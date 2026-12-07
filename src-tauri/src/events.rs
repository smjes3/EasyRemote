//! 后端向前端推送事件的小工具。
//! 全局保存 AppHandle；所有后台线程都能安全地 emit。

use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};

static APP: OnceLock<AppHandle> = OnceLock::new();

/// 初始化全局事件发送器；应在 Tauri setup 阶段调用一次。
pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

/// 右下角提示：title + message
pub fn notice(title: &str, message: &str) {
    #[derive(Clone, serde::Serialize)]
    struct Payload {
        title: String,
        message: String,
    }
    if let Some(app) = APP.get() {
        let _ = app.emit(
            "notice",
            Payload {
                title: title.to_string(),
                message: message.to_string(),
            },
        );
    }
}

/// 终端有新输出：前端收到后重绘该会话
pub fn terminal(session_id: &str, screen: &str, status: &str, kind: &str) {
    #[derive(Clone, serde::Serialize)]
    struct Payload {
        id: String,
        screen: String,
        status: String,
        kind: String,
    }
    if let Some(app) = APP.get() {
        let _ = app.emit(
            "terminal-update",
            Payload {
                id: session_id.to_string(),
                screen: screen.to_string(),
                status: status.to_string(),
                kind: kind.to_string(),
            },
        );
    }
}

/// 写一行到应用日志（沿用旧版的 perf.log 位置）
pub fn log(text: &str) {
    use std::io::Write;
    let dir = crate::store::data_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("app.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "[{}] {}", crate::winreg::local_time(), text);
    }
}
