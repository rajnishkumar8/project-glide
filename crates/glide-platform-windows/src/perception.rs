use windows::{
    core::Result,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::{
        Graphics::Gdi::*,
        System::Com::*,
        UI::{Accessibility::*, Input::KeyboardAndMouse::*},
    },
};

pub fn escape_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 }
}

// Scope COM and its objects to a single worker thread.
pub(crate) fn worker<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let value = f();
    unsafe { CoUninitialize() };
    value
}

pub fn focused_control() -> Result<String> {
    worker(|| unsafe {
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let element = api.GetFocusedElement()?;
        if element.CurrentIsPassword()?.as_bool() {
            return Ok("Protected field".into());
        }
        Ok(format!(
            "{} · {}",
            element.CurrentLocalizedControlType()?,
            element.CurrentName()?
        ))
    })
}

fn dimensions(w: i32, h: i32) -> Option<usize> {
    if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
        return None;
    }
    Some(w as usize * h as usize * 4)
}

// Copy a bounded screen region into a top-down BGRA buffer. Release GDI objects
// before starting recognition, including on partial allocation failures.
pub(crate) fn capture([x, y, right, bottom]: [i32; 4]) -> Result<(i32, i32, Vec<u8>)> {
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }
        let (w, h) = (right.saturating_sub(x), bottom.saturating_sub(y));
        let result = (|| {
            let size = dimensions(w, h).ok_or_else(|| {
                windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG)
            })?;
            let dc = CreateCompatibleDC(screen);
            if dc.is_invalid() {
                return Err(windows::core::Error::from_win32());
            }
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            if bitmap.is_invalid() {
                let _ = DeleteDC(dc);
                return Err(windows::core::Error::from_win32());
            }
            let old = SelectObject(dc, bitmap);
            let copied = BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY);
            SelectObject(dc, old);
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            };
            let mut bytes = vec![0u8; size];
            let rows = GetDIBits(
                dc,
                bitmap,
                0,
                h as u32,
                Some(bytes.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(dc);
            copied?;
            if rows != h {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            Ok((w, h, bytes))
        })();
        ReleaseDC(None, screen);
        result
    }
}

pub fn read_screen() -> Result<String> {
    worker(|| {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        super::native::desktop()?;
        let hwnd = unsafe { super::GetForegroundWindow() };
        let info = super::read_window(hwnd).ok_or(windows::Win32::Foundation::E_FAIL)?;
        let api: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)? };
        let focused = unsafe { api.GetFocusedElement()? };
        if unsafe {
            focused.CurrentIsPassword()?.as_bool()
                || focused.CurrentProcessId()? as u32 != info.process_id
        } {
            return Err(windows::Win32::Foundation::E_ACCESSDENIED.into());
        }
        let (w, h, data) = capture(info.bounds)?;
        if unsafe { super::GetForegroundWindow() } != hwnd || super::read_window(hwnd) != Some(info)
        {
            return Err(windows::Win32::Foundation::E_ABORT.into());
        }
        let writer = DataWriter::new()?;
        writer.WriteBytes(&data)?;
        drop(data);
        let image = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            w,
            h,
            BitmapAlphaMode::Ignore,
        )?;
        Ok(engine.RecognizeAsync(&image)?.get()?.Text()?.to_string())
    })
}

#[test]
fn bounded_frame() {
    assert_eq!(dimensions(1920, 1080), Some(8294400));
    assert_eq!(dimensions(-1, 1), None);
    assert_eq!(dimensions(4097, 2160), None);
}
