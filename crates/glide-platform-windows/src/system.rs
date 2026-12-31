//! Lightweight Windows hardware checks for the local-model onboarding screen.
//! Zero external dependencies; uses kernel32.dll directly.

use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path, ptr};

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    fn GetDiskFreeSpaceExW(
        directory: *const u16,
        free_bytes_available: *mut u64,
        total_bytes: *mut u64,
        total_free_bytes: *mut u64,
    ) -> i32;
}

/// Returns total installed physical RAM rounded to the nearest GiB.
pub fn total_memory_gb() -> u64 {
    let mut status = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        return 0;
    }
    let gib = 1024u64 * 1024 * 1024;
    (status.ull_total_phys + gib / 2) / gib
}

/// Returns free disk space available to the current user in decimal GB (like Windows Explorer / OpenSky).
pub fn free_disk_gb(path: &Path) -> f64 {
    let mut target = path;
    while !target.exists() {
        let Some(parent) = target.parent() else {
            break;
        };
        target = parent;
    }
    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut avail: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, ptr::null_mut(), ptr::null_mut())
    };
    if ok == 0 {
        return 0.0;
    }
    (avail as f64) / 1_000_000_000.0
}
