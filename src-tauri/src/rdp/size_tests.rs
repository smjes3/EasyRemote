//! RDP 分辨率/尺寸映射测试。
use super::*;
use crate::model::{Link, RemoteKind, SIZE_LIST_START};

fn link() -> Link {
    let mut l = Link::new(RemoteKind::Rdp, None, "Lhy3".into());
    l.server = "127.0.0.13".into();
    l.username = "Lhy3".into();
    l
}

#[test]
fn windowed_session_requests_exact_size() {
    let mut s = RdpSetting::system_default();
    s.size_index = SIZE_LIST_START + 8; // 1920x1080
    let text = rdp_content(&link(), &s);
    assert!(text.contains("screen mode id:i:1"));
    assert!(text.contains("desktopwidth:i:1920"));
    assert!(text.contains("desktopheight:i:1080"));
    // 固定分辨率必须真的固定：动态分辨率会把它改成 1853×1080 这种尺寸
    assert!(text.contains("dynamic resolution:i:0"));
    // 窗口装不下时靠 smart sizing 缩放显示，不裁剪、不改分辨率
    assert!(text.contains("smart sizing:i:1"));
    // winposstr 里必须是外框矩形（比桌面尺寸大出边框），不能再是 0,0,w,h
    assert!(text
        .lines()
        .any(|l| l.starts_with("winposstr:s:0,3,") && l != "winposstr:s:0,3,0,0,1920,1080"));
}

#[test]
fn window_is_centered_inside_work_area() {
    let area = WorkArea {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    // 小尺寸：居中，且不越界
    let (l, t, r, b) = window_rect_in(1280, 720, Some(area));
    assert_eq!(r - l, 1280 + FRAME_W as i32);
    assert_eq!(b - t, 720 + FRAME_H as i32);
    assert!(l > 0 && t > 0);
    assert!(l >= area.left && r <= area.right);
    assert!(t >= area.top && b <= area.bottom);
}

#[test]
fn oversized_request_is_clamped_to_work_area() {
    let area = WorkArea {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    // 1920×1080 在 1920×1040 的工作区里放不下：外框被夹到工作区
    let (l, t, r, b) = window_rect_in(1920, 1080, Some(area));
    assert_eq!((l, t, r, b), (0, 0, 1920, 1040));
}

#[test]
fn no_work_area_falls_back_to_origin() {
    assert_eq!(window_rect_in(1024, 768, None), (0, 0, 1024, 768));
}

/// 一套与 mstsc 默认行为一致、允许走 /v: 直连的设置。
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

/// 音频非“本机播放”时必须写 .rdp，直连不生效。
#[test]
fn audio_setting_forces_rdp_file_even_in_direct_mode() {
    let base = std::env::temp_dir().join(format!("sr-audio-{}", crate::model::new_id()));
    let mut st = direct_defaults();
    let p = prepare_in(&base, &link(), &st).unwrap();
    assert!(p.args[0].starts_with("/v:"), "默认音频才允许直连");

    st.audio = 1; // 本机播放 = audiomode 0，与 mstsc 默认一致
    let p = prepare_in(&base, &link(), &st).unwrap();
    assert!(p.args[0].starts_with("/v:"), "本机播放不应强制 .rdp");

    st.audio = 2; // 远程播放
    let p = prepare_in(&base, &link(), &st).unwrap();
    assert!(p.args[0].ends_with(".rdp"), "远程播放必须走 .rdp 文件");
    // .rdp 是 UTF-16LE + BOM，不能用 read_to_string
    let raw = fs::read(&p.args[0]).unwrap();
    let units: Vec<u16> = raw[2..]
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    let written = String::from_utf16_lossy(&units);
    assert!(written.contains("audiomode:i:1"), "应为远程播放");
    let _ = fs::remove_dir_all(&base);
}

/// 点击“连接”时唯一同步做的事就是写 .rdp + 拼参数，这里给它定个上限：
/// 如果哪天有人把 cmdkey / mstsc 的等待又挪回同步路径，这个测试会先炸。
#[test]
fn malicious_host_and_id_are_rejected_or_sanitized() {
    let base = std::env::temp_dir().join(format!("sr-inject-{}", crate::model::new_id()));
    let mut l = link();
    l.server = "10.0.0.1\r\nsession bpp:i:16".into();
    let mut st = RdpSetting::system_default();
    st.direct = false;
    assert!(prepare_in(&base, &l, &st).is_err(), "换行注入必须被拒绝");

    l.server = "10.0.0.1".into();
    l.id = "..\\..\\escape".into();
    let p = prepare_in(&base, &l, &st).unwrap();
    let arg = p.args.last().unwrap();
    assert!(
        !arg.contains(".."),
        "ID 里的路径穿越必须被换成哈希：{}",
        arg
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn stale_rdp_files_are_cleaned() {
    let dir = std::env::temp_dir().join(format!("sr-rdp-clean-{}", crate::model::new_id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("old.rdp"), b"old").unwrap();
    fs::write(dir.join("keep.txt"), b"keep").unwrap();
    let n = cleanup_stale_rdp_in(&dir, std::time::Duration::ZERO);
    assert_eq!(n, 1);
    assert!(!dir.join("old.rdp").exists());
    assert!(dir.join("keep.txt").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn click_path_prepare_is_fast() {
    let base = std::env::temp_dir().join(format!("sr-prep-{}", crate::model::new_id()));
    let mut s = RdpSetting::system_default();
    s.size_index = SIZE_LIST_START + 8;
    s.direct = false; // 走 .rdp 文件那条路径（写文件才是同步工作的主体）
    let t = std::time::Instant::now();
    for _ in 0..20 {
        let p = prepare_in(&base, &link(), &s).unwrap();
        assert!(p.args.last().unwrap().ends_with(".rdp"));
    }
    let per_call = t.elapsed().as_secs_f64() * 1000.0 / 20.0;
    assert!(per_call < 20.0, "单次准备耗时 {:.1}ms，太慢", per_call);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn rdp_file_is_utf16_with_bom() {
    let mut path = std::env::temp_dir();
    path.push(format!("simpleremote-{}.rdp", crate::model::new_id()));
    write_rdp_file(&path, &rdp_content(&link(), &RdpSetting::system_default())).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..2], &[0xFF, 0xFE]);
    let text = String::from_utf16_lossy(
        &bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect::<Vec<u16>>(),
    );
    assert!(text.contains("full address:s:127.0.0.13:3389"));
    let _ = std::fs::remove_file(&path);
}
