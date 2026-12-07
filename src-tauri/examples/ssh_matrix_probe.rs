//! Live SSH compatibility probe for the local test server.
//!
//! This uses the same `ssh2` crate (and therefore the same libssh2 build) as
//! EasyRemote. It is an example, not part of the release binary. The matrix
//! runner in `tools/test-server/ssh_matrix.py` drives it through success and
//! failure cases so KEX/auth regressions are reproducible.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use ssh2::{MethodType, Session};

struct Args {
    host: String,
    port: u16,
    user: String,
    password: String,
    key: String,
    kex: String,
    expect: String,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Self {
            host: "127.0.0.1".into(),
            port: 2222,
            user: "demo".into(),
            password: String::new(),
            key: String::new(),
            kex: String::new(),
            expect: "ok".into(),
        };
        let mut it = std::env::args().skip(1);
        while let Some(flag) = it.next() {
            let value = it
                .next()
                .ok_or_else(|| format!("missing value for {flag}"))?;
            match flag.as_str() {
                "--host" => args.host = value,
                "--port" => args.port = value.parse().map_err(|_| "bad --port".to_string())?,
                "--user" => args.user = value,
                "--password" => args.password = value,
                "--key" => args.key = value,
                "--kex" => args.kex = value,
                "--expect" => args.expect = value,
                other => return Err(format!("unknown flag {other}")),
            }
        }
        Ok(args)
    }
}

fn auth(sess: &Session, args: &Args) -> Result<Option<String>, String> {
    let mut key_error = None;
    if !args.key.is_empty() {
        if let Err(e) = sess.userauth_pubkey_file(&args.user, None, args.key.as_ref(), None) {
            key_error = Some(e.message().to_string());
        }
    }
    if sess.authenticated() {
        return Ok(key_error);
    }
    if key_error.is_some() && args.password.is_empty() {
        return Ok(key_error);
    }
    if let Err(e) = sess.userauth_password(&args.user, &args.password) {
        return Ok(Some(match key_error {
            Some(k) => format!("key: {k}; password: {}", e.message()),
            None => e.message().to_string(),
        }));
    }
    Ok(key_error)
}

fn main() {
    let args = match Args::parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("bad arguments: {e}");
            std::process::exit(2);
        }
    };
    let expect = args.expect.as_str();
    let tcp = match TcpStream::connect((args.host.as_str(), args.port)) {
        Ok(t) => t,
        Err(e) => {
            println!("RESULT connect-fail {e}");
            std::process::exit(if expect == "connect-fail" { 0 } else { 1 });
        }
    };
    tcp.set_read_timeout(Some(Duration::from_secs(8))).ok();
    let mut sess = Session::new().expect("libssh2 session");
    sess.set_tcp_stream(tcp);
    sess.set_timeout(8_000);
    if !args.kex.is_empty() {
        sess.method_pref(MethodType::Kex, &args.kex)
            .expect("set client KEX preference");
    }
    if let Err(e) = sess.handshake() {
        println!("RESULT handshake-fail {}", e.message());
        std::process::exit(if expect == "handshake-fail" { 0 } else { 1 });
    }
    println!("kex={}", sess.methods(MethodType::Kex).unwrap_or("?"));
    println!(
        "hostkey={}",
        sess.methods(MethodType::HostKey).unwrap_or("?")
    );
    println!(
        "cipher-cs={}",
        sess.methods(MethodType::CryptCs).unwrap_or("?")
    );
    println!(
        "cipher-sc={}",
        sess.methods(MethodType::CryptSc).unwrap_or("?")
    );
    println!("mac-cs={}", sess.methods(MethodType::MacCs).unwrap_or("?"));
    println!("mac-sc={}", sess.methods(MethodType::MacSc).unwrap_or("?"));

    let auth_error = auth(&sess, &args).unwrap_or_else(|e| Some(e));
    if !sess.authenticated() {
        println!("RESULT auth-fail {}", auth_error.unwrap_or_default());
        std::process::exit(if expect == "auth-fail" { 0 } else { 1 });
    }
    if expect == "auth-fail" {
        println!("RESULT unexpected-auth-success");
        std::process::exit(1);
    }
    if auth_error.is_some() {
        println!("key-fallback=password");
    }

    let mut channel = match sess.channel_session() {
        Ok(c) => c,
        Err(e) => {
            println!("RESULT channel-fail {}", e.message());
            std::process::exit(1);
        }
    };
    if let Err(e) = channel.request_pty("xterm-256color", None, Some((90, 28, 0, 0))) {
        println!("RESULT pty-fail {}", e.message());
        std::process::exit(1);
    }
    if let Err(e) = channel.shell() {
        println!("RESULT shell-fail {}", e.message());
        std::process::exit(1);
    }
    if let Err(e) = channel.write_all(b"status\r\n") {
        println!("RESULT write-fail {e}");
        std::process::exit(1);
    }
    let _ = channel.flush();

    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    for _ in 0..12 {
        match channel.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                if String::from_utf8_lossy(&out).contains("protocol=SSH") {
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => break,
            Err(e) => {
                println!("RESULT read-fail {e}");
                std::process::exit(1);
            }
        }
    }
    let text = String::from_utf8_lossy(&out);
    if !text.contains("protocol=SSH") {
        println!("RESULT shell-no-status");
        std::process::exit(1);
    }
    println!("RESULT ok");
    let _ = channel.close();
    let _ = sess.disconnect(None, "matrix probe done", None);
}
