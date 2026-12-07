//! Windows 通知区域气泡。
//!
//! 旧版 WPF 是在自己的托盘图标上调用 ShowBalloonTip；这里不能再用临时
//! `NIM_ADD` 注册第二个图标，否则托盘里会同时出现“应用图标”和“气泡图标”。
//! 改为找到 Tauri 托盘图标自己的 `(hWnd, uID)`，直接对该图标 `NIM_MODIFY`
//! 写入 `NIF_INFO`，气泡消失后托盘里仍只有原来的应用图标。

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconGetRect, Shell_NotifyIconW, NIF_INFO, NIIF_INFO, NIM_MODIFY, NOTIFYICONDATAW,
    NOTIFYICONIDENTIFIER,
};

fn copy_wide(dst: &mut [u16], text: &str) {
    for (slot, unit) in dst.iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}

/// Tauri/tray-icon 的图标 id 从 1 开始递增；用 GetRect 逐个探测，
/// 不依赖 crate 内部计数器，也不会误改别的图标。
fn find_icon_id(hwnd: HWND) -> Option<u32> {
    for id in 1..=64u32 {
        let ident = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: hwnd,
            uID: id,
            ..Default::default()
        };
        if unsafe { Shell_NotifyIconGetRect(&ident) }.is_ok() {
            return Some(id);
        }
    }
    None
}

/// 在已经存在的托盘图标上显示一条信息气泡；不创建临时图标。
pub fn show(tray_hwnd: isize, title: &str, message: &str) {
    if tray_hwnd == 0 {
        return;
    }
    let hwnd = HWND(tray_hwnd as *mut _);
    let Some(id) = find_icon_id(hwnd) else {
        return;
    };

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: id,
        ..Default::default()
    };
    copy_wide(&mut nid.szInfoTitle, title);
    copy_wide(&mut nid.szInfo, message);
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}
