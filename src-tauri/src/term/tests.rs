//! 终端会话、Telnet 协商与字符集解码测试。
use super::*;
use crate::model::{Link, PuttySetting, RemoteKind};

#[test]
fn term_status_follows_ui_language() {
    crate::l10n::set_language("zh-CN");
    assert_eq!(TermStatus::Connecting.text(), "正在连接…");
    assert_eq!(TermStatus::Error("x".into()).text(), "连接失败：x");
    assert_eq!(TermStatus::Error("x".into()).kind(), "error");
    assert_eq!(TermStatus::Connected.kind(), "connected");
    crate::l10n::set_language("en-US");
    assert_eq!(TermStatus::Connecting.text(), "Connecting…");
    assert_eq!(TermStatus::Error("x".into()).text(), "Connection failed: x");
    crate::l10n::set_language("zh-CN");
}

#[test]
fn telnet_negotiation_is_filtered_and_answered() {
    let mut buf = vec![
        IAC, DO, OPT_TTYPE, // 要求终端类型
        IAC, DO, 99, // 未支持选项
        b'h', b'i', // 正常数据
    ];
    let (payload, replies) = telnet_parse(&mut buf);
    assert_eq!(payload, b"hi".to_vec());
    assert_eq!(replies[0], IAC);
    assert_eq!(replies[1], WILL);
    assert_eq!(replies[2], OPT_TTYPE);
    // 第二个选项应答 WONT 99
    assert_eq!(&replies[3..6], &[IAC, WONT, 99]);
    assert!(buf.is_empty());
}

#[test]
fn telnet_literal_iac_is_kept() {
    let mut buf = vec![IAC, IAC, b'a'];
    let (payload, replies) = telnet_parse(&mut buf);
    assert_eq!(payload, vec![IAC, b'a']);
    assert!(replies.is_empty());
}

#[test]
fn line_ending_fixups() {
    assert_eq!(fix_line_endings(b"a\nb", (false, false)), b"a\nb".to_vec());
    assert_eq!(fix_line_endings(b"a\nb", (true, false)), b"a\r\nb".to_vec());
    assert_eq!(fix_line_endings(b"a\rb", (false, true)), b"a\r\nb".to_vec());
    // 已经成对的不重复补
    assert_eq!(
        fix_line_endings(b"a\r\nb", (true, true)),
        b"a\r\nb".to_vec()
    );
}

/// 字符集下拉的每个标签都要落到明确的解码器，未知值回退 UTF-8。
#[test]
fn charset_labels_are_normalized() {
    assert_eq!(Charset::from_label(""), Charset::Utf8);
    assert_eq!(Charset::from_label("UTF-8"), Charset::Utf8);
    assert_eq!(Charset::from_label("utf8"), Charset::Utf8);
    assert_eq!(Charset::from_label("GBK"), Charset::Gbk);
    assert_eq!(Charset::from_label(" gb18030 "), Charset::Gb18030);
    assert_eq!(Charset::from_label("Big5"), Charset::Big5);
    assert!(matches!(Charset::from_label("KOI8-R"), Charset::Other(_)));
    assert!(matches!(
        Charset::from_label("Windows-1252"),
        Charset::Other(_)
    ));
    assert_eq!(Charset::from_label("不存在的编码"), Charset::Utf8);
}

#[test]
fn non_chinese_legacy_encoding_decodes() {
    // Windows-1252 的 0x80 是欧元符号
    let mut d = StreamDecoder::new(Charset::from_label("Windows-1252"));
    assert_eq!(String::from_utf8(d.decode(&[0x80])).unwrap(), "€");
}

#[test]
fn utf8_is_passed_through_byte_for_byte() {
    let mut d = StreamDecoder::new(Charset::Utf8);
    let raw = "中文 abc".as_bytes();
    assert_eq!(d.decode(raw), raw);
}

/// GBK 的多字节字符可能被 TCP 拆成两个包，解码器必须把半个字符留在内部。
#[test]
fn gbk_decodes_chinese_across_split_chunks() {
    // “中文”的 GBK 编码：D6 D0 CE C4
    let bytes = [0xD6u8, 0xD0, 0xCE, 0xC4];
    let mut d = StreamDecoder::new(Charset::Gbk);
    let first = d.decode(&bytes[..3]);
    let second = d.decode(&bytes[3..]);
    let text = String::from_utf8([first, second].concat()).expect("输出必须是 UTF-8");
    assert_eq!(text, "中文");
}

#[test]
fn gb18030_and_big5_decode_chinese() {
    // “中文”的 Big5 编码：A4 A4 A4 E5
    let mut big5 = StreamDecoder::new(Charset::Big5);
    let text = String::from_utf8(big5.decode(&[0xA4, 0xA4, 0xA4, 0xE5])).unwrap();
    assert_eq!(text, "中文");

    // GB18030 与 GBK 对常用汉字一致
    let mut gb = StreamDecoder::new(Charset::Gb18030);
    let text = String::from_utf8(gb.decode(&[0xD6, 0xD0, 0xCE, 0xC4])).unwrap();
    assert_eq!(text, "中文");
}

#[test]
fn invalid_bytes_become_replacement_char_not_panic() {
    let mut d = StreamDecoder::new(Charset::Gbk);
    // 0x81 是合法的 GBK 首字节，后面跟空格（不是合法尾字节）→ 替换符 + 空格
    let mut bytes = d.decode(&[0x81, 0x20]);
    bytes.extend(d.finish());
    let text = String::from_utf8(bytes).unwrap();
    assert!(
        text.contains('\u{FFFD}'),
        "非法字节应替换为 U+FFFD，实际: {text:?}"
    );
    assert!(text.ends_with(' '), "空格必须保留，实际: {text:?}");
}

/// PuttySetting.charset → 会话解码器的映射。
#[test]
fn charset_setting_reaches_session_decoder() {
    let mut s = PuttySetting::system_default();
    s.charset = "GBK".into();
    assert_eq!(Charset::from_label(&s.charset), Charset::Gbk);

    // 未设置（0 值/空串）回退 UTF-8
    let z = PuttySetting::default();
    assert_eq!(Charset::from_label(&z.charset), Charset::Utf8);
}

/// 手动验证（需要网络）：真实服务器的主机密钥指纹算得出、格式对。
///   cargo test ssh_host_key_fingerprint -- --ignored --nocapture
#[test]
#[ignore]
fn ssh_host_key_fingerprint_from_github() {
    use ssh2::Session;
    let tcp = std::net::TcpStream::connect("github.com:22").expect("连不上 github:22");
    let mut sess = Session::new().unwrap();
    sess.set_tcp_stream(tcp);
    sess.handshake().expect("握手失败");
    let hash = sess
        .host_key_hash(ssh2::HashType::Sha256)
        .expect("拿不到主机密钥哈希");
    let fp = crate::known_hosts::fingerprint(hash);
    println!("github.com:22 指纹 = {}", fp);
    assert!(fp.starts_with("SHA256:"));
    assert_eq!(fp.len(), 7 + 43);
}

#[test]
fn telnet_prompts_and_failures_are_recognized() {
    assert!(telnet_prompt_user("Welcome\r\nlogin: "));
    assert!(telnet_prompt_user("Username:"));
    assert!(telnet_prompt_user("User Name:"));
    assert!(!telnet_prompt_user("Last login: yesterday"));
    assert!(telnet_prompt_password("Password:"));
    assert!(telnet_prompt_password("passcode: "));
    assert!(telnet_login_failed("Login incorrect\r\n"));
    assert!(telnet_login_failed("Authentication failed"));
    assert!(telnet_login_failed("Invalid password"));
    assert!(!telnet_login_failed("Welcome to the device"));
    assert!(!telnet_login_failed("Last login: today"));
}

/// Telnet 自动登录：收到 login:/Password: 后发送保存的用户名/密码，
/// 并识别远端的 Login incorrect，避免用户误以为连接成功。
#[test]
fn telnet_auto_login_and_failure_notice() {
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"Welcome\r\nlogin: ");
            let mut got = Vec::new();
            let mut buf = [0u8; 256];
            // 读到用户名行，忽略 Telnet 协商字节
            while !String::from_utf8_lossy(&got).contains("root\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                }
            }
            let _ = stream.write_all(b"Password: ");
            got.clear();
            while !String::from_utf8_lossy(&got).contains("secret\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => return,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                }
            }
            let _ = stream.write_all(b"Login incorrect\r\nlogin: ");
            std::thread::sleep(Duration::from_millis(200));
        }
    });

    let mut link = Link::new(RemoteKind::Telnet, None, "local".into());
    link.server = format!("127.0.0.1:{}", port);
    link.username = "root".into();
    link.password = "secret".into();
    let term = Terminal::connect(&link, &PuttySetting::system_default(), 80, 24);

    for _ in 0..300 {
        std::thread::sleep(Duration::from_millis(20));
        if matches!(term.state(), TermStatus::Error(_)) {
            break;
        }
    }
    assert!(
        matches!(term.state(), TermStatus::Error(_)),
        "Telnet 登录失败应进入错误状态"
    );
    assert!(
        term.screen_text().contains("Login incorrect"),
        "远端登录失败文案应显示在终端"
    );
}

/// 端到端：真实 TCP 回显服务 + Telnet 会话线程
#[test]
fn telnet_session_roundtrip() {
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"server-ready\r\n");
            let mut buf = [0u8; 256];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        // 原样回显（不解析 telnet 协商，仅验证链路）
                        if stream.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    });

    let mut link = Link::new(RemoteKind::Telnet, None, "local".into());
    link.server = format!("127.0.0.1:{}", port);
    let term = Terminal::connect(&link, &PuttySetting::system_default(), 80, 24);

    let wait_for = |needle: &str| -> bool {
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(20));
            if let Ok(p) = term.parser.lock() {
                if p.screen().contents().contains(needle) {
                    return true;
                }
            }
        }
        false
    };

    assert!(wait_for("server-ready"), "应收到服务端欢迎语");
    assert_eq!(term.state(), TermStatus::Connected);

    // 客户端不做本地回显，屏幕上出现 "ping" 说明输入经服务端往返成功
    assert!(!wait_for("ping"), "此时不应有输入回显");
    term.send(b"ping".to_vec());
    assert!(wait_for("ping"), "输入应被服务端回显");
}
