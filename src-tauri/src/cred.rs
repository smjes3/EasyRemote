//! Windows 凭据管理器（`CredWriteW`）：给 mstsc 预置登录凭据。

use std::ffi::c_void;

const CRED_TYPE_GENERIC: u32 = 1;
/// 保存在本机，重启后仍在（与 cmdkey 默认行为一致）
const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

#[repr(C)]
struct FileTime {
    low: u32,
    high: u32,
}

#[repr(C)]
struct CredentialW {
    flags: u32,
    type_: u32,
    target_name: *const u16,
    comment: *const u16,
    last_written: FileTime,
    credential_blob_size: u32,
    credential_blob: *const u8,
    persist: u32,
    attribute_count: u32,
    attributes: *mut c_void,
    target_alias: *const u16,
    user_name: *const u16,
}

#[link(name = "advapi32")]
extern "system" {
    fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
    fn CredDeleteW(target_name: *const u16, type_: u32, flags: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// 写入一条通用凭据。target 形如 `TERMSRV/10.0.0.21`。
pub fn write_generic(target: &str, user: &str, password: &str) -> Result<(), String> {
    let target_w = wide(target);
    let user_w = wide(user);
    // 密码按 UTF-16LE 存放，不含结尾 0
    let mut blob: Vec<u8> = Vec::with_capacity(password.len() * 2);
    for unit in password.encode_utf16() {
        blob.extend_from_slice(&unit.to_le_bytes());
    }
    let cred = CredentialW {
        flags: 0,
        type_: CRED_TYPE_GENERIC,
        target_name: target_w.as_ptr(),
        comment: std::ptr::null(),
        last_written: FileTime { low: 0, high: 0 },
        credential_blob_size: blob.len() as u32,
        credential_blob: if blob.is_empty() {
            std::ptr::null()
        } else {
            blob.as_ptr()
        },
        persist: CRED_PERSIST_LOCAL_MACHINE,
        attribute_count: 0,
        attributes: std::ptr::null_mut(),
        target_alias: std::ptr::null(),
        user_name: user_w.as_ptr(),
    };
    // 注意：这些 API 返回的是 BOOL —— 非 0 才是成功。
    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok != 0 {
        Ok(())
    } else {
        Err(crate::tr!(
            "cred.write_failed",
            code = unsafe { GetLastError() }
        ))
    }
}

/// 删除凭据（切连接/取消时用得上）。
#[allow(dead_code)]
pub fn delete(target: &str) -> Result<(), String> {
    let target_w = wide(target);
    let ok = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
    if ok != 0 {
        return Ok(());
    }
    // 1168 = ERROR_NOT_FOUND，本来就没有也算删掉了
    let err = unsafe { GetLastError() };
    if err == 1168 {
        Ok(())
    } else {
        Err(crate::tr!("cred.delete_failed", code = err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_delete_generic_credential() {
        // 用一个不可能冲突的目标名，测完删掉，不污染用户的凭据库
        let target = format!("TERMSRV/simpleremote-selftest-{}", crate::model::new_id());
        write_generic(&target, "probe", "p@ss 中文").expect("写入凭据应成功");
        delete(&target).expect("删除凭据应成功");
        // 再删一次不应报错（幂等）
        delete(&target).unwrap();
    }
}
