//! Run explicitly on an interactive desktop. Never point these tests at user documents.
use super::*;
use glide_core::{Engine, Mode};
use windows::Win32::{System::Com::*, UI::HiDpi::*};

struct Fixture(HWND);
impl Drop for Fixture {
    fn drop(&mut self) {
        unsafe {
            let _ = PostMessageW(self.0, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}
#[test]
#[ignore = "requires a dedicated interactive Windows desktop"]
fn scratch_input() -> Result<()> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Glide scratch"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            120,
            120,
            620,
            390,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let text = HSTRING::from("Glide fixture line\r\n".repeat(60));
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            &text,
            WS_CHILD
                | WS_VISIBLE
                | WS_VSCROLL
                | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32),
            10,
            10,
            540,
            270,
            parent,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = SetForegroundWindow(parent);
        let _ = SetFocus(edit);
        tx.send((parent.0 as usize, edit.0 as usize)).unwrap();
        let mut msg = MSG::default();
        while IsWindow(parent).as_bool() && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    let (root, child) = rx.recv().unwrap();
    let hwnd = HWND(root as _);
    let edit = HWND(child as _);
    let _fixture = Fixture(hwnd);
    thread::sleep(Duration::from_millis(450));
    crate::perception::worker(|| unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let control = api.ElementFromHandle(edit)?;
        let rect = control.CurrentBoundingRectangle()?;
        let area = Region([rect.left, rect.top, rect.right, rect.bottom]);
        let pid = std::process::id();
        let mut driver = Bound {
            hwnd,
            pid,
            bounds: crate::read_window(hwnd.0).unwrap().bounds,
            area,
            api,
            approved: Gesture::DocumentStart,
            watch: Watch::start()?,
        };
        let engine = Engine::default();
        let token = engine.begin(Mode::Agent);
        let mut act = |g: Gesture| {
            driver.approved = g.clone();
            engine
                .dispatch(
                    token,
                    &Action::Input(Request {
                        pid,
                        area,
                        gesture: g,
                    }),
                    &mut driver,
                )
                .unwrap();
            thread::sleep(Duration::from_millis(90));
        };
        let message = |id| SendMessageW(edit, id, WPARAM(0), LPARAM(0)).0;
        let pos = [rect.left + 12, rect.top + 9];
        act(Gesture::Click(pos));
        let sel = message(0xB0); // EM_GETSEL
        assert_eq!(sel & 65535, sel >> 16);
        thread::sleep(Duration::from_millis(GetDoubleClickTime() as u64 + 50));
        act(Gesture::DoubleClick(pos));
        let sel = message(0xB0);
        assert!(sel >> 16 > sel & 65535);
        act(Gesture::Scroll(pos, -3));
        assert!(message(0xCE) > 0); // EM_GETFIRSTVISIBLELINE
        act(Gesture::DocumentStart);
        let sel = message(0xB0);
        assert_eq!(sel, 0);
        assert_eq!(message(0xCE), 0);
        act(Gesture::Text("Glide Ω".into()));
        assert!(crate::read_window(edit.0)
            .unwrap()
            .title
            .starts_with("Glide ΩGlide fixture"));
        let signal = driver.watch.stop.clone();
        // Simulate unrelated injected movement. It must trigger takeover, not be swallowed.
        let mut foreign = mouse(MOUSEEVENTF_MOVE, 0);
        foreign.Anonymous.mi.dwExtraInfo = 0;
        foreign.Anonymous.mi.dx = 3;
        let now = std::time::Instant::now();
        send(foreign)?;
        while !signal.cancelled() && now.elapsed() < Duration::from_secs(1) {
            thread::yield_now();
        }
        assert!(signal.cancelled());
        println!("Foreign input cancellation {:?}", now.elapsed());
        assert!(driver.check(&signal).is_err());
        Ok(())
    })
}
