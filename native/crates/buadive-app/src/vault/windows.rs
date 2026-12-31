//! Native Windows Credential Manager adapter using advapi32.dll.
//! Stores user-approved API keys encrypted in the current user's Windows vault.

use super::credentials::{target_name, validate_secret, CredentialError, CredentialStore};
use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr};

const CRED_TYPE_GENERIC: u32 = 1;
const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;
const ERROR_NOT_FOUND: u32 = 1168;

#[repr(C)]
struct FileTime {
    low: u32,
    high: u32,
}

#[repr(C)]
struct CredentialW {
    flags: u32,
    cred_type: u32,
    target_name: *mut u16,
    comment: *mut u16,
    last_written: FileTime,
    credential_blob_size: u32,
    credential_blob: *mut u8,
    persist: u32,
    attribute_count: u32,
    attributes: *mut c_void,
    target_alias: *mut u16,
    user_name: *mut u16,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
    fn CredReadW(
        target_name: *const u16,
        cred_type: u32,
        flags: u32,
        credential: *mut *mut CredentialW,
    ) -> i32;
    fn CredDeleteW(target_name: *const u16, cred_type: u32, flags: u32) -> i32;
    fn CredFree(buffer: *mut c_void);
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLastError() -> u32;
}

fn wide_null(value: &str) -> Vec<u16> {
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Zero-dependency Windows Credential Manager store.
#[derive(Default)]
pub struct WindowsCredentialStore;

impl CredentialStore for WindowsCredentialStore {
    fn save(&mut self, provider_id: &str, secret: &str) -> Result<(), CredentialError> {
        let target = target_name(provider_id)?;
        validate_secret(secret)?;
        let mut target_w = wide_null(&target);
        let mut user_w = wide_null("ProjectGlide");
        let mut blob = secret.as_bytes().to_vec();
        let cred = CredentialW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: target_w.as_mut_ptr(),
            comment: ptr::null_mut(),
            last_written: FileTime { low: 0, high: 0 },
            credential_blob_size: blob.len() as u32,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: ptr::null_mut(),
            target_alias: ptr::null_mut(),
            user_name: user_w.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&cred, 0) };
        for byte in &mut blob {
            unsafe { ptr::write_volatile(byte, 0) };
        }
        if ok == 0 {
            let code = unsafe { GetLastError() };
            return Err(CredentialError::Os(format!(
                "Could not save key to Windows Credential Manager (code {code})"
            )));
        }
        Ok(())
    }

    fn load(&self, provider_id: &str) -> Result<Option<String>, CredentialError> {
        let target = target_name(provider_id)?;
        let target_w = wide_null(&target);
        let mut cred_ptr: *mut CredentialW = ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code == ERROR_NOT_FOUND {
                return Ok(None);
            }
            return Err(CredentialError::Os(format!(
                "Could not read key from Windows Credential Manager (code {code})"
            )));
        }
        if cred_ptr.is_null() {
            return Ok(None);
        }
        let result = unsafe {
            let cred = &*cred_ptr;
            if cred.credential_blob.is_null() || cred.credential_blob_size == 0 {
                Ok(None)
            } else {
                let len = cred.credential_blob_size as usize;
                let slice = std::slice::from_raw_parts(cred.credential_blob, len);
                match std::str::from_utf8(slice) {
                    Ok(text) => validate_secret(text).map(|()| Some(text.to_owned())),
                    Err(_) => Err(CredentialError::InvalidSecret),
                }
            }
        };
        unsafe { CredFree(cred_ptr.cast()) };
        result
    }

    fn delete(&mut self, provider_id: &str) -> Result<(), CredentialError> {
        let target = target_name(provider_id)?;
        let target_w = wide_null(&target);
        let ok = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_NOT_FOUND {
                return Err(CredentialError::Os(format!(
                    "Could not remove key from Windows Credential Manager (code {code})"
                )));
            }
        }
        Ok(())
    }
}
