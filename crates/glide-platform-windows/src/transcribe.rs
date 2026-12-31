//! Dynamic loader for handy-computer/transcribe.cpp v0.6.0 (transcribe.dll + ggml-*.dll).
//! Reuses existing .gguf speech models installed by Handy (%APPDATA%\com.pais.handy\models)
//! or placed in Project Glide's own models folder (%APPDATA%\ProjectGlide\models).

use glide_core::input::Stop;
use glide_core::voice::{pcm16_to_f32, scan_gguf_dir, SpeechModelInfo};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr,
};

const TRANSCRIBE_OK: i32 = 0;
const LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR: u32 = 0x0000_0100;
const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x0000_1000;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

type AbortCb = extern "C" fn(*mut c_void) -> bool;
type FnInitBackends = unsafe extern "C" fn(*const c_char) -> i32;
type FnOpen =
    unsafe extern "C" fn(*const c_char, *const c_void, *const c_void, *mut *mut c_void) -> i32;
type FnSessionFree = unsafe extern "C" fn(*mut c_void);
type FnRun = unsafe extern "C" fn(*mut c_void, *const f32, i32, *const c_void) -> i32;
type FnFullText = unsafe extern "C" fn(*const c_void) -> *const c_char;
type FnStatusString = unsafe extern "C" fn(i32) -> *const c_char;
type FnGetModel = unsafe extern "C" fn(*const c_void) -> *const c_void;
type FnModelBackend = unsafe extern "C" fn(*const c_void) -> *const c_char;
type FnSetAbort = unsafe extern "C" fn(*mut c_void, Option<AbortCb>, *mut c_void);

extern "C" fn abort_from_stop(user_data: *mut c_void) -> bool {
    if user_data.is_null() {
        return false;
    }
    unsafe { (&*(user_data as *const Stop)).cancelled() }
}

/// Discovers `.gguf` speech models from Handy, the shared Hugging Face cache
/// (used by Handy v0.10.3+), and Glide's own model folders.
pub fn discover_models() -> Vec<SpeechModelInfo> {
    let mut all = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let base = PathBuf::from(appdata);
        all.extend(scan_gguf_dir(
            &base.join("com.pais.handy").join("models"),
            "Handy",
        ));
    }
    if let Some(hf_home) = std::env::var_os("HF_HOME") {
        all.extend(scan_gguf_dir(
            &PathBuf::from(hf_home).join("hub"),
            "Handy / HF cache",
        ));
    } else if let Some(profile) = std::env::var_os("USERPROFILE") {
        all.extend(scan_gguf_dir(
            &PathBuf::from(profile)
                .join(".cache")
                .join("huggingface")
                .join("hub"),
            "Handy / HF cache",
        ));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        all.extend(scan_gguf_dir(
            &PathBuf::from(appdata).join("ProjectGlide").join("models"),
            "Glide",
        ));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            all.extend(scan_gguf_dir(&dir.join("models"), "Portable"));
        }
    }
    // Deduplicate by exact path string while preserving discovery priority.
    let mut seen = std::collections::HashSet::new();
    all.retain(|m| seen.insert(m.path.to_lowercase()));
    all
}

/// Returns Glide's dedicated user models directory (`%APPDATA%\ProjectGlide\models`).
pub fn glide_models_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("ProjectGlide").join("models"))
}

/// Finds the `transcribe.dll` runtime directory bundled beside `glide.exe` or in `%APPDATA%`.
pub fn find_runtime_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("transcribe"));
            candidates.push(dir.to_path_buf());
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        candidates.push(
            PathBuf::from(appdata)
                .join("ProjectGlide")
                .join("runtime")
                .join("transcribe"),
        );
    }
    candidates
        .into_iter()
        .find(|dir| dir.join("transcribe.dll").is_file())
}

pub struct TranscribeEngine {
    module: *mut c_void,
    session: *mut c_void,
    loaded_model: PathBuf,
    backend_name: String,
    fn_free: FnSessionFree,
    fn_run: FnRun,
    fn_full_text: FnFullText,
    fn_status: FnStatusString,
    fn_set_abort: Option<FnSetAbort>,
}

// The underlying transcribe_session is single-threaded; callers serialize access via Mutex or a single worker thread.
unsafe impl Send for TranscribeEngine {}

unsafe fn load_sym(module: *mut c_void, name: &[u8]) -> Result<*mut c_void, String> {
    let ptr = GetProcAddress(module, name.as_ptr());
    if ptr.is_null() {
        let label = std::str::from_utf8(&name[..name.len().saturating_sub(1)]).unwrap_or("symbol");
        return Err(format!("transcribe.dll missing required symbol {label}"));
    }
    Ok(ptr)
}

impl TranscribeEngine {
    pub fn load(model_path: &Path) -> Result<Self, String> {
        if !model_path.is_file() {
            return Err("Selected speech model file does not exist.".into());
        }
        let runtime_dir = find_runtime_dir().ok_or(
            "Local transcription runtime (transcribe.dll) not found beside glide.exe.",
        )?;
        let dll_path = runtime_dir.join("transcribe.dll");
        let wide: Vec<u16> = dll_path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let module = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        };
        if module.is_null() {
            return Err(format!(
                "Failed to load transcribe.dll from {}",
                runtime_dir.display()
            ));
        }

        let res = (|| -> Result<Self, String> {
            let fn_init: FnInitBackends =
                unsafe { std::mem::transmute(load_sym(module, b"transcribe_init_backends\0")?) };
            let fn_open: FnOpen =
                unsafe { std::mem::transmute(load_sym(module, b"transcribe_open\0")?) };
            let fn_free: FnSessionFree =
                unsafe { std::mem::transmute(load_sym(module, b"transcribe_session_free\0")?) };
            let fn_run: FnRun =
                unsafe { std::mem::transmute(load_sym(module, b"transcribe_run\0")?) };
            let fn_full_text: FnFullText =
                unsafe { std::mem::transmute(load_sym(module, b"transcribe_full_text\0")?) };
            let fn_status: FnStatusString =
                unsafe { std::mem::transmute(load_sym(module, b"transcribe_status_string\0")?) };
            let fn_get_model: Option<FnGetModel> = {
                let p = unsafe { GetProcAddress(module, b"transcribe_get_model\0".as_ptr()) };
                (!p.is_null()).then(|| unsafe { std::mem::transmute(p) })
            };
            let fn_backend: Option<FnModelBackend> = {
                let p = unsafe { GetProcAddress(module, b"transcribe_model_backend\0".as_ptr()) };
                (!p.is_null()).then(|| unsafe { std::mem::transmute(p) })
            };
            let fn_set_abort: Option<FnSetAbort> = {
                let p =
                    unsafe { GetProcAddress(module, b"transcribe_set_abort_callback\0".as_ptr()) };
                (!p.is_null()).then(|| unsafe { std::mem::transmute(p) })
            };

            let dir_c = CString::new(runtime_dir.to_string_lossy().as_bytes())
                .map_err(|_| "Invalid runtime directory path")?;
            let init_rc = unsafe { fn_init(dir_c.as_ptr()) };
            if init_rc != TRANSCRIBE_OK {
                return Err(format!(
                    "Failed to initialize speech backends: {}",
                    status_text(fn_status, init_rc)
                ));
            }

            let model_c = CString::new(model_path.to_string_lossy().as_bytes())
                .map_err(|_| "Invalid speech model path")?;
            let mut session: *mut c_void = ptr::null_mut();
            let open_rc =
                unsafe { fn_open(model_c.as_ptr(), ptr::null(), ptr::null(), &mut session) };
            if open_rc != TRANSCRIBE_OK || session.is_null() {
                return Err(format!(
                    "Failed to load speech model: {}",
                    status_text(fn_status, open_rc)
                ));
            }

            let backend_name = match (fn_get_model, fn_backend) {
                (Some(get_m), Some(get_b)) => unsafe {
                    let m = get_m(session);
                    if m.is_null() {
                        "CPU".to_owned()
                    } else {
                        let ptr = get_b(m);
                        if ptr.is_null() {
                            "CPU".to_owned()
                        } else {
                            CStr::from_ptr(ptr).to_string_lossy().into_owned()
                        }
                    }
                },
                _ => "CPU".to_owned(),
            };

            Ok(Self {
                module,
                session,
                loaded_model: model_path.to_path_buf(),
                backend_name,
                fn_free,
                fn_run,
                fn_full_text,
                fn_status,
                fn_set_abort,
            })
        })();

        if res.is_err() {
            unsafe { FreeLibrary(module) };
        }
        res
    }

    pub fn loaded_model(&self) -> &Path {
        &self.loaded_model
    }

    pub fn backend_name(&self) -> &str {
        &self.backend_name
    }

    /// Transcribes mono 16 kHz PCM16 audio samples offline using the loaded GGUF model.
    pub fn transcribe_pcm16(&mut self, samples: &[i16], stop: &Stop) -> Result<String, String> {
        if samples.is_empty() {
            return Ok(String::new());
        }
        if stop.cancelled() {
            return Err("Stopped".into());
        }
        let pcm = pcm16_to_f32(samples);
        if let Some(set_abort) = self.fn_set_abort {
            unsafe {
                set_abort(
                    self.session,
                    Some(abort_from_stop),
                    (stop as *const Stop) as *mut c_void,
                );
            }
        }
        let rc = unsafe { (self.fn_run)(self.session, pcm.as_ptr(), pcm.len() as i32, ptr::null()) };
        if let Some(set_abort) = self.fn_set_abort {
            unsafe { set_abort(self.session, None, ptr::null_mut()) };
        }
        if rc != TRANSCRIBE_OK {
            return Err(format!(
                "Transcription failed: {}",
                status_text(self.fn_status, rc)
            ));
        }
        let text_ptr = unsafe { (self.fn_full_text)(self.session) };
        if text_ptr.is_null() {
            return Ok(String::new());
        }
        let text = unsafe { CStr::from_ptr(text_ptr) }
            .to_string_lossy()
            .trim()
            .to_owned();
        Ok(text)
    }
}

fn status_text(fn_status: FnStatusString, code: i32) -> String {
    unsafe {
        let ptr = fn_status(code);
        if ptr.is_null() {
            format!("code {code}")
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

impl Drop for TranscribeEngine {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                (self.fn_free)(self.session);
            }
            if !self.module.is_null() {
                FreeLibrary(self.module);
            }
        }
    }
}
