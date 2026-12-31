//! Resolve the focused control or nearest scrollable ancestor at execution time.
use super::*;
use glide_core::{Engine, Mode};
use windows::Win32::System::Com::*;

fn resolve(api: &IUIAutomation, pid: u32) -> Result<(Region, IUIAutomationScrollPattern)> {
    unsafe {
        let mut e = api.GetFocusedElement()?;
        let walker = api.ControlViewWalker()?;
        for _ in 0..12 {
            ensure(
                e.CurrentProcessId()? as u32 == pid
                    && !e.CurrentIsPassword()?.as_bool()
                    && !e.CurrentIsOffscreen()?.as_bool(),
                "Unverified scroll target",
            )?;
            if let Ok(pattern) =
                e.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId)
            {
                if pattern.CurrentVerticallyScrollable()?.as_bool() {
                    let RECT {
                        left,
                        top,
                        right,
                        bottom,
                    } = e.CurrentBoundingRectangle()?;
                    return Ok((Region([left, top, right, bottom]), pattern));
                }
            }
            e = walker.GetParentElement(&e)?;
        }
    }
    Err(Error::new(E_FAIL, "No vertical scroll pattern"))
}

pub(super) fn apply(d: &Bound, down: bool, stop: &Stop) -> Result<()> {
    let (area, pattern) = resolve(&d.api, d.pid)?;
    ensure(area == d.area, "Scroll target moved")?;
    let before = unsafe { pattern.CurrentVerticalScrollPercent()? };
    ensure(
        (0.0..=100.0).contains(&before),
        "No measurable scroll position",
    )?;
    d.check(stop)?;
    unsafe {
        pattern.Scroll(
            ScrollAmount_NoAmount,
            if down {
                ScrollAmount_LargeIncrement
            } else {
                ScrollAmount_LargeDecrement
            },
        )?
    };
    for _ in 0..12 {
        thread::sleep(Duration::from_millis(30));
        d.check(stop)?;
        let after = unsafe { pattern.CurrentVerticalScrollPercent()? };
        if (0.0..=100.0).contains(&after) && if down { after > before } else { after < before } {
            return Ok(());
        }
    }
    Err(Error::new(
        E_FAIL,
        "Scroll did not move in the requested direction",
    ))
}

pub fn scroll_page(down: bool, stop: Stop) -> Result<()> {
    crate::perception::worker(|| unsafe {
        let hwnd = GetForegroundWindow();
        let info = crate::read_window(hwnd.0).ok_or(E_FAIL)?;
        let watch = Watch::start(stop)?;
        let pid = info.process_id;
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let (area, _) = resolve(&api, pid)?;
        let gesture = Gesture::Page(down);
        let mut driver = Bound {
            hwnd,
            pid,
            bounds: info.bounds,
            area,
            watch,
            api,
            approved: gesture.clone(),
        };
        let engine = Engine::default();
        let token = engine.begin(Mode::Agent);
        engine
            .dispatch(
                token,
                &Action::Input(Request { pid, area, gesture }),
                &mut driver,
            )
            .map_err(|e| Error::new(E_ABORT, format!("{e:?}")))?;
        engine.stop();
        Ok(())
    })
}
