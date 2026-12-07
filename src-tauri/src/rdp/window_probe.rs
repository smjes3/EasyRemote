//! RDP 窗口探测测试：验证进程存活与无效 PID 判定。
use super::*;

#[test]
fn process_probe_distinguishes_alive_and_invalid_pid() {
    assert!(process_alive(std::process::id()));
    assert!(!process_alive(0));
}

/// 手动验证：cargo test probe_force_size -- --ignored --nocapture。
#[test]
#[ignore]
fn probe_force_size() {
    let mut path = std::env::temp_dir();
    path.push("simpleremote-probe.rdp");
    let mut s = RdpSetting::system_default();
    s.size_index = crate::model::SIZE_LIST_START + 8; // 1920x1080
    s.direct = false;
    write_rdp_file(&path, &rdp_content(&sample_link(), &s)).unwrap();

    let child = Command::new("mstsc.exe").arg(&path).spawn().unwrap();
    let pid = child.id();
    println!("mstsc pid = {}", pid);
    if let Some(h) = find_shell_window(pid) {
        println!("校正前 = {:?}", measure(h));
    }
    let w: u32 = std::env::var("SR_PROBE_W")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1920);
    let h: u32 = std::env::var("SR_PROBE_H")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1080);
    enforce_client_size(pid, w, h);
    if let Some(hw) = find_shell_window(pid) {
        println!("校正后 = {:?}（目标客户区 {}x{}）", measure(hw), w, h);
    } else {
        println!("没找到 TscShellContainerClass 窗口");
    }
    let _ = Command::new("taskkill.exe")
        .args(["/PID", &pid.to_string(), "/F"])
        .status();
    let _ = std::fs::remove_file(&path);
}

fn sample_link() -> Link {
    let mut l = Link::new(crate::model::RemoteKind::Rdp, None, "probe".into());
    l.server = "127.0.0.1".into();
    l
}
