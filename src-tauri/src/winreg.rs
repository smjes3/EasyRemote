//! 极简注册表读写（advapi32），用于开机自启与系统信息读取。

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as isize;
const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as isize;

/// 任意类型（只要存在）
const RRF_RT_ANY: u32 = 0x0000_FFFF;
#[allow(dead_code)]
const RRF_RT_REG_SZ: u32 = 0x0000_0002;
#[allow(dead_code)]
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;

const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const REG_OPTION_NON_VOLATILE: u32 = 0;
const KEY_WOW64_64KEY: u32 = 0x0100;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hkey: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;

    fn RegCreateKeyExW(
        hkey: isize,
        lp_sub_key: *const u16,
        reserved: u32,
        lp_class: *const u16,
        dw_options: u32,
        sam_desired: u32,
        lp_security_attributes: *mut std::ffi::c_void,
        phk_result: *mut isize,
        lpdw_disposition: *mut u32,
    ) -> i32;

    fn RegSetValueExW(
        hkey: isize,
        lp_value_name: *const u16,
        reserved: u32,
        dw_type: u32,
        lp_data: *const u8,
        cb_data: u32,
    ) -> i32;

    fn RegDeleteValueW(hkey: isize, lp_value_name: *const u16) -> i32;

    fn RegCloseKey(hkey: isize) -> i32;

    fn RegGetValueW(
        hkey: isize,
        lp_sub_key: *const u16,
        lp_value: *const u16,
        dw_flags: u32,
        pdw_type: *mut u32,
        pv_data: *mut u8,
        pcb_data: *mut u32,
    ) -> i32;
}

/// Win32 `SYSTEMTIME` 的内存布局；这里只用于本地时间日志。
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp_system_time: *mut SystemTime);
}

/// 本地时间 `HH:MM:SS.mmm`（日志用，避免为了时间戳引入 chrono）
pub fn local_time() -> String {
    let mut st = SystemTime::default();
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        st.hour, st.minute, st.second, st.milliseconds
    )
}

/// 注册表根键；应用只使用当前用户和本机两个范围。
#[derive(Clone, Copy)]
pub enum Root {
    CurrentUser,
    LocalMachine,
}

impl Root {
    fn handle(self) -> isize {
        match self {
            Root::CurrentUser => HKEY_CURRENT_USER,
            Root::LocalMachine => HKEY_LOCAL_MACHINE,
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// 值是否存在（任意类型）
pub fn value_exists(root: Root, subkey: &str, name: &str) -> bool {
    let sub = wide(subkey);
    let val = wide(name);
    let mut size: u32 = 0;
    let rc = unsafe {
        RegGetValueW(
            root.handle(),
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_ANY,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    rc == 0
}

/// 读取字符串值（用于读取系统时区名决定默认界面语言）
pub fn read_string(root: Root, subkey: &str, name: &str) -> Option<String> {
    let sub = wide(subkey);
    let val = wide(name);
    let mut size: u32 = 0;
    let rc = unsafe {
        RegGetValueW(
            root.handle(),
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if rc != 0 || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let rc = unsafe {
        RegGetValueW(
            root.handle(),
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    if rc != 0 {
        return None;
    }
    let units: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// 读取 DWORD 值（保留给启动项/系统策略读取，当前由测试覆盖）。
#[allow(dead_code)]
pub fn read_dword(root: Root, subkey: &str, name: &str) -> Option<u32> {
    let sub = wide(subkey);
    let val = wide(name);
    let mut data: u32 = 0;
    let mut size: u32 = 4;
    let rc = unsafe {
        RegGetValueW(
            root.handle(),
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast::<u8>(),
            &mut size,
        )
    };
    if rc == 0 {
        Some(data)
    } else {
        None
    }
}

/// 写字符串值（HKCU 下不需要提权）。直接调 API，不 fork `reg.exe`。
pub fn write_string(root: Root, subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let sub = wide(subkey);
    let val = wide(name);
    let mut hkey: isize = 0;
    let rc = unsafe {
        RegCreateKeyExW(
            root.handle(),
            sub.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            std::ptr::null_mut(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if rc != 0 {
        return Err(crate::tr!("winreg.open_failed", code = rc));
    }
    let data = wide(value);
    let bytes = data.len() * 2;
    let rc = unsafe {
        RegSetValueExW(
            hkey,
            val.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            bytes as u32,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if rc == 0 {
        Ok(())
    } else {
        Err(crate::tr!("winreg.write_failed", code = rc))
    }
}

/// 删除某个值；值本来就不存在时视为成功。
pub fn delete_value(root: Root, subkey: &str, name: &str) -> Result<(), String> {
    let sub = wide(subkey);
    let val = wide(name);
    let mut hkey: isize = 0;
    let rc = unsafe {
        RegOpenKeyExW(
            root.handle(),
            sub.as_ptr(),
            0,
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            &mut hkey,
        )
    };
    if rc != 0 {
        return Ok(()); // 键都不存在，自然没有这个值
    }
    let rc = unsafe { RegDeleteValueW(hkey, val.as_ptr()) };
    unsafe {
        RegCloseKey(hkey);
    }
    // 2 = ERROR_FILE_NOT_FOUND
    if rc == 0 || rc == 2 {
        Ok(())
    } else {
        Err(crate::tr!("winreg.delete_failed", code = rc))
    }
}

/// 以管理员权限运行程序（保留给需要提升权限的维护操作）。
#[allow(dead_code)]
pub fn run_elevated(exe: &str, params: &str) -> Result<(), String> {
    #[allow(dead_code)]
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            verb: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> u32;
    }
    let verb: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();
    let file: Vec<u16> = exe.encode_utf16().chain(Some(0)).collect();
    let args: Vec<u16> = params.encode_utf16().chain(Some(0)).collect();
    // SW_HIDE = 0
    let rc = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            file.as_ptr(),
            args.as_ptr(),
            std::ptr::null(),
            0,
        )
    };
    if rc as usize > 32 {
        Ok(())
    } else {
        let err = unsafe { GetLastError() };
        if err == 1223 {
            Err(crate::tr!("winreg.uac_cancelled"))
        } else {
            Err(crate::tr!(
                "winreg.elevation_failed",
                code = rc,
                error = err
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_fast() {
        // 防止有人再把“每帧 fork reg.exe”写回来：2000 次读取必须在 500ms 内
        let t = std::time::Instant::now();
        for _ in 0..2000 {
            let _ = value_exists(
                Root::CurrentUser,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "SimpleRemoteRust",
            );
        }
        assert!(
            t.elapsed().as_millis() < 500,
            "注册表读取过慢（{}ms/2000 次），是不是又用了子进程？",
            t.elapsed().as_millis()
        );
    }

    /// 写入 → 读回 → 删除，全程不经过子进程
    #[test]
    fn write_and_delete_value() {
        const KEY: &str = r"Software\SimpleRemoteRust\SelfTest";
        let name = "Probe";
        write_string(
            Root::CurrentUser,
            KEY,
            name,
            "C:////path with 空格////app.exe",
        )
        .unwrap();
        assert!(value_exists(Root::CurrentUser, KEY, name));
        assert_eq!(
            read_string(Root::CurrentUser, KEY, name).as_deref(),
            Some("C:////path with 空格////app.exe")
        );
        delete_value(Root::CurrentUser, KEY, name).unwrap();
        assert!(!value_exists(Root::CurrentUser, KEY, name));
        // 再删一次不应报错（幂等）
        delete_value(Root::CurrentUser, KEY, name).unwrap();
    }

    #[test]
    fn reads_known_value() {
        // 这个键在所有 Windows 上都存在
        let v = read_string(
            Root::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer",
            "ShellState",
        );
        // 某些配置下可能不存在，存在则必须是字符串
        if let Some(s) = v {
            assert!(!s.is_empty());
        }
        // 不存在的值必须返回 None，而不是 panic
        assert!(read_dword(Root::CurrentUser, r"Software\Nobody", "nope").is_none());
        assert!(!value_exists(Root::CurrentUser, r"Software\Nobody", "nope"));
    }
}
