//! SSH 私钥导入：把用户选择的文件复制到应用数据目录下的 keys 子目录，
//! 连接条目只保存这份受管路径，避免原文件被移动/删除后连接失效。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MAX_KEY_BYTES: u64 = 1024 * 1024;

/// 打开文件选择框，导入并返回受管路径；用户取消时返回 None。
pub fn import_for(link_id: &str) -> Result<Option<String>, String> {
    let title = crate::tr!("keys.dialog_title");
    let filter = crate::tr!("keys.dialog_filter");
    let all = crate::tr!("keys.dialog_all");
    let picked = rfd::FileDialog::new()
        .set_title(&title)
        .add_filter(&filter, &["pem", "key", "ppk", "txt"])
        .add_filter(&all, &["*"])
        .pick_file();
    let Some(src) = picked else {
        return Ok(None);
    };

    let meta = fs::metadata(&src).map_err(|e| crate::tr!("keys.read_failed", error = e))?;
    if !meta.is_file() {
        return Err(crate::tr!("keys.not_file"));
    }
    if meta.len() == 0 {
        return Err(crate::tr!("keys.empty"));
    }
    if meta.len() > MAX_KEY_BYTES {
        return Err(crate::tr!("keys.too_large", limit = MAX_KEY_BYTES));
    }

    let bytes = fs::read(&src).map_err(|e| crate::tr!("keys.read_failed", error = e))?;
    let dir = crate::store::data_dir().join("keys");
    fs::create_dir_all(&dir).map_err(|e| crate::tr!("keys.create_dir_failed", error = e))?;
    let dest = dir.join(managed_name(
        link_id,
        src.extension().and_then(|e| e.to_str()),
    ));
    crate::store::atomic_write(&dest, &bytes)
        .map_err(|e| crate::tr!("keys.write_failed", error = e))?;

    // 私钥是敏感文件：去掉继承权限，只给当前用户完全控制。
    // 失败就删掉刚写入的副本，避免留下一份权限不确定的私钥。
    if let Err(e) = restrict_to_current_user(&dest) {
        let _ = fs::remove_file(&dest);
        return Err(crate::tr!("keys.acl_failed", error = e));
    }

    Ok(Some(dest.to_string_lossy().into_owned()))
}

/// 生成受管文件名：link-id 只保留字母、数字、-、_，扩展名只保留短 ASCII。
fn managed_name(link_id: &str, ext: Option<&str>) -> String {
    let mut safe_id: String = link_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(80)
        .collect();
    if safe_id.is_empty() {
        safe_id.push_str("key");
    }
    let safe_ext = ext
        .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_else(|| "pem".into());
    format!("{safe_id}.{safe_ext}")
}

fn current_user() -> Result<String, String> {
    if let Ok(out) = Command::new("whoami").output() {
        if out.status.success() {
            let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !name.is_empty() {
                return Ok(name);
            }
        }
    }
    std::env::var("USERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| crate::tr!("keys.no_user"))
}

fn restrict_to_current_user(path: &Path) -> Result<(), String> {
    let user = current_user()?;
    let icacls = std::env::var("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("icacls.exe"))
        .ok()
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("icacls.exe"));
    let out = Command::new(icacls)
        .arg(path)
        .arg("/inheritance:r")
        .arg("/grant:r")
        .arg(format!("{}:F", user))
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if detail.is_empty() {
            crate::tr!("keys.icacls_failed", status = out.status)
        } else {
            detail
        })
    }
}

#[cfg(test)]
mod tests {
    use super::managed_name;

    #[test]
    fn managed_name_keeps_extension_and_strips_path_chars() {
        assert_eq!(managed_name("a/b..c", Some("PEM")), "abc.pem");
        assert_eq!(managed_name("", Some("key")), "key.key");
        assert_eq!(managed_name("id_01", None), "id_01.pem");
        assert_eq!(managed_name("x", Some("verylongextension")), "x.pem");
    }
}
