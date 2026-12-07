//! 数据模型、端点与默认值测试。
use super::*;

/// 密码不能出现在任何 Debug 输出里（日志、dbg!、panic 消息都可能带 Debug）
#[test]
fn debug_output_never_leaks_password() {
    let mut l = Link::new(RemoteKind::Ssh, None, "机".into());
    l.password = "Sup3r-Secret!".into();
    let text = format!("{:?}", l);
    assert!(
        !text.contains("Sup3r-Secret!"),
        "Debug 里出现了明文密码：{text}"
    );
    assert!(text.contains("***"), "应显示打码占位：{text}");
    // StoreData 整体打出来也不能漏
    let mut d = StoreData::with_system_defaults();
    d.links.push(l);
    let all = format!("{:?}", d);
    assert!(!all.contains("Sup3r-Secret!"));
}

/// RDP 系统默认值必须与实际生效的 mstsc 行为对齐（音频映射后 = 本地播放）。
#[test]
fn rdp_system_defaults_are_explicit() {
    let d = RdpSetting::system_default();
    assert_eq!(d.size_index, SIZE_AUTO);
    assert_eq!(d.color_depth, 4, "默认 32 位色");
    assert_eq!(d.audio, 1, "默认本机播放");
    assert_eq!(d.audio_capture, 2, "默认不录制");
    assert_eq!(d.keyboard, 3, "默认仅全屏时远程");
    assert_eq!(d.performance, 7, "默认自动检测连接质量");
    assert!(d.direct, "系统默认优先直连，跳过 .rdp 文件安全提示");
}

#[test]
fn putty_system_defaults_are_explicit() {
    let d = PuttySetting::system_default();
    assert_eq!(d.open_mode, OPEN_TAB);
    assert_eq!(d.font_size, 13);
    assert_eq!(d.font_name, "Consolas");
    assert_eq!(d.cursor, 2, "默认下划线光标");
    assert_eq!(d.charset, "UTF-8");
    assert_eq!(d.mouse_action, 1, "默认混合鼠标模式");
    assert_eq!(d.cjk_ambig_wide, Some(false));
    assert_eq!(d.caps_lock_cyr, Some(false));
    assert_eq!(d.backspace, 2, "默认 Delete(^?)");
    assert_eq!(d.home_end, 1, "默认标准 Home/End");
    assert_eq!(d.function_keys, 3, "默认 Xterm R6");
}

#[test]
fn host_port_defaults_and_overrides() {
    let mut link = Link::new(RemoteKind::Ssh, None, "a".into());
    assert_eq!(link.host_port(), ("".to_string(), 22));

    link.server = "1.2.3.4".into();
    assert_eq!(link.host_port(), ("1.2.3.4".to_string(), 22));

    link.server = "example.com:2222".into();
    assert_eq!(link.host_port(), ("example.com".to_string(), 2222));

    link.kind = RemoteKind::Telnet;
    link.server = "10.0.0.1".into();
    assert_eq!(link.host_port(), ("10.0.0.1".to_string(), 23));

    link.server = "[::1]:2022".into();
    assert_eq!(link.host_port(), ("::1".to_string(), 2022));

    link.server = "host:notaport".into();
    assert_eq!(link.host_port(), ("host:notaport".to_string(), 23));
}

/// 前后端共用的端点样例：Rust 解析结果必须与 `Logic.hostPort` 完全一致。
#[test]
fn endpoint_cases_match_shared_fixture() {
    #[derive(serde::Deserialize)]
    struct Case {
        kind: String,
        default_port: u16,
        server: String,
        host: String,
        port: u16,
        endpoint: String,
    }

    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../../../tests/fixtures/endpoint_cases.json"))
            .expect("端点样例 JSON 损坏");
    assert!(!cases.is_empty());

    for case in cases {
        let kind = match case.kind.as_str() {
            "rdp" => RemoteKind::Rdp,
            "ssh" => RemoteKind::Ssh,
            "telnet" => RemoteKind::Telnet,
            other => panic!("未知协议：{other}"),
        };
        assert_eq!(kind.default_port(), case.default_port, "样例默认端口错误");
        let mut link = Link::new(kind, None, "样例".into());
        link.server = case.server;
        assert_eq!(
            link.host_port(),
            (case.host, case.port),
            "host_port 与共享样例不一致：{}",
            link.server
        );
        assert_eq!(
            link.endpoint(),
            case.endpoint,
            "endpoint 与共享样例不一致：{}",
            link.server
        );
    }
}

#[test]
fn bare_ipv6_display_and_rdp_endpoint_are_bracketed() {
    let mut link = Link::new(RemoteKind::Rdp, None, "IPv6".into());
    link.server = "::1".into();
    assert_eq!(link.host_port(), ("::1".to_string(), 3389));
    assert_eq!(link.endpoint(), "[::1]:3389");
    assert_eq!(link.display_title(), "IPv6 ([::1])");

    link.server = "[::1]:3390".into();
    assert_eq!(link.endpoint(), "[::1]:3390");
    assert_eq!(link.display_title(), "IPv6 ([::1]:3390)");
}

#[test]
fn new_id_is_unique_uuid_v4() {
    let a = new_id();
    let b = new_id();
    assert_eq!(a.len(), 36);
    assert_eq!(&a[8..9], "-");
    assert_eq!(&a[13..14], "-");
    assert_eq!(&a[14..15], "4", "应为 UUID v4");
    assert_ne!(a, b);
}

#[test]
fn display_title_hides_default_port() {
    let mut link = Link::new(RemoteKind::Ssh, None, "跳板机".into());
    link.server = "10.0.0.11".into();
    assert_eq!(link.display_title(), "跳板机 (10.0.0.11)");
    link.server = "10.0.0.11:2200".into();
    assert_eq!(link.display_title(), "跳板机 (10.0.0.11:2200)");
}
