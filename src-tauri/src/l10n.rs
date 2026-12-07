//! 后端用户可见文案：资源文件与代码分离，按语义 key 查找。
//! 语言在启动/保存设置时同步，避免后台线程每次读配置文件。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

static ZH: AtomicBool = AtomicBool::new(true);

fn load(raw: &str) -> HashMap<String, String> {
    serde_json::from_str(raw).unwrap_or_default()
}

static ZH_TEXT: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| load(include_str!("../locales/zh-CN.json")));
static EN_TEXT: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| load(include_str!("../locales/en-US.json")));

/// 切换后端文案语言；除 `zh-CN` 外的值一律按英文处理。
pub fn set_language(language: &str) {
    ZH.store(language == "zh-CN", Ordering::Relaxed);
}

/// 当前是否使用简体中文文案。
pub fn is_zh() -> bool {
    ZH.load(Ordering::Relaxed)
}

/// 按当前语言取语义 key 对应文案；未知 key 原样返回，避免静默丢信息。
pub fn text(key: &str) -> String {
    let table = if is_zh() { &*ZH_TEXT } else { &*EN_TEXT };
    table.get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// 翻译并替换命名占位符：`tr!("term.connect_failed", error = e)`。
/// 使用宏而不是运行时 format，避免把翻译文案拼进 Rust 源码。
#[macro_export]
macro_rules! tr {
    ($key:expr) => {
        $crate::l10n::text($key)
    };
    ($key:expr, $($name:ident = $val:expr),+ $(,)?) => {{
        let mut message = $crate::l10n::text($key);
        $(message = message.replace(
            concat!("{", stringify!($name), "}"),
            &$val.to_string(),
        );)+
        message
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_key_sets_match() {
        assert_eq!(ZH_TEXT.len(), EN_TEXT.len(), "中英文资源 key 数量不一致");
        for key in ZH_TEXT.keys() {
            assert!(EN_TEXT.contains_key(key), "英文资源缺少 key: {key}");
        }
    }

    #[test]
    fn language_switch_changes_backend_messages() {
        set_language("zh-CN");
        assert!(is_zh());
        assert_eq!(text("term.connecting"), "正在连接…");
        assert_eq!(
            crate::tr!("term.connect_failed", error = "x"),
            "连接失败：x"
        );
        set_language("en-US");
        assert!(!is_zh());
        assert_eq!(text("term.connecting"), "Connecting…");
        assert_eq!(
            crate::tr!("term.connect_failed", error = "x"),
            "Connection failed: x"
        );
        set_language("zh-CN");
    }
}
