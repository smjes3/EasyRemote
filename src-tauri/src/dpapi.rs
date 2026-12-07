//! Windows DPAPI 加解密，用于保护落盘的连接密码。

use std::ffi::c_void;

#[repr(C)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

// CRYPTPROTECT_UI_FORBIDDEN：不允许弹任何界面（后台进程里也能用）
const UI_FORBIDDEN: u32 = 0x1;

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        data_in: *const DataBlob,
        sz_descr: *const u16,
        entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt: *mut c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;

    fn CryptUnprotectData(
        data_in: *const DataBlob,
        descr_out: *mut *mut u16,
        entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt: *mut c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(h: *mut c_void) -> *mut c_void;
}

fn blob(data: &[u8]) -> DataBlob {
    DataBlob {
        cb_data: data.len() as u32,
        pb_data: data.as_ptr() as *mut u8,
    }
}

fn take(out: DataBlob) -> Vec<u8> {
    if out.pb_data.is_null() || out.cb_data == 0 {
        return Vec::new();
    }
    let v = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize) }.to_vec();
    unsafe {
        LocalFree(out.pb_data as *mut c_void);
    }
    v
}

/// 用当前用户凭据加密。失败返回 None（调用方需回退或报错，不能静默写明文）。
pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
    if plain.is_empty() {
        return None;
    }
    let input = blob(plain);
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        None
    } else {
        Some(take(output))
    }
}

/// 解密（只有同一用户、同一台机器能解开）。
pub fn unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
    if cipher.is_empty() {
        return None;
    }
    let input = blob(cipher);
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        None
    } else {
        Some(take(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let plain = b"{\"password\":\"p@ss\"}";
        let cipher = protect(plain).expect("DPAPI 加密应成功");
        assert_ne!(cipher.as_slice(), plain.as_slice());
        assert_eq!(unprotect(&cipher).unwrap(), plain.to_vec());
    }

    #[test]
    fn refuses_garbage() {
        assert!(unprotect(b"not a dpapi blob").is_none());
    }
}
