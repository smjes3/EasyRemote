//! WebView2 Runtime 预检：在 Tauri 创建窗口之前给出可操作的提示。
//!
//! Tauri 2 依赖 Edge WebView2。Windows 10 1803+ / Windows 11 通常自带，
//! 但企业镜像、精简系统或策略清理后可能缺失；缺失时直接启动只会得到
//! 一个没有窗口的进程，用户很难判断原因。这里不静默安装，只在随包
//! 带有官方 Evergreen Bootstrapper 时询问后执行，并再次校验结果。

use std::path::{Path, PathBuf};

use crate::winreg::{read_string, Root};

const CLIENT_ID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const DOWNLOAD_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// 返回已安装的 WebView2 Runtime 版本；固定运行时目录也算可用。
pub fn runtime_version() -> Option<String> {
    if let Ok(folder) = std::env::var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER") {
        if !folder.trim().is_empty() && Path::new(&folder).exists() {
            return Some("fixed-runtime".to_string());
        }
    }

    let keys = [
        format!("SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{CLIENT_ID}"),
        format!("SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{CLIENT_ID}"),
    ];
    for root in [Root::CurrentUser, Root::LocalMachine] {
        for key in &keys {
            if let Some(version) = read_string(root, key, "pv") {
                let version = version.trim().to_string();
                if !version.is_empty() && version != "0.0.0.0" {
                    return Some(version);
                }
            }
        }
    }
    None
}

fn bootstrapper_candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(dir) = std::env::current_exe().and_then(|p| {
        p.parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no exe parent"))
    }) {
        dirs.push(dir);
    }
    if let Ok(dir) = std::env::current_dir() {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    let names = [
        "MicrosoftEdgeWebview2Setup.exe",
        "MicrosoftEdgeWebView2Setup.exe",
        "WebView2Setup.exe",
    ];
    dirs.iter()
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .filter(|path| path.is_file())
        .collect()
}

fn message(text: &str, yes_no: bool) -> bool {
    use rfd::{MessageButtons, MessageDialog, MessageLevel};
    let dialog = MessageDialog::new()
        .set_title("EasyRemote / WebView2")
        .set_description(text)
        .set_level(MessageLevel::Warning)
        .set_buttons(if yes_no {
            MessageButtons::YesNo
        } else {
            MessageButtons::Ok
        });
    if yes_no {
        dialog.show() == rfd::MessageDialogResult::Yes
    } else {
        let _ = dialog.show();
        false
    }
}

/// 在进入 Tauri 之前确保 WebView2 可用；返回 false 时调用方应直接退出。
pub fn ensure_runtime() -> bool {
    if runtime_version().is_some() {
        return true;
    }

    let Some(installer) = bootstrapper_candidates().into_iter().next() else {
        message(
            &format!(
                "EasyRemote 需要 Microsoft Edge WebView2 Runtime。\n\n\
                 当前系统未检测到运行时，且程序目录中没有 WebView2 安装器。\n\
                 请安装 Evergreen Runtime 后重新启动：\n{DOWNLOAD_URL}\n\n\
                 EasyRemote requires the Microsoft Edge WebView2 Runtime."
            ),
            false,
        );
        return false;
    };

    let prompt = format!(
        "EasyRemote 需要 Microsoft Edge WebView2 Runtime。\n\n\
         已找到随包安装器：\n{}\n\n\
         是否现在安装？安装过程可能需要联网，并可能弹出系统权限提示。",
        installer.display()
    );
    if !message(&prompt, true) {
        return false;
    }

    let status = std::process::Command::new(&installer)
        .args(["/silent", "/install"])
        .status();
    if status.as_ref().is_ok_and(|s| s.success()) && runtime_version().is_some() {
        return true;
    }

    message(
        &format!(
            "WebView2 安装未完成或安装后仍未检测到运行时。\n\
             请手动安装 Evergreen Runtime 后重试：\n{DOWNLOAD_URL}"
        ),
        false,
    );
    false
}
