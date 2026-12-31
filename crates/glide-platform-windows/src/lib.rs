//! Native Windows driver. The portable core has no Win32 dependencies.
#![cfg(windows)]
pub mod audio;
pub mod credentials;
pub mod native;
pub mod perception;
pub mod system;
pub mod transcribe;
use glide_core::{Action, App, DriverError, Outcome, PlatformDriver, WindowInfo};
use std::{ffi::{c_void, OsString}, os::windows::ffi::OsStringExt, path::PathBuf, process::Command};
type Hwnd = *mut c_void;
#[repr(C)] struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowTextW(hwnd: Hwnd, text: *mut u16, max_count: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn IsWindowVisible(hwnd: Hwnd) -> i32;
    fn EnumWindows(callback: unsafe extern "system" fn(Hwnd, isize) -> i32, param: isize) -> i32;
}
#[link(name = "kernel32")]
extern "system" { fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32; }

fn read_window(hwnd: Hwnd) -> Option<WindowInfo> {
    if hwnd.is_null() { return None; }
    let mut text = [0u16; 1024]; let mut pid = 0; let mut r = Rect {left:0,top:0,right:0,bottom:0};
    // Fixed-size buffers; all pointers are valid for the synchronous Win32 calls.
    unsafe {
        let count = GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32);
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || GetWindowRect(hwnd, &mut r) == 0 { return None; }
        Some(WindowInfo { title: String::from_utf16_lossy(&text[..count.max(0) as usize]), process_id: pid, bounds: [r.left,r.top,r.right,r.bottom] })
    }
}
unsafe extern "system" fn collect(hwnd: Hwnd, param: isize) -> i32 {
    // EnumWindows calls this on the calling thread before it returns.
    let output = &mut *(param as *mut Vec<WindowInfo>);
    if IsWindowVisible(hwnd) != 0 { if let Some(info) = read_window(hwnd) { if !info.title.is_empty() { output.push(info); } } }
    1
}
fn open_app(app: App) -> Result<Outcome, DriverError> {
    let mut dir = [0u16; 32768];
    let n = unsafe { GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;
    if n == 0 || n >= dir.len() { return Err(DriverError::Os("Cannot resolve Windows system directory".into())); }
    let system = PathBuf::from(OsString::from_wide(&dir[..n]));
    // Only typed allowlisted executables; no shell, model-supplied paths or args.
    let executable = match app { App::Notepad => "notepad.exe", App::Calculator => "calc.exe" };
    let child = Command::new(system.join(executable)).spawn().map_err(|e| DriverError::Os(e.to_string()))?;
    Ok(Outcome::AppStarted { process_id: child.id() })
}
#[derive(Default)] pub struct WindowsDriver;
impl PlatformDriver for WindowsDriver {
    fn dispatch(&mut self, action: &Action) -> Result<Outcome, DriverError> {
        match action {
            Action::InspectForeground => Ok(Outcome::Foreground(read_window(unsafe { GetForegroundWindow() }))),
            Action::ListWindows => { let mut windows = Vec::new(); let ok = unsafe { EnumWindows(collect, &mut windows as *mut Vec<WindowInfo> as isize) }; if ok == 0 { return Err(DriverError::Os("EnumWindows failed".into())); } Ok(Outcome::Windows(windows)) },
            Action::OpenApp(app) => open_app(*app),
            Action::Input(_) | Action::Annotate(_) => Err(DriverError::Unsupported),
        }
    }
}
