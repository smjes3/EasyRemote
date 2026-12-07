//! RDP 会话：生成 .rdp 配置并调用 mstsc，凭据写入 Windows 凭据管理器。

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

use crate::model::{Link, RdpSetting, DESKTOP_SIZES, SIZE_AUTO, SIZE_FULLSCREEN, SIZE_LIST_START};
use crate::store;

fn yes_no(v: bool) -> &'static str {
    if v {
        "1"
    } else {
        "0"
    }
}

/// 会话窗口模式
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScreenMode {
    /// 全屏（mstsc /f）
    Fullscreen,
    /// 指定桌面尺寸
    Fixed(u32, u32),
    /// 自适应：窗口多大，远程桌面就多大（动态分辨率）
    Auto,
}

fn screen_mode(setting: &RdpSetting) -> ScreenMode {
    match setting.size_index {
        SIZE_FULLSCREEN => ScreenMode::Fullscreen,
        SIZE_AUTO => ScreenMode::Auto,
        v if v >= SIZE_LIST_START => DESKTOP_SIZES
            .get((v - SIZE_LIST_START) as usize)
            .map(|&(w, h)| ScreenMode::Fixed(w, h))
            .unwrap_or(ScreenMode::Auto),
        _ => ScreenMode::Auto,
    }
}

fn rdp_content(link: &Link, setting: &RdpSetting) -> String {
    let full_address = link.endpoint();
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("full address:s:{}", full_address));
    if !link.username.trim().is_empty() {
        lines.push(format!("username:s:{}", link.username.trim()));
    }
    lines.push("prompt for credentials:i:0".into());
    lines.push("promptcredentialonce:i:1".into());
    // 0 = 不弹“未知的远程连接”安全警告（改为 2 可恢复）。
    lines.push("authentication level:i:0".into());
    lines.push("enablecredsspsupport:i:1".into());
    lines.push("negotiate security layer:i:1".into());

    match screen_mode(setting) {
        ScreenMode::Fixed(w, h) => {
            // 固定分辨率：锁死远端尺寸，窗口装不下时等比缩放。
            lines.push("screen mode id:i:1".into());
            lines.push("use multimon:i:0".into());
            lines.push(format!("desktopwidth:i:{}", w));
            lines.push(format!("desktopheight:i:{}", h));
            let (l, t, r, b) = window_rect(w, h);
            lines.push(format!("winposstr:s:0,3,{},{},{},{}", l, t, r, b));
            lines.push("smart sizing:i:1".into());
            lines.push("dynamic resolution:i:0".into());
            lines.push("desktopscalefactor:i:100".into());
        }
        ScreenMode::Auto => {
            // 不给固定尺寸，由会话跟随窗口；smart sizing 作为不支持动态分辨率时的兜底
            lines.push("screen mode id:i:1".into());
            lines.push("use multimon:i:0".into());
            lines.push("smart sizing:i:1".into());
            lines.push("dynamic resolution:i:1".into());
            lines.push("desktopscalefactor:i:100".into());
        }
        ScreenMode::Fullscreen => {
            lines.push("screen mode id:i:2".into());
            lines.push("use multimon:i:0".into());
            lines.push("smart sizing:i:0".into());
            lines.push("dynamic resolution:i:0".into());
            lines.push("desktopscalefactor:i:100".into());
        }
    }
    lines.push("displayconnectionbar:i:1".into());
    lines.push("autoreconnection enabled:i:1".into());

    let bpp = match setting.color_depth {
        1 => 15,
        2 => 16,
        3 => 24,
        4 => 32,
        _ => 32,
    };
    lines.push(format!("session bpp:i:{}", bpp));

    // 前端 audio：0 默认 / 1 本机 / 2 远程 / 3 不播放；映射到 .rdp audiomode。
    let audio = match setting.audio {
        2 => 1, // 在远程计算机播放
        3 => 2, // 不播放
        _ => 0, // 默认 / 本机播放 → 在本地播放（audiomode 0，mstsc 默认值）
    };
    lines.push(format!("audiomode:i:{}", audio));

    let audio_capture = match setting.audio_capture {
        1 => 1,
        _ => 0,
    };
    lines.push(format!("audiocapturemode:i:{}", audio_capture));

    let keyboard = match setting.keyboard {
        1 => 0, // 仅在本地应用
        2 => 1, // 在远程应用
        3 => 2, // 仅全屏时远程
        _ => 2,
    };
    lines.push(format!("keyboardhook:i:{}", keyboard));

    let perf = match setting.performance {
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        6 => 6,
        7 => 7,
        _ => 7,
    };
    lines.push(format!("connection type:i:{}", perf));
    lines.push("networkautodetect:i:1".into());
    lines.push("bandwidthautodetect:i:1".into());

    lines.push(format!(
        "redirectclipboard:i:{}",
        yes_no(setting.redirect_clipboard.unwrap_or(true))
    ));
    lines.push(format!(
        "redirectprinters:i:{}",
        yes_no(setting.redirect_printer.unwrap_or(false))
    ));
    lines.push(format!(
        "redirectsmartcards:i:{}",
        yes_no(setting.redirect_smartcard.unwrap_or(false))
    ));
    lines.push(format!(
        "redirectcomports:i:{}",
        yes_no(setting.redirect_port.unwrap_or(false))
    ));
    lines.push(format!(
        "drivestoredirect:s:{}",
        if setting.redirect_drive.unwrap_or(false) {
            "*"
        } else {
            ""
        }
    ));
    lines.push("disable wallpaper:i:0".into());
    lines.push("disable full window drag:i:1".into());
    lines.push("disable menu anims:i:1".into());
    lines.join("\r\n") + "\r\n"
}

/// .rdp 用 UTF-16LE + BOM 保存（与 mstsc 自己保存的格式一致）
fn write_rdp_file(path: &PathBuf, text: &str) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(text.len() * 2 + 2);
    bytes.extend_from_slice(&[0xFF, 0xFE]);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    fs::write(path, bytes)
}

// ---- 屏幕工作区（决定会话窗口开多大、开在哪） ----

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WorkArea {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(
        action: u32,
        param: u32,
        pv: *mut std::ffi::c_void,
        win_ini: u32,
    ) -> i32;
}

/// 主屏工作区（不含任务栏）。失败返回 None。
fn primary_work_area() -> Option<WorkArea> {
    const SPI_GETWORKAREA: u32 = 0x0030;
    let mut r = WorkArea {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut r as *mut WorkArea as *mut std::ffi::c_void,
            0,
        )
    };
    if ok == 0 || r.right <= r.left || r.bottom <= r.top {
        None
    } else {
        Some(r)
    }
}

/// mstsc 窗口的非客户区尺寸，仅用于首次摆位。
const FRAME_W: u32 = 16;
const FRAME_H: u32 = 39;

/// 算出 mstsc 窗口的**外框**矩形（winposstr 用的就是外框坐标）：
/// 有工作区时居中且不越界，没有就退回左上角。
fn window_rect_in(w: u32, h: u32, area: Option<WorkArea>) -> (i32, i32, i32, i32) {
    let Some(area) = area else {
        return (0, 0, w as i32, h as i32);
    };
    let work_w = (area.right - area.left).max(320) as u32;
    let work_h = (area.bottom - area.top).max(240) as u32;
    let outer_w = (w + FRAME_W).min(work_w);
    let outer_h = (h + FRAME_H).min(work_h);
    let left = area.left + ((work_w - outer_w) / 2) as i32;
    let top = area.top + ((work_h - outer_h) / 2) as i32;
    (left, top, left + outer_w as i32, top + outer_h as i32)
}

fn window_rect(w: u32, h: u32) -> (i32, i32, i32, i32) {
    window_rect_in(w, h, primary_work_area())
}

// ---- 凭据：cmdkey 写一次就记住，避免每次点击都跑一遍 ----

fn credential_key(host: &str, user: &str, pass: &str) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    host.hash(&mut h);
    user.hash(&mut h);
    pass.hash(&mut h);
    h.finish()
}

fn cred_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, u64>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, u64>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn credential_done(host: &str, user: &str, pass: &str) -> bool {
    cred_cache()
        .lock()
        .map(|m| m.get(host) == Some(&credential_key(host, user, pass)))
        .unwrap_or(false)
}

fn remember_credential(host: &str, user: &str, pass: &str) {
    if let Ok(mut m) = cred_cache().lock() {
        m.insert(host.to_string(), credential_key(host, user, pass));
    }
}

/// 清理长期残留的 .rdp 配置：里面虽然没有密码，但有服务器地址和用户名，
/// 没必要在磁盘上无限期留着。启动时跑一次，只删超过 7 天的。
pub fn cleanup_stale_rdp() -> usize {
    cleanup_stale_rdp_in(
        &store::data_dir().join("rdp"),
        std::time::Duration::from_secs(7 * 86400),
    )
}

fn cleanup_stale_rdp_in(dir: &std::path::Path, max_age: std::time::Duration) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let now = std::time::SystemTime::now();
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rdp") {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if now
            .duration_since(modified)
            .map(|age| age > max_age)
            .unwrap_or(false)
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// 当前进程内按连接 id 记录 mstsc PID；0 表示正在启动。
fn running_map() -> &'static Mutex<HashMap<String, u32>> {
    static MAP: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_running() -> std::sync::MutexGuard<'static, HashMap<String, u32>> {
    running_map()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn remember_pid(link_id: &str, pid: u32) {
    lock_running().insert(link_id.to_string(), pid);
}

fn forget_pid(link_id: &str) {
    lock_running().remove(link_id);
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn GetExitCodeProcess(process: isize, code: *mut u32) -> i32;
    fn CloseHandle(handle: isize) -> i32;
}

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const STILL_ACTIVE: u32 = 259;

fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle == 0 {
        return false;
    }
    let mut code = 0;
    let ok = unsafe { GetExitCodeProcess(handle, &mut code) };
    unsafe { CloseHandle(handle) };
    ok != 0 && code == STILL_ACTIVE
}

/// 同一链接再次打开时，把已有 mstsc 窗口提到前台；找不到窗口就认为仍在连接中。
fn activate_existing(pid: u32) -> bool {
    let hwnd = find_shell_window(pid).or_else(|| find_any_window(pid));
    let Some(hwnd) = hwnd else { return false };
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
    true
}

/// 启动 RDP 会话；凭据写入与 mstsc 启动在后台线程执行。
pub fn launch(link: &Link, setting: &RdpSetting) -> Result<String, String> {
    let link_id = link.id.clone();
    {
        let map = lock_running();
        if let Some(&pid) = map.get(&link_id) {
            if pid == 0 {
                return Ok(crate::tr!("rdp.session_starting"));
            }
            if process_alive(pid) {
                drop(map);
                let focused = activate_existing(pid);
                return Ok(if focused {
                    crate::tr!("rdp.session_switched")
                } else {
                    crate::tr!("rdp.session_connecting")
                });
            }
        }
    }
    {
        let mut map = lock_running();
        if map.get(&link_id).is_some_and(|&pid| pid != 0) {
            map.remove(&link_id);
        }
        map.insert(link_id.clone(), 0);
    }

    let prepared = match prepare(link, setting) {
        Ok(p) => p,
        Err(e) => {
            forget_pid(&link_id);
            return Err(e);
        }
    };

    let user = link.username.trim().to_string();
    let pass = link.password.clone();
    let need_cred = !user.is_empty() || !pass.is_empty();
    let host = link.host_port().0;
    // 固定分辨率时记下目标尺寸，用于启动后校正窗口客户区
    let fixed_size = match screen_mode(setting) {
        ScreenMode::Fixed(w, h) => Some((w, h)),
        _ => None,
    };
    let args = prepared.args;
    let summary = prepared.summary;
    let note = prepared.note;

    std::thread::spawn(move || {
        if need_cred && !credential_done(&host, &user, &pass) {
            // 只用 CredWriteW：密码不会出现在命令行。
            match crate::cred::write_generic(&format!("TERMSRV/{}", host), &user, &pass) {
                Ok(()) => remember_credential(&host, &user, &pass),
                Err(e) => crate::events::notice(
                    &crate::tr!("rdp.credential_notice"),
                    &crate::tr!("rdp.password_manual", error = e),
                ),
            }
        }
        match run_hidden_spawn("mstsc.exe", &args) {
            Ok(pid) => {
                remember_pid(&link_id, pid);
                if let Some((w, h)) = fixed_size {
                    // 直连模式下 /w /h 不一定被采纳，这里兜底校正客户区
                    enforce_client_size(pid, w, h);
                }
                crate::events::notice(
                    &crate::tr!("rdp.started_notice"),
                    &format!("mstsc.exe (pid {})", pid),
                );
            }
            Err(e) => {
                forget_pid(&link_id);
                crate::events::notice(&crate::tr!("rdp.start_failed_notice"), &e);
            }
        }
    });

    Ok(crate::tr!("rdp.opening", summary = summary, note = note))
}

/// 点击路径上**唯一**的同步工作：写 .rdp 文件 + 拼命令行参数。
/// 其余（cmdkey、启动 mstsc）都在后台线程，所以这里必须很快。
struct Prepared {
    args: Vec<String>,
    summary: String,
    note: String,
}

fn prepare(link: &Link, setting: &RdpSetting) -> Result<Prepared, String> {
    prepare_in(&store::data_dir(), link, setting)
}

/// 直连模式仅能表达地址/尺寸/全屏；其他设置偏离 mstsc 默认值时返回 false。
fn direct_is_safe(setting: &RdpSetting) -> bool {
    // color_depth：0=使用默认 4=32 位（mstsc 默认 32 位）
    let color_ok = matches!(setting.color_depth, 0 | 4);
    // performance：0=使用默认 7=自动检测（mstsc 默认自动）
    let perf_ok = matches!(setting.performance, 0 | 7);
    // keyboard：0=使用默认 3=仅全屏时远程（mstsc 默认 2=仅全屏）
    let keyboard_ok = matches!(setting.keyboard, 0 | 3);
    // audio：0=使用默认 1=本机播放（audiomode 0，mstsc 默认本地）
    let audio_ok = matches!(setting.audio, 0 | 1);
    // audio_capture：0=使用默认 2=不录制（mstsc 默认不录制）
    let capture_ok = matches!(setting.audio_capture, 0 | 2);
    // 重定向：mstsc 默认 剪贴板=开，打印机/智能卡/端口/驱动器=关
    let redirect_ok = !setting.redirect_printer.unwrap_or(false)
        && setting.redirect_clipboard.unwrap_or(true)
        && !setting.redirect_smartcard.unwrap_or(false)
        && !setting.redirect_port.unwrap_or(false)
        && !setting.redirect_drive.unwrap_or(false);

    color_ok && perf_ok && keyboard_ok && audio_ok && capture_ok && redirect_ok
}

fn prepare_in(
    base: &std::path::Path,
    link: &Link,
    setting: &RdpSetting,
) -> Result<Prepared, String> {
    let (host, _) = link.host_port();
    if host.is_empty() {
        return Err(crate::tr!("rdp.server_required"));
    }
    // 主机地址会同时进 .rdp 文本、mstsc 命令行、Windows 凭据目标名。
    // 控制字符 / 路径分隔符会造成配置项注入或凭据目标混淆，直接拒绝。
    if host
        .chars()
        .any(|c| c.is_control() || matches!(c, '/' | '\\' | '"' | '%' | '\0'))
    {
        return Err(crate::tr!("rdp.server_invalid"));
    }
    let mode = screen_mode(setting);
    let mut args: Vec<String> = Vec::new();

    if setting.direct && direct_is_safe(setting) {
        // 命令行直连：不打开 .rdp 文件，因此不触发 Windows 2026-04 之后
        // 新增的“无法验证发布者”确认框。
        args.push(format!("/v:{}", link.endpoint()));
        let summary = match mode {
            ScreenMode::Fixed(w, h) => {
                args.push(format!("/w:{}", w));
                args.push(format!("/h:{}", h));
                format!("{}×{}", w, h)
            }
            ScreenMode::Fullscreen => {
                args.push("/f".into());
                crate::tr!("rdp.fullscreen")
            }
            ScreenMode::Auto => crate::tr!("rdp.fit"),
        };
        return Ok(Prepared {
            args,
            summary,
            note: crate::tr!("rdp.direct_note"),
        });
    }

    let dir = base.join("rdp");
    fs::create_dir_all(&dir).map_err(|e| crate::tr!("rdp.temp_dir_failed", error = e))?;
    // ID 来自数据文件，可能是损坏或被改过的。只接受安全字符，
    // 否则用稳定哈希代替，避免 `..\\` 之类把文件写到目录外面。
    let safe_id = if !link.id.is_empty()
        && link.id.len() <= 64
        && link
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        link.id.clone()
    } else {
        format!("id-{:016x}", {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            link.id.hash(&mut h);
            h.finish()
        })
    };
    let file: PathBuf = dir.join(format!("{}.rdp", safe_id));
    write_rdp_file(&file, &rdp_content(link, setting))
        .map_err(|e| crate::tr!("rdp.temp_write_failed", error = e))?;
    args.push(file.display().to_string());
    if mode == ScreenMode::Fullscreen {
        args.push("/f".into());
    }
    let summary = match mode {
        ScreenMode::Fixed(w, h) => format!("{}×{}", w, h),
        ScreenMode::Fullscreen => crate::tr!("rdp.fullscreen"),
        ScreenMode::Auto => crate::tr!("rdp.fit"),
    };
    Ok(Prepared {
        args,
        summary,
        note: crate::tr!("rdp.file_note"),
    })
}

// 直连模式的窗口客户区校正：mstsc /w /h 不保证精确尺寸。

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(cb: extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    fn GetClassNameW(hwnd: isize, buf: *mut u16, cap: i32) -> i32;
    fn GetWindowRect(hwnd: isize, r: *mut WinRect) -> i32;
    fn GetClientRect(hwnd: isize, r: *mut WinRect) -> i32;
    fn IsWindowVisible(hwnd: isize) -> i32;
    fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32)
        -> i32;
}

const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SW_RESTORE: i32 = 9;

static TARGET_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static FOUND_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static FOUND_ANY: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn probe_guard() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

extern "system" fn find_shell_cb(hwnd: isize, _lparam: isize) -> i32 {
    use std::sync::atomic::Ordering;
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid != TARGET_PID.load(Ordering::Relaxed) {
        return 1;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), 64) };
    if n <= 0 {
        return 1;
    }
    if String::from_utf16_lossy(&buf[..n as usize]) == "TscShellContainerClass" {
        FOUND_HWND.store(hwnd, Ordering::Relaxed);
        return 0; // 找到了，停止枚举
    }
    1
}

fn find_shell_window(pid: u32) -> Option<isize> {
    use std::sync::atomic::Ordering;
    let _guard = probe_guard();
    TARGET_PID.store(pid, Ordering::Relaxed);
    FOUND_HWND.store(0, Ordering::Relaxed);
    unsafe { EnumWindows(find_shell_cb, 0) };
    let h = FOUND_HWND.load(Ordering::Relaxed);
    if h == 0 {
        None
    } else {
        Some(h)
    }
}

extern "system" fn find_any_cb(hwnd: isize, _lparam: isize) -> i32 {
    use std::sync::atomic::Ordering;
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == TARGET_PID.load(Ordering::Relaxed) && unsafe { IsWindowVisible(hwnd) } != 0 {
        FOUND_ANY.store(hwnd, Ordering::Relaxed);
        return 0;
    }
    1
}

/// 找不到 TscShellContainerClass 时（例如全屏切换间隙）退而求其次找该进程的可见窗口。
fn find_any_window(pid: u32) -> Option<isize> {
    use std::sync::atomic::Ordering;
    let _guard = probe_guard();
    TARGET_PID.store(pid, Ordering::Relaxed);
    FOUND_ANY.store(0, Ordering::Relaxed);
    unsafe { EnumWindows(find_any_cb, 0) };
    let h = FOUND_ANY.load(Ordering::Relaxed);
    if h == 0 {
        None
    } else {
        Some(h)
    }
}

/// 返回 (外框宽, 外框高, 客户区宽, 客户区高, 左上角 x, 左上角 y)
fn measure(hwnd: isize) -> Option<(i32, i32, i32, i32, i32, i32)> {
    let mut outer = WinRect::default();
    let mut client = WinRect::default();
    let a = unsafe { GetWindowRect(hwnd, &mut outer) };
    let b = unsafe { GetClientRect(hwnd, &mut client) };
    if a == 0 || b == 0 {
        return None;
    }
    Some((
        outer.right - outer.left,
        outer.bottom - outer.top,
        client.right - client.left,
        client.bottom - client.top,
        outer.left,
        outer.top,
    ))
}

/// 把 mstsc 窗口的客户区校正到 `w×h`（等窗口出现，最多约 3 秒）。
fn enforce_client_size(pid: u32, w: u32, h: u32) {
    let (want_w, want_h) = (w as i32, h as i32);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let Some(hwnd) = find_shell_window(pid) else {
            continue;
        };
        let Some((ow, oh, cw, ch, cur_x, cur_y)) = measure(hwnd) else {
            continue;
        };
        if cw <= 0 || ch <= 0 {
            continue; // 窗口还没布局
        }
        if cw == want_w && ch == want_h {
            return;
        }
        // 边框差值直接从窗口本身量出来，不用猜
        let dw = ow - cw;
        let dh = oh - ch;
        let (wx, wy, ww, wh) = match primary_work_area() {
            Some(a) => (a.left, a.top, a.right - a.left, a.bottom - a.top),
            None => (0, 0, 2560, 1400),
        };
        let outer_w = (want_w + dw).min(ww);
        let outer_h = (want_h + dh).min(wh);
        if outer_w < want_w || outer_h < want_h {
            // 屏幕装不下：不硬掰，保持原样（用户该改选更小的尺寸或全屏）
            crate::events::log(&format!(
                "RDP 窗口校正放弃：屏幕工作区 {}x{} 放不下 {}x{}",
                ww, wh, want_w, want_h
            ));
            return;
        }
        // 原位置还能放下就别挪（多显示器时不会把窗口拽回主屏）
        let fits =
            cur_x >= wx && cur_y >= wy && cur_x + outer_w <= wx + ww && cur_y + outer_h <= wy + wh;
        let (x, y) = if fits {
            (cur_x, cur_y)
        } else {
            (wx + (ww - outer_w) / 2, wy + (wh - outer_h) / 2)
        };
        unsafe {
            SetWindowPos(
                hwnd,
                0,
                x,
                y,
                outer_w,
                outer_h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        // 给 mstsc 一点时间按新客户区重新协商，再确认
        std::thread::sleep(std::time::Duration::from_millis(400));
        if let Some((_, _, cw2, ch2, _, _)) = measure(hwnd) {
            crate::events::log(&format!(
                "RDP 窗口客户区 {}x{} → {}x{}（目标 {}x{}）",
                cw, ch, cw2, ch2, want_w, want_h
            ));
            if cw2 == want_w && ch2 == want_h {
                return;
            }
        } else {
            return;
        }
    }
}

/// 只 spawn 不等（mstsc 要一直开着）。
fn run_hidden_spawn(exe: &str, args: &[String]) -> Result<u32, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new(exe)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|c| c.id())
        .map_err(|e| crate::tr!("rdp.launch_failed", exe = exe, error = e))
}

#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod settings_matrix_tests;
#[cfg(test)]
mod size_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod window_probe;
