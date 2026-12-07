//! 本地存储：data.json（连接数据，可加密）与 settings.json（界面偏好）。

use std::fs;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{AeadCore, Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use pbkdf2::pbkdf2_hmac;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::StoreData;

/// 数据目录：%APPDATA%\EasyRemote（首次运行从旧目录迁入）。
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                Path::new(&appdata).join("EasyRemote")
            } else {
                fallback_data_dir()
            }
        } else {
            fallback_data_dir()
        };
        // 一次性迁移：旧目录存在、新目录尚不存在时整体改名
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                let old = Path::new(&appdata).join("SimpleRemoteRust");
                if old.is_dir() && !dir.exists() {
                    let _ = fs::rename(&old, &dir);
                }
            }
        }
        dir
    })
    .clone()
}

fn fallback_data_dir() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("data")
}

/// 当前数据目录下的连接数据文件。
pub fn data_file() -> PathBuf {
    data_dir().join("data.json")
}

/// 当前数据目录下的界面/启动偏好文件。
pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

/// 原子写：临时文件 + rename，避免中断后留下半截文件。
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let tmp = path.with_file_name(format!(".{}.tmp", name));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// 用户偏好（对应 UserSettings.xml 的 UserHabits / General 节点）
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default = "d_width")]
    pub window_width: f32,
    #[serde(default = "d_height")]
    pub window_height: f32,
    #[serde(default)]
    pub window_maximized: bool,
    #[serde(default = "yes")]
    pub pane_open: bool,
    #[serde(default = "d_tree_width")]
    pub tree_width: f32,
    #[serde(default)]
    pub expanded: Vec<String>,
    /// true 表示 data.json 已用密码加密
    #[serde(default)]
    pub has_password: bool,
    /// 密钥派生盐（明文保存，用于下次登录重新派生密钥）
    #[serde(default)]
    pub kdf_salt: Option<String>,
    /// 点击窗口关闭按钮时最小化到系统托盘（而不是退出程序）
    #[serde(default)]
    pub minimize_to_tray: bool,
    /// 界面语言：首次启动按系统时区决定（中国时区 zh-CN，其余 en-US），用户可手动覆盖
    #[serde(default = "d_lang")]
    pub language: String,
    /// 最近一次检查更新日期（对应 FinalCheckDateTime）
    #[serde(default)]
    pub last_check: String,
}

fn d_width() -> f32 {
    1000.0
}
fn d_height() -> f32 {
    760.0
}
fn d_tree_width() -> f32 {
    260.0
}
fn yes() -> bool {
    true
}
/// 默认语言：中国时区用中文，其余英文。
fn d_lang() -> String {
    let tz = crate::winreg::read_string(
        crate::winreg::Root::LocalMachine,
        r"SYSTEM\CurrentControlSet\Control\TimeZoneInformation",
        "TimeZoneKeyName",
    );
    language_for_timezone(tz.as_deref()).into()
}

/// 时区和默认语言的映射，抽成纯函数便于单测（不依赖真实系统时区）。
fn language_for_timezone(tz: Option<&str>) -> &'static str {
    match tz {
        Some("China Standard Time") => "zh-CN",
        _ => "en-US",
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            window_width: d_width(),
            window_height: d_height(),
            window_maximized: false,
            pane_open: true,
            tree_width: d_tree_width(),
            expanded: Vec::new(),
            has_password: false,
            kdf_salt: None,
            minimize_to_tray: false,
            language: d_lang(),
            last_check: String::new(),
        }
    }
}

impl Prefs {
    /// 读取偏好；文件缺失或损坏时使用默认值。
    pub fn load() -> Self {
        match fs::read_to_string(settings_file()) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// 原子保存偏好；写入失败不覆盖旧文件。
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = atomic_write(&settings_file(), text.as_bytes());
        }
    }
}

// ---- 密码学：PBKDF2-HMAC-SHA256 + AES-256-GCM ----

/// AES-256-GCM 使用的 32 字节密钥。
pub type Key = [u8; 32];

/// 迭代次数：210,000 是 OWASP 2023 对 PBKDF2-HMAC-SHA256 的建议值。
const PBKDF2_ITERATIONS: u32 = 210_000;
const KDF_PBKDF2: &str = "pbkdf2-sha256";
/// 旧版信封没有 kdf 字段，空串代表旧式的 SHA-256 链式迭代，只在解密旧文件时用。
const KDF_LEGACY: &str = "legacy-sha256";

/// 标准 PBKDF2-HMAC-SHA256（RFC 2898）；实现由 `pbkdf2` crate 提供。
fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    pbkdf2_hmac::<Sha256>(password, salt, iterations, out);
}

/// 旧版的“PBKDF2 风格”链式迭代（不是真正的 PBKDF2），仅用于解密历史文件。
fn derive_key_legacy(password: &str, salt: &[u8]) -> Key {
    let mut acc = Sha256::new();
    acc.update(salt);
    acc.update(password.as_bytes());
    let mut digest = acc.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    for _ in 1..120_000 {
        let mut h = Sha256::new();
        h.update(out);
        h.update(salt);
        digest = h.finalize();
        out.copy_from_slice(&digest);
    }
    out
}

/// 生成新的随机盐（base64），用于自定义密码的 PBKDF2 信封。
pub fn new_salt() -> String {
    let salt = Aes256Gcm::generate_nonce(&mut OsRng);
    B64.encode(salt.as_slice())
}

/// 用当前算法派生密钥。
pub fn key_from_password(password: &str, salt_b64: &str) -> Option<Key> {
    let salt = B64.decode(salt_b64).ok()?;
    let mut out = [0u8; 32];
    pbkdf2_sha256(password.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut out);
    Some(out)
}

/// 按信封记录的算法派生（兼容旧文件）。
fn key_for_kdf(password: &str, salt_b64: &str, kdf: &str) -> Option<Key> {
    let salt = B64.decode(salt_b64).ok()?;
    match kdf {
        KDF_PBKDF2 => {
            let mut out = [0u8; 32];
            pbkdf2_sha256(password.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut out);
            Some(out)
        }
        // 没有 kdf 字段的旧信封（version 1/2）用的是旧链式算法
        KDF_LEGACY | "" => Some(derive_key_legacy(password, &salt)),
        _ => None,
    }
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u32,
    encrypted: bool,
    /// 加密方式："aes"（自定义密码）或 "dpapi"（默认，绑定当前 Windows 用户）
    #[serde(default)]
    method: String,
    #[serde(default)]
    salt: String,
    #[serde(default)]
    nonce: String,
    /// 密钥派生算法。空串 = 旧版链式 SHA-256（兼容旧文件）；新文件写 "pbkdf2-sha256"
    #[serde(default)]
    kdf: String,
    /// base64 密文；只有老版本（version 1 且未加密）才是明文 JSON
    payload: String,
}

/// 数据文件格式版本：1/2 为历史格式，3 为当前 PBKDF2 + AES/DPAPI。
const FORMAT_VERSION: u32 = 3;

/// 加载数据文件的结果
pub enum LoadResult {
    /// 已正常解密的数据
    Plain(StoreData),
    /// 老版本留下的明文数据文件：能用，但调用方应立即重新保存一次（自动转成加密）
    LegacyPlain(StoreData),
    /// 用旧 KDF 加密的数据，解密成功但**必须迁移**到 PBKDF2（调用方持有密码）
    LegacyKdf(StoreData),
    /// 已加密，需要用户输入密码
    NeedPassword,
    /// 已加密，密码错误
    BadPassword,
    /// 首次运行/文件损坏，使用默认数据
    Fresh,
    /// 其它错误
    Failed(String),
}

/// 从默认数据文件加载；返回值区分首次运行、需要密码、密码错误和损坏。
pub fn load_data(password: Option<&str>) -> LoadResult {
    load_data_at(&data_file(), password)
}

fn load_data_at(path: &Path, password: Option<&str>) -> LoadResult {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        // 只有“文件本来就不存在”才是首次运行。其它错误（权限、文件被占用、
        // 路径异常）绝不能当成空数据——否则编辑后一保存就把原文件覆盖没了。
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LoadResult::Fresh,
        Err(e) => {
            return LoadResult::Failed(crate::tr!(
                "store.read_failed",
                path = path.display(),
                error = e
            ))
        }
    };
    let env: Envelope = match serde_json::from_str(&text) {
        Ok(e) => e,
        Err(e) => return LoadResult::Failed(crate::tr!("store.format_error", error = e)),
    };
    if !env.encrypted {
        // 老版本明文文件：解析出来后交给调用方，让它立刻按新格式重存
        return match serde_json::from_str::<StoreData>(&env.payload) {
            Ok(d) => LoadResult::LegacyPlain(d),
            Err(e) => LoadResult::Failed(crate::tr!("store.parse_failed", error = e)),
        };
    }

    if env.method == "dpapi" {
        let Some(blob) = B64.decode(env.payload.as_bytes()).ok() else {
            return LoadResult::Failed(crate::tr!("store.corrupt_base64"));
        };
        let Some(plain) = crate::dpapi::unprotect(&blob) else {
            return LoadResult::Failed(crate::tr!("store.decrypt_failed"));
        };
        let text = String::from_utf8_lossy(&plain).to_string();
        return match serde_json::from_str::<StoreData>(&text) {
            Ok(d) => LoadResult::Plain(d),
            Err(e) => LoadResult::Failed(crate::tr!("store.parse_failed", error = e)),
        };
    }
    let Some(password) = password else {
        return LoadResult::NeedPassword;
    };
    let legacy_kdf = env.kdf.is_empty() || env.kdf == KDF_LEGACY;
    let Some(key) = key_for_kdf(password, &env.salt, &env.kdf) else {
        return LoadResult::Failed(crate::tr!("store.unknown_kdf", kdf = env.kdf));
    };
    match decrypt(&key, &env.nonce, &env.payload) {
        Some(plain) => match serde_json::from_str::<StoreData>(&plain) {
            // 旧 KDF 解开了也要标记迁移：下次保存换成 PBKDF2 + 新盐
            Ok(d) if legacy_kdf => LoadResult::LegacyKdf(d),
            Ok(d) => LoadResult::Plain(d),
            Err(e) => LoadResult::Failed(crate::tr!("store.parse_failed", error = e)),
        },
        None => LoadResult::BadPassword,
    }
}

/// 将数据写入默认文件；`key` 为 `None` 时使用 DPAPI，否则使用 AES-256-GCM。
///
/// # Errors
///
/// 目录创建、序列化或加密失败时返回可展示的错误文本。
pub fn save_data(data: &StoreData, key: Option<&Key>, salt: &str) -> Result<(), String> {
    let _ = fs::create_dir_all(data_dir());
    save_data_at(&data_file(), data, key, salt)
}

fn save_data_at(
    path: &Path,
    data: &StoreData,
    key: Option<&Key>,
    salt: &str,
) -> Result<(), String> {
    let json = serde_json::to_string(data).map_err(|e| e.to_string())?;
    let env = match key {
        None => {
            // 没有自定义密码 → 用 DPAPI 保护。**绝不写明文**。
            let blob = crate::dpapi::protect(json.as_bytes())
                .ok_or_else(|| crate::tr!("store.dpapi_unavailable"))?;
            Envelope {
                version: FORMAT_VERSION,
                encrypted: true,
                method: "dpapi".into(),
                salt: String::new(),
                nonce: String::new(),
                kdf: String::new(),
                payload: B64.encode(blob),
            }
        }
        Some(key) => {
            let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
            let cipher = Aes256Gcm::new(key.into());
            let encrypted = cipher
                .encrypt(&nonce, json.as_bytes())
                .map_err(|_| crate::tr!("store.encrypt_failed"))?;
            Envelope {
                version: FORMAT_VERSION,
                encrypted: true,
                method: "aes".into(),
                salt: salt.to_string(),
                nonce: B64.encode(nonce.as_slice()),
                kdf: KDF_PBKDF2.into(),
                payload: B64.encode(encrypted),
            }
        }
    };
    let text = serde_json::to_string_pretty(&env).map_err(|e| e.to_string())?;
    atomic_write(path, text.as_bytes()).map_err(|e| crate::tr!("store.write_failed", error = e))
}

fn decrypt(key: &Key, nonce_b64: &str, payload_b64: &str) -> Option<String> {
    let nonce_bytes = B64.decode(nonce_b64).ok()?;
    let cipher_bytes = B64.decode(payload_b64).ok()?;
    let cipher = Aes256Gcm::new(key.into());
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plain = cipher.decrypt(nonce, cipher_bytes.as_slice()).ok()?;
    String::from_utf8(plain).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Link, RemoteKind};

    fn tmp_file(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "simpleremote-test-{}-{}",
            tag,
            crate::model::new_id()
        ));
        p.push("data.json");
        p
    }

    #[test]
    fn default_language_follows_system_timezone() {
        // 只有中国标准时间默认中文，其余时区（含读不到）默认英文
        assert_eq!(language_for_timezone(Some("China Standard Time")), "zh-CN");
        assert_eq!(
            language_for_timezone(Some("Pacific Standard Time")),
            "en-US"
        );
        assert_eq!(language_for_timezone(Some("Tokyo Standard Time")), "en-US");
        assert_eq!(
            language_for_timezone(Some("Singapore Standard Time")),
            "en-US"
        );
        assert_eq!(language_for_timezone(None), "en-US");
        assert_eq!(language_for_timezone(Some("")), "en-US");
    }

    #[test]
    fn prefs_roundtrip_keeps_window_geometry_and_defaults() {
        let prefs = Prefs {
            window_width: 1280.0,
            window_height: 820.0,
            window_maximized: true,
            pane_open: false,
            tree_width: 320.0,
            expanded: vec!["d1".into()],
            has_password: true,
            kdf_salt: Some("salt".into()),
            minimize_to_tray: true,
            language: "zh-CN".into(),
            last_check: "2026-12-07".into(),
        };
        let text = serde_json::to_string(&prefs).unwrap();
        let back: Prefs = serde_json::from_str(&text).unwrap();
        assert_eq!(back.window_width, 1280.0);
        assert_eq!(back.window_height, 820.0);
        assert!(back.window_maximized);
        assert_eq!(back.tree_width, 320.0);
        assert_eq!(back.expanded, vec!["d1".to_string()]);
        assert!(back.minimize_to_tray);

        // 旧 settings.json 只有窗口字段时，其余字段应回退默认值
        let legacy: Prefs = serde_json::from_str(
            r#"{"window_width":1440,"window_height":900,"window_maximized":true}"#,
        )
        .unwrap();
        assert_eq!(legacy.window_width, 1440.0);
        assert!(legacy.window_maximized);
        assert!(!legacy.minimize_to_tray);
        assert!(legacy.tree_width > 0.0);
    }

    fn sample_data() -> StoreData {
        let mut data = StoreData::with_system_defaults();
        let mut link = Link::new(RemoteKind::Ssh, None, "测试机".into());
        link.server = "10.0.0.5".into();
        link.password = "p@ss".into();
        data.links.push(link);
        data
    }

    /// 默认路径：不设密码也必须落盘为密文（DPAPI），且读回来不用密码
    #[test]
    fn default_save_is_encrypted_by_dpapi() {
        let path = tmp_file("dpapi");
        let data = sample_data();
        save_data_at(&path, &data, None, "").unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("p@ss"), "文件里不能出现明文密码");
        assert!(!raw.contains("10.0.0.5"), "文件里不能出现明文服务器地址");
        assert!(raw.contains("\"method\": \"dpapi\""), "应标记为 DPAPI 加密");
        assert!(raw.contains("\"encrypted\": true"));

        match load_data_at(&path, None) {
            LoadResult::Plain(loaded) => {
                assert_eq!(loaded.links.len(), 1);
                assert_eq!(loaded.links[0].name, "测试机");
                assert_eq!(loaded.links[0].server, "10.0.0.5");
                assert_eq!(loaded.links[0].password, "p@ss");
            }
            _ => panic!("DPAPI 数据应能无密码读回"),
        }
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    /// 老版本留下的明文文件：要能读，并且被标记成待迁移
    #[test]
    fn legacy_plaintext_is_readable_and_flagged() {
        let path = tmp_file("legacy");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let pretty = serde_json::to_string(&sample_data()).unwrap();
        let legacy = format!(
            "{{\n  \"version\": 1,\n  \"encrypted\": false,\n  \"salt\": \"\",\n  \"nonce\": \"\",\n  \"payload\": {}\n}}",
            serde_json::to_string(&pretty).unwrap()
        );
        fs::write(&path, legacy).unwrap();
        match load_data_at(&path, None) {
            LoadResult::LegacyPlain(d) => assert_eq!(d.links[0].password, "p@ss"),
            _ => panic!("老明文文件应被识别为待迁移"),
        }
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn encrypted_roundtrip_requires_password() {
        let path = tmp_file("enc");
        let data = sample_data();
        let salt = new_salt();
        let key = key_from_password("s3cret", &salt).unwrap();
        save_data_at(&path, &data, Some(&key), &salt).unwrap();

        // 文件里不应出现明文密码
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("p@ss"));
        assert!(raw.contains("\"encrypted\": true"));

        assert!(matches!(
            load_data_at(&path, None),
            LoadResult::NeedPassword
        ));
        assert!(matches!(
            load_data_at(&path, Some("wrong")),
            LoadResult::BadPassword
        ));
        match load_data_at(&path, Some("s3cret")) {
            LoadResult::Plain(d) => assert_eq!(d.links[0].password, "p@ss"),
            _ => panic!("正确密码应能解密"),
        }
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    /// 文件不可读（这里是传目录）必须先报错，不能退化成 Fresh——
    /// 否则启动后一保存就把原来的数据覆盖成空表。
    #[test]
    fn unreadable_data_file_is_not_fresh() {
        let dir = std::env::temp_dir().join(format!("sr-unreadable-{}", crate::model::new_id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(matches!(load_data_at(&dir, None), LoadResult::Failed(_)));
        let missing = dir.join("does-not-exist.json");
        assert!(matches!(load_data_at(&missing, None), LoadResult::Fresh));
        let _ = fs::remove_dir_all(&dir);
    }

    /// 原子写必须真的覆盖旧文件，且不能留下临时文件
    #[test]
    fn atomic_write_replaces_existing_file() {
        let dir = std::env::temp_dir().join(format!("sr-atomic-{}", crate::model::new_id()));
        let path = dir.join("x.json");
        atomic_write(&path, b"old").unwrap();
        atomic_write(&path, b"new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert!(
            !dir.join(".x.json.tmp").exists(),
            "临时文件必须被 rename 掉"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// RFC 6070 标准向量，确认手写的 PBKDF2 没有实现偏差
    #[test]
    fn pbkdf2_matches_rfc6070_vectors() {
        let salt = b"salt";
        let mut out = [0u8; 20];
        pbkdf2_sha256(b"password", salt, 1, &mut out);
        assert_eq!(hex(&out), "120fb6cffcf8b32c43e7225256c4f837a86548c9");
        pbkdf2_sha256(b"password", salt, 2, &mut out);
        assert_eq!(hex(&out), "ae4d0c95af6b46d32d0adff928f06dd02a303f8e");
        pbkdf2_sha256(b"password", salt, 4096, &mut out);
        assert_eq!(hex(&out), "c5e478d59288c841aa530db6845c4c8d962893a0");
        // 多块输出
        let mut long = [0u8; 30];
        pbkdf2_sha256(b"password", salt, 4096, &mut long);
        assert_eq!(
            hex(&long),
            "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98"
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }

    /// 旧版（无 kdf 字段、链式 SHA-256）加密文件必须能打开，并被标记待迁移
    #[test]
    fn legacy_kdf_file_decrypts_and_is_flagged_for_migration() {
        let path = tmp_file("legacy-kdf");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let data = sample_data();
        let salt = new_salt();
        let salt_bytes = B64.decode(&salt).unwrap();
        let key = derive_key_legacy("s3cret", &salt_bytes);
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let cipher = Aes256Gcm::new((&key).into());
        let encrypted = cipher
            .encrypt(&nonce, serde_json::to_string(&data).unwrap().as_bytes())
            .unwrap();
        let env = Envelope {
            version: 2,
            encrypted: true,
            method: "aes".into(),
            salt: salt.clone(),
            nonce: B64.encode(nonce.as_slice()),
            kdf: String::new(), // 旧文件没有这个字段
            payload: B64.encode(encrypted),
        };
        fs::write(&path, serde_json::to_string_pretty(&env).unwrap()).unwrap();

        match load_data_at(&path, Some("s3cret")) {
            LoadResult::LegacyKdf(d) => assert_eq!(d.links[0].password, "p@ss"),
            other => panic!("旧 KDF 文件应被标记迁移，实际 {:?}", discriminant(&other)),
        }
        // 迁移后重存：kdf 变成 PBKDF2，且用新算法能读回
        let new_salt = new_salt();
        let new_key = key_from_password("s3cret", &new_salt).unwrap();
        save_data_at(&path, &data, Some(&new_key), &new_salt).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains(KDF_PBKDF2));
        assert!(matches!(
            load_data_at(&path, Some("s3cret")),
            LoadResult::Plain(_)
        ));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    fn discriminant<T>(_: &T) -> &'static str {
        "other"
    }

    #[test]
    fn key_derivation_is_deterministic() {
        let salt = new_salt();
        let a = key_from_password("abc", &salt).unwrap();
        let b = key_from_password("abc", &salt).unwrap();
        let c = key_from_password("abd", &salt).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
