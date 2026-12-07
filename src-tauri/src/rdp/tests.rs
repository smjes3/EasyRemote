//! RDP 连接配置与凭据生成的单元测试。
use super::*;
use crate::model::{Link, RemoteKind, SIZE_FULLSCREEN, SIZE_LIST_START};

fn sample_link() -> Link {
    let mut link = Link::new(RemoteKind::Rdp, None, "财务服务器".into());
    link.server = "10.0.0.21:3389".into();
    link.username = "Administrator".into();
    link
}

#[test]
fn fullscreen_session_file() {
    let link = sample_link();
    let mut s = RdpSetting::system_default();
    s.size_index = SIZE_FULLSCREEN;
    s.color_depth = 4;
    s.audio = 3;
    s.keyboard = 2;
    s.redirect_clipboard = Some(true);
    s.redirect_drive = Some(true);
    let text = rdp_content(&link, &s);
    assert!(text.contains("full address:s:10.0.0.21:3389"));
    assert!(text.contains("username:s:Administrator"));
    assert!(text.contains("screen mode id:i:2"));
    assert!(text.contains("session bpp:i:32"));
    assert!(text.contains("audiomode:i:2")); // 不播放
    assert!(text.contains("keyboardhook:i:1")); // 远程应用
    assert!(text.contains("redirectclipboard:i:1"));
    assert!(text.contains("drivestoredirect:s:*"));
    assert!(!text.contains("desktopwidth"));
    // 不弹“未知的远程连接”安全警告
    assert!(text.contains("authentication level:i:0"));
}

/// audiomode 映射回归测试。
#[test]
fn audio_mode_mapping_matches_microsoft_spec() {
    let link = sample_link();
    let cases = [
        (0u32, "audiomode:i:0"), // 使用默认 → 本地播放
        (1, "audiomode:i:0"),    // 本机播放
        (2, "audiomode:i:1"),    // 远程播放
        (3, "audiomode:i:2"),    // 不播放
    ];
    for (audio, expected) in cases {
        let mut s = RdpSetting::default();
        s.audio = audio;
        let text = rdp_content(&link, &s);
        assert!(
            text.lines().any(|l| l == expected),
            "audio={} 应生成 {}，实际音频行: {:?}",
            audio,
            expected,
            text.lines()
                .filter(|l| l.starts_with("audiomode"))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn fixed_resolution_session_file() {
    let link = sample_link();
    let mut s = RdpSetting::system_default();
    s.size_index = SIZE_LIST_START; // 列表第一个分辨率 1024x768
    s.redirect_drive = Some(false);
    let text = rdp_content(&link, &s);
    assert!(text.contains("screen mode id:i:1"));
    assert!(text.contains("desktopwidth:i:1024"));
    assert!(text.contains("desktopheight:i:768"));
    // lines() 会去掉行尾的 \r\n，因此直接比较整行即可
    assert!(text.lines().any(|l| l == "drivestoredirect:s:"));
}
