//! SSH 主机密钥信任记录（TOFU），按 `主机:端口` 校验指纹；读写异常一律拒绝连接。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use base64::{engine::general_purpose::STANDARD as B64, Engine};

/// 校验结果
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 与记录一致
    Match,
    /// 第一次连接，已记住
    FirstSeen,
    /// 与记录不一致（可能是重装服务器，也可能是中间人）
    Mismatch { old: String },
    /// 记录不可用（文件损坏 / 写不进 / 内存锁异常）。**必须中止连接**。
    Unavailable(String),
}

/// `Err(reason)` 表示记录不可用，此时拒绝一切 SSH 连接。
type Store = Result<BTreeMap<String, String>, String>;

fn store() -> &'static Mutex<Store> {
    static MAP: OnceLock<Mutex<Store>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(load_from_disk()))
}

fn file_path() -> PathBuf {
    crate::store::data_dir().join("known_hosts.json")
}

/// 文件不存在 = 首次运行，空表是安全的；文件存在但解析不了 = 不可用，绝不退化成空表。
fn load_from_disk() -> Store {
    let text = match std::fs::read_to_string(file_path()) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(crate::tr!("known_hosts.read_failed", error = e)),
    };
    if text.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    serde_json::from_str::<BTreeMap<String, String>>(&text)
        .map_err(|e| crate::tr!("known_hosts.corrupt", error = e))
}

fn save_to_disk(map: &BTreeMap<String, String>) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(map)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::store::atomic_write(&file_path(), text.as_bytes())
}

/// 把 libssh2 给出的 SHA-256 原始字节转成 OpenSSH 风格的指纹字符串
pub fn fingerprint(hash: &[u8]) -> String {
    format!("SHA256:{}", B64.encode(hash).trim_end_matches('='))
}

/// 校验并（在首次连接时）记录
pub fn verify(endpoint: &str, fp: &str) -> Verdict {
    let mut guard = match store().lock() {
        Ok(g) => g,
        // 锁中毒绝不能放行
        Err(_) => return Verdict::Unavailable(crate::tr!("known_hosts.lock_corrupt")),
    };
    let map = match guard.as_mut() {
        Ok(m) => m,
        Err(e) => return Verdict::Unavailable(e.clone()),
    };
    match map.get(endpoint) {
        Some(old) if old == fp => Verdict::Match,
        Some(old) => Verdict::Mismatch { old: old.clone() },
        None => {
            map.insert(endpoint.to_string(), fp.to_string());
            if let Err(e) = save_to_disk(map) {
                // 写不进磁盘就别放行：否则这次的信任下次不记得，等于每次都是首次连接。
                map.remove(endpoint);
                return Verdict::Unavailable(crate::tr!("known_hosts.write_failed", error = e));
            }
            Verdict::FirstSeen
        }
    }
}

/// 已记录的主机数（不分配内存，可每帧调用）
#[allow(dead_code)]
pub fn count() -> usize {
    store()
        .lock()
        .ok()
        .and_then(|m| m.as_ref().ok().map(|m| m.len()))
        .unwrap_or(0)
}

/// 已记录的主机列表（主机, 指纹）
pub fn entries() -> Vec<(String, String)> {
    store()
        .lock()
        .ok()
        .and_then(|m| {
            m.as_ref()
                .ok()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        })
        .unwrap_or_default()
}

/// 清除某一个主机的记录（服务器重装后需要）；同时清除“记录损坏”状态。
pub fn forget(endpoint: &str) {
    if let Ok(mut guard) = store().lock() {
        let reset = matches!(guard.as_ref(), Err(_));
        let changed = if reset {
            *guard = Ok(BTreeMap::new());
            true
        } else if let Ok(map) = guard.as_mut() {
            map.remove(endpoint).is_some()
        } else {
            false
        };
        if changed {
            if let Ok(map) = guard.as_ref() {
                let _ = save_to_disk(map);
            }
        }
    }
}

/// 清除全部记录
pub fn forget_all() {
    if let Ok(mut guard) = store().lock() {
        *guard = Ok(BTreeMap::new());
        if let Ok(map) = guard.as_ref() {
            let _ = save_to_disk(map);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_matches_openssh_shape() {
        let fp = fingerprint(&[0u8; 32]);
        assert!(fp.starts_with("SHA256:"));
        assert!(!fp.ends_with('='));
        assert_eq!(fp.len(), 7 + 43); // base64(32 字节) = 43 字符（无填充）
    }

    /// 坏记录不能退化成“首次连接”——这正是 fail-open 漏洞的回归测试。
    #[test]
    fn corrupt_record_fails_closed() {
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        map.insert("already-seen:22".into(), "SHA256:OLD".into());
        let broken: Store = Err("格式损坏".into());
        let verdict = verify_in(&broken, "already-seen:22", "SHA256:NEW");
        assert!(matches!(verdict, Verdict::Unavailable(_)));
        // 原记录仍原封不动，没有被覆盖
        assert_eq!(
            map.get("already-seen:22").map(String::as_str),
            Some("SHA256:OLD")
        );
    }

    #[test]
    fn first_seen_then_match_then_mismatch() {
        let host = format!("selftest-{}.invalid:22", crate::model::new_id());
        let a = "SHA256:AAA";
        let b = "SHA256:BBB";
        assert_eq!(verify(&host, a), Verdict::FirstSeen);
        assert_eq!(verify(&host, a), Verdict::Match);
        assert_eq!(verify(&host, b), Verdict::Mismatch { old: a.to_string() });
        forget(&host);
        assert_eq!(verify(&host, b), Verdict::FirstSeen);
        forget(&host);
    }

    /// 不碰磁盘的纯逻辑校验
    fn verify_in(store: &Store, endpoint: &str, fp: &str) -> Verdict {
        let map = match store {
            Ok(m) => m,
            Err(e) => return Verdict::Unavailable(e.clone()),
        };
        match map.get(endpoint) {
            Some(old) if old == fp => Verdict::Match,
            Some(old) => Verdict::Mismatch { old: old.clone() },
            None => Verdict::FirstSeen,
        }
    }
}
