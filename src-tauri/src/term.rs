//! 终端工作线程：SSH（libssh2）与 Telnet 的收发、协商和屏幕解析。

mod session;

pub use session::*;

use session::{ConnCfg, StreamDecoder, TermCmd, TermStatus};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
fn connect_tcp(host: &str, port: u16) -> std::io::Result<TcpStream> {
    let timeout = Duration::from_secs(12);
    let addrs: Vec<_> = (host, port).to_socket_addrs()?.collect();
    let mut last_err = std::io::Error::new(
        std::io::ErrorKind::NotFound,
        crate::tr!("term.resolve_failed"),
    );
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn set_status(status: &Arc<Mutex<TermStatus>>, s: TermStatus) {
    if let Ok(mut guard) = status.lock() {
        *guard = s;
    }
}

fn mark_closed(status: &Arc<Mutex<TermStatus>>, closed: &Arc<Mutex<bool>>) {
    if let Ok(mut c) = closed.lock() {
        *c = true;
    }
    let mut guard = status.lock().unwrap();
    if matches!(*guard, TermStatus::Connecting | TermStatus::Connected) {
        *guard = TermStatus::Closed;
    }
}

/// 取出所有待发送内容：返回 (是否要求关闭, 最新一次尺寸)
fn drain_input(rx: &Receiver<TermCmd>, out: &mut Vec<u8>) -> (bool, Option<(u16, u16)>) {
    let mut resize = None;
    loop {
        match rx.try_recv() {
            Ok(TermCmd::Data(d)) => out.extend_from_slice(&d),
            Ok(TermCmd::Close) => return (true, resize),
            Ok(TermCmd::Resize(c, r)) => resize = Some((c, r)),
            Err(TryRecvError::Empty) => return (false, resize),
            Err(TryRecvError::Disconnected) => return (true, resize),
        }
    }
}

// ---- SSH ----

fn ssh_worker(
    cfg: &mut ConnCfg,
    rows: u32,
    cols: u32,
    parser: Arc<Mutex<vt100::Parser>>,
    status: Arc<Mutex<TermStatus>>,
    closed: Arc<Mutex<bool>>,
    rx: Receiver<TermCmd>,
    line_fix: (bool, bool),
    charset: Charset,
    rev: Arc<AtomicU64>,
    wake: Wake,
) {
    let result = ssh_run(
        cfg, rows, cols, &parser, &status, &closed, &rx, line_fix, charset, &rev,
    );
    wake();
    match result {
        Ok(()) => mark_closed(&status, &closed),
        Err(e) => {
            if let Ok(mut s) = status.lock() {
                if matches!(*s, TermStatus::Connecting | TermStatus::Connected) {
                    *s = TermStatus::Error(e);
                }
            }
            if let Ok(mut c) = closed.lock() {
                *c = true;
            }
        }
    }
}

fn ssh_run(
    cfg: &mut ConnCfg,
    rows: u32,
    cols: u32,
    parser: &Arc<Mutex<vt100::Parser>>,
    status: &Arc<Mutex<TermStatus>>,
    _closed: &Arc<Mutex<bool>>,
    rx: &Receiver<TermCmd>,
    line_fix: (bool, bool),
    charset: Charset,
    rev: &Arc<AtomicU64>,
) -> Result<(), String> {
    use ssh2::Session;

    if cfg.host.is_empty() {
        return Err(crate::tr!("term.server_required"));
    }
    let tcp = connect_tcp(&cfg.host, cfg.port)
        .map_err(|e| format!("{}:{} - {}", cfg.host, cfg.port, e))?;

    let mut sess = Session::new().map_err(|e| e.to_string())?;
    sess.set_tcp_stream(tcp);
    sess.set_timeout(20_000);
    sess.handshake()
        .map_err(|e| crate::tr!("term.ssh_handshake", error = e.message()))?;

    // 主机密钥校验（TOFU）：不校验就等于把密码交给任何能劫持连接的人。
    let endpoint = format!("{}:{}", cfg.host, cfg.port);
    let fp = match sess.host_key_hash(ssh2::HashType::Sha256) {
        Some(h) => crate::known_hosts::fingerprint(h),
        None => return Err(crate::tr!("term.host_key_missing")),
    };
    match crate::known_hosts::verify(&endpoint, &fp) {
        crate::known_hosts::Verdict::Match => {}
        crate::known_hosts::Verdict::FirstSeen => {
            crate::events::notice(
                &crate::tr!("term.host_key_first_seen"),
                &crate::tr!("term.fingerprint", endpoint = endpoint, fingerprint = fp),
            );
        }
        crate::known_hosts::Verdict::Mismatch { old } => {
            return Err(crate::tr!(
                "term.host_key_changed",
                endpoint = endpoint,
                old = old,
                new = fp
            ));
        }
        // 记录损坏/不可写时绝不能当成“首次连接”重新信任，否则正好给中间人开门。
        crate::known_hosts::Verdict::Unavailable(reason) => {
            return Err(crate::tr!("term.host_key_unavailable", reason = reason));
        }
    }

    // 私钥优先，失败后再尝试密码；只配了私钥时保留私钥错误。
    let mut key_error: Option<String> = None;
    if !cfg.key_file.trim().is_empty() {
        let key = Path::new(cfg.key_file.trim());
        if !key.exists() {
            return Err(crate::tr!("term.key_missing", path = key.display()));
        }
        if let Err(e) = sess.userauth_pubkey_file(&cfg.user, None, key, None) {
            key_error = Some(e.message().to_string());
        }
    }
    if !sess.authenticated() {
        if let Some(key_error) = key_error.as_deref() {
            if cfg.pass.is_empty() {
                return Err(crate::tr!("term.key_auth_failed", error = key_error));
            }
        }
        sess.userauth_password(&cfg.user, &cfg.pass)
            .map_err(|e| match key_error.as_deref() {
                Some(key_error) => crate::tr!(
                    "term.both_auth_failed",
                    key_error = key_error,
                    password_error = e.message()
                ),
                None => crate::tr!("term.password_auth_failed", error = e.message()),
            })?;
    }
    if !sess.authenticated() {
        return Err(crate::tr!("term.auth_failed"));
    }

    let mut channel = sess.channel_session().map_err(|e| e.to_string())?;
    channel
        .request_pty("xterm-256color", None, Some((cols, rows, 0, 0)))
        .map_err(|e| crate::tr!("term.pty_failed", error = e.message()))?;
    channel
        .shell()
        .map_err(|e| crate::tr!("term.shell_failed", error = e.message()))?;

    set_status(status, TermStatus::Connected);
    rev.fetch_add(1, Ordering::Relaxed);
    // 之后所有阻塞调用 15ms 超时，保证按键能及时送出
    sess.set_timeout(15);

    let mut buf = [0u8; 8192];
    let mut pending: Vec<u8> = Vec::new();
    let mut decoder = StreamDecoder::new(charset);

    loop {
        let (close, resize) = drain_input(rx, &mut pending);
        if close {
            let _ = channel.send_eof();
            let _ = channel.close();
            return Ok(());
        }
        if let Some((c, r)) = resize {
            let _ = channel.request_pty_size(c as u32, r as u32, None, None);
        }

        if !pending.is_empty() {
            let data = std::mem::take(&mut pending);
            if channel.write_all(&data).is_err() && channel.eof() {
                return Ok(());
            }
            let _ = channel.flush();
        }

        match channel.read(&mut buf) {
            Ok(0) => {
                if channel.eof() {
                    let tail = decoder.finish();
                    if !tail.is_empty() {
                        let data = fix_line_endings(&tail, line_fix);
                        if let Ok(mut p) = parser.lock() {
                            p.process(&data);
                        }
                        rev.fetch_add(1, Ordering::Relaxed);
                    }
                    return Ok(());
                }
            }
            Ok(n) => {
                let decoded = decoder.decode(&buf[..n]);
                let data = fix_line_endings(&decoded, line_fix);
                if let Ok(mut p) = parser.lock() {
                    p.process(&data);
                }
                rev.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                if channel.eof() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(6));
            }
        }
    }
}

// ---- Telnet ----

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const OPT_SGA: u8 = 3;
const OPT_TTYPE: u8 = 24;
const OPT_NAWS: u8 = 31;

/// Telnet 没有协议级的认证结果，只能跟着远端提示走：
/// 看到 login:/Password: 时自动发送保存的凭据，看到常见失败文案时提示。
#[derive(Clone, Copy, Debug, PartialEq)]
enum TelnetLogin {
    WaitUser,
    WaitPass,
    Done,
    Failed,
}

fn telnet_tail(text: &str) -> String {
    text.rsplit(|c| c == '\r' || c == '\n')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

fn telnet_prompt_user(text: &str) -> bool {
    let tail = telnet_tail(text);
    tail.ends_with("login:")
        || tail.ends_with("login: ")
        || tail.ends_with("username:")
        || tail.ends_with("user name:")
        || tail.ends_with("user:")
}

fn telnet_prompt_password(text: &str) -> bool {
    let tail = telnet_tail(text);
    tail.ends_with("password:") || tail.ends_with("passcode:")
}

fn telnet_login_failed(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "login incorrect",
        "login failed",
        "login invalid",
        "authentication failed",
        "password incorrect",
        "invalid password",
        "access denied",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn telnet_trim_probe(probe: &mut String) {
    const MAX: usize = 4096;
    if probe.len() > MAX {
        let keep = probe.len() - MAX;
        let cut = probe
            .char_indices()
            .find(|(i, _)| *i >= keep)
            .map(|(i, _)| i)
            .unwrap_or(probe.len());
        probe.drain(..cut);
    }
}

fn telnet_worker(
    cfg: &mut ConnCfg,
    rows: u32,
    cols: u32,
    parser: Arc<Mutex<vt100::Parser>>,
    status: Arc<Mutex<TermStatus>>,
    closed: Arc<Mutex<bool>>,
    rx: Receiver<TermCmd>,
    line_fix: (bool, bool),
    charset: Charset,
    rev: Arc<AtomicU64>,
    wake: Wake,
) {
    telnet_session(
        cfg,
        rows,
        cols,
        parser,
        status,
        closed,
        rx,
        line_fix,
        charset,
        rev,
        wake.clone(),
    );
    // 会话结束（正常关闭或出错）后一定要唤醒 UI，否则状态行不会刷新
    wake();
}

fn telnet_session(
    cfg: &mut ConnCfg,
    rows: u32,
    cols: u32,
    parser: Arc<Mutex<vt100::Parser>>,
    status: Arc<Mutex<TermStatus>>,
    closed: Arc<Mutex<bool>>,
    rx: Receiver<TermCmd>,
    line_fix: (bool, bool),
    charset: Charset,
    rev: Arc<AtomicU64>,
    wake: Wake,
) {
    let mut size = (cols as u16, rows as u16);
    if cfg.host.is_empty() {
        set_status(
            &status,
            TermStatus::Error(crate::tr!("term.server_required")),
        );
        if let Ok(mut c) = closed.lock() {
            *c = true;
        }
        return;
    }
    let mut stream = match connect_tcp(&cfg.host, cfg.port) {
        Ok(s) => s,
        Err(e) => {
            set_status(&status, TermStatus::Error(e.to_string()));
            if let Ok(mut c) = closed.lock() {
                *c = true;
            }
            return;
        }
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(15)));

    // 初始协商：声明支持终端类型与窗口大小
    let hello = [
        IAC, WILL, OPT_TTYPE, IAC, WILL, OPT_NAWS, IAC, WILL, OPT_SGA, IAC, DO, OPT_SGA,
    ];
    let _ = stream.write_all(&hello);

    set_status(&status, TermStatus::Connected);
    rev.fetch_add(1, Ordering::Relaxed);
    wake();

    let mut buf = [0u8; 8192];
    let mut pending: Vec<u8> = Vec::new();
    let mut frame: Vec<u8> = Vec::new(); // 未处理完的 IAC 序列
    let mut decoder = StreamDecoder::new(charset);
    let mut login = TelnetLogin::WaitUser;
    let mut login_probe = String::new();
    let mut login_notice_sent = false;
    let auto_user = cfg.user.trim().to_string();
    let auto_pass = cfg.pass.clone();

    loop {
        let (close, resize) = drain_input(&rx, &mut pending);
        if close {
            let _ = stream.shutdown(std::net::Shutdown::Both);
            mark_closed(&status, &closed);
            return;
        }
        if let Some((c, r)) = resize {
            size = (c, r);
            // NAWS 子协商：IAC SB 31 宽(2字节) 高(2字节) IAC SE
            let naws = [
                IAC,
                SB,
                OPT_NAWS,
                (c >> 8) as u8,
                c as u8,
                (r >> 8) as u8,
                r as u8,
                IAC,
                SE,
            ];
            let _ = stream.write_all(&naws);
        }
        let _ = size;
        if !pending.is_empty() {
            // 上次登录失败后用户开始手动重试：把状态条从红色恢复为“已连接”，
            // 避免已经能继续操作了还一直显示失败。
            if login == TelnetLogin::Failed {
                login = TelnetLogin::Done;
                set_status(&status, TermStatus::Connected);
            }
            let data = std::mem::take(&mut pending);
            if stream.write_all(&data).is_err() {
                mark_closed(&status, &closed);
                return;
            }
        }

        match stream.read(&mut buf) {
            Ok(0) => {
                let tail = decoder.finish();
                if !tail.is_empty() {
                    let data = fix_line_endings(&tail, line_fix);
                    if let Ok(mut p) = parser.lock() {
                        p.process(&data);
                    }
                    rev.fetch_add(1, Ordering::Relaxed);
                }
                mark_closed(&status, &closed);
                return;
            }
            Ok(n) => {
                frame.extend_from_slice(&buf[..n]);
                let (payload, replies) = telnet_parse(&mut frame);
                if !replies.is_empty() {
                    let _ = stream.write_all(&replies);
                }
                if !payload.is_empty() {
                    let decoded = decoder.decode(&payload);
                    if !auto_user.is_empty() {
                        login_probe.push_str(&String::from_utf8_lossy(&decoded));
                        telnet_trim_probe(&mut login_probe);
                        if telnet_login_failed(&login_probe) {
                            if login != TelnetLogin::Failed {
                                login = TelnetLogin::Failed;
                                set_status(
                                    &status,
                                    TermStatus::Error(crate::tr!("term.telnet_login_failed")),
                                );
                                if !login_notice_sent {
                                    login_notice_sent = true;
                                    crate::events::notice(
                                        &crate::tr!("term.telnet_login_failed"),
                                        &crate::tr!("term.telnet_login_failed_hint"),
                                    );
                                }
                            }
                            login_probe.clear();
                        } else if login == TelnetLogin::WaitUser && telnet_prompt_user(&login_probe)
                        {
                            let line = format!("{}\r\n", auto_user);
                            if stream.write_all(line.as_bytes()).is_err() {
                                mark_closed(&status, &closed);
                                return;
                            }
                            login = TelnetLogin::WaitPass;
                            login_probe.clear();
                            wake();
                        } else if login == TelnetLogin::WaitPass
                            && telnet_prompt_password(&login_probe)
                        {
                            let line = format!("{}\r\n", auto_pass);
                            if stream.write_all(line.as_bytes()).is_err() {
                                mark_closed(&status, &closed);
                                return;
                            }
                            login = TelnetLogin::Done;
                            login_probe.clear();
                            wake();
                        }
                    }
                    let data = fix_line_endings(&decoded, line_fix);
                    if let Ok(mut p) = parser.lock() {
                        p.process(&data);
                    }
                    rev.fetch_add(1, Ordering::Relaxed);
                    wake();
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => {
                mark_closed(&status, &closed);
                return;
            }
        }
    }
}

/// 按设置补齐换行：LF→CRLF / CR→CRLF（对应 Putty 的两个换行选项）
fn fix_line_endings(data: &[u8], opts: (bool, bool)) -> Vec<u8> {
    let (lf_to_crlf, cr_to_crlf) = opts;
    if !lf_to_crlf && !cr_to_crlf {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(data.len() + 8);
    let mut prev = 0u8;
    let mut skip_lf = false;
    for &b in data {
        if skip_lf {
            skip_lf = false;
            if b == b'\n' {
                prev = b;
                continue;
            }
        }
        if cr_to_crlf && b == b'\r' {
            out.push(b'\r');
            out.push(b'\n');
            skip_lf = true;
            prev = b'\r';
            continue;
        }
        if lf_to_crlf && b == b'\n' && prev != b'\r' {
            out.push(b'\r');
        }
        out.push(b);
        prev = b;
    }
    out
}

/// 过滤 telnet 协商字节，返回（可显示数据，需要回送的协商响应）
fn telnet_parse(buffer: &mut Vec<u8>) -> (Vec<u8>, Vec<u8>) {
    let mut payload = Vec::with_capacity(buffer.len());
    let mut replies = Vec::new();
    let mut i = 0;
    while i < buffer.len() {
        let b = buffer[i];
        if b != IAC {
            payload.push(b);
            i += 1;
            continue;
        }
        // 需要后续字节
        if i + 1 >= buffer.len() {
            break;
        }
        let cmd = buffer[i + 1];
        match cmd {
            WILL | WONT | DO | DONT => {
                if i + 2 >= buffer.len() {
                    break;
                }
                let opt = buffer[i + 2];
                match cmd {
                    DO => {
                        // 对端要求我们开启某选项
                        if opt == OPT_SGA || opt == OPT_TTYPE || opt == OPT_NAWS {
                            replies.extend_from_slice(&[IAC, WILL, opt]);
                        } else {
                            replies.extend_from_slice(&[IAC, WONT, opt]);
                        }
                    }
                    WILL => {
                        // 对端声明开启某选项：只接受抑制 GA
                        if opt == OPT_SGA {
                            replies.extend_from_slice(&[IAC, DO, opt]);
                        } else {
                            replies.extend_from_slice(&[IAC, DONT, opt]);
                        }
                    }
                    _ => {}
                }
                i += 3;
            }
            SB => {
                // 子协商：IAC SB opt ... IAC SE
                let mut j = i + 2;
                let mut found = false;
                while j + 1 < buffer.len() {
                    if buffer[j] == IAC && buffer[j + 1] == SE {
                        found = true;
                        break;
                    }
                    j += 1;
                }
                if !found {
                    break;
                }
                let opt = *buffer.get(i + 2).unwrap_or(&0);
                if opt == OPT_TTYPE {
                    // 答复终端类型子协商
                    let name = b"XTERM-256COLOR";
                    replies.extend_from_slice(&[IAC, SB, OPT_TTYPE, 0]);
                    replies.extend_from_slice(name);
                    replies.extend_from_slice(&[IAC, SE]);
                }
                i = j + 2;
            }
            IAC => {
                payload.push(IAC);
                i += 2;
            }
            _ => {
                i += 2;
            }
        }
    }
    buffer.drain(..i);
    (payload, replies)
}

/// 按错误文本给出可操作的排查建议（界面在“连接失败”卡片里展示）
#[cfg(test)]
mod tests;
