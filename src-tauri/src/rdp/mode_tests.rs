//! RDP 打开模式归一化测试。
use super::*;

fn link() -> Link {
    let mut l = Link::new(crate::model::RemoteKind::Rdp, None, "x".into());
    l.server = "10.0.0.9".into();
    l
}

#[test]
fn auto_mode_follows_window() {
    let mut s = RdpSetting::system_default();
    s.size_index = SIZE_AUTO;
    assert_eq!(screen_mode(&s), ScreenMode::Auto);
    let text = rdp_content(&link(), &s);
    assert!(text.contains("screen mode id:i:1"));
    assert!(text.contains("dynamic resolution:i:1"));
    assert!(text.contains("smart sizing:i:1"));
    // 自适应不应写死尺寸
    assert!(!text.contains("desktopwidth"));
}

#[test]
fn unknown_index_falls_back_to_auto() {
    let mut s = RdpSetting::system_default();
    s.size_index = 999;
    assert_eq!(screen_mode(&s), ScreenMode::Auto);
}

#[test]
fn security_warning_suppressed() {
    let text = rdp_content(&link(), &RdpSetting::system_default());
    assert!(text.contains("authentication level:i:0"));
    assert!(!text.contains("authentication level:i:2"));
}
