//! RDP 设置矩阵与回退测试。
use super::*;

fn link() -> Link {
    let mut l = Link::new(crate::model::RemoteKind::Rdp, None, "matrix".into());
    l.server = "10.0.0.10".into();
    l
}

fn direct_defaults() -> RdpSetting {
    RdpSetting {
        size_index: SIZE_AUTO,
        performance: 7,
        color_depth: 4,
        audio: 0,
        audio_capture: 0,
        keyboard: 3,
        redirect_printer: Some(false),
        redirect_clipboard: Some(true),
        redirect_smartcard: Some(false),
        redirect_port: Some(false),
        redirect_drive: Some(false),
        direct: true,
    }
}

/// 颜色下拉的 5 个选项必须逐个映射到 .rdp 的 session bpp，
/// 不能只对“使用默认设置”做处理。
#[test]
fn color_depth_maps_to_session_bpp() {
    for (depth, bpp) in [(0u32, 32), (1, 15), (2, 16), (3, 24), (4, 32)] {
        let mut s = RdpSetting::default();
        s.color_depth = depth;
        let text = rdp_content(&link(), &s);
        assert!(
            text.lines().any(|l| l == format!("session bpp:i:{}", bpp)),
            "color_depth={} 应生成 session bpp:i:{}，实际: {:?}",
            depth,
            bpp,
            text.lines()
                .filter(|l| l.starts_with("session bpp"))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn performance_maps_to_connection_type() {
    for (perf, expected) in [
        (0u32, 7),
        (1, 1),
        (2, 2),
        (3, 3),
        (4, 4),
        (5, 5),
        (6, 6),
        (7, 7),
    ] {
        let mut s = RdpSetting::default();
        s.performance = perf;
        let text = rdp_content(&link(), &s);
        assert!(
            text.lines()
                .any(|l| l == format!("connection type:i:{}", expected)),
            "performance={} 应生成 connection type:i:{}",
            perf,
            expected
        );
    }
}

#[test]
fn keyboard_maps_to_keyboardhook() {
    for (kbd, expected) in [(0u32, 2), (1, 0), (2, 1), (3, 2)] {
        let mut s = RdpSetting::default();
        s.keyboard = kbd;
        let text = rdp_content(&link(), &s);
        assert!(
            text.lines()
                .any(|l| l == format!("keyboardhook:i:{}", expected)),
            "keyboard={} 应生成 keyboardhook:i:{}",
            kbd,
            expected
        );
    }
}

#[test]
fn audio_capture_maps_to_audiocapturemode() {
    for (rec, expected) in [(0u32, 0), (1, 1), (2, 0)] {
        let mut s = RdpSetting::default();
        s.audio_capture = rec;
        let text = rdp_content(&link(), &s);
        assert!(
            text.lines()
                .any(|l| l == format!("audiocapturemode:i:{}", expected)),
            "audio_capture={} 应生成 audiocapturemode:i:{}",
            rec,
            expected
        );
    }
}

/// 三态重定向：None/Some(false) 用 mstsc 默认，Some(true) 必须显式打开。
#[test]
fn redirect_switches_are_written_explicitly() {
    let mut s = RdpSetting::default();
    s.redirect_clipboard = Some(true);
    s.redirect_printer = Some(true);
    s.redirect_smartcard = Some(true);
    s.redirect_port = Some(true);
    s.redirect_drive = Some(true);
    let on = rdp_content(&link(), &s);
    for line in [
        "redirectclipboard:i:1",
        "redirectprinters:i:1",
        "redirectsmartcards:i:1",
        "redirectcomports:i:1",
        "drivestoredirect:s:*",
    ] {
        assert!(on.lines().any(|l| l == line), "缺少 {}", line);
    }

    s.redirect_clipboard = Some(false);
    s.redirect_printer = Some(false);
    s.redirect_smartcard = Some(false);
    s.redirect_port = Some(false);
    s.redirect_drive = Some(false);
    let off = rdp_content(&link(), &s);
    for line in [
        "redirectclipboard:i:0",
        "redirectprinters:i:0",
        "redirectsmartcards:i:0",
        "redirectcomports:i:0",
        "drivestoredirect:s:",
    ] {
        assert!(off.lines().any(|l| l == line), "缺少 {}", line);
    }
}

/// 回归：直连 + 非默认颜色深度必须回退 .rdp。
#[test]
fn non_default_color_depth_forces_rdp_file() {
    let base = std::env::temp_dir().join(format!("sr-color-{}", crate::model::new_id()));
    let mut s = direct_defaults();
    let p = prepare_in(&base, &link(), &s).unwrap();
    assert!(p.args[0].starts_with("/v:"), "全默认时允许直连");

    s.color_depth = 2; // 16 位
    let p = prepare_in(&base, &link(), &s).unwrap();
    assert!(p.args[0].ends_with(".rdp"), "改颜色后必须写 .rdp");
    let raw = fs::read(&p.args[0]).unwrap();
    let text = String::from_utf16_lossy(
        &raw[2..]
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect::<Vec<u16>>(),
    );
    assert!(text.contains("session bpp:i:16"), "颜色深度必须写入 .rdp");
    let _ = fs::remove_dir_all(&base);
}

/// 举一反三：所有文件级设置只要偏离 mstsc 默认，都必须让直连失效。
#[test]
fn every_file_level_setting_forces_rdp_file() {
    let cases: Vec<(&str, Box<dyn Fn(&mut RdpSetting)>)> = vec![
        ("performance", Box::new(|s| s.performance = 2)),
        ("color_depth", Box::new(|s| s.color_depth = 3)),
        ("audio", Box::new(|s| s.audio = 2)),
        ("audio_capture", Box::new(|s| s.audio_capture = 1)),
        ("keyboard", Box::new(|s| s.keyboard = 1)),
        (
            "redirect_printer",
            Box::new(|s| s.redirect_printer = Some(true)),
        ),
        (
            "redirect_clipboard",
            Box::new(|s| s.redirect_clipboard = Some(false)),
        ),
        (
            "redirect_smartcard",
            Box::new(|s| s.redirect_smartcard = Some(true)),
        ),
        ("redirect_port", Box::new(|s| s.redirect_port = Some(true))),
        (
            "redirect_drive",
            Box::new(|s| s.redirect_drive = Some(true)),
        ),
    ];
    for (name, mutate) in cases {
        let base = std::env::temp_dir().join(format!("sr-direct-{}", crate::model::new_id()));
        let mut s = direct_defaults();
        mutate(&mut s);
        let p = prepare_in(&base, &link(), &s).unwrap();
        assert!(
            p.args[0].ends_with(".rdp"),
            "{} 偏离默认值时必须回退 .rdp，实际参数: {:?}",
            name,
            p.args
        );
        let _ = fs::remove_dir_all(&base);
    }
}

/// 直连开关本身必须有效：全默认 → /v:，关掉直连 → .rdp。
#[test]
fn direct_switch_changes_launch_mode() {
    let base = std::env::temp_dir().join(format!("sr-direct-sw-{}", crate::model::new_id()));
    let mut s = direct_defaults();
    assert!(prepare_in(&base, &link(), &s).unwrap().args[0].starts_with("/v:"));
    s.direct = false;
    assert!(prepare_in(&base, &link(), &s).unwrap().args[0].ends_with(".rdp"));
    let _ = fs::remove_dir_all(&base);
}
