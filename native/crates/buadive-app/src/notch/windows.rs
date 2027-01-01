//! Win32 layered window, tray icon and hotkey behind the notch.
use super::*;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, ScreenToClient, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent,
    UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_SPACE,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowRect, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, LoadImageW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SendMessageW,
    SetCursor, SetForegroundWindow, SetTimer, SetWindowDisplayAffinity, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, UpdateLayeredWindow, CS_DBLCLKS,
    CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE, HTCLIENT, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW,
    IDC_HAND, IDC_SIZEALL, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, MA_ACTIVATE,
    MA_NOACTIVATE, MF_SEPARATOR, MF_STRING, MSG, SC_MINIMIZE, SC_RESTORE, SM_CXSCREEN,
    SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOWNOACTIVATE,
    TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, ULW_ALPHA,
    WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_APP, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_HOTKEY, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_NULL, WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON,
    WM_SYSCOMMAND, WM_TIMER, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

pub(super) type Window = HWND;

const HOTKEY_TOGGLE_ID: i32 = 0xBD01;
const HOTKEY_LENS_ID: i32 = 0xBD03;
const TIMER_ANIM_ID: usize = 1;
const TIMER_KEEPALIVE_ID: usize = 2;
const TIMER_POINTER_ID: usize = 3;
const TRAY_ICON_ID: u32 = 0xBD02;
const WM_TRAY_ICON: u32 = WM_APP + 17;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const TRAY_TOGGLE_BAR_ID: usize = 3;
const TRAY_RESET_POS_ID: usize = 4;

const RELEASE_HOTKEY: u32 = WM_APP + 20;
const REBIND: u32 = WM_APP + 19;
const WAKE: u32 = WM_APP + 18;
const APPLY_PREFS: u32 = WM_APP + 21;
const RESTORED: u32 = WM_APP + 22;
// Explorer can activate a restored window after IsIconic has already turned false.
static MINIMIZING_OR_RESTORING: AtomicBool = AtomicBool::new(false);
static ACTIVE_KEY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static LENS_KEY_ACTIVE: AtomicBool = AtomicBool::new(false);
static NOTCH_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static CAPTURE_EXCLUDED: AtomicBool = AtomicBool::new(true);
static SHOW_TASKBAR: AtomicBool = AtomicBool::new(true);
static CUSTOM_POS: parking_lot::Mutex<Option<(i32, i32)>> = parking_lot::Mutex::new(None);

#[derive(Clone, Copy, Default)]
struct DragState {
    armed: bool,
    dragging: bool,
    start_cursor: (i32, i32),
    start_origin: (i32, i32),
    win_w: i32,
    win_h: i32,
}

static DRAG: parking_lot::Mutex<DragState> = parking_lot::Mutex::new(DragState {
    armed: false,
    dragging: false,
    start_cursor: (0, 0),
    start_origin: (0, 0),
    win_w: 0,
    win_h: 0,
});

pub(super) fn set_capture_excluded(excluded: bool) {
    CAPTURE_EXCLUDED.store(excluded, Ordering::Release);
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(raw as *mut _), APPLY_PREFS, WPARAM(1), LPARAM(0));
        }
    }
}

pub(super) fn set_taskbar_visible(visible: bool) {
    SHOW_TASKBAR.store(visible, Ordering::Release);
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(raw as *mut _), APPLY_PREFS, WPARAM(2), LPARAM(0));
        }
    }
}

pub(super) fn reset_position() {
    *CUSTOM_POS.lock() = None;
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(raw as *mut _), WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

// Virtual desktop bounds include gaps between staggered monitors and taskbars.
// Choose the work area under the handle, even when a monitor has been removed.
fn clamp_to_work_area(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: x + 18, y: y + 18 }, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return (x, y);
        }
    }
    let area = info.rcWork;
    (
        x.clamp(area.left, (area.right - w).max(area.left)),
        y.clamp(area.top, (area.bottom - h).max(area.top)),
    )
}

fn over_emblem(st: &NotchWindowState, x: i32, y: i32) -> bool {
    let scale = st.scale.max(0.5);
    !st.expanded && x >= 0 && y >= 0 && (x as f32) < 38.0 * scale && (y as f32) < 44.0 * scale
}

// Explorer activates an inactive taskbar window on the first click instead of
// sending SC_MINIMIZE. Only convert that activation when it came from a taskbar.
fn pointer_on_taskbar() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetClassNameW, WindowFromPoint, GA_ROOT,
    };
    let mut pt = POINT::default();
    let mut class = [0u16; 64];
    unsafe {
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
        let root = GetAncestor(WindowFromPoint(pt), GA_ROOT);
        let len = GetClassNameW(root, &mut class);
        matches!(String::from_utf16_lossy(&class[..len.max(0) as usize]).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}


fn apply_exe_icons(hwnd: HWND) {
    unsafe {
        let Ok(hmod) = GetModuleHandleW(None) else { return };
        let res_id = PCWSTR(1usize as *const u16);
        if let Ok(sm) = LoadImageW(hmod, res_id, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR) {
            if !sm.is_invalid() {
                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(sm.0 as isize));
            }
        }
        if let Ok(lg) = LoadImageW(hmod, res_id, IMAGE_ICON, 48, 48, LR_DEFAULTCOLOR) {
            if !lg.is_invalid() {
                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(lg.0 as isize));
            }
        }
    }
}

fn apply_capture_affinity(hwnd: HWND) {
    let excluded = CAPTURE_EXCLUDED.load(Ordering::Acquire);
    let affinity = if excluded { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, affinity);
    }
}

fn apply_taskbar_style(hwnd: HWND) {
    let show = SHOW_TASKBAR.load(Ordering::Acquire);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let app = WS_EX_APPWINDOW.0 as isize;
        let tool = WS_EX_TOOLWINDOW.0 as isize;
        let next = if show { (ex | app) & !tool } else { (ex | tool) & !app };
        if next != ex {
            let was_visible = IsWindowVisible(hwnd).as_bool();
            if was_visible {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            if was_visible {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
}

pub fn release_shortcut() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                HWND(raw as *mut _),
                RELEASE_HOTKEY,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

pub fn wake() {
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                HWND(raw as *mut _),
                WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

// Only the window thread owns the active display. Presentation already holds
// the animation state lock, so it must not acquire that lock again.
thread_local! {
    static DISPLAY: std::cell::Cell<Option<(i32, i32, i32, i32)>> = const { std::cell::Cell::new(None) };
}

fn pointer_display() -> buadive_cursor::MonitorBinding {
    if let Some((x, y)) = *CUSTOM_POS.lock() {
        let (x, y) = clamp_to_work_area(x, y, IDLE_W, IDLE_H);
        return buadive_cursor::MonitorBinding::from_physical_point(x + 18, y + 18);
    }
    let (x, y) = if buadive_cursor::input::is_synthetic_pointer_active() {
        DISPLAY.get().map(|(left, top, _, _)| (left, top))
    } else {
        buadive_cursor::cursor_pos()
    }.unwrap_or((0, 0));
    buadive_cursor::MonitorBinding::from_physical_point(x, y)
}

fn update_display(st: &mut NotchWindowState, display: &buadive_cursor::MonitorBinding) -> bool {
    let bounds = display.monitor_rect;
    let width = (bounds.2 - bounds.0 - 32).max(1);
    let scale = display.scale.clamp(1.0, 2.5).min(width as f32 / EXP_W as f32);
    let moved = DISPLAY.replace(Some(bounds)) != Some(bounds);
    let resized = (st.scale - scale).abs() > 0.01;
    st.scale = scale;
    moved || resized
}

fn sync_pointer_timer(hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::SM_CMONITORS;
    unsafe {
        if GetSystemMetrics(SM_CMONITORS) > 1 {
            let _ = SetTimer(hwnd, TIMER_POINTER_ID, 100, None);
        } else {
            let _ = KillTimer(hwnd, TIMER_POINTER_ID);
        }
    }
}

fn check_pointer(hwnd: HWND) {
    if CUSTOM_POS.lock().is_some() || buadive_cursor::input::is_synthetic_pointer_active() {
        return;
    }
    let Some((x, y)) = buadive_cursor::cursor_pos() else { return };
    if DISPLAY.get().is_some_and(|(l, t, r, b)| x >= l && x < r && y >= t && y < b) {
        return;
    }
    let display = buadive_cursor::MonitorBinding::from_physical_point(x, y);
    let changed = state_slot().lock().as_mut().is_some_and(|st| update_display(st, &display));
    if changed {
        render_and_present(hwnd);
    }
}

pub(super) fn run_notch_window(shared: Arc<NotchShared>) -> Result<()> {
    let (init_excl, init_taskbar, saved_pos) = {
        let c = shared.config.read();
        (c.exclude_from_capture, c.show_in_taskbar, c.bar_x.zip(c.bar_y))
    };
    CAPTURE_EXCLUDED.store(init_excl, Ordering::Release);
    SHOW_TASKBAR.store(init_taskbar, Ordering::Release);
    *CUSTOM_POS.lock() = saved_pos;
    let display = pointer_display();
    let (init_x, top) = saved_pos
        .map(|(x, y)| clamp_to_work_area(x, y, IDLE_W, IDLE_H))
        .unwrap_or_else(|| panel_origin(display.monitor_rect, IDLE_W, 0));

    let hwnd = unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("ProjectGlideDynamicNotchClass");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(notch_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: LoadIconW(hinstance, PCWSTR(1usize as _))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let ex_style = WS_EX_LAYERED
            | WS_EX_TOPMOST
            | WS_EX_NOACTIVATE
            | if init_taskbar { WS_EX_APPWINDOW } else { WS_EX_TOOLWINDOW };
        let hwnd = CreateWindowExW(
            ex_style,
            class_name,
            w!("GlideForth"),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            init_x,
            top,
            IDLE_W,
            IDLE_H,
            None,
            None,
            hinstance,
            None,
        )?;
        if hwnd.0.is_null() {
            return Err(anyhow!("CreateWindowExW for GlideForth bar returned null"));
        }
        apply_exe_icons(hwnd);
        // Hide from screenshots/recordings by default; user can toggle in Settings -> Access and privacy.
        apply_capture_affinity(hwnd);

        let (hotkey_str, lens_hotkey_str) = {
            let c = shared.config.read();
            (c.hotkeys.toggle_notch.clone(), c.hotkeys.dive_lens.clone())
        };
        if let Ok((mods, vk)) = parse_hotkey(&hotkey_str) {
            if RegisterHotKey(hwnd, HOTKEY_TOGGLE_ID, mods | MOD_NOREPEAT, vk).is_ok() {
                ACTIVE_KEY.store(HOTKEY_TOGGLE_ID, Ordering::Release);
            } else {
                tracing::warn!(
                    "Shortcut {hotkey_str} unavailable. Click the notch or change it in Controls."
                );
            }
        }
        if let Ok((mods, vk)) = parse_hotkey(&lens_hotkey_str) {
            if RegisterHotKey(hwnd, HOTKEY_LENS_ID, mods | MOD_NOREPEAT, vk).is_ok() {
                LENS_KEY_ACTIVE.store(true, Ordering::Release);
            } else {
                tracing::debug!("Dive Lens shortcut {lens_hotkey_str} unavailable.");
            }
        }

        let _ = SetWindowPos(hwnd, HWND_TOPMOST, init_x, top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        sync_visibility(hwnd, shared.config.read().hide_notch);
        add_tray_icon(hwnd);
        hwnd
    };

    NOTCH_HWND.store(hwnd.0 as isize, Ordering::Release);
    if let Some(st) = state_slot().lock().as_mut() {
        update_display(st, &display);
    }
    // Always-on low-frequency keepalive (1.5s, ~0% CPU) keeps the notch pinned HWND_TOPMOST
    // and recovers instantly after Win+D, Snipping Tool, UWP overlays, or fullscreen exits!
    unsafe {
        update_animation_setting();
        let _ = SetTimer(hwnd, TIMER_KEEPALIVE_ID, 1500, None);
    }
    sync_pointer_timer(hwnd);
    quick::init_first_run();
    wake();
    render_and_present(hwnd);

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(hwnd, TIMER_KEEPALIVE_ID);
        let _ = KillTimer(hwnd, TIMER_POINTER_ID);
        let _ = UnregisterHotKey(hwnd, ACTIVE_KEY.swap(0, Ordering::AcqRel));
        if LENS_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
            let _ = UnregisterHotKey(hwnd, HOTKEY_LENS_ID);
        }
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}

static HIGH_SURROGATE: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
static REDUCED: AtomicBool = AtomicBool::new(false);

pub(super) fn reduce_motion() -> bool { REDUCED.load(Ordering::Acquire) }

fn update_animation_setting() {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut enabled: i32 = 1;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0,
        Some((&mut enabled as *mut i32).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    REDUCED.store(ok.is_ok() && enabled == 0, Ordering::Release);
}

fn is_light_taskbar() -> bool {
    let mut val: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    status.is_ok() && val != 0
}

fn tray_icon_handle() -> windows::Win32::UI::WindowsAndMessaging::HICON {
    // Embedded in build.rs: ID 1 = App.ico, ID 2 = Tray-light.ico (dark taskbar), ID 3 = Tray-dark.ico (light taskbar).
    let preferred_id = if is_light_taskbar() { 3usize } else { 2usize };
    unsafe {
        let hmod = GetModuleHandleW(None).unwrap_or_default();
        LoadImageW(hmod, PCWSTR(preferred_id as _), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR)
            .ok()
            .filter(|h| !h.is_invalid())
            .map(|h| windows::Win32::UI::WindowsAndMessaging::HICON(h.0))
            .or_else(|| LoadIconW(hmod, PCWSTR(1usize as _)).ok())
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default()
    }
}

fn build_tray_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: tray_icon_handle(),
        ..Default::default()
    };
    let tip = "GlideForth · Click to toggle the mic · Right-click to open or quit";
    for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
        *dst = src;
    }
    nid
}

fn add_tray_icon(hwnd: HWND) {
    let nid = build_tray_nid(hwnd);
    unsafe {
        TRAY_READY.store(Shell_NotifyIconW(NIM_ADD, &nid).as_bool(), Ordering::Release);
    }
}

fn refresh_tray_icon(hwnd: HWND) {
    if !TRAY_READY.load(Ordering::Acquire) {
        return;
    }
    let nid = build_tray_nid(hwnd);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

/// Broadcast by Explorer when the taskbar is recreated, which drops every tray icon.
fn taskbar_created() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Shows the tray menu at the pointer and waits for a choice. Do not hold the state lock here:
/// the menu runs its own message loop, which keeps delivering timers to the notch.
fn pick_tray_command(hwnd: HWND) -> usize {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return TrayCommand::Open.id();
        };
        let _ = AppendMenuW(menu, MF_STRING, TrayCommand::Open.id(), w!("Open Settings"));
        let _ = AppendMenuW(menu, MF_STRING, TRAY_TOGGLE_BAR_ID, w!("Show / Hide Bar"));
        let _ = AppendMenuW(menu, MF_STRING, TRAY_RESET_POS_ID, w!("Reset Bar Position"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, TrayCommand::Quit.id(), w!("Quit GlideForth"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        // Windows only dismisses a tray menu on an outside click if its owner is in the foreground.
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        picked.0 as usize
    }
}

fn remove_tray_icon(hwnd: HWND) {
    TRAY_READY.store(false, Ordering::Release);
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Toggles `WS_EX_NOACTIVATE` off ONLY while the user is actively typing in the floating bar
/// (or Instructions box) so normal clicks never steal focus from the active desktop app.
fn set_typing_focus(hwnd: HWND, focus: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let no_act = WS_EX_NOACTIVATE.0 as isize;
        let next = if focus { ex & !no_act } else { ex | no_act };
        if next != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED;
            if !focus {
                flags |= SWP_NOACTIVATE;
            }
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
        if focus {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

unsafe extern "system" fn notch_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        RELEASE_HOTKEY => {
            NOTCH_HWND.store(0, Ordering::Release);
            let old = ACTIVE_KEY.swap(0, Ordering::AcqRel);
            if old != 0 {
                let _ = unsafe { UnregisterHotKey(hwnd, old) };
            }
            if LENS_KEY_ACTIVE.swap(false, Ordering::AcqRel) {
                let _ = unsafe { UnregisterHotKey(hwnd, HOTKEY_LENS_ID) };
            }
            remove_tray_icon(hwnd);
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        REBIND => {
            let previous = ACTIVE_KEY.load(Ordering::Acquire);
            let new = if previous == HOTKEY_TOGGLE_ID {
                HOTKEY_TOGGLE_ID + 1
            } else {
                HOTKEY_TOGGLE_ID
            };
            let mods = HOT_KEY_MODIFIERS(wparam.0 as u32);
            if unsafe { RegisterHotKey(hwnd, new, mods | MOD_NOREPEAT, lparam.0 as u32) }.is_err() {
                return LRESULT(0);
            }
            ACTIVE_KEY.store(new, Ordering::Release);
            if previous != 0 {
                let _ = unsafe { UnregisterHotKey(hwnd, previous) };
            }
            LRESULT(1)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SIZE => {
            use windows::Win32::UI::WindowsAndMessaging::SIZE_MINIMIZED;
            if wparam.0 == SIZE_MINIMIZED as usize {
                MINIMIZING_OR_RESTORING.store(true, Ordering::Release);
            } else if MINIMIZING_OR_RESTORING.load(Ordering::Acquire) {
                unsafe { let _ = PostMessageW(hwnd, RESTORED, WPARAM(0), LPARAM(0)); }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        RESTORED => {
            if !unsafe { IsIconic(hwnd).as_bool() }
                && MINIMIZING_OR_RESTORING.swap(false, Ordering::AcqRel)
            {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_ACTIVATE => {
            if wparam.0 & 0xffff != 0 && wparam.0 >> 16 == 0
                && SHOW_TASKBAR.load(Ordering::Acquire)
                && !MINIMIZING_OR_RESTORING.load(Ordering::Acquire)
                && !unsafe { IsIconic(hwnd).as_bool() }
                && !quick::is_typing() && pointer_on_taskbar()
            {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SYSCOMMAND => {
            let cmd = (wparam.0 & 0xFFF0) as u32;
            if cmd == SC_MINIMIZE {
                quick::stop_typing();
                quick::close();
                set_typing_focus(hwnd, false);
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            } else if cmd == SC_RESTORE {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                render_and_present(hwnd);
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_HOTKEY => {
            if unsafe { IsIconic(hwnd).as_bool() } {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                render_and_present(hwnd);
            }
            let id = wparam.0 as i32;
            if id == ACTIVE_KEY.load(Ordering::Acquire) {
                toggle_mic(hwnd);
            } else if id == HOTKEY_LENS_ID {
                trigger_dive_lens_point(hwnd);
            }
            LRESULT(0)
        }
        APPLY_PREFS => {
            if wparam.0 == 1 {
                apply_capture_affinity(hwnd);
            } else if wparam.0 == 2 {
                apply_taskbar_style(hwnd);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(st) = state_slot().lock().as_ref() {
                st.shared.quit.store(true, Ordering::SeqCst);
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                toggle_mic(hwnd);
            } else if ev == WM_RBUTTONUP {
                let picked = pick_tray_command(hwnd);
                if picked == TRAY_TOGGLE_BAR_ID {
                    let was_iconic = unsafe { IsIconic(hwnd).as_bool() };
                    if was_iconic {
                        if let Some(st) = state_slot().lock().as_ref() {
                            let mut cfg = st.shared.config.write();
                            cfg.hide_notch = false;
                            let _ = cfg.save();
                        }
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                        render_and_present(hwnd);
                    } else {
                        if let Some(st) = state_slot().lock().as_ref() {
                            let mut cfg = st.shared.config.write();
                            cfg.hide_notch = !cfg.hide_notch;
                            let _ = cfg.save();
                        }
                        keep_notch_always_on_top(hwnd, true);
                    }
                } else if picked == TRAY_RESET_POS_ID {
                    if let Some(st) = state_slot().lock().as_ref() {
                        let mut cfg = st.shared.config.write();
                        cfg.bar_x = None;
                        cfg.bar_y = None;
                        cfg.hide_notch = false;
                        let _ = cfg.save();
                    }
                    *CUSTOM_POS.lock() = None;
                    if unsafe { IsIconic(hwnd).as_bool() } {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                    }
                    keep_notch_always_on_top(hwnd, true);
                } else if let Some(command) = TrayCommand::from_id(picked) {
                    match command {
                        TrayCommand::Open => {
                            if let Some(st) = state_slot().lock().as_ref() {
                                let mut cfg = st.shared.config.write();
                                if cfg.hide_notch {
                                    cfg.hide_notch = false;
                                    let _ = cfg.save();
                                }
                            }
                            if unsafe { IsIconic(hwnd).as_bool() } {
                                unsafe {
                                    let _ = ShowWindow(hwnd, SW_RESTORE);
                                }
                            }
                            quick::open_settings();
                            render_and_present(hwnd);
                        }
                        TrayCommand::Quit => {
                            if let Some(st) = state_slot().lock().as_ref() {
                                st.shared.quit.store(true, Ordering::SeqCst);
                            }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        0x020A => { // WM_MOUSEWHEEL
            let handled = state_slot().lock().as_ref().is_some_and(|st|
                quick::scroll((wparam.0 >> 16) as i16, st));
            if handled {
                render_and_present(hwnd);
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut drag_move: Option<(i32, i32)> = None;
            {
                let mut d = DRAG.lock();
                if d.armed {
                    // Use the signed coordinates of this captured event, not the
                    // cursor position of a potentially later event in the queue.
                    let mut rect = windows::Win32::Foundation::RECT::default();
                    if unsafe { GetWindowRect(hwnd, &mut rect).is_ok() } {
                        let dx = rect.left + x - d.start_cursor.0;
                        let dy = rect.top + y - d.start_cursor.1;
                        if !d.dragging && (dx.abs() > 4 || dy.abs() > 4) {
                            d.dragging = true;
                        }
                        if d.dragging {
                            let (nx, ny) = clamp_to_work_area(
                                d.start_origin.0 + dx,
                                d.start_origin.1 + dy,
                                d.win_w,
                                d.win_h,
                            );
                            *CUSTOM_POS.lock() = Some((nx, ny));
                            drag_move = Some((nx, ny));
                        }
                    }
                }
            }
            if let Some((nx, ny)) = drag_move {
                unsafe {
                    let _ = SetWindowPos(hwnd, HWND_TOPMOST, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
                return LRESULT(0);
            }
            let changed = {
                let mut guard = state_slot().lock();
                if let Some(st) = guard.as_mut() {
                    if !st.tracking_mouse {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        unsafe {
                            let _ = TrackMouseEvent(&mut tme);
                        }
                        st.tracking_mouse = true;
                    }
                    let prev_row = st.hovered_row;
                    let prev_stop = st.hovered_stop;
                    let prev_hide = st.hovered_hide;
                    update_hover(st, x, y);
                    let q_hover = !st.expanded
                        && quick::update_hover(x as f32 / st.scale.max(0.5), y as f32 / st.scale.max(0.5));
                    q_hover
                        || prev_row != st.hovered_row
                        || prev_stop != st.hovered_stop
                        || prev_hide != st.hovered_hide
                } else {
                    false
                }
            };
            if changed {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let changed = {
                let mut guard = state_slot().lock();
                if let Some(st) = guard.as_mut() {
                    st.tracking_mouse = false;
                    let had = st.hovered_row.is_some() || st.hovered_stop || st.hovered_hide;
                    st.hovered_row = None;
                    st.hovered_stop = false;
                    st.hovered_hide = false;
                    had
                } else {
                    false
                }
            };
            if changed {
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if state_slot().lock().as_ref().is_some_and(|st| over_emblem(st, x, y)) {
                if let Some(st) = state_slot().lock().as_ref() {
                    let mut cfg = st.shared.config.write();
                    cfg.bar_x = None;
                    cfg.bar_y = None;
                    let _ = cfg.save();
                }
                *CUSTOM_POS.lock() = None;
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if state_slot().lock().as_ref().is_some_and(|st| over_emblem(st, x, y)) {
                let mut rect = windows::Win32::Foundation::RECT::default();
                unsafe {
                    if GetWindowRect(hwnd, &mut rect).is_err() { return LRESULT(0); }
                    SetCapture(hwnd);
                }
                *DRAG.lock() = DragState {
                    armed: true,
                    dragging: false,
                    start_cursor: (rect.left + x, rect.top + y),
                    start_origin: (rect.left, rect.top),
                    win_w: (rect.right - rect.left).max(1),
                    win_h: (rect.bottom - rect.top).max(1),
                };
                return LRESULT(0);
            }
            let result = state_slot().lock().as_mut().map(|st| {
                let live = live_status(st);
                let reply_header = st.expanded && st.extra_h > 0.0 && !live.running
                    && !st.shared.voice.is_listening() && !crate::gemini_live::active()
                    && crate::workflows::status().is_none()
                    && y as f32 / st.scale < COMPACT_H as f32;
                if reply_header && prefers_compact(st) {
                    st.dismissed_output_at = live.output_updated_at;
                    st.expanded = false;
                    st.extra_h = 0.0;
                    st.anim_progress = 0.0;
                }
                if !st.expanded && prefers_compact(st) {
                    quick::click(x as f32 / st.scale.max(0.5), y as f32 / st.scale.max(0.5), st)
                } else {
                    (false, false)
                }
            });
            match result {
                Some((true, focus)) => {
                    set_typing_focus(hwnd, focus);
                    render_and_present(hwnd);
                }
                _ => {
                    set_typing_focus(hwnd, false);
                    handle_notch_click(hwnd, x, y);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | windows::Win32::UI::WindowsAndMessaging::WM_CAPTURECHANGED => {
            let ended_drag = {
                let mut d = DRAG.lock();
                if d.armed {
                    let was_dragging = d.dragging;
                    d.armed = false;
                    d.dragging = false;
                    Some(was_dragging)
                } else {
                    None
                }
            };
            if let Some(was_dragging) = ended_drag {
                if msg == WM_LBUTTONUP {
                    unsafe { let _ = ReleaseCapture(); }
                }
                if was_dragging {
                    // Drop the mutex before presenting. The renderer reads CUSTOM_POS too.
                    let position = *CUSTOM_POS.lock();
                    if let Some((nx, ny)) = position {
                        if let Some(st) = state_slot().lock().as_mut() {
                            let mut cfg = st.shared.config.write();
                            cfg.bar_x = Some(nx);
                            cfg.bar_y = Some(ny);
                            let _ = cfg.save();
                            drop(cfg);
                            let mon = buadive_cursor::MonitorBinding::from_physical_point(nx + 20, ny + 20);
                            update_display(st, &mon);
                        }
                        render_and_present(hwnd);
                    }
                }
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CHAR => {
            // Windows delivers supplementary characters as two UTF-16 messages.
            let unit = wparam.0 as u16;
            if (0xD800..=0xDBFF).contains(&unit) {
                HIGH_SURROGATE.store(unit,Ordering::Release);
                return LRESULT(0);
            }
            let high = HIGH_SURROGATE.swap(0,Ordering::AcqRel);
            let ch = if high != 0 && (0xDC00..=0xDFFF).contains(&unit) {
                char::decode_utf16([high,unit]).next().and_then(|v| v.ok())
            } else { char::from_u32(wparam.0 as u32) };
            if let Some(ch) = ch {
                if quick::handle_char(ch) {
                    render_and_present(hwnd);
                    return LRESULT(0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_KEYDOWN => {
            let outcome = state_slot().lock().as_ref().map(|st| quick::handle_key(wparam.0 as u32, st));
            if let Some((true, release)) = outcome {
                if release {
                    set_typing_focus(hwnd, false);
                }
                render_and_present(hwnd);
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_KILLFOCUS => {
            HIGH_SURROGATE.store(0,Ordering::Release);
            if quick::is_typing() {
                quick::stop_typing();
                set_typing_focus(hwnd, false);
                render_and_present(hwnd);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            toggle_notch_mode(hwnd);
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_SETCURSOR => {
            let cursor_id = {
                let mut pt = POINT::default();
                let over_handle = unsafe {
                    GetCursorPos(&mut pt).is_ok() && ScreenToClient(hwnd, &mut pt).as_bool()
                } && state_slot().lock().as_ref().is_some_and(|st| over_emblem(st, pt.x, pt.y));
                if over_handle {
                    IDC_SIZEALL
                } else if quick::is_open() || is_cursor_over_interactive(hwnd) {
                    IDC_HAND
                } else {
                    IDC_ARROW
                }
            };
            if let Ok(cur) = unsafe { LoadCursorW(None, cursor_id) } {
                unsafe { SetCursor(cur) };
                return LRESULT(1);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEACTIVATE => LRESULT(if quick::is_typing() { MA_ACTIVATE } else { MA_NOACTIVATE } as isize),
        WAKE => {
            if let Some(st) = state_slot().lock().as_mut() {
                st.last_tick = Instant::now();
                ensure_timer(hwnd, st, true);
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE => {
            update_animation_setting();
            refresh_tray_icon(hwnd);
            keep_notch_always_on_top(hwnd, true);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            sync_pointer_timer(hwnd);
            keep_notch_always_on_top(hwnd, true);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ANIM_ID {
                tick_notch_animation(hwnd);
            } else if wparam.0 == TIMER_POINTER_ID {
                check_pointer(hwnd);
            } else if wparam.0 == TIMER_KEEPALIVE_ID {
                keep_notch_always_on_top(hwnd, false);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            NOTCH_HWND.store(0, Ordering::Release);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        m if m == taskbar_created() => {
            add_tray_icon(hwnd);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub(super) fn hide(hwnd: Window) {
    sync_visibility(hwnd, true);
}

/// Shows or hides the notch window and returns whether that changed anything. The window itself
/// stays alive while hidden because it owns the shortcuts, the tray icon and the Esc check.
fn sync_visibility(hwnd: HWND, hide: bool) -> bool {
    unsafe {
        if IsWindowVisible(hwnd).as_bool() != hide {
            return false;
        }
        let _ = ShowWindow(hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
    }
    true
}

fn keep_notch_always_on_top(hwnd: HWND, force_redraw: bool) {
    if unsafe { IsIconic(hwnd).as_bool() } {
        return;
    }
    let display = pointer_display();
    let mut needs_redraw = force_redraw;
    let mut hide = false;
    if let Some(st) = state_slot().lock().as_mut() {
        hide = st.shared.config.read().hide_notch;
        needs_redraw |= update_display(st, &display);
    }
    needs_redraw |= sync_visibility(hwnd, hide);
    if hide {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    if needs_redraw {
        render_and_present(hwnd);
    }
}

pub(super) fn ensure_timer(hwnd: HWND, st: &mut NotchWindowState, run: bool) {
    if run && !st.timer_running {
        unsafe {
            let _ = SetTimer(hwnd, TIMER_ANIM_ID, 16, None);
        }
        st.timer_running = true;
    } else if !run && st.timer_running {
        unsafe {
            let _ = KillTimer(hwnd, TIMER_ANIM_ID);
        }
        st.timer_running = false;
    }
}

fn is_cursor_over_interactive(hwnd: HWND) -> bool {
    let guard = state_slot().lock();
    let Some(st) = guard.as_ref() else { return false };
    if !st.expanded {
        return true;
    }
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_err() || !ScreenToClient(hwnd, &mut pt).as_bool() {
            return false;
        }
    }
    hit_test_expanded(st, pt.x, pt.y) != NotchHit::None
}

pub(super) fn escape_down() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}

pub(super) fn present(hwnd: Window, frame: &Pixmap, scale: f32, floating: bool) {
    let x = (unsafe { GetSystemMetrics(SM_CXSCREEN) } - frame.width() as i32) / 2;
    let gap = if floating { (FLOATING_GAP * scale).round() as i32 } else { 0 };
    present_layered(hwnd, x, gap, frame, floating);
}

fn present_layered(hwnd: HWND, screen_x: i32, screen_y: i32, pixmap: &Pixmap, floating: bool) {
    // Animation and provider events may still request frames while minimized.
    if unsafe { IsIconic(hwnd).as_bool() } || !unsafe { IsWindowVisible(hwnd).as_bool() } {
        return;
    }
    let w = pixmap.width() as i32;
    let h = pixmap.height() as i32;
    let custom = *CUSTOM_POS.lock();
    let (screen_x, screen_y) = match custom {
        Some((cx, cy)) => clamp_to_work_area(cx, cy, w, h),
        None => DISPLAY
            .get()
            .map_or((screen_x, screen_y), |bounds| panel_origin(bounds, w, screen_y)),
    };
    unsafe {
        let mem_dc = CreateCompatibleDC(None);
        if mem_dc.is_invalid() {
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            return;
        };
        let src = pixmap.data();
        let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let old = SelectObject(mem_dc, hbmp);
        let mut dst_pt = POINT { x: screen_x, y: screen_y };
        // Only default-docked floating panels need to clear a top-docked taskbar.
        if floating && custom.is_none() {
            use windows::Win32::Graphics::Gdi::{
                GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
            };
            let monitor = MonitorFromPoint(dst_pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                dst_pt.y += info.rcWork.top - info.rcMonitor.top;
            }
        }
        let size = SIZE { cx: w, cy: h };
        let src_pt = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            None,
            Some(&dst_pt),
            Some(&size),
            mem_dc,
            Some(&src_pt),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(hbmp);
        let _ = DeleteDC(mem_dc);
    }
}

fn parse_hotkey(spec: &str) -> Result<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut key = None;
    for part in spec.split('+').map(|s| s.trim().to_ascii_uppercase()) {
        let modifier = match part.as_str() {
            "ALT" => MOD_ALT,
            "CTRL" | "CONTROL" => MOD_CONTROL,
            "SHIFT" => MOD_SHIFT,
            s => {
                anyhow::ensure!(key.is_none(), "Use only one key with the modifiers");
                key = Some(match s {
                    "SPACE" => VK_SPACE.0 as u32,
                    s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => {
                        s.as_bytes()[0] as u32
                    }
                    s if s.starts_with('F') => {
                        let f = s[1..].parse::<u32>().unwrap_or_default();
                        anyhow::ensure!(
                            (1..=24).contains(&f) && f != 12,
                            "Choose F1–F11 or F13–F24"
                        );
                        0x70 + f - 1
                    }
                    _ => {
                        return Err(anyhow!(
                            "Use Ctrl, Shift or Alt with Space, a letter, number or function key"
                        ))
                    }
                });
                continue;
            }
        };
        anyhow::ensure!(mods.0 & modifier.0 == 0, "Remove the duplicate modifier");
        mods |= modifier;
    }
    anyhow::ensure!(mods.0 != 0, "Include Ctrl, Alt or Shift");
    Ok((mods, key.ok_or_else(|| anyhow!("Add a key such as Space"))?))
}

pub fn registered() -> bool {
    ACTIVE_KEY.load(Ordering::Acquire) != 0
}

pub fn rebind(previous: &str, requested: &str) -> Result<()> {
    let (mods, key) = parse_hotkey(requested)?;
    if registered() && parse_hotkey(previous).ok() == Some((mods, key)) {
        return Ok(());
    }
    let raw = NOTCH_HWND.load(Ordering::Acquire);
    anyhow::ensure!(raw != 0, "The notch is still starting");
    let result = unsafe {
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            HWND(raw as *mut _),
            REBIND,
            WPARAM(mods.0 as usize),
            LPARAM(key as isize),
        )
    };
    anyhow::ensure!(
        result.0 == 1,
        "Shortcut unavailable. Try a different combination."
    );
    Ok(())
}

#[test]
fn validate_shortcuts_without_silent_fallbacks() {
    assert_eq!(parse_hotkey(" Ctrl + alt + k ").unwrap(), (MOD_ALT | MOD_CONTROL, 75));
    assert_eq!(parse_hotkey("Shift+F9").unwrap().1, 0x78);
    for invalid in ["", "Alt", "A", "Alt+Shift+X+Y", "Ctrl+Ctrl+K", "Ctrl+F12", "Alt+Unknown"] {
        assert!(parse_hotkey(invalid).is_err());
    }
}

#[test]
fn hidden_notch_window_stays_alive_and_can_be_shown_again() {
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("ProjectGlide visibility test"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    }
    .unwrap();
    let visible = || unsafe { IsWindowVisible(hwnd) }.as_bool();

    assert!(!sync_visibility(hwnd, true), "already hidden at launch");
    assert!(sync_visibility(hwnd, false));
    assert!(visible());
    assert!(!sync_visibility(hwnd, false), "no redraw when nothing changed");
    assert!(sync_visibility(hwnd, true));
    assert!(!visible());
    // The same window still exists, so its shortcuts and tray icon keep working.
    assert!(sync_visibility(hwnd, false));
    assert!(visible());
    unsafe { DestroyWindow(hwnd) }.unwrap();
}
