//! Scoped input. Only local workflows can construct a bound driver.
use glide_core::{input::*, Action, DriverError, Outcome, PlatformDriver};
use std::{cell::RefCell, sync::mpsc, thread, time::Duration};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{StationsAndDesktops::*, Threading::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
#[cfg(test)]
mod fixture;
mod paint;
mod scroll;
pub use scroll::scroll_page;
/// Verify the executable in the foreground instead of trusting a title or launch PID.
pub fn active_app(app: glide_core::App) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        let Some(info) = crate::read_window(hwnd.0) else {
            return false;
        };
        // UWP frame hosts own the top-level HWND. Check the actual focused
        // process, with a stable foreground handle across both observations.
        let pid = crate::perception::worker(|| {
            use windows::Win32::System::Com::*;
            let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            api.GetFocusedElement()?.CurrentProcessId()
        })
        .ok()
        .filter(|id| *id > 0)
        .map(|id| id as u32)
        .unwrap_or(info.process_id);
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut buf = [0u16; 1024];
        let mut size = 1024;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if result.is_err() || GetForegroundWindow() != hwnd {
            return false;
        }
        let name = String::from_utf16_lossy(&buf[..size as usize]).to_lowercase();
        match app {
            glide_core::App::Notepad => name.ends_with(r"\notepad.exe"),
            glide_core::App::Calculator => {
                name.contains(r"\windowsapps\microsoft.windowscalculator_")
                    && (name.ends_with(r"\calculatorapp.exe") || name.ends_with(r"\calculator.exe"))
            }
        }
    }
}

unsafe extern "system" fn focus_changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    SIGNAL.with(|s| {
        if let Some(stop) = s.borrow().as_ref() {
            stop.cancel()
        }
    });
}
pub use paint::execute_drawing;

const TAG: usize = 0x474c4944;
thread_local! {static SIGNAL:RefCell<Option<Stop>>=const{RefCell::new(None)};}
unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n == 0 {
        let ours = if matches!(
            w.0 as u32,
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP
        ) {
            let e = &*(l.0 as *const KBDLLHOOKSTRUCT);
            e.flags.contains(LLKHF_INJECTED) && e.dwExtraInfo == TAG
        } else {
            let e = &*(l.0 as *const MSLLHOOKSTRUCT);
            e.flags & LLMHF_INJECTED != 0 && e.dwExtraInfo == TAG
        };
        if !ours {
            SIGNAL.with(|s| {
                if let Some(stop) = s.borrow().as_ref() {
                    stop.cancel()
                }
            });
        }
    }
    CallNextHookEx(None, n, w, l)
}
struct Watch {
    tid: u32,
    worker: Option<thread::JoinHandle<()>>,
    stop: Stop,
}
impl Watch {
    fn start(stop: Stop) -> Result<Self> {
        let signal = stop.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || unsafe {
            SIGNAL.with(|s| *s.borrow_mut() = Some(signal.clone()));
            let Ok(keys) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) else {
                return;
            };
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0);
            if let Ok(mouse) = mouse {
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let focus = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(focus_changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if !focus.is_invalid() && tx.send(GetCurrentThreadId()).is_ok() {
                    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
                }
                let _ = UnhookWinEvent(focus);
                if msg.message != WM_QUIT || msg.wParam.0 != TAG {
                    signal.cancel();
                }
                let _ = UnhookWindowsHookEx(mouse);
            }
            let _ = UnhookWindowsHookEx(keys);
        });
        let tid = rx
            .recv()
            .map_err(|_| Error::new(E_FAIL, "Input hooks unavailable"))?;
        Ok(Self {
            tid,
            worker: Some(worker),
            stop,
        })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.tid, WM_QUIT, WPARAM(TAG), LPARAM(0));
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

pub(crate) fn desktop() -> Result<()> {
    unsafe {
        let d = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS)?;
        let mut buf = [0u16; 64];
        let result = GetUserObjectInformationW(
            HANDLE(d.0),
            UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            128,
            None,
        );
        CloseDesktop(d)?;
        result?;
        ensure(
            String::from_utf16_lossy(&buf)
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("default"),
            "Protected desktop",
        )
    }
}
fn ensure(ok: bool, msg: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::new(E_ABORT, msg))
    }
}
fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data as u32,
                dwExtraInfo: TAG,
                ..Default::default()
            },
        },
    }
}
fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                dwExtraInfo: TAG,
                ..Default::default()
            },
        },
    }
}
fn send(e: INPUT) -> Result<()> {
    ensure(
        unsafe { SendInput(&[e], std::mem::size_of::<INPUT>() as i32) } == 1,
        "SendInput refused",
    )
}
struct Held(Option<INPUT>);
impl Held {
    fn press(down: INPUT, up: INPUT) -> Result<Self> {
        send(down)?;
        Ok(Self(Some(up)))
    }
    fn release(mut self) -> Result<()> {
        send(self.0.unwrap())?;
        self.0 = None;
        Ok(())
    }
}
impl Drop for Held {
    fn drop(&mut self) {
        if let Some(e) = self.0 {
            let _ = send(e);
        }
    }
}

struct Bound {
    hwnd: HWND,
    pid: u32,
    bounds: [i32; 4],
    area: Region,
    watch: Watch,
    api: IUIAutomation,
    approved: Gesture,
}
impl Bound {
    fn check(&self, stop: &Stop) -> Result<()> {
        desktop()?;
        let active = unsafe { GetForegroundWindow() };
        ensure(
            active == self.hwnd
                && super::read_window(active.0)
                    .is_some_and(|w| w.process_id == self.pid && w.bounds == self.bounds),
            "Target changed",
        )?;
        ensure(
            !stop.cancelled() && !self.watch.stop.cancelled(),
            "Local takeover",
        )
    }
    fn point(&self, p: Point, stop: &Stop) -> Result<()> {
        self.check(stop)?;
        let [x, y] = p;
        ensure(
            self.area.contains(p)
                && unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) } == self.hwnd,
            "Point outside target",
        )
    }
    fn position(&self, p: Point, stop: &Stop) -> Result<()> {
        self.point(p, stop)?;
        unsafe {
            let scale = |v: i32, origin, size| -> Result<i32> {
                let offset = v - GetSystemMetrics(origin);
                let span = GetSystemMetrics(size);
                ensure((0..span).contains(&offset), "Point off desktop")?;
                Ok((((offset as i64) * 65536 + 32768) / span as i64) as i32)
            };
            let mut e = mouse(
                MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                0,
            );
            e.Anonymous.mi.dx = scale(p[0], SM_XVIRTUALSCREEN, SM_CXVIRTUALSCREEN)?;
            e.Anonymous.mi.dy = scale(p[1], SM_YVIRTUALSCREEN, SM_CYVIRTUALSCREEN)?;
            send(e)?;
        }
        thread::sleep(Duration::from_millis(3));
        self.point(p, stop)?;
        let mut actual = POINT::default();
        unsafe { GetCursorPos(&mut actual)? };
        ensure([actual.x, actual.y] == p, "Pointer displaced")
    }
    fn edit(&self, stop: &Stop) -> Result<()> {
        unsafe {
            let e = self.api.GetFocusedElement()?;
            ensure(
                !e.CurrentIsPassword()?.as_bool()
                    && e.CurrentProcessId()? as u32 == self.pid
                    && e.CurrentHasKeyboardFocus()?.as_bool()
                    && e.CurrentControlType()? == UIA_EditControlTypeId
                    && e.CurrentBoundingRectangle()? == rect(self.area),
                "Unverified text field",
            )?;
        }
        self.check(stop)
    }
    fn perform(&self, r: &Request, stop: &Stop) -> Result<()> {
        ensure(
            r.valid() && r.pid == self.pid && r.area == self.area && r.gesture == self.approved,
            "Unapproved input",
        )?;
        self.check(stop)?;
        match &r.gesture {
            Gesture::Click(p) | Gesture::DoubleClick(p) => {
                for _ in 0..if matches!(r.gesture, Gesture::Click(_)) {
                    1
                } else {
                    2
                } {
                    self.position(*p, stop)?;
                    let click =
                        Held::press(mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0))?;
                    thread::sleep(Duration::from_millis(20));
                    click.release()?;
                    thread::sleep(Duration::from_millis(30));
                }
            }
            Gesture::Stroke(path) => {
                self.position(path[0], stop)?;
                let held =
                    Held::press(mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0))?;
                for p in samples(path) {
                    self.position(p, stop)?;
                }
                held.release()?;
            }
            Gesture::Scroll(p, n) => {
                self.position(*p, stop)?;
                send(mouse(MOUSEEVENTF_WHEEL, n * 120))?;
            }
            Gesture::Text(s) => {
                for c in s.encode_utf16() {
                    self.edit(stop)?;
                    Held::press(
                        key(VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE),
                        key(VIRTUAL_KEY(0), c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
                    )?
                    .release()?;
                }
            }
            Gesture::Page(down) => scroll::apply(self, *down, stop)?,
            Gesture::Palette(name) => paint::choose(self, name, stop)?,
            Gesture::DocumentStart => {
                self.edit(stop)?;
                let press =
                    |v| Held::press(key(v, 0, KEYBD_EVENT_FLAGS(0)), key(v, 0, KEYEVENTF_KEYUP));
                let ctrl = press(VK_CONTROL)?;
                self.edit(stop)?;
                Held::press(
                    key(VK_HOME, 0, KEYEVENTF_EXTENDEDKEY),
                    key(VK_HOME, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
                )?
                .release()?;
                ctrl.release()?;
            }
        }
        self.check(stop)
    }
}
fn rect(Region([left, top, right, bottom]): Region) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}
impl PlatformDriver for Bound {
    fn dispatch(&mut self, _: &Action) -> std::result::Result<Outcome, DriverError> {
        Err(DriverError::Unsupported)
    }
    fn input(&mut self, r: &Request, stop: &Stop) -> std::result::Result<Outcome, DriverError> {
        self.perform(r, stop)
            .map_err(|e| DriverError::Os(e.to_string()))?;
        Ok(Outcome::Applied)
    }
}
