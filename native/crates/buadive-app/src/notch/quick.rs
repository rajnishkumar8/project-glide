//! Project Glide native OpenSky-inspired floating Settings & First-Run Onboarding panels.
//! Rendered purely via `tiny-skia` + `Inter` directly attached to the floating pill —
//! zero bulky IDE sidebar window, zero "Open full settings" bounce, zero jargon.
use super::*;
use buadive_core::{ProviderKind, SpeechModel, SteerEvent};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

pub(super) const PAGE_CLOSED: usize = 0;
pub(super) const PAGE_ROOT: usize = 1;
pub(super) const PAGE_YOUR_AI: usize = 2;
pub(super) const PAGE_SWITCH_AI: usize = 3;
pub(super) const PAGE_VOICE: usize = 4;
pub(super) const PAGE_MORE_MODELS: usize = 5;
pub(super) const PAGE_ASK_BEFORE: usize = 6;
pub(super) const PAGE_ACCESS: usize = 7;
pub(super) const PAGE_SHORTCUT: usize = 8;
pub(super) const PAGE_WORKFLOWS: usize = 9;
pub(super) const PAGE_MORE: usize = 10;
pub(super) const PAGE_COMMANDS: usize = 11;
pub(super) const PAGE_INSTRUCTIONS: usize = 12;
pub(super) const PAGE_WELCOME_1: usize = 20;
pub(super) const PAGE_WELCOME_2: usize = 21;
pub(super) const PAGE_WELCOME_3: usize = 22;

const PANEL_TOP: f32 = 52.0;
const HEADER_H: f32 = 42.0;
const ROW_H: f32 = 44.0;
const PAD_X: f32 = 14.0;
const PANEL_W: f32 = IDLE_W as f32;

const ROOT_ITEMS: [(&str, &str, usize); 7] = [
    ("Your AI", "Provider, model & Gemini Live", PAGE_YOUR_AI),
    ("Voice and language", "Handy reuse, Whisper & mic", PAGE_VOICE),
    ("Ask before", "When Glide checks with you", PAGE_ASK_BEFORE),
    ("Access and privacy", "Mic, shield & blocked apps", PAGE_ACCESS),
    ("Shortcuts", "Global hotkey & stop key", PAGE_SHORTCUT),
    ("Workflows", "Record & replay local controls", PAGE_WORKFLOWS),
    ("More", "Commands, notes & setup", PAGE_MORE),
];

const LANG_OPTIONS: [(&str, &str); 10] = [
    ("auto", "Auto·Hinglish"),
    ("hi", "Hindi"),
    ("en", "English"),
    ("bn", "Bengali"),
    ("ta", "Tamil"),
    ("ur", "Urdu"),
    ("mr", "Marathi"),
    ("te", "Telugu"),
    ("gu", "Gujarati"),
    ("pa", "Punjabi"),
];

const SHORTCUT_PRESETS: [(&str, &str); 3] = [
    ("Alt+Shift+Space", "Alt + Shift + Space"),
    ("Ctrl+Space", "Ctrl + Space"),
    ("Alt+Space", "Alt + Space"),
];

static PAGE: AtomicUsize = AtomicUsize::new(PAGE_CLOSED);
static TYPING_MODE: AtomicU8 = AtomicU8::new(0); // 0 = off, 1 = bar prompt, 2 = instructions
static INSTALLING: AtomicBool = AtomicBool::new(false);
static INSTALL_PCT: AtomicU8 = AtomicU8::new(0);
static INPUT_TEXT: Mutex<String> = Mutex::new(String::new());
static TOAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static HOVER_IDX: AtomicUsize = AtomicUsize::new(usize::MAX);

pub(super) fn welcome_marker() -> std::path::PathBuf {
    AppConfig::config_path().with_file_name("welcome-v1")
}

/// Shows the native atmospheric onboarding card automatically on first run.
pub(super) fn init_first_run() {
    if !welcome_marker().is_file() {
        PAGE.store(PAGE_WELCOME_1, Ordering::Release);
    }
}

pub(super) fn is_open() -> bool {
    PAGE.load(Ordering::Acquire) != PAGE_CLOSED
}

pub(super) fn is_typing() -> bool {
    TYPING_MODE.load(Ordering::Acquire) != 0
}

pub(super) fn typing_text() -> String {
    INPUT_TEXT.lock().clone()
}

pub(super) fn open_settings() {
    stop_typing();
    PAGE.store(PAGE_ROOT, Ordering::Release);
}

pub(super) fn close() {
    stop_typing();
    PAGE.store(PAGE_CLOSED, Ordering::Release);
}

pub(super) fn stop_typing() {
    TYPING_MODE.store(0, Ordering::Release);
}

fn toast(msg: impl Into<String>) {
    *TOAST.lock() = Some((msg.into(), Instant::now()));
}

fn current_toast() -> Option<String> {
    let g = TOAST.lock();
    g.as_ref()
        .filter(|(_, at)| at.elapsed() < Duration::from_secs(4))
        .map(|(s, _)| s.clone())
}

fn finish_welcome() {
    let marker = welcome_marker();
    if let Some(parent) = marker.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&marker, b"1");
    PAGE.store(PAGE_CLOSED, Ordering::Release);
    toast("Ready! Click 'Ask Glide…' or tap the mic.");
}

fn parent_page(page: usize) -> usize {
    match page {
        PAGE_SWITCH_AI => PAGE_YOUR_AI,
        PAGE_MORE_MODELS => PAGE_VOICE,
        PAGE_COMMANDS | PAGE_INSTRUCTIONS => PAGE_MORE,
        PAGE_WELCOME_2 => PAGE_WELCOME_1,
        PAGE_WELCOME_3 => PAGE_WELCOME_2,
        PAGE_ROOT | PAGE_WELCOME_1 | PAGE_CLOSED => PAGE_CLOSED,
        _ => PAGE_ROOT,
    }
}

/// Handles printable characters while typing inside the floating bar or Instructions field.
/// Returns `true` if state changed and a repaint is needed.
pub(super) fn handle_char(ch: char) -> bool {
    let mode = TYPING_MODE.load(Ordering::Acquire);
    if mode == 0 || ch.is_control() {
        return false;
    }
    let mut buf = INPUT_TEXT.lock();
    let max_len = if mode == 2 { 320 } else { 240 };
    if buf.chars().count() < max_len {
        buf.push(ch);
        return true;
    }
    false
}

/// Handles Backspace / Enter / Escape while inline typing is active.
/// Returns `(handled, release_focus)`.
pub(super) fn handle_key(vk: u32, st: &NotchWindowState) -> (bool, bool) {
    let mode = TYPING_MODE.load(Ordering::Acquire);
    if mode == 0 {
        return (false, false);
    }
    match vk {
        0x1B => {
            // Escape
            stop_typing();
            INPUT_TEXT.lock().clear();
            (true, true)
        }
        0x08 => {
            // Backspace
            INPUT_TEXT.lock().pop();
            (true, false)
        }
        0x0D => {
            // Enter
            let value = std::mem::take(&mut *INPUT_TEXT.lock());
            let trimmed = value.trim().to_string();
            stop_typing();
            if mode == 2 {
                let mut cfg = st.shared.config.write();
                cfg.custom_instructions = trimmed;
                let _ = cfg.save();
                toast("Instructions saved");
                return (true, true);
            }
            if !trimmed.is_empty() {
                let words = trimmed.split_whitespace().count().max(1);
                if let Some(cmds) = buadive_core::app_command::parse(&trimmed) {
                    st.shared.hub.send_app_commands(&cmds);
                } else {
                    st.shared.hub.send(SteerEvent::text_final(trimmed, words));
                }
                close();
            }
            (true, true)
        }
        _ => (false, false),
    }
}

pub(super) fn update_hover(_x: f32, y: f32) -> bool {
    let prev = HOVER_IDX.load(Ordering::Acquire);
    let page = PAGE.load(Ordering::Acquire);
    let next = if page == PAGE_ROOT && y >= PANEL_TOP + HEADER_H {
        let idx = ((y - PANEL_TOP - HEADER_H) / ROW_H) as usize;
        if idx < ROOT_ITEMS.len() { idx } else { usize::MAX }
    } else {
        usize::MAX
    };
    if next != prev {
        HOVER_IDX.store(next, Ordering::Release);
        return true;
    }
    false
}

/// Returns `(handled, wants_keyboard_focus)`.
pub(super) fn click(x: f32, y: f32, st: &NotchWindowState) -> (bool, bool) {
    let page = PAGE.load(Ordering::Acquire);
    // Clicks on the top pill bar (y < PANEL_TOP)
    if y < PANEL_TOP {
        // Sliders / Settings button zone
        if (PANEL_W - 82.0..PANEL_W - 44.0).contains(&x) {
            stop_typing();
            PAGE.store(if page == PAGE_CLOSED { PAGE_ROOT } else { PAGE_CLOSED }, Ordering::Release);
            return (true, false);
        }
        // Inline "Ask Glide…" text area zone
        if x >= 38.0 && x < PANEL_W - 82.0 {
            PAGE.store(PAGE_CLOSED, Ordering::Release);
            INPUT_TEXT.lock().clear();
            TYPING_MODE.store(1, Ordering::Release);
            return (true, true);
        }
        // Mic button falls through to toggle_mic in notch.rs
        stop_typing();
        if page != PAGE_CLOSED && page < PAGE_WELCOME_1 {
            close();
        }
        return (false, false);
    }

    if page == PAGE_CLOSED {
        return (false, false);
    }

    // Header back / close controls (shared across all non-welcome pages)
    if page < PAGE_WELCOME_1 && y < PANEL_TOP + HEADER_H {
        if x >= PANEL_W - 44.0 {
            close();
        } else if x < 96.0 && page > PAGE_ROOT {
            stop_typing();
            PAGE.store(parent_page(page), Ordering::Release);
        }
        return (true, false);
    }

    let ry = y - (PANEL_TOP + HEADER_H);
    match page {
        PAGE_ROOT => {
            let idx = (ry / ROW_H) as usize;
            if idx < ROOT_ITEMS.len() {
                PAGE.store(ROOT_ITEMS[idx].2, Ordering::Release);
            }
            (true, false)
        }
        PAGE_YOUR_AI => click_your_ai(x, ry, st),
        PAGE_SWITCH_AI => click_switch_ai(ry, st),
        PAGE_VOICE => click_voice(x, ry, st),
        PAGE_MORE_MODELS => click_more_models(ry, st),
        PAGE_ASK_BEFORE => click_ask_before(ry, st),
        PAGE_ACCESS => (true, false),
        PAGE_SHORTCUT => click_shortcut(ry, st),
        PAGE_WORKFLOWS => click_workflows(x, ry, st),
        PAGE_MORE => click_more(ry, st),
        PAGE_COMMANDS => (true, false),
        PAGE_INSTRUCTIONS => {
            if ry >= 12.0 && ry <= 104.0 {
                let current = st.shared.config.read().custom_instructions.clone();
                *INPUT_TEXT.lock() = current;
                TYPING_MODE.store(2, Ordering::Release);
                return (true, true);
            }
            if ry > 104.0 {
                let text = std::mem::take(&mut *INPUT_TEXT.lock());
                stop_typing();
                let mut cfg = st.shared.config.write();
                cfg.custom_instructions = text.trim().to_string();
                let _ = cfg.save();
                toast("Instructions saved");
                PAGE.store(PAGE_MORE, Ordering::Release);
            }
            (true, false)
        }
        PAGE_WELCOME_1 => {
            // Primary "Get started" CTA at bottom of welcome card
            if y >= PANEL_TOP + 220.0 {
                PAGE.store(PAGE_WELCOME_2, Ordering::Release);
            } else if y < PANEL_TOP + 34.0 && x >= PANEL_W - 40.0 {
                finish_welcome();
            }
            (true, false)
        }
        PAGE_WELCOME_2 => {
            if y < PANEL_TOP + 34.0 && x >= PANEL_W - 40.0 {
                finish_welcome();
                return (true, false);
            }
            let by = y - (PANEL_TOP + 62.0);
            if by >= 0.0 && by < 160.0 {
                let idx = (by / 40.0) as usize;
                let chosen = match idx {
                    0 => Some(ProviderKind::OpenCode),
                    1 => Some(ProviderKind::Codex),
                    2 => Some(ProviderKind::GeminiByok),
                    3 => Some(ProviderKind::OpenAiByok),
                    _ => None,
                };
                if let Some(kind) = chosen {
                    set_provider(st, kind);
                    PAGE.store(PAGE_WELCOME_3, Ordering::Release);
                }
            } else if y >= PANEL_TOP + 230.0 {
                PAGE.store(PAGE_WELCOME_3, Ordering::Release);
            }
            (true, false)
        }
        PAGE_WELCOME_3 => {
            if y < PANEL_TOP + 34.0 && x >= PANEL_W - 40.0 {
                finish_welcome();
                return (true, false);
            }
            if y >= PANEL_TOP + 224.0 {
                finish_welcome();
                return (true, false);
            }
            let by = y - (PANEL_TOP + 64.0);
            if by >= 0.0 && by < 152.0 {
                let idx = (by / 38.0) as usize;
                let model = match idx {
                    0 => Some(SpeechModel::ParakeetTdt),
                    1 => Some(SpeechModel::WhisperUrdu),
                    2 => Some(SpeechModel::WhisperLargeV3Turbo),
                    3 => Some(SpeechModel::WhisperMedium),
                    _ => None,
                };
                if let Some(m) = model {
                    select_or_install_model(st, m);
                }
            }
            (true, false)
        }
        _ => (true, false),
    }
}

fn set_provider(st: &NotchWindowState, kind: ProviderKind) {
    let mut cfg = st.shared.config.write();
    cfg.provider = kind;
    match cfg.provider {
        ProviderKind::GeminiByok if cfg.model.is_empty() || cfg.model == "gemini-helium" => {
            cfg.model = "gemini-2.5-flash".into();
        }
        ProviderKind::OpenAiByok if cfg.model.is_empty() || cfg.model == "gemini-helium" => {
            cfg.model = "gpt-4.1-mini".into();
        }
        ProviderKind::AnthropicByok if cfg.model.is_empty() || cfg.model == "gemini-helium" => {
            cfg.model = "claude-sonnet-4-20250514".into();
        }
        _ => {}
    }
    let _ = cfg.save();
    toast(format!("Switched to {}", cfg.provider.display_name()));
}

fn click_your_ai(x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    // Row 0: Switch AI
    if (0.0..50.0).contains(&ry) {
        PAGE.store(PAGE_SWITCH_AI, Ordering::Release);
        return (true, false);
    }
    // Row 1: Paste / Save API key via Windows Credential Manager | Forget
    if (50.0..96.0).contains(&ry) {
        if x < PANEL_W * 0.62 {
            paste_and_save_key(st);
        } else {
            forget_key(st);
        }
        return (true, false);
    }
    // Row 2: Live model selector (Gemini 4 Live | Gemini 3.8 Live)
    if (96.0..140.0).contains(&ry) {
        let mut cfg = st.shared.config.write();
        cfg.live_model = if x < PANEL_W * 0.5 {
            "gemini-4-live".into()
        } else {
            "gemini-3.8-live".into()
        };
        let label = cfg.live_model.clone();
        let _ = cfg.save();
        toast(format!("Live model: {label}"));
        return (true, false);
    }
    // Row 3: Start / Stop Gemini Live (Option A: mic-only, text replies)
    if (140.0..192.0).contains(&ry) {
        if crate::gemini_live::active() {
            crate::gemini_live::stop();
            toast("Live mic stopped");
        } else {
            let (key, model, device) = {
                let cfg = st.shared.config.read();
                let api = cfg.account(&ProviderKind::GeminiByok).map_or(&cfg.byok, |a| &a.api);
                (api.gemini_api_key.clone(), cfg.live_model.clone(), cfg.voice.input_device.clone())
            };
            st.shared.voice.stop_listening();
            if let Err(e) = crate::gemini_live::start(key, model, device, st.shared.hub.clone()) {
                toast(e.to_string());
            } else {
                toast("Live mic started (text replies)");
            }
        }
        wake();
    }
    (true, false)
}

fn paste_and_save_key(st: &NotchWindowState) {
    let Ok(mut cb) = arboard::Clipboard::new() else {
        toast("Clipboard unavailable");
        return;
    };
    let Ok(raw) = cb.get_text() else {
        toast("Copy an API key first");
        return;
    };
    let secret = raw.trim().to_string();
    if secret.len() < 8 {
        toast("Clipboard doesn't look like a key");
        return;
    }
    let mut cfg = st.shared.config.write();
    if !matches!(
        cfg.provider,
        ProviderKind::GeminiByok | ProviderKind::OpenAiByok | ProviderKind::AnthropicByok
    ) {
        cfg.provider = ProviderKind::GeminiByok;
    }
    match cfg.provider {
        ProviderKind::GeminiByok => cfg.byok.gemini_api_key = secret,
        ProviderKind::OpenAiByok => cfg.byok.openai_api_key = secret,
        ProviderKind::AnthropicByok => cfg.byok.anthropic_api_key = secret,
        _ => {}
    }
    match crate::vault::save(&cfg) {
        Ok(()) => {
            let _ = cfg.save();
            toast("Key saved in Windows Vault");
        }
        Err(e) => toast(format!("Vault error: {e}")),
    }
}

fn forget_key(st: &NotchWindowState) {
    let mut cfg = st.shared.config.write();
    match crate::vault::forget(&cfg) {
        Ok(()) => {
            match cfg.provider {
                ProviderKind::GeminiByok => cfg.byok.gemini_api_key.clear(),
                ProviderKind::OpenAiByok => cfg.byok.openai_api_key.clear(),
                ProviderKind::AnthropicByok => cfg.byok.anthropic_api_key.clear(),
                _ => {}
            }
            toast("Saved key removed");
        }
        Err(e) => toast(format!("Error: {e}")),
    }
}

fn click_switch_ai(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = (ry / ROW_H) as usize;
    let kind = match idx {
        0 => Some(ProviderKind::OpenCode),
        1 => Some(ProviderKind::Codex),
        2 => Some(ProviderKind::GeminiByok),
        3 => Some(ProviderKind::OpenAiByok),
        4 => Some(ProviderKind::AnthropicByok),
        5 => Some(ProviderKind::Claude),
        _ => None,
    };
    if let Some(k) = kind {
        set_provider(st, k);
        PAGE.store(PAGE_YOUR_AI, Ordering::Release);
    }
    (true, false)
}

fn click_voice(x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    // Banner: Install engine (~35 MB) if Handy model exists & runtime is missing
    if (0.0..44.0).contains(&ry) {
        let cfg = st.shared.config.read().clone();
        if !crate::install::voice_runtime_ready(&cfg.voice) {
            if let Some(m) = SpeechModel::PRIMARY.into_iter().find(|m| m.installed_path().is_some()) {
                select_or_install_model(st, m);
            } else {
                select_or_install_model(st, SpeechModel::WhisperUrdu);
            }
        } else if let Some(path) = SpeechModel::ParakeetTdt.installed_path() {
            let mut c = st.shared.config.write();
            c.voice.stt_model_path = path;
            c.voice.enabled = true;
            let _ = c.save();
            st.shared.voice.reload(c.voice.clone());
            toast("Using Handy · Parakeet TDT v3");
        }
        return (true, false);
    }
    // Language chip grid (2 rows x 5 cols)
    if (44.0..98.0).contains(&ry) {
        let col = (((x - PAD_X) / ((PANEL_W - PAD_X * 2.0) / 5.0)).clamp(0.0, 4.0)) as usize;
        let row = if ry < 71.0 { 0 } else { 1 };
        let idx = row * 5 + col;
        if let Some((tag, title)) = LANG_OPTIONS.get(idx) {
            let mut cfg = st.shared.config.write();
            cfg.voice.whisper_language = (*tag).into();
            let _ = cfg.save();
            st.shared.voice.reload(cfg.voice.clone());
            toast(format!("Language: {title}"));
        }
        return (true, false);
    }
    // 4 primary models
    let my = ry - 104.0;
    if (0.0..176.0).contains(&my) {
        let idx = (my / 44.0) as usize;
        if let Some(&model) = SpeechModel::PRIMARY.get(idx) {
            select_or_install_model(st, model);
        }
        return (true, false);
    }
    // More language packs row
    if (176.0..214.0).contains(&my) {
        PAGE.store(PAGE_MORE_MODELS, Ordering::Release);
        return (true, false);
    }
    // Unfiltered microphone toggle (bottom row)
    if my >= 214.0 {
        let mut cfg = st.shared.config.write();
        cfg.voice.raw_microphone = !cfg.voice.raw_microphone;
        let state = if cfg.voice.raw_microphone { "bypassed" } else { "enabled" };
        let _ = cfg.save();
        st.shared.voice.reload(cfg.voice.clone());
        toast(format!("Driver echo cancel {state}"));
    }
    (true, false)
}

fn click_more_models(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = (ry / ROW_H) as usize;
    let all: Vec<SpeechModel> = SpeechModel::MORE
        .iter()
        .chain(SpeechModel::LEGACY.iter())
        .copied()
        .collect();
    if let Some(&m) = all.get(idx) {
        select_or_install_model(st, m);
    }
    (true, false)
}

fn select_or_install_model(st: &NotchWindowState, model: SpeechModel) {
    if INSTALLING.load(Ordering::Acquire) {
        toast("Download already in progress…");
        return;
    }
    let runtime_ok = crate::install::voice_runtime_ready(&st.shared.config.read().voice);
    if let Some(found) = model.installed_path() {
        if runtime_ok {
            let mut cfg = st.shared.config.write();
            cfg.voice.stt_model_path = found.clone();
            cfg.voice.enabled = true;
            let _ = cfg.save();
            st.shared.voice.reload(cfg.voice.clone());
            let src = if SpeechModel::is_reused_from_handy(&found) { " (Handy cache)" } else { "" };
            toast(format!("{} ready{src}", model.label()));
            return;
        }
        // Only download the ~35 MB speech engine — reuse Handy's model in place!
        INSTALLING.store(true, Ordering::Release);
        INSTALL_PCT.store(0, Ordering::Release);
        toast(format!("Installing engine (~{} MB) · Reuses {}", crate::install::runtime_download_mb(), model.label()));
        let cfg_arc = Arc::clone(&st.shared.config);
        let voice = st.shared.voice.clone();
        st.shared.runtime.spawn(async move {
            let res = async {
                let dir = crate::install::folder()?;
                crate::install::download_runtime_only(&dir, |p| {
                    INSTALL_PCT.store(p, Ordering::Release);
                    wake();
                }).await?;
                Ok::<_, anyhow::Error>(dir)
            }.await;
            INSTALLING.store(false, Ordering::Release);
            match res {
                Ok(dir) => {
                    let mut cfg = cfg_arc.write();
                    crate::install::configure(&mut cfg.voice, &dir, model);
                    cfg.voice.stt_model_path = found;
                    let _ = cfg.save();
                    voice.reload(cfg.voice.clone());
                    toast(format!("{} active (reused!)", model.label()));
                }
                Err(e) => toast(format!("Engine failed: {e}")),
            }
            wake();
        });
        return;
    }
    // Model not on disk: download verified model (+ engine if missing)
    INSTALLING.store(true, Ordering::Release);
    INSTALL_PCT.store(0, Ordering::Release);
    let mb = crate::install::download_mb(model, runtime_ok);
    toast(format!("Downloading {} (~{mb} MB)…", model.label()));
    let cfg_arc = Arc::clone(&st.shared.config);
    let voice = st.shared.voice.clone();
    st.shared.runtime.spawn(async move {
        let res = async {
            let dir = crate::install::folder()?;
            if runtime_ok {
                let p = crate::install::download_model(model, |pct| {
                    INSTALL_PCT.store(pct, Ordering::Release);
                    wake();
                }).await?;
                Ok::<_, anyhow::Error>((None, Some(p)))
            } else {
                crate::install::download(&dir, model, |pct| {
                    INSTALL_PCT.store(pct, Ordering::Release);
                    wake();
                }).await?;
                Ok::<_, anyhow::Error>((Some(dir), None))
            }
        }.await;
        INSTALLING.store(false, Ordering::Release);
        match res {
            Ok((Some(dir), _)) => {
                let mut cfg = cfg_arc.write();
                crate::install::configure(&mut cfg.voice, &dir, model);
                let _ = cfg.save();
                voice.reload(cfg.voice.clone());
                toast(format!("{} ready!", model.label()));
            }
            Ok((None, Some(p))) => {
                let mut cfg = cfg_arc.write();
                cfg.voice.stt_model_path = p.to_string_lossy().into_owned();
                cfg.voice.enabled = true;
                let _ = cfg.save();
                voice.reload(cfg.voice.clone());
                toast(format!("{} ready!", model.label()));
            }
            _ => toast("Download failed — check connection"),
        }
        wake();
    });
}

fn click_ask_before(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = (ry / 54.0) as usize;
    let mut cfg = st.shared.config.write();
    match idx {
        0 => {
            cfg.confirm_dialog_enabled = true;
            cfg.confirm_risky_only = true;
            toast("Asking only when it matters");
        }
        1 => {
            cfg.confirm_dialog_enabled = true;
            cfg.confirm_risky_only = false;
            toast("Asking before every step");
        }
        2 => {
            cfg.confirm_dialog_enabled = false;
            toast("Acting without asking");
        }
        _ => {}
    }
    let _ = cfg.save();
    (true, false)
}

fn click_shortcut(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = ((ry - 56.0) / 40.0) as usize;
    if let Some(&(hotkey, label)) = SHORTCUT_PRESETS.get(idx) {
        let mut cfg = st.shared.config.write();
        let prev = cfg.hotkeys.toggle_notch.clone();
        cfg.hotkeys.toggle_notch = hotkey.into();
        let _ = cfg.save();
        drop(cfg);
        match rebind(&prev, hotkey) {
            Ok(()) => toast(format!("Shortcut: {label}")),
            Err(e) => toast(format!("Shortcut busy: {e}")),
        }
    }
    (true, false)
}

fn click_workflows(x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    if ry < 44.0 {
        if crate::workflows::status().is_some() {
            st.shared.hub.request_cancel();
            toast("Stopped workflow");
            return (true, false);
        }
        let hub = st.shared.hub.clone();
        let voice = st.shared.voice.clone();
        let harness = st.shared.harness.clone();
        let config = Arc::clone(&st.shared.config);
        toast("Focus your app within 4s…");
        st.shared.runtime.spawn(async move {
            match crate::workflows::run_raw(&hub, &voice, &harness, &config, true, None).await {
                Ok(msg) => toast(msg),
                Err(e) => toast(format!("Workflow: {e}")),
            }
            wake();
        });
        return (true, false);
    }
    let items = crate::workflows::list_workflows();
    let idx = ((ry - 48.0) / 42.0) as usize;
    if let Some(wf) = items.get(idx) {
        if x >= PANEL_W - 42.0 {
            let _ = crate::workflows::delete_workflow(&wf.path);
            toast("Workflow removed");
        } else {
            let hub = st.shared.hub.clone();
            let voice = st.shared.voice.clone();
            let harness = st.shared.harness.clone();
            let config = Arc::clone(&st.shared.config);
            let path = wf.path.clone();
            toast("Focus target app within 4s…");
            st.shared.runtime.spawn(async move {
                match crate::workflows::run_raw(&hub, &voice, &harness, &config, false, Some(path)).await {
                    Ok(msg) => toast(msg),
                    Err(e) => toast(format!("Replay: {e}")),
                }
                wake();
            });
        }
    }
    (true, false)
}

fn click_more(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = (ry / ROW_H) as usize;
    match idx {
        0 => PAGE.store(PAGE_COMMANDS, Ordering::Release),
        1 => PAGE.store(PAGE_INSTRUCTIONS, Ordering::Release),
        2 => {
            let mut cfg = st.shared.config.write();
            cfg.cursor_glide_ms = if cfg.cursor_glide_ms > 220 { 160 } else { 360 };
            let slow = cfg.cursor_glide_ms > 220;
            let _ = cfg.save();
            toast(if slow { "Slower mouse enabled" } else { "Normal mouse speed" });
        }
        3 => {
            let _ = std::fs::remove_file(welcome_marker());
            PAGE.store(PAGE_WELCOME_1, Ordering::Release);
        }
        4 => {
            st.shared.quit.store(true, Ordering::SeqCst);
        }
        _ => {}
    }
    (true, false)
}

pub(super) fn attach(frame: Pixmap, scale: f32, cfg: &AppConfig) -> Pixmap {
    let page = PAGE.load(Ordering::Acquire);
    if page == PAGE_CLOSED {
        return frame;
    }
    paint(&frame, scale, cfg, page).unwrap_or(frame)
}

fn aec_label(raw_bypass: bool) -> &'static str {
    if raw_bypass {
        return "Bypassed (unfiltered mic)";
    }
    match buadive_voice::aec_status() {
        buadive_voice::AecStatus::On => "Active (Windows AEC)",
        buadive_voice::AecStatus::Off => "Off (driver reported none)",
        buadive_voice::AecStatus::Bypassed => "Bypassed (unfiltered mic)",
        buadive_voice::AecStatus::Unknown => "Unknown (starts on mic use)",
    }
}

fn panel_height(page: usize) -> f32 {
    match page {
        PAGE_ROOT => HEADER_H + ROW_H * ROOT_ITEMS.len() as f32 + 28.0,
        PAGE_YOUR_AI => HEADER_H + 224.0,
        PAGE_SWITCH_AI => HEADER_H + ROW_H * 6.0 + 14.0,
        PAGE_VOICE => HEADER_H + 362.0,
        PAGE_MORE_MODELS => HEADER_H + ROW_H * 5.0 + 14.0,
        PAGE_ASK_BEFORE => HEADER_H + 54.0 * 3.0 + 20.0,
        PAGE_ACCESS => HEADER_H + 190.0,
        PAGE_SHORTCUT => HEADER_H + 196.0,
        PAGE_WORKFLOWS => {
            let count = crate::workflows::list_workflows().len().min(4);
            HEADER_H + 58.0 + (count.max(1) as f32) * 42.0 + 16.0
        }
        PAGE_MORE => HEADER_H + ROW_H * 5.0 + 18.0,
        PAGE_COMMANDS => HEADER_H + 240.0,
        PAGE_INSTRUCTIONS => HEADER_H + 160.0,
        PAGE_WELCOME_1 | PAGE_WELCOME_2 | PAGE_WELCOME_3 => 272.0,
        _ => 0.0,
    }
}

pub(super) fn paint(frame: &Pixmap, scale: f32, cfg: &AppConfig, page: usize) -> Option<Pixmap> {
    let regular = inter(false)?;
    let bold = inter(true).unwrap_or(regular);
    let height = panel_height(page);
    if height <= 1.0 {
        return None;
    }
    let width = frame.width() as f32 / scale;
    let total_h = PANEL_TOP + height;
    let mut canvas = Pixmap::new(frame.width(), (total_h * scale).ceil() as u32)?;
    canvas.draw_pixmap(0, 0, frame.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let tr = Transform::from_scale(scale, scale);

    if page >= PAGE_WELCOME_1 {
        paint_welcome(&mut canvas, tr, scale, width, height, regular, bold, page, cfg)?;
        return Some(canvas);
    }

    // Translucent deep twilight-indigo glass card
    let mut p = Paint::default();
    let shell = rounded_rect(0.8, PANEL_TOP, width - 1.6, height - 1.0, 16.0)?;
    p.set_color(Color::from_rgba8(14, 27, 50, 246));
    p.anti_alias = true;
    canvas.fill_path(&shell, &p, FillRule::Winding, tr, None);
    p.set_color(Color::from_rgba8(120, 174, 248, 108));
    canvas.stroke_path(&shell, &p, &Stroke { width: 1.0, ..Default::default() }, tr, None);

    let draw_lbl = |c: &mut Pixmap, val: &str, x: f32, y: f32, sz: f32, strong: bool, rgb: (u8, u8, u8)| {
        let face = if strong { bold } else { regular };
        let clipped = truncate_head(val, face, sz * scale, (width - x - 12.0).max(20.0) * scale);
        draw_text(c, face, &clipped, sz * scale, (x * scale) as i32, ((PANEL_TOP + y) * scale) as i32, rgb);
    };

    // Header
    let title = match page {
        PAGE_ROOT => "Settings",
        PAGE_YOUR_AI => "‹  Your AI",
        PAGE_SWITCH_AI => "‹  Switch AI",
        PAGE_VOICE => "‹  Voice and language",
        PAGE_MORE_MODELS => "‹  More language packs",
        PAGE_ASK_BEFORE => "‹  Ask before",
        PAGE_ACCESS => "‹  Access and privacy",
        PAGE_SHORTCUT => "‹  Shortcuts",
        PAGE_WORKFLOWS => "‹  Workflows",
        PAGE_MORE => "‹  More",
        PAGE_COMMANDS => "‹  What you can say",
        PAGE_INSTRUCTIONS => "‹  Instructions",
        _ => "Settings",
    };
    draw_lbl(&mut canvas, title, PAD_X, 27.0, 14.5, true, (240, 246, 255));
    draw_lbl(&mut canvas, "×", width - 28.0, 27.0, 17.0, true, (175, 200, 232));
    // Hairline under header
    p.set_color(Color::from_rgba8(140, 185, 245, 42));
    if let Some(div) = rounded_rect(PAD_X, PANEL_TOP + HEADER_H - 1.0, width - PAD_X * 2.0, 1.0, 0.5) {
        canvas.fill_path(&div, &p, FillRule::Winding, tr, None);
    }

    let hover = HOVER_IDX.load(Ordering::Acquire);
    let body_y = HEADER_H;

    match page {
        PAGE_ROOT => {
            for (i, (label, sub, _)) in ROOT_ITEMS.iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                if hover == i {
                    p.set_color(Color::from_rgba8(62, 128, 224, 52));
                    if let Some(hl) = rounded_rect(6.0, PANEL_TOP + y + 2.0, width - 12.0, ROW_H - 4.0, 10.0) {
                        canvas.fill_path(&hl, &p, FillRule::Winding, tr, None);
                    }
                }
                draw_lbl(&mut canvas, label, PAD_X, y + 18.0, 13.0, true, (238, 245, 255));
                draw_lbl(&mut canvas, sub, PAD_X, y + 33.0, 10.6, false, (162, 190, 224));
                draw_lbl(&mut canvas, "›", width - 26.0, y + 24.0, 15.5, true, (150, 184, 228));
            }
            let foot = current_toast().unwrap_or_else(|| "Project Glide · v0.6.0-preview".into());
            draw_lbl(&mut canvas, &foot, PAD_X, height - 10.0, 9.8, false, (124, 156, 198));
        }
        PAGE_YOUR_AI => {
            let api = cfg.account(&ProviderKind::GeminiByok).map_or(&cfg.byok, |a| &a.api);
            let key_set = match cfg.provider {
                ProviderKind::GeminiByok => !api.gemini_api_key.is_empty(),
                ProviderKind::OpenAiByok => !cfg.byok.openai_api_key.is_empty(),
                ProviderKind::AnthropicByok => !cfg.byok.anthropic_api_key.is_empty(),
                _ => true,
            };
            // Switch AI row
            draw_lbl(&mut canvas, cfg.provider.display_name(), PAD_X, body_y + 19.0, 13.0, true, (238, 245, 255));
            draw_lbl(&mut canvas, if key_set { "Connected · Tap to switch" } else { "Key not saved yet" }, PAD_X, body_y + 34.0, 10.5, false, (162, 190, 224));
            draw_lbl(&mut canvas, "Switch ›", width - 68.0, body_y + 25.0, 11.5, true, (125, 190, 255));

            // Key buttons (Windows Credential Manager)
            let ky = PANEL_TOP + body_y + 52.0;
            paint_pill(&mut canvas, tr, PAD_X, ky, (width - PAD_X * 2.0) * 0.60 - 4.0, 32.0, (44, 96, 178, 230));
            draw_lbl(&mut canvas, "Paste key → Vault", PAD_X + 12.0, body_y + 72.0, 11.2, true, (240, 247, 255));
            let fx = PAD_X + (width - PAD_X * 2.0) * 0.60 + 4.0;
            paint_pill(&mut canvas, tr, fx, ky, (width - PAD_X * 2.0) * 0.40 - 4.0, 32.0, (34, 52, 82, 235));
            draw_lbl(&mut canvas, "Forget key", fx + 12.0, body_y + 72.0, 11.0, false, (210, 222, 242));

            // Live model pills
            let is_g4 = cfg.live_model != "gemini-3.8-live";
            let ly = PANEL_TOP + body_y + 100.0;
            let hw = (width - PAD_X * 2.0 - 8.0) * 0.5;
            paint_pill(&mut canvas, tr, PAD_X, ly, hw, 32.0, if is_g4 { (53, 134, 246, 255) } else { (29, 46, 74, 235) });
            draw_lbl(&mut canvas, "Gemini 4 Live", PAD_X + 14.0, body_y + 120.0, 11.0, is_g4, (242, 248, 255));
            paint_pill(&mut canvas, tr, PAD_X + hw + 8.0, ly, hw, 32.0, if !is_g4 { (53, 134, 246, 255) } else { (29, 46, 74, 235) });
            draw_lbl(&mut canvas, "Gemini 3.8 Live", PAD_X + hw + 18.0, body_y + 120.0, 11.0, !is_g4, (242, 248, 255));

            // Live start/stop button
            let live_on = crate::gemini_live::active();
            let by = PANEL_TOP + body_y + 144.0;
            paint_pill(&mut canvas, tr, PAD_X, by, width - PAD_X * 2.0, 36.0, if live_on { (194, 56, 68, 255) } else { (34, 112, 214, 255) });
            draw_lbl(&mut canvas, if live_on { "Stop Live mic" } else { "Start Live mic (text replies)" }, PAD_X + 16.0, body_y + 166.0, 12.0, true, (255, 255, 255));
            let note = if live_on {
                let st = crate::gemini_live::status_note();
                if st.is_empty() { "Mic → Google · No screen sharing".into() } else { st }
            } else {
                current_toast().unwrap_or_else(|| "Voice goes to Google · No screen sharing".into())
            };
            draw_lbl(&mut canvas, &note, PAD_X, body_y + 200.0, 10.0, false, (162, 190, 224));
        }
        PAGE_SWITCH_AI => {
            let options = [
                (ProviderKind::OpenCode, "OpenCode", "Uses your CLI login (free & pro)"),
                (ProviderKind::Codex, "ChatGPT (Codex)", "Uses your ChatGPT plan"),
                (ProviderKind::GeminiByok, "Google Gemini API", "Key stored in Windows Vault"),
                (ProviderKind::OpenAiByok, "OpenAI API", "Key stored in Windows Vault"),
                (ProviderKind::AnthropicByok, "Anthropic API", "Key stored in Windows Vault"),
                (ProviderKind::Claude, "Claude Code", "Uses your Claude CLI login"),
            ];
            for (i, (kind, name, note)) in options.iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                let active = cfg.provider == *kind;
                if active {
                    paint_pill(&mut canvas, tr, 8.0, PANEL_TOP + y + 3.0, width - 16.0, ROW_H - 6.0, (46, 106, 196, 95));
                }
                draw_lbl(&mut canvas, name, PAD_X, y + 18.0, 12.6, true, (238, 245, 255));
                draw_lbl(&mut canvas, note, PAD_X, y + 33.0, 10.4, false, (162, 190, 224));
                if active {
                    draw_lbl(&mut canvas, "✓", width - 28.0, y + 25.0, 14.0, true, (120, 212, 255));
                }
            }
        }
        PAGE_VOICE => {
            let rt_ok = crate::install::voice_runtime_ready(&cfg.voice);
            let handy = SpeechModel::ParakeetTdt.installed_path();
            let banner_rgb = if handy.is_some() && rt_ok {
                (20, 96, 72, 235)
            } else if handy.is_some() {
                (122, 82, 22, 235)
            } else {
                (30, 50, 82, 235)
            };
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 4.0, width - PAD_X * 2.0, 34.0, banner_rgb);
            let banner = if INSTALLING.load(Ordering::Acquire) {
                format!("Downloading… {}%", INSTALL_PCT.load(Ordering::Acquire))
            } else if let Some(ref path) = handy {
                let fname = path.rsplit(['\\', '/']).next().unwrap_or("parakeet-tdt");
                if rt_ok {
                    format!("Handy found: {fname}")
                } else {
                    format!("Tap: install engine (~{} MB) · Reuses Handy", crate::install::runtime_download_mb())
                }
            } else if !rt_ok {
                "Pick Whisper or Handy · Engine ~35 MB".into()
            } else {
                "Speech engine ready · Choose a model below".into()
            };
            draw_lbl(&mut canvas, &banner, PAD_X + 10.0, body_y + 25.0, 10.3, true, (240, 248, 255));

            // 2x5 India & global language chips
            let cw = (width - PAD_X * 2.0 - 16.0) / 5.0;
            for (i, (tag, short)) in LANG_OPTIONS.iter().enumerate() {
                let r = i / 5;
                let col = i % 5;
                let x = PAD_X + col as f32 * (cw + 4.0);
                let y = PANEL_TOP + body_y + 46.0 + r as f32 * 25.0;
                let sel = cfg.voice.whisper_language == *tag;
                paint_pill(&mut canvas, tr, x, y, cw, 21.0, if sel { (53, 134, 246, 255) } else { (27, 43, 70, 235) });
                let lbl = if *tag == "auto" { "Auto" } else { short };
                draw_lbl(&mut canvas, lbl, x + 5.0, body_y + 60.0 + r as f32 * 25.0, 8.8, sel, (238, 245, 255));
            }

            // 4 Primary Models (India + Handy first)
            let active_model = SpeechModel::from_path(&cfg.voice.stt_model_path);
            for (i, &model) in SpeechModel::PRIMARY.iter().enumerate() {
                let y = body_y + 104.0 + i as f32 * 44.0;
                let installed = model.installed_path();
                let is_active = installed.is_some() && active_model == model && rt_ok;
                if is_active {
                    paint_pill(&mut canvas, tr, 8.0, PANEL_TOP + y + 2.0, width - 16.0, 40.0, (44, 106, 198, 95));
                }
                draw_lbl(&mut canvas, model.label(), PAD_X, y + 17.0, 12.0, true, (238, 245, 255));
                draw_lbl(&mut canvas, model.language_summary(), PAD_X, y + 32.0, 9.7, false, (162, 190, 224));
                let badge = match installed {
                    Some(ref p) if !rt_ok => format!("Engine {}M", crate::install::runtime_download_mb()),
                    Some(ref p) if SpeechModel::is_reused_from_handy(p) => "Handy".into(),
                    Some(_) if is_active => "Active".into(),
                    Some(_) => "Ready".into(),
                    None => format!("{}M", crate::install::download_mb(model, rt_ok)),
                };
                draw_lbl(&mut canvas, &badge, width - 58.0, y + 24.0, 9.8, true, if installed.is_some() { (120, 232, 185) } else { (148, 192, 248) });
            }

            // More language packs row
            let my = body_y + 280.0;
            draw_lbl(&mut canvas, "More language packs", PAD_X, my + 22.0, 12.0, true, (226, 238, 255));
            draw_lbl(&mut canvas, "Cohere (no Hindi), Parakeet Ultra, Qwen3…", PAD_X, my + 36.0, 9.6, false, (150, 180, 218));
            draw_lbl(&mut canvas, "›", width - 26.0, my + 27.0, 15.0, true, (150, 184, 228));

            // Real Windows AEC status + Unfiltered mic toggle
            let ay = body_y + 332.0;
            let aec = format!("Echo cancel: {}", aec_label(cfg.voice.raw_microphone));
            draw_lbl(&mut canvas, &aec, PAD_X, ay, 10.0, false, (162, 196, 232));
            draw_lbl(&mut canvas, if cfg.voice.raw_microphone { "Raw: ON" } else { "Raw: OFF" }, width - 66.0, ay, 10.0, true, (196, 220, 248));
        }
        PAGE_MORE_MODELS => {
            let rt_ok = crate::install::voice_runtime_ready(&cfg.voice);
            let all: Vec<SpeechModel> = SpeechModel::MORE
                .iter()
                .chain(SpeechModel::LEGACY.iter())
                .copied()
                .collect();
            for (i, model) in all.iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                let installed = model.installed_path().is_some();
                draw_lbl(&mut canvas, model.label(), PAD_X, y + 18.0, 12.2, true, (238, 245, 255));
                draw_lbl(&mut canvas, model.language_summary(), PAD_X, y + 33.0, 9.8, false, (162, 190, 224));
                let badge = if installed { "Ready".into() } else { format!("{}M", crate::install::download_mb(*model, rt_ok)) };
                draw_lbl(&mut canvas, &badge, width - 54.0, y + 25.0, 10.0, true, (148, 192, 248));
            }
        }
        PAGE_ASK_BEFORE => {
            let opts = [
                ("Only when it matters", "Suggested · sending, deleting, buying", cfg.confirm_dialog_enabled && cfg.confirm_risky_only),
                ("Every click & keystroke", "Slower · you approve each step", cfg.confirm_dialog_enabled && !cfg.confirm_risky_only),
                ("Never", "Glide acts without asking", !cfg.confirm_dialog_enabled),
            ];
            for (i, (label, sub, sel)) in opts.iter().enumerate() {
                let y = body_y + i as f32 * 54.0;
                if *sel {
                    paint_pill(&mut canvas, tr, 8.0, PANEL_TOP + y + 4.0, width - 16.0, 46.0, (46, 106, 196, 95));
                }
                draw_lbl(&mut canvas, label, PAD_X + 20.0, y + 22.0, 12.6, true, (238, 245, 255));
                draw_lbl(&mut canvas, sub, PAD_X + 20.0, y + 38.0, 10.2, false, (162, 190, 224));
                draw_lbl(&mut canvas, if *sel { "●" } else { "○" }, PAD_X, y + 24.0, 12.0, true, if *sel { (92, 178, 255) } else { (120, 148, 184) });
            }
            draw_lbl(&mut canvas, "Press Esc anytime to stop immediately.", PAD_X, height - 10.0, 9.8, false, (140, 172, 212));
        }
        PAGE_ACCESS => {
            let items = [
                ("Microphone", if cfg.voice.enabled { "Ready (local)" } else { "Off" }),
                ("Screen capture shield", "Active (hidden from screenshots)"),
                ("Cloud sharing", if crate::gemini_live::active() { "Mic → Google Live" } else { "Local only until you ask" }),
                ("Excluded apps", "Password managers & banks blocked"),
            ];
            for (i, (title, val)) in items.iter().enumerate() {
                let y = body_y + i as f32 * 42.0;
                draw_lbl(&mut canvas, title, PAD_X, y + 18.0, 12.2, true, (238, 245, 255));
                draw_lbl(&mut canvas, val, PAD_X, y + 33.0, 10.2, false, (132, 224, 184));
            }
        }
        PAGE_SHORTCUT => {
            draw_lbl(&mut canvas, "Active shortcut", PAD_X, body_y + 20.0, 11.2, false, (162, 190, 224));
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 26.0, width - PAD_X * 2.0, 28.0, (32, 56, 94, 240));
            draw_lbl(&mut canvas, &cfg.hotkeys.toggle_notch, PAD_X + 12.0, body_y + 44.0, 12.5, true, (240, 248, 255));
            for (i, (key, label)) in SHORTCUT_PRESETS.iter().enumerate() {
                let y = body_y + 60.0 + i as f32 * 40.0;
                let active = cfg.hotkeys.toggle_notch.eq_ignore_ascii_case(key);
                paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + y, width - PAD_X * 2.0, 32.0, if active { (53, 134, 246, 220) } else { (27, 43, 70, 235) });
                draw_lbl(&mut canvas, label, PAD_X + 12.0, y + 20.0, 11.5, active, (238, 245, 255));
            }
            draw_lbl(&mut canvas, "Esc always cancels active actions.", PAD_X, height - 10.0, 9.8, false, (140, 172, 212));
        }
        PAGE_WORKFLOWS => {
            let status = crate::workflows::status();
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 8.0, width - PAD_X * 2.0, 34.0, if status.is_some() { (194, 56, 68, 255) } else { (44, 108, 206, 240) });
            draw_lbl(&mut canvas, status.unwrap_or("Record changes (15s · named workflow)"), PAD_X + 12.0, body_y + 29.0, 11.5, true, (255, 255, 255));
            let list = crate::workflows::list_workflows();
            if list.is_empty() {
                draw_lbl(&mut canvas, "No saved workflows yet.", PAD_X, body_y + 72.0, 11.2, false, (162, 190, 224));
            } else {
                for (i, wf) in list.iter().take(4).enumerate() {
                    let y = body_y + 52.0 + i as f32 * 42.0;
                    draw_lbl(&mut canvas, &wf.label, PAD_X, y + 17.0, 11.5, true, (238, 245, 255));
                    draw_lbl(&mut canvas, &format!("{} steps · tap to replay", wf.steps), PAD_X, y + 32.0, 9.8, false, (162, 190, 224));
                    draw_lbl(&mut canvas, "×", width - 26.0, y + 23.0, 14.0, true, (210, 160, 168));
                }
            }
        }
        PAGE_MORE => {
            let slow = cfg.cursor_glide_ms > 220;
            let items = [
                ("What you can say", "Quick voice examples"),
                ("Instructions", if cfg.custom_instructions.is_empty() { "Add preferences" } else { "Edit saved notes" }),
                ("Slower mouse", if slow { "On — easy to follow" } else { "Off — faster pointer" }),
                ("Run welcome setup again", "Re-open onboarding cards"),
                ("Quit Project Glide", "Exit tray & floating bar"),
            ];
            for (i, (label, sub)) in items.iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                draw_lbl(&mut canvas, label, PAD_X, y + 18.0, 12.6, true, if i == 4 { (255, 168, 168) } else { (238, 245, 255) });
                draw_lbl(&mut canvas, sub, PAD_X, y + 33.0, 10.2, false, (162, 190, 224));
            }
        }
        PAGE_COMMANDS => {
            let cmds = [
                ("\"Open Notepad\"", "Any app"),
                ("\"Scroll down\"", "Any page"),
                ("\"Show me the File menu\"", "Highlights control"),
                ("\"Actually, make it short\"", "Steers mid-task"),
                ("\"Press Ctrl A\"", "Keyboard shortcut"),
                ("\"Stop\"", "Instant cancel"),
            ];
            for (i, (say, desc)) in cmds.iter().enumerate() {
                let y = body_y + 10.0 + i as f32 * 36.0;
                draw_lbl(&mut canvas, say, PAD_X, y + 16.0, 11.6, true, (238, 245, 255));
                draw_lbl(&mut canvas, desc, width - 118.0, y + 16.0, 10.0, false, (152, 192, 238));
            }
        }
        PAGE_INSTRUCTIONS => {
            let typing = TYPING_MODE.load(Ordering::Acquire) == 2;
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 12.0, width - PAD_X * 2.0, 88.0, (22, 38, 66, 245));
            let val = if typing {
                format!("{}|", INPUT_TEXT.lock())
            } else if cfg.custom_instructions.is_empty() {
                "Tap here to type preferences…".into()
            } else {
                cfg.custom_instructions.clone()
            };
            draw_lbl(&mut canvas, &val, PAD_X + 10.0, body_y + 38.0, 11.0, false, (224, 236, 252));
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 110.0, width - PAD_X * 2.0, 34.0, (53, 134, 246, 255));
            draw_lbl(&mut canvas, "Save instructions", PAD_X + 16.0, body_y + 131.0, 12.0, true, (255, 255, 255));
        }
        _ => {}
    }

    Some(canvas)
}

fn paint_pill(c: &mut Pixmap, tr: Transform, x: f32, y: f32, w: f32, h: f32, rgba: (u8, u8, u8, u8)) {
    let mut p = Paint::default();
    p.anti_alias = true;
    p.set_color(Color::from_rgba8(rgba.0, rgba.1, rgba.2, rgba.3));
    if let Some(rr) = rounded_rect(x, y, w.max(2.0), h.max(2.0), (h * 0.34).min(11.0)) {
        c.fill_path(&rr, &p, FillRule::Winding, tr, None);
    }
}

/// Atmospheric twilight mountain onboarding wizard (Project Glide's own native artwork).
#[allow(clippy::too_many_arguments)]
fn paint_welcome(
    c: &mut Pixmap,
    tr: Transform,
    scale: f32,
    width: f32,
    height: f32,
    regular: &Font,
    bold: &Font,
    page: usize,
    cfg: &AppConfig,
) -> Option<()> {
    let shell = rounded_rect(0.8, PANEL_TOP, width - 1.6, height - 1.0, 18.0)?;
    let mut p = Paint::default();
    p.anti_alias = true;
    // Deep twilight sky gradient base
    p.set_color(Color::from_rgba8(14, 26, 52, 250));
    c.fill_path(&shell, &p, FillRule::Winding, tr, None);

    // Subtle twilight horizon band + layered mountain ridges
    paint_pill(c, tr, 10.0, PANEL_TOP + 128.0, width - 20.0, 62.0, (44, 72, 134, 72));
    let ridge_color = [(28, 48, 92, 180), (20, 36, 72, 220), (14, 24, 48, 245)];
    for (idx, rgba) in ridge_color.iter().enumerate() {
        let mut pb = PathBuilder::new();
        let base_y = PANEL_TOP + height - 14.0;
        let peak_shift = idx as f32 * 22.0;
        pb.move_to(2.0, base_y);
        pb.line_to(2.0, PANEL_TOP + 150.0 + peak_shift);
        pb.line_to(width * 0.28, PANEL_TOP + 118.0 + peak_shift);
        pb.line_to(width * 0.56, PANEL_TOP + 146.0 + peak_shift);
        pb.line_to(width * 0.80, PANEL_TOP + 122.0 + peak_shift);
        pb.line_to(width - 2.0, PANEL_TOP + 148.0 + peak_shift);
        pb.line_to(width - 2.0, base_y);
        pb.close();
        if let Some(path) = pb.finish() {
            p.set_color(Color::from_rgba8(rgba.0, rgba.1, rgba.2, rgba.3));
            c.fill_path(&path, &p, FillRule::Winding, tr, None);
        }
    }

    p.set_color(Color::from_rgba8(126, 180, 255, 118));
    c.stroke_path(&shell, &p, &Stroke { width: 1.2, ..Default::default() }, tr, None);

    let txt = |canvas: &mut Pixmap, s: &str, x: f32, y: f32, sz: f32, strong: bool, rgb: (u8, u8, u8)| {
        let f = if strong { bold } else { regular };
        let clipped = truncate_head(s, f, sz * scale, (width - x - 14.0).max(20.0) * scale);
        draw_text(canvas, f, &clipped, sz * scale, (x * scale) as i32, ((PANEL_TOP + y) * scale) as i32, rgb);
    };
    txt(c, "×", width - 26.0, 24.0, 16.0, true, (176, 200, 232));

    match page {
        PAGE_WELCOME_1 => {
            paint_pill(c, tr, 18.0, PANEL_TOP + 22.0, 36.0, 36.0, (56, 134, 250, 255));
            let mut mark = PathBuilder::new();
            mark.move_to(24.0, PANEL_TOP + 45.0);
            mark.line_to(48.0, PANEL_TOP + 30.0);
            mark.line_to(39.0, PANEL_TOP + 51.0);
            mark.line_to(36.0, PANEL_TOP + 42.0);
            mark.close();
            if let Some(m) = mark.finish() {
                p.set_color(Color::WHITE);
                c.fill_path(&m, &p, FillRule::Winding, tr, None);
            }
            txt(c, "Project Glide", 18.0, 96.0, 22.0, true, (244, 248, 255));
            txt(c, "Your computer, by voice.", 18.0, 122.0, 14.0, true, (150, 202, 255));
            txt(c, "Say what you want or type right in the bar.", 18.0, 148.0, 11.2, false, (206, 222, 246));
            txt(c, "No heavy window. You stay in control.", 18.0, 166.0, 11.2, false, (186, 206, 236));
            paint_pill(c, tr, 18.0, PANEL_TOP + 222.0, width - 36.0, 36.0, (53, 134, 246, 255));
            txt(c, "Get started", width * 0.5 - 34.0, 244.0, 12.6, true, (255, 255, 255));
        }
        PAGE_WELCOME_2 => {
            txt(c, "Choose your AI", 18.0, 28.0, 18.0, true, (244, 248, 255));
            txt(c, "You can switch anytime from Settings.", 18.0, 48.0, 10.6, false, (176, 204, 238));
            let cards = [
                ("OpenCode", "Uses your CLI login"),
                ("ChatGPT (Codex)", "Uses your ChatGPT plan"),
                ("Google Gemini API", "Saved in Windows Vault"),
                ("OpenAI API", "Saved in Windows Vault"),
            ];
            for (i, (t, s)) in cards.iter().enumerate() {
                let y = PANEL_TOP + 62.0 + i as f32 * 40.0;
                paint_pill(c, tr, 18.0, y, width - 36.0, 34.0, (28, 48, 84, 235));
                txt(c, t, 28.0, 79.0 + i as f32 * 40.0, 11.6, true, (240, 246, 255));
                txt(c, s, 28.0, 91.0 + i as f32 * 40.0, 9.4, false, (164, 194, 230));
            }
            txt(c, "Skip for now ›", width - 98.0, 248.0, 10.8, true, (148, 198, 255));
        }
        _ => {
            txt(c, "Choose your voice", 18.0, 28.0, 18.0, true, (244, 248, 255));
            let handy = SpeechModel::ParakeetTdt.installed_path().is_some();
            let sub = if handy {
                "Handy Parakeet TDT detected! Ready to reuse."
            } else {
                "Whisper supports Hindi, Hinglish & 99 langs."
            };
            txt(c, sub, 18.0, 48.0, 10.4, false, if handy { (126, 232, 186) } else { (176, 204, 238) });
            for (i, &model) in SpeechModel::PRIMARY.iter().enumerate() {
                let y = PANEL_TOP + 64.0 + i as f32 * 38.0;
                let has = model.installed_path().is_some();
                paint_pill(c, tr, 18.0, y, width - 36.0, 33.0, if has { (24, 92, 74, 235) } else { (28, 48, 84, 235) });
                txt(c, model.label(), 28.0, 81.0 + i as f32 * 38.0, 11.2, true, (240, 246, 255));
                let badge = if has {
                    if crate::install::voice_runtime_ready(&cfg.voice) { "Ready" } else { "Reuse" }
                } else {
                    "Download"
                };
                txt(c, badge, width - 78.0, 84.0 + i as f32 * 38.0, 9.6, true, if has { (130, 240, 192) } else { (150, 196, 250) });
            }
            paint_pill(c, tr, 18.0, PANEL_TOP + 226.0, width - 36.0, 34.0, (53, 134, 246, 255));
            txt(c, "Finish setup", width * 0.5 - 38.0, 247.0, 12.2, true, (255, 255, 255));
        }
    }
    Some(())
}

/// Renders visual verification screenshots of every native Glide screen during CI.
pub(super) fn preview_all(bar: &Pixmap, scale: f32, stem: &str) -> Result<()> {
    let cfg = AppConfig::default();
    let shots = [
        ("settings", PAGE_ROOT),
        ("your-ai", PAGE_YOUR_AI),
        ("switch-ai", PAGE_SWITCH_AI),
        ("voice", PAGE_VOICE),
        ("more-models", PAGE_MORE_MODELS),
        ("ask-before", PAGE_ASK_BEFORE),
        ("access", PAGE_ACCESS),
        ("shortcut", PAGE_SHORTCUT),
        ("workflows", PAGE_WORKFLOWS),
        ("more", PAGE_MORE),
        ("commands", PAGE_COMMANDS),
        ("welcome-1", PAGE_WELCOME_1),
        ("welcome-2", PAGE_WELCOME_2),
        ("welcome-3", PAGE_WELCOME_3),
    ];
    for (name, page) in shots {
        paint(bar, scale, &cfg, page)
            .ok_or_else(|| anyhow!("Could not render {name}"))?
            .save_png(format!("{stem}-{name}.png"))?;
    }
    Ok(())
}
