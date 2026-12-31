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
        let secret = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_PASSWORD as u32),
            10,
            286,
            320,
            26,
            parent,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = SetForegroundWindow(parent);
        let _ = SetFocus(edit);
        tx.send((parent.0 as usize, edit.0 as usize, secret.0 as usize))
            .unwrap();
        let mut msg = MSG::default();
        while IsWindow(parent).as_bool() && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    let (root, child, secret) = rx.recv().unwrap();
    let hwnd = HWND(root as _);
    let edit = HWND(child as _);
    let secret = HWND(secret as _);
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
            watch: Watch::start(Stop::default())?,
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
        let semantic_stop = Stop::default();
        scroll_page(true, semantic_stop.clone())?;
        assert!(!semantic_stop.cancelled());
        assert!(message(0xCE) > 0);
        scroll_page(false, semantic_stop.clone())?;
        assert_eq!(message(0xCE), 0);
        let pos = [rect.left + 12, rect.top + 9];
        act(Gesture::Click(pos));
        let sel = message(0xB0); // EM_GETSEL
        assert_eq!(sel & 65535, sel >> 16);
        thread::sleep(Duration::from_millis(GetDoubleClickTime() as u64 + 50));
        act(Gesture::DoubleClick([pos[0] + 42, pos[1] + 18]));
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
        let ocr = crate::perception::read_screen()?;
        assert!(ocr.to_lowercase().contains("fixture"));
        let secret_rect = driver
            .api
            .ElementFromHandle(secret)?
            .CurrentBoundingRectangle()?;
        let protected = Region([
            secret_rect.left,
            secret_rect.top,
            secret_rect.right,
            secret_rect.bottom,
        ]);
        driver.area = protected;
        driver.approved = Gesture::Click([secret_rect.left + 10, secret_rect.top + 10]);
        let request = |area, gesture| Action::Input(Request { pid, area, gesture });
        engine
            .dispatch(
                token,
                &request(protected, driver.approved.clone()),
                &mut driver,
            )
            .unwrap();
        thread::sleep(Duration::from_millis(70));
        assert!(driver
            .api
            .GetFocusedElement()?
            .CurrentIsPassword()?
            .as_bool());
        assert!(crate::perception::read_screen().is_err());
        driver.approved = Gesture::Text("blocked".into());
        assert!(engine
            .dispatch(
                token,
                &request(protected, driver.approved.clone()),
                &mut driver
            )
            .is_err());
        assert_eq!(
            SendMessageW(secret, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0)).0,
            0
        );
        driver.area = area;
        let signal = driver.watch.stop.clone();
        // Simulate unrelated injected movement. It must trigger takeover, not be swallowed.
        let signal_copy = signal.clone();
        let takeover = thread::spawn(move || {
            let started = std::time::Instant::now();
            while GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 {
                assert!(started.elapsed() < Duration::from_secs(2));
                thread::sleep(Duration::from_millis(1));
            }
            let mut foreign = mouse(MOUSEEVENTF_MOVE, 0);
            foreign.Anonymous.mi.dwExtraInfo = 0;
            foreign.Anonymous.mi.dx = 3;
            let now = std::time::Instant::now();
            send(foreign).unwrap();
            while !signal_copy.cancelled() && now.elapsed() < Duration::from_secs(1) {
                thread::yield_now();
            }
            now
        });
        driver.approved = Gesture::Stroke(vec![pos, [pos[0] + 400, pos[1] + 150]]);
        assert!(engine
            .dispatch(token, &request(area, driver.approved.clone()), &mut driver)
            .is_err());
        let now = takeover.join().unwrap();
        assert!(signal.cancelled());
        assert!(GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0);
        println!(
            "Foreign input to drag stopped and released {:?}",
            now.elapsed()
        );
        assert!(driver.check(&signal).is_err());
        Ok(())
    })
}
