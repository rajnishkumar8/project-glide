use super::*;
use crate::perception::{capture, worker};
use glide_core::{Engine, Mode};
use windows::Win32::{System::Com::*, UI::HiDpi::*};

fn find(
    api: &IUIAutomation,
    hwnd: HWND,
    id: UIA_PROPERTY_ID,
    name: &str,
) -> Result<IUIAutomationElement> {
    unsafe {
        let condition = api.CreatePropertyCondition(id, &VARIANT::from(name))?;
        let item = api
            .ElementFromHandle(hwnd)?
            .FindFirst(TreeScope_Descendants, &condition)?;
        ensure(
            item.CurrentIsEnabled()?.as_bool() && !item.CurrentIsOffscreen()?.as_bool(),
            "Hidden control",
        )?;
        Ok(item)
    }
}
fn bounds(item: &IUIAutomationElement) -> Result<Region> {
    let RECT {
        left,
        top,
        right,
        bottom,
    } = unsafe { item.CurrentBoundingRectangle()? };
    Ok(Region([left, top, right, bottom]))
}
fn canvas(api: &IUIAutomation, hwnd: HWND) -> Result<Region> {
    let item = find(api, hwnd, UIA_AutomationIdPropertyId, "image")?;
    ensure(
        unsafe { item.CurrentName()? }.to_string() == "Using Brush tool on Canvas",
        "Expected Paint brush",
    )?;
    let Region([l, t, r, b]) = bounds(&item)?;
    ensure(r - l >= 360 && b - t >= 360, "Canvas too small")?;
    Ok(Region([l + 16, t + 16, r - 16, b - 16]))
}
pub(super) fn choose(driver: &Bound, name: &str, stop: &Stop) -> Result<()> {
    let item = find(&driver.api, driver.hwnd, UIA_NamePropertyId, name)?;
    ensure(
        bounds(&item)? == driver.area
            && unsafe { item.CurrentControlType()? } == UIA_ListItemControlTypeId,
        "Unexpected palette item",
    )?;
    let invoke: IUIAutomationInvokePattern =
        unsafe { item.GetCurrentPatternAs(UIA_InvokePatternId)? };
    driver.check(stop)?;
    unsafe { invoke.Invoke()? };
    for _ in 0..8 {
        thread::sleep(Duration::from_millis(35));
        driver.check(stop)?;
        if ["Colour", "Color"].iter().any(|label| {
            find(
                &driver.api,
                driver.hwnd,
                UIA_NamePropertyId,
                &format!("{label} 1: {name}"),
            )
            .is_ok()
        }) {
            return Ok(());
        }
    }
    Err(Error::new(E_FAIL, "Palette verification failed"))
}
#[test]
fn verification_rejects_unrelated_changes() {
    let area = Region([0, 0, 50, 50]);
    let before = vec![255; 50 * 50 * 4];
    let mut after = before.clone();
    let path = [[3, 20], [45, 20]];
    assert!(!changed(&before, &after, area, &path));
    after[..50 * 4].fill(0);
    assert!(!changed(&before, &after, area, &path));
    after[20 * 50 * 4..21 * 50 * 4].fill(0);
    assert!(changed(&before, &after, area, &path));
}
fn scene() -> Vec<(&'static str, Vec<Point>)> {
    let mut lines = Vec::new();
    let sun = |i: i32, r: f64| {
        let a = i as f64 * std::f64::consts::TAU / 48.;
        [422 + (a.cos() * r) as i32, 95 + (a.sin() * r) as i32]
    };
    lines.push(("Orange", (0..=48).map(|i| sun(i, 42.)).collect()));
    for i in (0..48).step_by(4) {
        lines.push(("Orange", vec![sun(i, 56.), sun(i, 72.)]));
    }
    lines.extend([
        (
            "Indigo",
            vec![[20, 302], [147, 155], [201, 218], [277, 104], [448, 303]],
        ),
        ("Indigo", vec![[345, 184], [382, 170], [497, 302]]),
        (
            "Indigo",
            vec![[225, 182], [254, 169], [272, 190], [288, 161], [325, 161]],
        ),
        (
            "Indigo",
            vec![[108, 201], [137, 191], [150, 205], [165, 183]],
        ),
        (
            "Indigo",
            vec![[96, 95], [109, 90], [121, 101], [134, 89], [147, 91]],
        ),
        ("Indigo", vec![[168, 65], [181, 72], [193, 61], [202, 63]]),
        ("Turquoise", vec![[25, 304], [494, 304]]),
        (
            "Turquoise",
            vec![
                [179, 331],
                [263, 331],
                [234, 351],
                [305, 351],
                [254, 379],
                [342, 379],
            ],
        ),
        ("Turquoise", vec![[354, 324], [437, 324]]),
        ("Turquoise", vec![[145, 391], [215, 391]]),
        ("Turquoise", vec![[267, 414], [345, 414]]),
        (
            "Green",
            vec![[18, 349], [84, 364], [121, 398], [203, 425], [261, 465]],
        ),
        (
            "Green",
            vec![[499, 357], [426, 371], [363, 421], [309, 439], [261, 465]],
        ),
    ]);
    for (x, y, h) in [
        (62, 357, 150),
        (116, 391, 110),
        (451, 364, 134),
        (407, 385, 85),
        (488, 357, 79),
    ] {
        lines.push((
            "Green",
            vec![
                [x, y],
                [x, y - h],
                [x - h / 5, y - h * 2 / 3],
                [x - h / 11, y - h * 2 / 3],
                [x - h / 4, y - h * 2 / 5],
                [x - h / 9, y - h * 2 / 5],
                [x - h / 3, y - h / 8],
                [x + h / 3, y - h / 8],
                [x + h / 9, y - h * 2 / 5],
                [x + h / 4, y - h * 2 / 5],
                [x + h / 11, y - h * 2 / 3],
                [x + h / 5, y - h * 2 / 3],
                [x, y - h],
            ],
        ));
    }
    lines
}
fn changed(before: &[u8], after: &[u8], area: Region, path: &[Point]) -> bool {
    let [l, t, r, b] = area.0;
    let mut hits = 0;
    let mut total = 0;
    for [x, y] in samples(path) {
        total += 1;
        if ((y - 4).max(t)..=(y + 4).min(b - 1)).any(|j| {
            ((x - 4).max(l)..=(x + 4).min(r - 1)).any(|i| {
                let k = (((j - t) * (r - l) + i - l) * 4) as usize;
                (k..k + 3).any(|n| before[n].abs_diff(after[n]) > 36)
            })
        }) {
            hits += 1;
        }
    }
    total > 0 && hits * 4 >= total * 3
}
pub fn landscape() -> Result<()> {
    worker(|| unsafe {
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        ensure(!previous.is_invalid(), "DPI awareness unavailable")?;
        let result = draw();
        SetThreadDpiAwarenessContext(previous);
        result
    })
}
/// Non-activating status strip outside the drawing area. No backing frame or timer.
struct Guide(HWND);
impl Guide {
    fn show(target: HWND, area: Region) -> Result<Self> {
        unsafe {
            let scale = GetDpiForWindow(target) as i32;
            let [left, top, _, _] = area.0;
            let height = 26 * scale / 96;
            let guide = Self(CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                w!("STATIC"),
                w!("  Glide   |   Drawing in Paint   |   Move or press a key to stop"),
                WS_POPUP,
                left,
                top - height - 16,
                430 * scale / 96,
                height,
                None,
                None,
                None,
                None,
            )?);
            SetLayeredWindowAttributes(guide.0, COLORREF(0), 220, LWA_ALPHA)?;
            SetWindowDisplayAffinity(guide.0, WDA_EXCLUDEFROMCAPTURE)?;
            let _ = ShowWindow(guide.0, SW_SHOWNOACTIVATE);
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(guide.0);
            ensure(
                GetForegroundWindow() == target
                    && WindowFromPoint(POINT {
                        x: left + 10,
                        y: top - height,
                    }) != guide.0,
                "Overlay captured focus or input",
            )?;
            Ok(guide)
        }
    }
}
impl Drop for Guide {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
fn draw() -> Result<()> {
    desktop()?;
    let hwnd = unsafe { GetForegroundWindow() };
    let info = crate::read_window(hwnd.0).ok_or(E_FAIL)?;
    ensure(
        info.title == "Untitled - Paint",
        "Focus a fresh Untitled - Paint window",
    )?;
    let pid = info.process_id;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let mut path = [0u16; 1024];
        let mut len = 1024;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        CloseHandle(process)?;
        result?;
        let path = String::from_utf16_lossy(&path[..len as usize]).to_lowercase();
        ensure(
            path.starts_with(r"c:\program files\windowsapps\microsoft.paint_")
                && path.ends_with(r"\paintapp\mspaint.exe"),
            "Not packaged Paint",
        )?;
    }
    let watch = Watch::start()?;
    ensure(
        !(1..=255).any(|k| unsafe { GetAsyncKeyState(k) } < 0),
        "Release held keys and buttons",
    )?;
    let api: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
    let area = canvas(&api, hwnd)?;
    let [l, t, r, b] = area.0;
    let mut driver = Bound {
        hwnd,
        pid,
        bounds: info.bounds,
        area,
        watch,
        api,
        approved: Gesture::Stroke(vec![]),
    };
    let stop = driver.watch.stop.clone();
    driver.check(&stop)?;
    let mut frame = capture(area.0)?.2;
    println!("Paint PID {pid}, canvas {:?}, DPI {}", area, unsafe {
        GetDpiForWindow(hwnd)
    });
    ensure(
        frame
            .chunks_exact(4)
            .all(|p| p[..3].iter().all(|v| *v >= 250)),
        "Canvas not blank or obscured",
    )?;
    let _guide = Guide::show(hwnd, area)?;
    let engine = Engine::default();
    let token = engine.begin(Mode::Agent);
    let apply = |d: &mut Bound, scope: Region, gesture: Gesture| -> Result<()> {
        d.area = scope;
        d.approved = gesture.clone();
        engine
            .dispatch(
                token,
                &Action::Input(Request {
                    pid,
                    area: scope,
                    gesture,
                }),
                d,
            )
            .map_err(|e| Error::new(E_ABORT, format!("{e:?}")))?;
        Ok(())
    };
    let mut current = "";
    for (index, (color, points)) in scene().into_iter().enumerate() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, _guide.0, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        driver.check(&stop)?;
        if color != current {
            let swatch = bounds(&find(&driver.api, hwnd, UIA_NamePropertyId, color)?)?;
            apply(&mut driver, swatch, Gesture::Palette(color.into()))?;
            current = color;
        }
        ensure(canvas(&driver.api, hwnd)? == area, "Canvas moved")?;
        let size = (r - l).min(b - t);
        let path: Vec<_> = points
            .iter()
            .map(|[x, y]| {
                [
                    l + (r - l - size) / 2 + x * size / 520,
                    t + (b - t - size) / 2 + y * size / 500,
                ]
            })
            .collect();
        apply(&mut driver, area, Gesture::Stroke(path.clone()))?;
        let mut verified = false;
        for _ in 0..5 {
            thread::sleep(Duration::from_millis(45));
            driver.check(&stop)?;
            let next = capture(area.0)?.2;
            driver.check(&stop)?;
            if changed(&frame, &next, area, &path) {
                frame = next;
                verified = true;
                break;
            }
        }
        ensure(verified, "Missing stroke, stopping")?;
        println!("Verified {} {color}", index + 1);
    }
    engine.stop();
    println!("Stopped after verified landscape");
    Ok(())
}
