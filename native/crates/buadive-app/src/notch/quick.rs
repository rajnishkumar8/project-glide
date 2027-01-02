//! GlideForth native floating Settings & First-Run Onboarding panels.
//! Rendered purely via `tiny-skia` + `Inter` directly attached to the floating pill —
//! zero bulky IDE sidebar window, zero "Open full settings" bounce, zero jargon.
use super::*;
#[path = "connections.rs"]
mod connections;
use connections::{catalog, ALL_MODELS, INSTALLED_MODELS, RUNTIME, CONSENT, ROUTES, KEYS, FORM, LOCAL, LIVE, UPDATES};
static SETUP: AtomicBool = AtomicBool::new(false);

fn connected_page() -> usize {
    if SETUP.swap(false, Ordering::AcqRel) { PAGE_WELCOME_3 } else { PAGE_YOUR_AI }
}
use buadive_core::{ProviderKind, ReasoningEffort, SpeechModel, SteerEvent};
use buadive_providers::{discovery::fallback_models, probe_all_providers, ModelInfo, ProviderStatus};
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
pub(super) const PAGE_MODELS: usize = 13;
pub(super) const PAGE_WELCOME_1: usize = 40;
pub(super) const PAGE_WELCOME_2: usize = 41;
pub(super) const PAGE_WELCOME_3: usize = 42;

const PANEL_TOP: f32 = 52.0;
const MIC: usize = 20;
const SPEECH: usize = 21;
const LANGUAGE: usize = 22;
const DESKTOP: usize = 23;
const REVIEW: usize = 24;
const RECORD: usize = 25;
const PACKAGE: usize = 26;
const REMOVE: usize = 27;
const FORGET: usize = 28;
const PAUSE_APPROVALS: usize = 33;
const SUMMARY: usize = 43;
const GROK_CONNECTION: usize = 34;
static PRACTICED: AtomicBool = AtomicBool::new(false);
static FLOW_NAME: Mutex<String> = Mutex::new(String::new());
static REVIEW_FLOW: Mutex<Option<(crate::workflows::SavedWorkflow, Vec<String>)>> = Mutex::new(None);
static REVIEW_INDEX: AtomicUsize = AtomicUsize::new(0);
static DEVICES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static MIC_TEST: AtomicBool = AtomicBool::new(false);
static MIC_SCAN: AtomicBool = AtomicBool::new(false);
static MIC_STATUS: Mutex<String> = Mutex::new(String::new());
static CAPTURING: AtomicBool = AtomicBool::new(false);

const HEADER_H: f32 = 42.0;
const ROW_H: f32 = 44.0;
const PAD_X: f32 = 14.0;
const PANEL_W: f32 = IDLE_W as f32;
const PAGE_SIZE: usize = 6;

const ROOT_ITEMS: [(&str, &str, usize); 7] = [
    ("Your AI", "Providers, models & speed", PAGE_YOUR_AI),
    ("Voice and language", "Handy reuse, Whisper & mic", PAGE_VOICE),
    ("Ask before", "When GlideForth checks with you", PAGE_ASK_BEFORE),
    ("Access and privacy", "Taskbar, capture shield & hide", PAGE_ACCESS),
    ("Shortcuts", "Global hotkey & stop key", PAGE_SHORTCUT),
    ("Workflows", "Record & replay local controls", PAGE_WORKFLOWS),
    ("More", "Commands, position & notes", PAGE_MORE),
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
static PROBING: AtomicBool = AtomicBool::new(false);
static SWITCH_PAGE_IDX: AtomicUsize = AtomicUsize::new(0);
static QUERY: Mutex<String> = Mutex::new(String::new());
static MODEL_PAGE_IDX: AtomicUsize = AtomicUsize::new(0);
static PROMPT: Mutex<String> = Mutex::new(String::new());
static INPUT_TEXT: Mutex<String> = Mutex::new(String::new());
static TOAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static HOVER_IDX: AtomicUsize = AtomicUsize::new(usize::MAX);
static PROVIDERS: Mutex<Vec<ProviderStatus>> = Mutex::new(Vec::new());

pub(super) fn set_providers(list: Vec<ProviderStatus>) {
    *PROVIDERS.lock() = list;
}

fn provider_list_for_ui() -> Vec<ProviderKind> {
    vec![
        ProviderKind::Antigravity,
        ProviderKind::OpenCode,
        ProviderKind::Codex,
        ProviderKind::Claude,
        ProviderKind::Cursor,
        ProviderKind::Grok,
        ProviderKind::Kiro,
        ProviderKind::Kilo,
        ProviderKind::Pi,
        ProviderKind::GeminiByok,
        ProviderKind::OpenAiByok,
        ProviderKind::AnthropicByok,
    ]
}

fn provider_status(kind: &ProviderKind) -> Option<ProviderStatus> {
    PROVIDERS.lock().iter().find(|p| &p.kind == kind).cloned()
}

fn grok_connection(kind: &ProviderKind) -> bool {
    matches!(kind, ProviderKind::Cursor | ProviderKind::Grok)
}

fn available(status: Option<&ProviderStatus>) -> bool {
    status.is_some_and(|p| p.installed && p.signed_in != Some(false) && p.needs_update().is_none())
}

#[test]
fn connected_apps_groups_grok_and_keeps_kilo_separate() {
    let rows = sorted_providers(&AppConfig::default());
    assert_eq!(rows.iter().filter(|(kind,_,_)| grok_connection(kind)).count(),1);
    assert!(rows.iter().any(|(kind,_,_)| *kind == ProviderKind::Kilo));
    assert_ne!(ProviderKind::Cursor.id(),ProviderKind::Grok.id());
}

fn sorted_providers(cfg: &AppConfig) -> Vec<(ProviderKind, Option<ProviderStatus>, u8)> {
    let mut rows: Vec<(ProviderKind, Option<ProviderStatus>, u8)> = provider_list_for_ui()
        .into_iter()
        .filter(|k| !k.is_byok())
        .map(|k| {
            let st = provider_status(&k);
            // Rank: 0 = signed-in/ready, 1 = active or installed, 2 = BYOK, 3 = not installed
            let rank = if cfg.provider == k {
                0
            } else if st.as_ref().is_some_and(|p| p.installed && p.signed_in == Some(true)) {
                0
            } else if st.as_ref().is_some_and(|p| p.installed) {
                1
            } else if k.is_byok() {
                2
            } else {
                3
            };
            (k, st, rank)
        })
        .collect();
    // Preserve independent accounts and model IDs behind one product row.
    let preferred = rows.iter().filter(|(kind,_,_)| grok_connection(kind))
        .min_by_key(|(kind,st,_)| {
            let usable = available(st.as_ref());
            (!usable, cfg.provider != *kind, !st.as_ref().is_some_and(|s| s.installed))
        }).map(|(kind,_,_)| kind.clone());
    rows.retain(|(kind,_,_)| !grok_connection(kind) || Some(kind) == preferred.as_ref());
    rows.sort_by_key(|(_, _, r)| *r);
    rows
}

fn models_for(kind: &ProviderKind) -> Vec<ModelInfo> {
    if let Some(st) = provider_status(kind) {
        if !st.models.is_empty() {
            return st.models;
        }
    }
    fallback_models(kind)
}

fn current_model_label(cfg: &AppConfig) -> String {
    let list = models_for(&cfg.provider);
    if !cfg.model.trim().is_empty() {
        if let Some(m) = list.iter().find(|m| m.id == cfg.model) {
            return m.name.clone();
        }
        return cfg.model.clone();
    }
    list.first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "Default".into())
}

fn refresh_providers(st: &NotchWindowState) {
    if PROBING.swap(true, Ordering::AcqRel) {
        toast("Already scanning installed AIs…");
        return;
    }
    let last = PROVIDERS.lock().clone();
    toast("Scanning AIs & models…");
    st.shared.runtime.spawn(async move {
        let live = probe_all_providers(true, &last).await;
        let ready_count = live.iter().filter(|p| p.installed).count();
        set_providers(live);
        PROBING.store(false, Ordering::Release);
        toast(format!("Found {ready_count} installed AI CLI(s)"));
        wake();
    });
}

fn provider_note(kind: &ProviderKind, st: Option<&ProviderStatus>, cfg: &AppConfig) -> (String, (u8, u8, u8)) {
    if kind.is_byok() {
        if let Some(server) = cfg.account(kind).filter(|a| !a.api.openai_base_url.is_empty()) {
            return (if server.api.openai_base_url == connections::LOCAL_URL {
                "Local · Ollama".into()
            } else { "Your server · OpenAI compatible".into() }, (161,209,249));
        }
        let has_key = match kind {
            ProviderKind::GeminiByok => !cfg.account(kind).map_or(&cfg.byok, |a| &a.api).gemini_api_key.is_empty(),
            ProviderKind::OpenAiByok => !cfg.account(kind).map_or(&cfg.byok, |a| &a.api).openai_api_key.is_empty(),
            ProviderKind::AnthropicByok => !cfg.account(kind).map_or(&cfg.byok, |a| &a.api).anthropic_api_key.is_empty(),
            _ => false,
        };
        if has_key {
            let count = models_for(kind).len();
            return (format!("Key in Vault · {count} models"), (120, 232, 185));
        }
        return ("Save key in Windows Vault".into(), (158, 184, 220));
    }
    match st {
        Some(p) if p.installed && p.needs_update().is_some() => ("Update CLI to connect".into(), (248, 198, 108)),
        Some(p) if p.installed && p.signed_in == Some(true) => {
            let count = p.models.len();
            let msg = if count > 0 {
                format!("Signed in · {count} models")
            } else {
                "Signed in · Usage not checked".into()
            };
            (msg, (120, 232, 185))
        }
        Some(p) if p.installed && p.signed_in == Some(false) => {
            ("Installed · sign in via CLI".into(), (248, 198, 108))
        }
        Some(p) if p.installed => {
            let count = p.models.len();
            let msg = if count > 0 {
                format!("Installed · {count} models")
            } else {
                "Installed · CLI detected".into()
            };
            (msg, (132, 206, 250))
        }
        _ if PROBING.load(Ordering::Acquire) => ("Scanning…".into(), (158, 184, 220)),
        None => ("Not checked yet".into(), (175,199,228)),
        _ => ("Not installed on this PC".into(), (138, 158, 188)),
    }
}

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

// Offsets are always UTF-8 boundaries. Keep the draft and its selection on blur.
#[derive(Default)]
struct Selection {
    anchor: usize,
    caret: usize,
    undo: Vec<(String,usize,usize)>,
}
static SELECTION: std::sync::LazyLock<Mutex<Selection>> = std::sync::LazyLock::new(Default::default);

static NOTES_SELECTION: std::sync::LazyLock<Mutex<Selection>> = std::sync::LazyLock::new(Default::default);

fn selection(mode:u8) -> &'static Mutex<Selection> {
    if mode == 2 { &NOTES_SELECTION } else { &SELECTION }
}

fn reset_instructions(text:String) {
    let pos = text.len();
    *INPUT_TEXT.lock() = text;
    *NOTES_SELECTION.lock() = Selection { caret:pos, anchor:pos, undo:Vec::new() };
}

impl Selection {
    fn range(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn replace(&mut self, text: &mut String, value: &str) {
        let range = self.range();
        if range.is_empty() && value.is_empty() { return; }
        if self.undo.len() >= 48 { self.undo.remove(0); }
        self.undo.push((text.clone(), self.anchor, self.caret));
        self.caret = range.start + value.len();
        self.anchor = self.caret;
        text.replace_range(range, value);
    }

    fn key(&mut self, text: &mut String, vk: u32, ctrl: bool, shift: bool) -> bool {
        let previous = text[..self.caret].char_indices().next_back().map_or(0, |(i,_)| i);
        let next = self.caret + text[self.caret..].chars().next().map_or(0, char::len_utf8);
        match vk {
            0x41 if ctrl => { self.anchor = 0; self.caret = text.len(); }
            0x5a if ctrl => {
                if let Some((old, a, c)) = self.undo.pop() {
                    *text = old; self.anchor = a; self.caret = c;
                }
            }
            0x43 | 0x58 if ctrl => {
                if !self.range().is_empty() && arboard::Clipboard::new()
                    .and_then(|mut c| c.set_text(text[self.range()].to_owned())).is_ok()
                    && vk == 0x58 { self.replace(text, ""); }
            }
            0x08 | 0x2e => {
                if self.anchor == self.caret { self.anchor = if vk == 8 { previous } else { next }; }
                self.replace(text, "");
            }
            0x24 | 0x23 | 0x25 | 0x27 => {
                self.caret = match vk {
                    0x24 => 0, 0x23 => text.len(),
                    0x25 if !shift && !self.range().is_empty() => self.range().start,
                    0x27 if !shift && !self.range().is_empty() => self.range().end,
                    0x25 => previous, _ => next,
                };
                if !shift { self.anchor = self.caret; }
            }
            _ => return false,
        }
        true
    }
}

pub(super) fn editing_prompt() -> bool { TYPING_MODE.load(Ordering::Acquire) == 1 }

pub(super) fn typing_text() -> String {
    let mut text = PROMPT.lock().clone();
    if editing_prompt() {
        let range = SELECTION.lock().range();
        if range.is_empty() { text.insert(range.start, '│'); }
        else { text.insert(range.end, '⟧'); text.insert(range.start, '⟦'); }
    }
    text
}

#[test]
fn compact_notch_unicode_edit_and_undo() {
    let mut s = Selection::default();
    let mut text = String::new();
    s.replace(&mut text, "go 🪶");
    s.key(&mut text, 0x25, false, true);
    s.replace(&mut text, "घर");
    assert_eq!(text, "go घर");
    s.key(&mut text, 0x5a, true, false);
    assert_eq!(text, "go 🪶");
    s.key(&mut text, 0x08, false, false);
    assert_eq!(text, "go ");
}

pub(super) fn has_draft() -> bool {
    !PROMPT.lock().trim().is_empty()
}

fn editor(mode: u8) -> &'static Mutex<String> {
    match mode { 8 => &QUERY, 7 => &FLOW_NAME, 2 => &INPUT_TEXT, 3..=5 => connections::field(mode), _ => &PROMPT }
}

pub(super) fn open_settings() {
    stop_typing();
    PAGE.store(PAGE_ROOT, Ordering::Release);
}

pub(super) fn close() {
    connections::leave();
    SETUP.store(false, Ordering::Release);
    stop_typing();
    PAGE.store(PAGE_CLOSED, Ordering::Release);
}

pub(super) fn stop_typing() {
    CAPTURING.store(false, Ordering::Release);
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
    PRACTICED.store(false,Ordering::Release);
    close();
}

fn parent_page(page: usize) -> usize {
    match page {
        FORGET | ROUTES | PAGE_MODELS | LIVE => PAGE_YOUR_AI,
        GROK_CONNECTION => PAGE_SWITCH_AI,
        PAUSE_APPROVALS => PAGE_ASK_BEFORE,
        REMOVE => PACKAGE,
        PACKAGE | RUNTIME => connections::catalog_parent(),
        CONSENT => PACKAGE,
        ALL_MODELS | INSTALLED_MODELS => LOCAL,
        FORM | KEYS | LOCAL | PAGE_SWITCH_AI => if SETUP.load(Ordering::Acquire) { PAGE_WELCOME_2 } else { ROUTES },
        UPDATES => PAGE_MORE,
        PAGE_MORE_MODELS => SPEECH,
        MIC | SPEECH | LANGUAGE => PAGE_VOICE,
        DESKTOP => PAGE_MORE,
        REVIEW | RECORD => PAGE_WORKFLOWS,
        PAGE_COMMANDS | PAGE_INSTRUCTIONS => PAGE_MORE,
        PAGE_WELCOME_2 => PAGE_WELCOME_1,
        SUMMARY => PAGE_WELCOME_3,
        PAGE_WELCOME_3 => PAGE_WELCOME_2,
        PAGE_ROOT | PAGE_WELCOME_1 | PAGE_CLOSED => PAGE_CLOSED,
        _ => PAGE_ROOT,
    }
}

/// Handles printable characters while typing inside the floating bar or Instructions field.
/// Returns `true` if state changed and a repaint is needed.
pub(super) fn handle_char(ch: char) -> bool {
    let mode = TYPING_MODE.load(Ordering::Acquire);
    if CAPTURING.load(Ordering::Acquire) { return true; }
    if mode == 0 || (ch.is_control() && !(mode == 2 && ch == '\n')) {
        return false;
    }
    let mut buf = editor(mode).lock();
    let max_len = if mode >= 3 { 1024 } else if mode == 2 { 320 } else { 240 };
    if matches!(mode,1|2) {
        let mut selection = selection(mode).lock();
        if buf.chars().count() < max_len || !selection.range().is_empty() {
            selection.replace(&mut buf, &ch.to_string());
        }
        return true;
    }
    if buf.chars().count() < max_len {
        if mode == 8 { MODEL_PAGE_IDX.store(0, Ordering::Release); }
        buf.push(ch);
        return true;
    }
    false
}

/// Handles Backspace / Enter / Escape while inline typing is active.
/// Returns `(handled, release_focus)`.
pub(super) fn handle_key(vk: u32, st: &NotchWindowState) -> (bool, bool) {
    let mode = TYPING_MODE.load(Ordering::Acquire);
    if CAPTURING.load(Ordering::Acquire) {
        if vk == 0x1B {
            stop_typing();
            return (true, true);
        }
        let key = match vk {
            0x20 => "Space".to_owned(),
            0x30..=0x39 | 0x41..=0x5a => (vk as u8 as char).to_string(),
            0x70..=0x87 if vk != 0x7b => format!("F{}", vk - 0x70 + 1),
            _ => return (true, false),
        };
        let mut parts = Vec::new();
        for (code, name) in [(0x11,"Ctrl"), (0x12,"Alt"), (0x10,"Shift")] {
            if unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(code) } < 0 {
                parts.push(name);
            }
        }
        if parts.is_empty() { return (true, false); }
        parts.push(&key);
        stop_typing();
        save_shortcut(st, &parts.join("+"));
        return (true, true);
    }
    if mode == 2 && vk == 0x0D {
        handle_char('\n');
        return (true, false);
    }
    if mode >= 3 && matches!(vk, 0x0D | 0x1B) {
        stop_typing();
        return (true, true);
    }
    if mode == 0 && vk == 0x1B && is_open() {
        let page = PAGE.load(Ordering::Acquire);
        connections::leave();
        PAGE.store(parent_page(page), Ordering::Release);
        return (true, true);
    }
    if mode == 0 {
        return (false, false);
    }
    if matches!(mode,1|2) {
        let down = |key| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key) < 0 };
        let mut draft = editor(mode).lock();
        if selection(mode).lock().key(&mut draft, vk, down(0x11), down(0x10)) {
            return (true, false);
        }
    }
    if vk == 0x56 && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) } < 0 {
        if let Ok(text) = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
            for ch in text.chars().take(1024) { handle_char(ch); }
        }
        return (true, false);
    }
    match vk {
        0x1B => {
            // Escape
            stop_typing();
            if mode == 1 { return (true, true); }
            if mode == 2 { reset_instructions(st.shared.config.read().custom_instructions.clone()); } else { editor(mode).lock().clear(); }
            (true, true)
        }
        0x08 => {
            // Backspace
            if mode == 8 { MODEL_PAGE_IDX.store(0, Ordering::Release); }
            editor(mode).lock().pop();
            (true, false)
        }
        0x0D => {
            // Enter
            let value = std::mem::take(&mut *editor(mode).lock());
            *SELECTION.lock() = Selection::default();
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

pub(super) fn update_hover(x: f32, y: f32) -> bool {
    let prev = HOVER_IDX.load(Ordering::Acquire);
    let page = PAGE.load(Ordering::Acquire);
    let next = if matches!(page, LOCAL | ALL_MODELS | INSTALLED_MODELS) {
        catalog::hit(page, x, y - PANEL_TOP - HEADER_H)
    } else if matches!(page, PAGE_ROOT | ROUTES | FORM | KEYS | UPDATES | CONSENT | RUNTIME | PACKAGE | REMOVE | PAGE_VOICE | MIC | LANGUAGE | DESKTOP) && y >= PANEL_TOP + HEADER_H {
        let idx = ((y - PANEL_TOP - HEADER_H) / ROW_H) as usize;
        if idx < 12 { idx } else { usize::MAX }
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
            if page == PAGE_CLOSED { open_settings(); } else { close(); }
            return (true, false);
        }
        // Inline "Ask Glide…" text area zone
        if x >= 38.0 && x < PANEL_W - 82.0 {
            close();
            TYPING_MODE.store(1, Ordering::Release);
            return (true, true);
        }
        if x >= PANEL_W - 44.0 && has_draft() {
            TYPING_MODE.store(1, Ordering::Release);
            handle_key(0x0D, st);
            return (true, false);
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
            connections::leave();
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
        LOCAL | ALL_MODELS | INSTALLED_MODELS => catalog::click(page,x,ry,st),
        ROUTES | KEYS | FORM | RUNTIME | CONSENT | PACKAGE | REMOVE | FORGET | UPDATES => connections::click(page, (ry / ROW_H) as usize, st),
        LIVE => click_your_ai(x, ry + 174.0, st),
        PAGE_YOUR_AI => click_your_ai(x, ry, st),
        GROK_CONNECTION => {
            let kind = match (ry / ROW_H) as usize {
                0 => ProviderKind::Cursor,
                1 => ProviderKind::Grok,
                _ => return (true,false),
            };
            if available(provider_status(&kind).as_ref()) {
                set_provider(st,kind);
                PAGE.store(connected_page(),Ordering::Release);
            } else { toast("Refresh connected apps and retry"); }
            (true,false)
        }
        PAGE_SWITCH_AI => click_switch_ai(x, ry, st),
        PAGE_MODELS => click_models(x, ry, st),
        PAGE_VOICE | LANGUAGE | MIC | DESKTOP => preference_click(page, (ry / ROW_H) as usize, st),
        SPEECH => click_voice(x, ry, st),
        PAGE_MORE_MODELS => click_more_models(ry, st),
        PAUSE_APPROVALS => {
            if (100.0..140.0).contains(&ry) && (14.0..346.).contains(&x) {
                save_approval(st,false,true);
            } else if (148.0..188.0).contains(&ry) {
                PAGE.store(PAGE_ASK_BEFORE, Ordering::Release);
            }
            (true,false)
        }
        PAGE_ASK_BEFORE => click_ask_before(ry, st),
        PAGE_ACCESS => click_access(ry, st),
        PAGE_SHORTCUT => click_shortcut(ry, st),
        REVIEW | RECORD | PAGE_WORKFLOWS => click_workflows(page, x, ry, st),
        PAGE_MORE => click_more(ry, st),
        PAGE_COMMANDS => (true, false),
        PAGE_INSTRUCTIONS => {
            if (8.0..191.).contains(&ry) {
                TYPING_MODE.store(2, Ordering::Release);
                return (true, true);
            }
            if (224.0..264.).contains(&ry) && (14.0..143.).contains(&x) {
                stop_typing();
                PAGE.store(PAGE_MORE,Ordering::Release);
                return (true,false);
            }
            if (224.0..264.).contains(&ry) && (153.0..346.).contains(&x) {
                let text = INPUT_TEXT.lock().clone();
                stop_typing();
                let mut cfg = st.shared.config.write();
                let mut next = cfg.clone();
                next.custom_instructions = text.trim().to_string();
                if next.save().is_err() {
                    toast("Save failed. Your edits are still here.");
                    return (true, false);
                }
                *cfg = next;
                toast("Instructions saved");
                PAGE.store(PAGE_MORE, Ordering::Release);
            }
            (true, false)
        }
        PAGE_WELCOME_1 => {
            // Primary "Get started" CTA at bottom of welcome card
            if (PANEL_TOP+222.0..PANEL_TOP+258.0).contains(&y) && (18.0..342.0).contains(&x) {
                refresh_providers(st);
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
            if (0.0..192.).contains(&by) && by % 48.0 < 44. && (18.0..342.0).contains(&x) {
                let idx = (by / 48.0) as usize;
                SETUP.store(true, Ordering::Release);
                connections::route(idx, st);
            } else if (PANEL_TOP+261.0..PANEL_TOP+301.).contains(&y) {
                if x < 110. { PAGE.store(PAGE_WELCOME_1,Ordering::Release); }
                if x > 210. { PAGE.store(PAGE_WELCOME_3, Ordering::Release); }
            }
            (true, false)
        }
        PAGE_WELCOME_3 => {
            if y < PANEL_TOP + 34.0 && x >= PANEL_W - 40.0 {
                finish_welcome();
                return (true, false);
            }
            if (PANEL_TOP+226.0..PANEL_TOP+266.).contains(&y) {
                if x < 100. { PAGE.store(PAGE_WELCOME_2,Ordering::Release); }
                else if x >= 110. { PAGE.store(SUMMARY,Ordering::Release); }
                return (true, false);
            }
            let by = y - (PANEL_TOP + 64.0);
            if (0.0..152.).contains(&by) && by % 38.0 < 33. && (18.0..342.0).contains(&x) {
                let idx = (by / 38.0) as usize;
                if let Some(&model) = SpeechModel::PRIMARY.get(idx) { select_or_install_model(st,model); }
            }
            (true,false)
        }
        SUMMARY => {
            let top = y - PANEL_TOP;
            if top < 36. && x > PANEL_W-40. { finish_welcome(); }
            else if (196.0..238.).contains(&top) && (18.0..342.).contains(&x) {
                let passed = buadive_core::app_command::parse("Show the GlideForth bar").is_some();
                PRACTICED.store(passed,Ordering::Release);
            } else if (254.0..294.).contains(&top) {
                if x < 100. { PAGE.store(PAGE_WELCOME_3,Ordering::Release); }
                else if x >= 110. { finish_welcome(); }
            }
            (true,false)
        }
        _ => (true, false),
    }
}

fn set_provider(st: &NotchWindowState, kind: ProviderKind) {
    let fallback = models_for(&kind)
        .into_iter()
        .next()
        .map(|m| m.id)
        .unwrap_or_default();
    let mut cfg = st.shared.config.write();
    let mut next = cfg.clone();
    next.select_account(kind.clone(), None, &fallback);
    if next.model.is_empty() && !fallback.is_empty() { next.model = fallback; }
    if next.save().is_err() { return toast("Could not save provider"); }
    *cfg = next;
    MODEL_PAGE_IDX.store(0, Ordering::Release);
    toast(format!("Switched to {}", cfg.provider.display_name()));
}

fn click_your_ai(x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    // Row 0 (0..44): Active provider -> Switch AI
    if (0.0..44.0).contains(&ry) {
        SWITCH_PAGE_IDX.store(0, Ordering::Release);
        PAGE.store(ROUTES, Ordering::Release);
        return (true, false);
    }
    // Row 1 (44..88): Active model -> Live model picker
    if (44.0..88.0).contains(&ry) {
        QUERY.lock().clear();
        MODEL_PAGE_IDX.store(0, Ordering::Release);
        let cfg = st.shared.config.read();
        let custom = cfg.provider == ProviderKind::OpenAiByok && !cfg.api().openai_base_url.is_empty();
        if custom {
            let local = cfg.api().openai_base_url == connections::LOCAL_URL;
            drop(cfg);
            connections::route(if local { 1 } else { 3 }, st);
        } else {
            PAGE.store(PAGE_MODELS, Ordering::Release);
        }
        return (true, false);
    }
    // Row 2 (88..134): Speed pills (Fast | Balanced | Thorough)
    if (88.0..132.0).contains(&ry) {
        PAGE.store(LIVE, Ordering::Release);
        return (true, false);
    }
    if (132.0..174.0).contains(&ry) {
        let mut cfg = st.shared.config.write();
        let third = PANEL_W / 3.0;
        if x < third {
            cfg.reasoning_effort = ReasoningEffort::None;
            cfg.realtime_mode = true;
            cfg.cli_isolation = true;
            if cfg.provider == ProviderKind::Codex {
                cfg.codex_fast = true;
            }
            toast("Speed: Fast (low latency)");
        } else if x < third * 2.0 {
            cfg.reasoning_effort = ReasoningEffort::Low;
            cfg.realtime_mode = false;
            cfg.cli_isolation = true;
            toast("Speed: Balanced");
        } else {
            cfg.reasoning_effort = ReasoningEffort::Medium;
            cfg.realtime_mode = false;
            cfg.cli_isolation = false;
            toast("Speed: Thorough (deeper reasoning)");
        }
        cfg.save_model();
        let _ = cfg.save();
        return (true, false);
    }
    if PAGE.load(Ordering::Acquire) == PAGE_YOUR_AI {
        if ry < 218.0 {
            if x >= PANEL_W * 0.65 && st.shared.config.read().provider.is_byok() {
                PAGE.store(FORGET, Ordering::Release);
            } else {
                PAGE.store(KEYS, Ordering::Release);
            }
        }
        return (true, false);
    }
    // Row 4 (174..212): Live model selector (Gemini 4 Live | Gemini 3.8 Live)
    if (174.0..212.0).contains(&ry) {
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
    // Row 5 (212..258): Start / Stop Gemini Live (Option A: mic-only, text replies)
    if (212.0..258.0).contains(&ry) {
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

fn forget_key(st: &NotchWindowState) {
    let mut cfg = st.shared.config.write();
    match crate::vault::forget(&cfg) {
        Ok(()) => {
            match cfg.provider {
                ProviderKind::GeminiByok => cfg.api_mut().gemini_api_key.clear(),
                ProviderKind::OpenAiByok => cfg.api_mut().openai_api_key.clear(),
                ProviderKind::AnthropicByok => cfg.api_mut().anthropic_api_key.clear(),
                _ => {}
            }
            toast("Saved key removed");
        }
        Err(e) => toast(format!("Error: {e}")),
    }
}

fn click_switch_ai(x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let cfg = st.shared.config.read().clone();
    let list = sorted_providers(&cfg);
    let pages = list.len().saturating_sub(PAGE_SIZE) + 1;
    let cur_page = SWITCH_PAGE_IDX.load(Ordering::Acquire).min(pages - 1);
    let footer_y = ROW_H * PAGE_SIZE as f32;
    if ry >= footer_y {
        if x < 104.0 {
            refresh_providers(st);
        } else if x >= PANEL_W - 88.0 && x < PANEL_W - 48.0 {
            SWITCH_PAGE_IDX.store(cur_page.saturating_sub(1), Ordering::Release);
        } else if x >= PANEL_W - 48.0 {
            SWITCH_PAGE_IDX.store((cur_page + 1).min(pages - 1), Ordering::Release);
        }
        return (true, false);
    }
    let idx = cur_page + (ry / ROW_H) as usize;
    if let Some((kind, _, _)) = list.get(idx) {
        if grok_connection(kind) && [ProviderKind::Cursor, ProviderKind::Grok]
            .iter().all(|k| available(provider_status(k).as_ref())) {
            PAGE.store(GROK_CONNECTION, Ordering::Release);
            return (true, false);
        }
        if !available(list[idx].1.as_ref()) {
            toast("Install or sign in, then refresh");
            return (true, false);
        }
        set_provider(st, kind.clone());
        PAGE.store(connected_page(), Ordering::Release);
    }
    (true, false)
}

fn matching_models(kind: &ProviderKind) -> Vec<ModelInfo> {
    let query = QUERY.lock().trim().to_lowercase();
    models_for(kind).into_iter().filter(|m| query.is_empty()
        || m.name.to_lowercase().contains(&query)
        || m.id.to_lowercase().contains(&query)).collect()
}

pub(super) fn scroll(delta: i16, st: &NotchWindowState) -> bool {
    let (index, len) = match PAGE.load(Ordering::Acquire) {
        PAGE_MODELS => (&MODEL_PAGE_IDX, matching_models(&st.shared.config.read().provider).len()),
        PAGE_SWITCH_AI => (&SWITCH_PAGE_IDX, sorted_providers(&st.shared.config.read()).len()),
        _ => return false,
    };
    let last = len.saturating_sub(PAGE_SIZE);
    let old = index.load(Ordering::Acquire).min(last);
    index.store(if delta > 0 { old.saturating_sub(1) } else { (old + 1).min(last) }, Ordering::Release);
    true
}

fn click_models(x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let kind = st.shared.config.read().provider.clone();
    if ry < 40.0 {
        TYPING_MODE.store(8, Ordering::Release);
        return (true, true);
    }
    stop_typing();
    let ry = ry - 40.0;
    let list = matching_models(&kind);
    let pages = list.len().saturating_sub(PAGE_SIZE) + 1;
    let cur_page = MODEL_PAGE_IDX.load(Ordering::Acquire).min(pages - 1);
    let footer_y = ROW_H * PAGE_SIZE as f32;
    if ry >= footer_y {
        if x < 104.0 {
            refresh_providers(st);
        } else if x >= PANEL_W - 88.0 && x < PANEL_W - 48.0 {
            MODEL_PAGE_IDX.store(cur_page.saturating_sub(1), Ordering::Release);
        } else if x >= PANEL_W - 48.0 {
            MODEL_PAGE_IDX.store((cur_page + 1).min(pages - 1), Ordering::Release);
        }
        return (true, false);
    }
    let idx = cur_page + (ry / ROW_H) as usize;
    if let Some(m) = list.get(idx) {
        let mut cfg = st.shared.config.write();
        let mut next = cfg.clone();
        next.model = m.id.clone();
        next.save_model();
        if next.save().is_err() {
            toast("Could not save model");
            return (true, false);
        }
        *cfg = next;
        toast(format!("Model: {}", m.name));
        PAGE.store(PAGE_YOUR_AI, Ordering::Release);
    }
    (true, false)
}

fn click_access(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = (ry / 44.0) as usize;
    match idx {
        0 => {
            let mut cfg = st.shared.config.write();
            cfg.voice.enabled = !cfg.voice.enabled;
            let on = cfg.voice.enabled;
            let _ = cfg.save();
            st.shared.voice.reload(cfg.voice.clone());
            toast(if on { "Voice input enabled" } else { "Microphone disabled" });
        }
        1 => {
            let mut cfg = st.shared.config.write();
            cfg.exclude_from_capture = !cfg.exclude_from_capture;
            let excl = cfg.exclude_from_capture;
            let _ = cfg.save();
            drop(cfg);
            platform::set_capture_excluded(excl);
            toast(if excl {
                "Capture exclusion requested"
            } else {
                "Visible in screenshots & recordings"
            });
        }
        2 => {
            let mut cfg = st.shared.config.write();
            cfg.show_in_taskbar = !cfg.show_in_taskbar;
            let show = cfg.show_in_taskbar;
            let _ = cfg.save();
            drop(cfg);
            platform::set_taskbar_visible(show);
            toast(if show { "Shown in taskbar" } else { "Tray icon only" });
        }
        3 => {
            let mut cfg = st.shared.config.write();
            cfg.hide_notch = true;
            let _ = cfg.save();
            close();
            toast("Bar hidden · hotkey or tray restores it");
        }
        _ => {}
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

fn save_approval(st: &NotchWindowState, enabled:bool, risky_only:bool) {
    let mut cfg = st.shared.config.write();
    let mut next = cfg.clone();
    next.confirm_dialog_enabled = enabled;
    next.confirm_risky_only = risky_only;
    if next.save().is_err() { return toast("Could not save approval preferences"); }
    *cfg = next;
    PAGE.store(PAGE_ASK_BEFORE, Ordering::Release);
}

fn click_ask_before(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    match (ry / 54.) as usize {
        0 => save_approval(st,true,true),
        1 => save_approval(st,true,false),
        2 => PAGE.store(PAUSE_APPROVALS, Ordering::Release),
        _ => {}
    }
    (true,false)
}

fn save_shortcut(st: &NotchWindowState, hotkey: &str) {
    let prev = st.shared.config.read().hotkeys.toggle_notch.clone();
    if hotkey == prev { return; }
    if let Err(e) = rebind(&prev, hotkey) {
        toast(format!("Shortcut busy · {e}"));
        return;
    }
    let mut cfg = st.shared.config.write();
    cfg.hotkeys.toggle_notch = hotkey.into();
    if cfg.save().is_err() {
        cfg.hotkeys.toggle_notch = prev.clone();
        drop(cfg);
        let _ = rebind(hotkey, &prev);
        toast("Could not save shortcut");
    } else {
        toast(format!("Shortcut saved · {hotkey}"));
    }
}

fn click_shortcut(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    stop_typing();
    if (146.0..186.0).contains(&ry) {
        CAPTURING.store(true, Ordering::Release);
        TYPING_MODE.store(6, Ordering::Release);
        return (true, true);
    }
    if ry >= 26.0 {
        if let Some(&(hotkey, _)) = SHORTCUT_PRESETS.get(((ry - 26.) / 40.) as usize) {
            save_shortcut(st, hotkey);
        }
    }
    (true, false)
}

fn preferences(page: usize, cfg: Option<&AppConfig>) -> Vec<(String, String)> {
    let voice = cfg.map(|c| &c.voice);
    let mic = voice.and_then(|v| v.input_device.clone()).unwrap_or_else(|| "System default".into());
    let language = voice.map(|v| v.whisper_language.as_str()).unwrap_or("auto");
    match page {
        MIC => {
            let mut rows = vec![
                ("Test for 2 seconds".into(), "Local audio test · no recording saved".into()),
                ("System default".into(), if mic == "System default" { "Selected · Follow Windows settings" } else { "Follow Windows input settings" }.into()),
            ];
            let devices = DEVICES.lock();
            rows.extend(devices.iter().take(7).map(|name|
                (name.clone(), if *name == mic { "Selected" } else { "Use microphone" }.into())));
            let result = MIC_STATUS.lock().clone();
            let state = if MIC_SCAN.load(Ordering::Acquire) { "Looking for inputs…".to_string() }
                else if devices.is_empty() { "No input detected".into() }
                else if mic != "System default" && !devices.contains(&mic) { "Selected device unavailable".into() }
                else { format!("{} inputs detected",devices.len()) };
            rows.push((state, if result.is_empty() { "Access untested · Run the audio test".into() } else { result }));
            rows
        }
        LANGUAGE => LANG_OPTIONS.iter().map(|(tag, label)|
            (label.to_string(), if *tag == language { "Selected".into() } else { tag.to_string() })).collect(),
        DESKTOP => vec![
            ("Show in taskbar".into(), if cfg.is_some_and(|c| c.show_in_taskbar) { "Tray and taskbar" } else { "Tray only" }.into()),
            ("Open at login".into(), if crate::startup::is_launch_at_startup_enabled() { "On" } else { "Off" }.into()),
            ("Reset position".into(), "Move the bar to top center".into()),
            ("Hide bar".into(), "Restore with shortcut or tray icon".into()),
        ],
        _ => vec![
            ("Microphone".into(), mic),
            ("Language".into(), language.into()),
            ("Speech recognition".into(), if INSTALLING.load(Ordering::Acquire) {
                format!("Downloading · {}%", INSTALL_PCT.load(Ordering::Acquire))
            } else { "Handy, Whisper and other local models".into() }),
            ("Listen at launch".into(), if voice.is_some_and(|v| v.always_listening) { "On" } else { "Off" }.into()),
            ("Live conversation".into(), "Google receives audio · text replies".into()),
            ("Local voice input".into(), if voice.is_some_and(|v| v.enabled) { "Enabled" } else { "Off" }.into()),
        ],
    }
}

fn preference_click(page: usize, index: usize, st: &NotchWindowState) -> (bool, bool) {
    match (page,index) {
        (PAGE_VOICE,0) => {
            PAGE.store(MIC, Ordering::Release);
            if MIC_SCAN.swap(true, Ordering::AcqRel) { return (true,false); }
            st.shared.runtime.spawn_blocking(|| {
                *DEVICES.lock() = buadive_voice::list_input_devices();
                MIC_SCAN.store(false, Ordering::Release);
                wake();
            });
        }
        (PAGE_VOICE,1) => PAGE.store(LANGUAGE, Ordering::Release),
        (PAGE_VOICE,2) => PAGE.store(SPEECH, Ordering::Release),
        (PAGE_VOICE,3) => {
            let mut cfg = st.shared.config.write();
            cfg.voice.always_listening = !cfg.voice.always_listening;
            let _ = cfg.save();
        }
        (PAGE_VOICE,4) => PAGE.store(LIVE, Ordering::Release),
        (PAGE_VOICE,5) => return click_access(0.,st),
        (MIC,0) => {
            let device = st.shared.config.read().voice.input_device.clone();
            if MIC_TEST.swap(true, Ordering::AcqRel) { return (true,false); }
            *MIC_STATUS.lock() = "Speak now…".into();
            st.shared.runtime.spawn_blocking(move || {
                let result = buadive_voice::capture::probe_selected_microphone(device.as_deref(),2000);
                *MIC_STATUS.lock() = match result {
                    Ok(report) => {
                        let peak = report.split("peak_rms=").nth(1).and_then(|s| s.split_whitespace().next())
                            .and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.);
                        if peak > 0.001 { "Access confirmed · Signal detected" } else { "Input opened · No signal detected" }
                    }
                    Err(_) => "Test failed · Check input and Windows access",
                }.into();
                MIC_TEST.store(false,Ordering::Release);
                wake();
            });
        }
        (MIC,1..=8) => {
            if MIC_TEST.load(Ordering::Acquire) || MIC_SCAN.load(Ordering::Acquire) { return (true,false); }
            let name = if index == 1 { None } else {
                let Some(name) = DEVICES.lock().get(index-2).cloned() else { return (true,false) };
                Some(name)
            };
            MIC_STATUS.lock().clear();
            let mut cfg = st.shared.config.write();
            cfg.voice.input_device = name.clone();
            let _ = cfg.save();
            st.shared.voice.set_input_device(name);
            toast("Microphone selected");
        }
        (LANGUAGE,_) => if let Some((tag,_)) = LANG_OPTIONS.get(index) {
            let mut cfg = st.shared.config.write();
            cfg.voice.whisper_language = (*tag).into();
            let _ = cfg.save();
            st.shared.voice.reload(cfg.voice.clone());
            PAGE.store(PAGE_VOICE, Ordering::Release);
        }
        (DESKTOP,0) => return click_access(88.,st),
        (DESKTOP,1) => {
            if crate::startup::set_launch_at_startup(!crate::startup::is_launch_at_startup_enabled()).is_err() {
                toast("Windows could not save the login setting");
            }
        }
        (DESKTOP,2) => {
            let mut cfg = st.shared.config.write();
            cfg.bar_x = None;
            cfg.bar_y = None;
            let _ = cfg.save();
            drop(cfg);
            platform::reset_position();
        }
        (DESKTOP,3) => return click_access(132.,st),
        _ => {}
    }
    (true,false)
}

fn click_workflows(page: usize, x: f32, ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let (path, name) = match page {
        PAGE_WORKFLOWS if ry < 44. => {
            FLOW_NAME.lock().clear();
            PAGE.store(RECORD, Ordering::Release);
            return (true, false);
        }
        PAGE_WORKFLOWS => {
            let index = ((ry - 52.) / 42.) as usize;
            if ry >= 52. && index < 4 {
                if let Some(flow) = crate::workflows::list_workflows().get(index) {
                    if let Ok(steps) = crate::workflows::preview_steps(&flow.path) {
                        REVIEW_INDEX.store(0, Ordering::Release);
                        *REVIEW_FLOW.lock() = Some((flow.clone(), steps));
                        PAGE.store(REVIEW, Ordering::Release);
                    }
                }
            }
            return (true, false);
        }
        RECORD if ry < 48. => {
            TYPING_MODE.store(7, Ordering::Release);
            return (true, true);
        }
        RECORD if (100.0..145.0).contains(&ry) => (None, Some(FLOW_NAME.lock().clone())),
        REVIEW => {
            let review = REVIEW_FLOW.lock();
            let Some((flow,steps)) = review.as_ref() else { return (true,false) };
            if (46.0..108.0).contains(&ry) {
                let current = REVIEW_INDEX.load(Ordering::Acquire);
                let next = if x < PANEL_W / 2. { current.saturating_sub(1) } else { (current+1).min(steps.len()-1) };
                REVIEW_INDEX.store(next, Ordering::Release);
                return (true,false);
            }
            if (162.0..198.0).contains(&ry) {
                if crate::workflows::delete_workflow(&flow.path).is_ok() {
                    PAGE.store(PAGE_WORKFLOWS, Ordering::Release);
                }
                return (true,false);
            }
            if !(116.0..158.0).contains(&ry) { return (true,false); }
            (Some(flow.path.clone()),None)
        }
        _ => return (true,false),
    };
    close();
    let shared = Arc::clone(&st.shared);
    st.shared.runtime.spawn(async move {
        let result = crate::workflows::run_raw(&shared.hub, &shared.voice, &shared.harness,
            &shared.config, path.is_none(), path, name).await;
        toast(result.unwrap_or_else(|e| format!("Workflow · {e}")));
        wake();
    });
    (true,false)
}

fn click_more(ry: f32, st: &NotchWindowState) -> (bool, bool) {
    let idx = (ry / ROW_H) as usize;
    match idx {
        0 => PAGE.store(PAGE_COMMANDS, Ordering::Release),
        1 => {
            reset_instructions(st.shared.config.read().custom_instructions.clone());
            PAGE.store(PAGE_INSTRUCTIONS, Ordering::Release);
        }
        2 => {
            let mut cfg = st.shared.config.write();
            cfg.cursor_glide_ms = if cfg.cursor_glide_ms > 220 { 160 } else { 360 };
            let slow = cfg.cursor_glide_ms > 220;
            let _ = cfg.save();
            toast(if slow { "Slower mouse enabled" } else { "Normal mouse speed" });
        }
        3 => {
            let mut cfg = st.shared.config.write();
            cfg.bar_x = None;
            cfg.bar_y = None;
            let _ = cfg.save();
            drop(cfg);
            platform::reset_position();
            toast("Bar snapped back to top-center");
        }
        4 => {
            SETUP.store(false, Ordering::Release);
            PAGE.store(PAGE_WELCOME_1, Ordering::Release);
        }
        5 => PAGE.store(UPDATES, Ordering::Release),
        7 => PAGE.store(DESKTOP, Ordering::Release),
        6 => {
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
        PAGE_YOUR_AI => HEADER_H + 236.0,
        LOCAL | ALL_MODELS | INSTALLED_MODELS => HEADER_H + catalog::height(page),
        ROUTES | KEYS | FORM | RUNTIME | CONSENT | PACKAGE | REMOVE | FORGET | UPDATES => HEADER_H + ROW_H * connections::items(page).len() as f32 + 40.0,
        LIVE => HEADER_H + 118.0,
        PAGE_MODELS => HEADER_H + ROW_H * PAGE_SIZE as f32 + 84.0,
        GROK_CONNECTION => HEADER_H + ROW_H*2. + 12.,
        PAGE_SWITCH_AI => HEADER_H + ROW_H * PAGE_SIZE as f32 + 44.0,
        PAGE_VOICE | LANGUAGE | MIC | DESKTOP => HEADER_H + preferences(page, None).len() as f32 * ROW_H + 28.0,
        SPEECH => HEADER_H + 362.0,
        PAGE_MORE_MODELS => HEADER_H + ROW_H * 5.0 + 14.0,
        PAUSE_APPROVALS => HEADER_H + 206.,
        PAGE_ASK_BEFORE => HEADER_H + 54.0 * 3.0 + 36.0,
        PAGE_ACCESS => HEADER_H + 272.0,
        PAGE_SHORTCUT => HEADER_H + 218.0,
        RECORD => HEADER_H + 155.,
        REVIEW => HEADER_H + 204.,
        PAGE_WORKFLOWS => {
            let count = crate::workflows::list_workflows().len().min(4);
            HEADER_H + 58.0 + (count.max(1) as f32) * 42.0 + 16.0
        }
        PAGE_MORE => HEADER_H + ROW_H * 8.0 + 18.0,
        PAGE_COMMANDS => HEADER_H + ROW_H * 6. + 20.,
        PAGE_INSTRUCTIONS => HEADER_H + 280.,
        PAGE_WELCOME_1 | PAGE_WELCOME_3 => 276.0,
        PAGE_WELCOME_2 | SUMMARY => 308.,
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

    // Translucent GlideForth Midnight/Abyss glass card with Glacier rim
    let mut p = Paint::default();
    let shell = rounded_rect(0.8, PANEL_TOP, width - 1.6, height - 1.0, 18.0)?;
    p.set_color(Color::from_rgba8(13, 28, 55, 251));
    p.anti_alias = true;
    canvas.fill_path(&shell, &p, FillRule::Winding, tr, None);
    p.set_color(Color::from_rgba8(143, 185, 245, 60));
    canvas.stroke_path(&shell, &p, &Stroke { width: 1.0, ..Default::default() }, tr, None);

    let draw_lbl = |c: &mut Pixmap, val: &str, x: f32, y: f32, sz: f32, strong: bool, rgb: (u8, u8, u8)| {
        let face = if strong { bold } else { regular };
        // Respect compact controls while keeping body text legible at 100% DPI.
        let sz = if x <= 36. && sz >= 9.5 {
            sz.max(if strong { 13.5 } else { 12.5 })
        } else { sz };
        let rgb = if rgb == (162, 190, 224) { (192, 211, 238) } else { rgb };
        let clipped = truncate_head(val, face, sz * scale, (width - x - 12.0).max(20.0) * scale);
        draw_text(c, face, &clipped, sz * scale, (x * scale) as i32, ((PANEL_TOP + y) * scale) as i32, rgb);
    };

    // Header
    let title = match page {
        ROUTES => "‹  Change AI",
        FORM => "‹  Connection",
        KEYS => "‹  API key",
        LOCAL | ALL_MODELS | INSTALLED_MODELS => "‹  On this PC",
        CONSENT => "‹  Review download",
        RUNTIME => "‹  Advanced settings",
        PACKAGE => "‹  Model details",
        REMOVE => "‹  Confirm removal",
        FORGET => "‹  Remove API key?",
        LIVE => "‹  Live mode",
        UPDATES => "‹  Updates",
        PAGE_ROOT => "Settings",
        PAGE_YOUR_AI => "‹  Your AI",
        GROK_CONNECTION => "‹  Grok Build",
        PAGE_SWITCH_AI => "‹  Connected apps",
        PAGE_MODELS => "‹  Choose model",
        PAGE_VOICE => "‹  Voice",
        SPEECH => "‹  Speech recognition",
        LANGUAGE => "‹  Language",
        MIC => "‹  Microphone",
        DESKTOP => "‹  Desktop behavior",
        PAGE_MORE_MODELS => "‹  More language packs",
        PAUSE_APPROVALS => "‹  Turn off approvals?",
        PAGE_ASK_BEFORE => "‹  Ask before",
        PAGE_ACCESS => "‹  Access and privacy",
        PAGE_SHORTCUT => "‹  Shortcuts",
        RECORD => "‹  Record a workflow",
        REVIEW => "‹  Review workflow",
        PAGE_WORKFLOWS => "‹  Workflows",
        PAGE_MORE => "‹  More",
        PAGE_COMMANDS => "‹  What you can say",
        PAGE_INSTRUCTIONS => "‹  Instructions",
        _ => "Settings",
    };
    draw_lbl(&mut canvas, title, PAD_X, 28.0, 16.0, true, (240, 246, 255));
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
                draw_lbl(&mut canvas, label, PAD_X, y + 18.0, 14.5, true, (238, 245, 255));
                let summary = match ROOT_ITEMS[i].2 {
                    PAGE_YOUR_AI => format!("{} · {}", cfg.provider.display_name(), current_model_label(cfg)),
                    PAGE_VOICE if !cfg.voice.enabled => "Microphone off".to_string(),
                    PAGE_VOICE if crate::gemini_live::active() => "Live · Google".to_string(),
                    PAGE_VOICE => format!("Local speech · {}", cfg.voice.whisper_language),
                    PAGE_ASK_BEFORE if !cfg.confirm_dialog_enabled => "Optional approvals off".into(),
                    PAGE_ASK_BEFORE if cfg.confirm_risky_only => "Only for sensitive actions".into(),
                    PAGE_ASK_BEFORE => "Every step".into(),
                    PAGE_ACCESS => format!("Capture shield {} · {}", if cfg.exclude_from_capture { "on" } else { "off" },
                        if cfg.show_in_taskbar { "Tray and taskbar" } else { "Tray only" }),
                    PAGE_SHORTCUT => format!("{} · Esc to stop", cfg.hotkeys.toggle_notch),
                    PAGE_WORKFLOWS => format!("{} saved workflows", crate::workflows::list_workflows().len()),
                    _ => (*sub).to_string(),
                };
                let summary = truncate_head(&summary, regular, 12.5 * scale, (width - 56.0) * scale);
                draw_lbl(&mut canvas, &summary, PAD_X, y + 34.0, 12.0, false, (162, 190, 224));
                draw_lbl(&mut canvas, "›", width - 26.0, y + 24.0, 15.5, true, (150, 184, 228));
            }
            let foot = current_toast().unwrap_or_else(|| concat!("GlideForth · v",env!("GLIDE_VERSION")).into());
            draw_lbl(&mut canvas, &foot, PAD_X, height - 10.0, 9.8, false, (124, 162, 206));
        }
        LOCAL | ALL_MODELS | INSTALLED_MODELS => catalog::paint(&mut canvas,scale,page,cfg)?,
        ROUTES | KEYS | FORM | RUNTIME | CONSENT | PACKAGE | REMOVE | FORGET | UPDATES => {
            for (i, (label, hint)) in connections::items(page).iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                if (page == PACKAGE && i == 2) || (page == CONSENT && i == 1) {
                    paint_pill(&mut canvas, tr, 7., PANEL_TOP+y, width-14., ROW_H-1., if hover == i { (38,95,208,255) } else { (31,75,165,255) });
                } else if hover == i || (page == FORM && TYPING_MODE.load(Ordering::Acquire) as usize == i + 3) {
                    paint_pill(&mut canvas, tr, 7., PANEL_TOP + y, width - 14., ROW_H - 2., (40, 78, 136, 210));
                }
                draw_lbl(&mut canvas, label, PAD_X, y + 17., 13., true, (240, 246, 255));
                draw_lbl(&mut canvas, hint, PAD_X, y + 34., 11.6, false, (176, 207, 244));
            }
            draw_lbl(&mut canvas, &connections::note(page), PAD_X, height - 14., 11.5, false, (130, 214, 251));
        }
        PAGE_YOUR_AI => {
            let st_opt = provider_status(&cfg.provider);
            let (note, note_rgb) = provider_note(&cfg.provider, st_opt.as_ref(), cfg);
            // Row 0: Active provider
            draw_lbl(&mut canvas, cfg.account(&cfg.provider).map_or(cfg.provider.display_name(), |a| a.name.as_str()), PAD_X, body_y + 18.0, 12.6, true, (238, 245, 255));
            draw_lbl(&mut canvas, &note, PAD_X, body_y + 33.0, 10.0, false, note_rgb);
            draw_lbl(&mut canvas, "Switch ›", width - 66.0, body_y + 24.0, 11.2, true, (125, 190, 255));

            // Row 1: Active model -> Choose model
            p.set_color(Color::from_rgba8(140, 185, 245, 28));
            if let Some(div) = rounded_rect(PAD_X, PANEL_TOP + body_y + 43.0, width - PAD_X * 2.0, 1.0, 0.5) {
                canvas.fill_path(&div, &p, FillRule::Winding, tr, None);
            }
            let model_name = current_model_label(cfg);
            let model_count = models_for(&cfg.provider).len();
            draw_lbl(&mut canvas, "Model", PAD_X, body_y + 61.0, 11.6, false, (162, 190, 224));
            draw_lbl(&mut canvas, &model_name, PAD_X, body_y + 77.0, 11.8, true, (238, 245, 255));
            let m_badge = format!("{model_count} ›");
            draw_lbl(&mut canvas, &m_badge, width - 48.0, body_y + 69.0, 11.2, true, (125, 190, 255));

            // Row 2: Speed pills (Fast | Balanced | Thorough)
            let is_fast = cfg.realtime_mode || cfg.reasoning_effort == ReasoningEffort::None;
            let is_thorough = !is_fast && matches!(cfg.reasoning_effort, ReasoningEffort::Medium | ReasoningEffort::High | ReasoningEffort::XHigh);
            let is_bal = !is_fast && !is_thorough;
            draw_lbl(&mut canvas, "Live mode", PAD_X, body_y + 105., 13., true, (238,245,255));
            draw_lbl(&mut canvas, if crate::gemini_live::active() { "On · Google" } else { "Off · Gemini audio" }, PAD_X, body_y + 122., 12., false, (158,192,232));
            draw_lbl(&mut canvas, "›", width - 26., body_y + 114., 16., true, (150,184,228));
            let sy = PANEL_TOP + body_y + 138.0;
            let tw = (width - PAD_X * 2.0 - 12.0) / 3.0;
            for (idx, (lbl, active)) in [("Fast", is_fast), ("Balanced", is_bal), ("Thorough", is_thorough)].iter().enumerate() {
                let sx = PAD_X + idx as f32 * (tw + 6.0);
                paint_pill(&mut canvas, tr, sx, sy, tw, 30.0, if *active { (40, 84, 245, 255) } else { (29, 46, 74, 235) });
                let tx = sx + if idx == 0 { 26.0 } else if idx == 1 { 16.0 } else { 14.0 };
                draw_lbl(&mut canvas, lbl, tx, body_y + 157.0, 10.6, *active, (242, 248, 255));
            }

            draw_lbl(&mut canvas, "Manage API keys", PAD_X, body_y + 200., 12., true, (150,205,255));
            if cfg.provider.is_byok() {
                draw_lbl(&mut canvas, "Forget key", width - 98., body_y + 200., 12., false, (255,178,164));
            }
            if let Some(message) = current_toast() {
                draw_lbl(&mut canvas, &message, PAD_X, body_y + 226., 11., false, (185,218,252));
            }
        }
        LIVE => {
            let body_y = body_y - 174.0;
            // Row 4: Live model pills
            let is_g4 = cfg.live_model != "gemini-3.8-live";
            let ly = PANEL_TOP + body_y + 178.0;
            let hw = (width - PAD_X * 2.0 - 8.0) * 0.5;
            paint_pill(&mut canvas, tr, PAD_X, ly, hw, 28.0, if is_g4 { (40, 84, 245, 255) } else { (29, 46, 74, 235) });
            draw_lbl(&mut canvas, "Gemini 4 Live", PAD_X + 16.0, body_y + 196.0, 10.6, is_g4, (242, 248, 255));
            paint_pill(&mut canvas, tr, PAD_X + hw + 8.0, ly, hw, 28.0, if !is_g4 { (40, 84, 245, 255) } else { (29, 46, 74, 235) });
            draw_lbl(&mut canvas, "Gemini 3.8 Live", PAD_X + hw + 20.0, body_y + 196.0, 10.6, !is_g4, (242, 248, 255));

            // Row 5: Live start/stop button
            let live_on = crate::gemini_live::active();
            let by = PANEL_TOP + body_y + 216.0;
            paint_pill(&mut canvas, tr, PAD_X, by, width - PAD_X * 2.0, 34.0, if live_on { (194, 56, 68, 255) } else { (34, 112, 214, 255) });
            draw_lbl(&mut canvas, if live_on { "Stop Live mic" } else { "Start Live mic (text replies)" }, PAD_X + 16.0, body_y + 237.0, 11.6, true, (255, 255, 255));
            let note = if live_on {
                let st = crate::gemini_live::status_note();
                if st.is_empty() { "Mic → Google · No screen sharing".into() } else { st }
            } else {
                current_toast().unwrap_or_else(|| "Voice goes to Google · No screen sharing".into())
            };
            draw_lbl(&mut canvas, &note, PAD_X, body_y + 269.0, 9.6, false, (162, 190, 224));
        }
        GROK_CONNECTION => {
            for (i,(label,kind)) in [("Cursor agent · ACP",ProviderKind::Cursor),("Grok CLI · Session",ProviderKind::Grok)].iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                draw_lbl(&mut canvas,label,PAD_X,y+18.,14.,true,(238,245,255));
                let sub = if cfg.provider == *kind { "Selected" } else { buadive_providers::discovery::command_for_provider(kind) };
                draw_lbl(&mut canvas,sub,PAD_X,y+35.,12.5,false,(185,213,245));
            }
        }
        PAGE_SWITCH_AI => {
            let list = sorted_providers(cfg);
            let pages = list.len().saturating_sub(PAGE_SIZE) + 1;
            let cur_page = SWITCH_PAGE_IDX.load(Ordering::Acquire).min(pages - 1);
            for (i, (kind, st_opt, _)) in list.iter().skip(cur_page).take(PAGE_SIZE).enumerate() {
                let y = body_y + i as f32 * ROW_H;
                let active = cfg.provider == *kind;
                if active {
                    paint_pill(&mut canvas, tr, 8.0, PANEL_TOP + y + 3.0, width - 16.0, ROW_H - 6.0, (46, 106, 196, 95));
                }
                let (note, dot_rgb) = provider_note(kind, st_opt.as_ref(), cfg);
                draw_lbl(&mut canvas, "●", PAD_X, y + 23.0, 9.0, true, dot_rgb);
                draw_lbl(&mut canvas, kind.display_name(), PAD_X + 14.0, y + 18.0, 12.2, true, (238, 245, 255));
                let note = if grok_connection(kind) { format!("Formerly Cursor · {note}") } else { note };
                draw_lbl(&mut canvas, &note, PAD_X + 14.0, y + 33.0, 10.0, false, (162, 190, 224));
                if active {
                    draw_lbl(&mut canvas, "✓", width - 28.0, y + 25.0, 14.0, true, (120, 212, 255));
                }
            }
            let fy = body_y + ROW_H * PAGE_SIZE as f32 + 8.0;
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + fy, 86.0, 26.0, (32, 56, 94, 240));
            draw_lbl(&mut canvas, if PROBING.load(Ordering::Acquire) { "Scanning…" } else { "Refresh" }, PAD_X + 12.0, fy + 17.0, 10.2, true, (226, 238, 255));
            let pg = format!("{}–{} / {}", (cur_page + 1).min(list.len()), (cur_page + PAGE_SIZE).min(list.len()), list.len());
            draw_lbl(&mut canvas, &pg, width * 0.5 - 24.0, fy + 17.0, 10.0, false, (158, 184, 220));
            paint_pill(&mut canvas, tr, width - 82.0, PANEL_TOP + fy, 30.0, 26.0, (29, 46, 74, 235));
            draw_lbl(&mut canvas, "‹", width - 70.0, fy + 18.0, 13.0, true, if cur_page > 0 { (238, 245, 255) } else { (110, 132, 162) });
            paint_pill(&mut canvas, tr, width - 44.0, PANEL_TOP + fy, 30.0, 26.0, (29, 46, 74, 235));
            draw_lbl(&mut canvas, "›", width - 32.0, fy + 18.0, 13.0, true, if cur_page + 1 < pages { (238, 245, 255) } else { (110, 132, 162) });
        }
        PAGE_MODELS => {
            let list = matching_models(&cfg.provider);
            let query = QUERY.lock().clone();
            let text = if TYPING_MODE.load(Ordering::Acquire) == 8 { format!("{query}│") }
                else if query.is_empty() { "Search by model name or ID".into() } else { query };
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 1., width - PAD_X * 2., 34., (22,38,66,245));
            draw_lbl(&mut canvas, &text, PAD_X + 10., body_y + 23., 13., false, (214,228,248));
            let body_y = body_y + 40.;
            if list.is_empty() {
                draw_lbl(&mut canvas, "No matching models", PAD_X, body_y + 25., 13., false, (184,207,235));
            }
            let pages = list.len().saturating_sub(PAGE_SIZE) + 1;
            let cur_page = MODEL_PAGE_IDX.load(Ordering::Acquire).min(pages - 1);
            let cur_id = if cfg.model.trim().is_empty() {
                ""
            } else {
                cfg.model.as_str()
            };
            for (i, m) in list.iter().skip(cur_page).take(PAGE_SIZE).enumerate() {
                let y = body_y + i as f32 * ROW_H;
                let active = cur_id == m.id;
                if active {
                    paint_pill(&mut canvas, tr, 8.0, PANEL_TOP + y + 3.0, width - 16.0, ROW_H - 6.0, (46, 106, 196, 95));
                }
                draw_lbl(&mut canvas, &m.name, PAD_X, y + 18.0, 11.8, true, (238, 245, 255));
                let sub = if m.description.is_empty() { &m.id } else { &m.description };
                draw_lbl(&mut canvas, sub, PAD_X, y + 33.0, 9.8, false, (162, 190, 224));
                if active {
                    draw_lbl(&mut canvas, "✓", width - 28.0, y + 25.0, 14.0, true, (120, 212, 255));
                }
            }
            let fy = body_y + ROW_H * PAGE_SIZE as f32 + 8.0;
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + fy, 86.0, 26.0, (32, 56, 94, 240));
            draw_lbl(&mut canvas, if PROBING.load(Ordering::Acquire) { "Scanning…" } else { "Refresh" }, PAD_X + 12.0, fy + 17.0, 10.2, true, (226, 238, 255));
            let pg = format!("{}–{} / {}", (cur_page + 1).min(list.len()), (cur_page + PAGE_SIZE).min(list.len()), list.len());
            draw_lbl(&mut canvas, &pg, width * 0.5 - 24.0, fy + 17.0, 10.0, false, (158, 184, 220));
            paint_pill(&mut canvas, tr, width - 82.0, PANEL_TOP + fy, 30.0, 26.0, (29, 46, 74, 235));
            draw_lbl(&mut canvas, "‹", width - 70.0, fy + 18.0, 13.0, true, if cur_page > 0 { (238, 245, 255) } else { (110, 132, 162) });
            paint_pill(&mut canvas, tr, width - 44.0, PANEL_TOP + fy, 30.0, 26.0, (29, 46, 74, 235));
            draw_lbl(&mut canvas, "›", width - 32.0, fy + 18.0, 13.0, true, if cur_page + 1 < pages { (238, 245, 255) } else { (110, 132, 162) });
        }
        PAGE_VOICE | LANGUAGE | MIC | DESKTOP => {
            for (i,(label, value)) in preferences(page, Some(cfg)).iter().enumerate() {
                let y = body_y + ROW_H * i as f32;
                if hover == i {
                    paint_pill(&mut canvas, tr, 7., PANEL_TOP + y, width - 14., ROW_H - 2., (40,78,136,210));
                }
                draw_lbl(&mut canvas, label, PAD_X, y+17., 13., true, (239,246,255));
                draw_lbl(&mut canvas, value, PAD_X, y+34., 12., false, (177,205,235));
            }
            let foot = current_toast().unwrap_or_default();
            draw_lbl(&mut canvas, &foot, PAD_X, height-11., 11., false, (148,218,251));
        }
        SPEECH => {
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
                paint_pill(&mut canvas, tr, x, y, cw, 21.0, if sel { (40, 84, 245, 255) } else { (27, 43, 70, 235) });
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
        PAUSE_APPROVALS => {
            for (i,line) in ["GlideForth could send, delete or buy without",
                "asking first. This setting stays off across",
                "restarts until you turn it back on."].iter().enumerate() {
                draw_lbl(&mut canvas,line,PAD_X,body_y+23.+21.*i as f32,13.5,false,(238,245,255));
            }
            for (i,label) in ["Turn off approvals","Keep current settings"].iter().enumerate() {
                let y = body_y+100.+i as f32*48.;
                paint_pill(&mut canvas,tr,14.,PANEL_TOP+y,332.,40.,if i==0 {(85,38,55,255)} else {(33,78,163,255)});
                draw_lbl(&mut canvas,label,28.,y+25.,14.,true,(248,249,255));
            }
        }
        PAGE_ASK_BEFORE => {
            let opts = [
                ("Only when it matters", "Suggested · sending, deleting, buying", cfg.confirm_dialog_enabled && cfg.confirm_risky_only),
                ("Every click & keystroke", "Slower · you approve each step", cfg.confirm_dialog_enabled && !cfg.confirm_risky_only),
                ("Off", "Skip optional approvals across sessions", !cfg.confirm_dialog_enabled),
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
            let items: [(&str, String, (u8, u8, u8), Option<&str>); 6] = [
                (
                    "Microphone",
                    if cfg.voice.enabled { "Voice enabled".into() } else { "Off".into() },
                    if cfg.voice.enabled { (132, 224, 184) } else { (176, 192, 214) },
                    Some(if cfg.voice.enabled { "ON" } else { "OFF" }),
                ),
                (
                    "Hide from recordings",
                    if cfg.exclude_from_capture { "Requested for compatible capture apps".into() } else { "Visible in screen recordings".into() },
                    if cfg.exclude_from_capture { (132, 224, 184) } else { (148, 200, 255) },
                    Some(if cfg.exclude_from_capture { "ON" } else { "OFF" }),
                ),
                (
                    "Show in taskbar",
                    if cfg.show_in_taskbar { "Click taskbar to hide/show · Close quits".into() } else { "Tray icon only".into() },
                    if cfg.show_in_taskbar { (132, 224, 184) } else { (176, 192, 214) },
                    Some(if cfg.show_in_taskbar { "ON" } else { "OFF" }),
                ),
                (
                    "Hide bar now",
                    "Use hotkey or tray icon to restore".into(),
                    (148, 196, 250),
                    Some("Hide"),
                ),
                (
                    "Cloud sharing",
                    if crate::gemini_live::active() { "Mic → Google Live".into() } else { "Requests follow your selected provider".into() },
                    (162, 190, 224),
                    None,
                ),
                (
                    "Sensitive apps",
                    "Pause before opening private information".into(),
                    (132, 224, 184),
                    None,
                ),
            ];
            for (i, (title, val, col, badge)) in items.iter().enumerate() {
                let y = body_y + i as f32 * 44.0;
                draw_lbl(&mut canvas, title, PAD_X, y + 18.0, 11.8, true, (238, 245, 255));
                draw_lbl(&mut canvas, val, PAD_X, y + 33.0, 9.6, false, *col);
                if let Some(b) = badge {
                    let is_on = *b == "ON";
                    paint_pill(&mut canvas, tr, width - 54.0, PANEL_TOP + y + 11.0, 40.0, 22.0, if is_on { (32, 116, 86, 240) } else { (32, 54, 88, 235) });
                    draw_lbl(&mut canvas, b, width - 45.0, y + 26.0, 9.4, true, (240, 248, 255));
                }
            }
        }
        PAGE_SHORTCUT => {
            draw_lbl(&mut canvas, "Choose hotkey", PAD_X, body_y + 18.0, 11.2, false, (162, 190, 224));
            for (i, (key, label)) in SHORTCUT_PRESETS.iter().enumerate() {
                let y = body_y + 28.0 + i as f32 * 40.0;
                let active = cfg.hotkeys.toggle_notch.eq_ignore_ascii_case(key);
                paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + y, width - PAD_X * 2.0, 32.0, if active { (40, 84, 245, 235) } else { (27, 43, 70, 235) });
                draw_lbl(&mut canvas, label, PAD_X + 12.0, y + 20.0, 11.5, active, (238, 245, 255));
                if active {
                    draw_lbl(&mut canvas, "✓", width - 36.0, y + 21.0, 12.5, true, (244, 250, 255));
                }
            }
            let hint = if CAPTURING.load(Ordering::Acquire) { "Press a shortcut · Esc to cancel".into() }
                else { format!("Change · {}",cfg.hotkeys.toggle_notch) };
            draw_lbl(&mut canvas, &hint, PAD_X, body_y + 169., 13., true, (135,210,255));
            draw_lbl(&mut canvas, &current_toast().unwrap_or_else(|| "Esc stops an active task".into()), PAD_X, height - 12., 11.5, false, (176,201,232));
        }
        RECORD => {
            let label = FLOW_NAME.lock().clone();
            draw_lbl(&mut canvas, "Workflow name", PAD_X, body_y + 14., 12., true, (235,244,255));
            draw_lbl(&mut canvas, if label.is_empty() { "Optional · click to type" } else { &label }, PAD_X, body_y + 36., 13., false, (165,210,255));
            draw_lbl(&mut canvas, "Switch to the target app within 4 seconds.", PAD_X, body_y + 68., 12., false, (211,229,255));
            draw_lbl(&mut canvas, "Record control changes for 15 s · Esc cancels", PAD_X, body_y + 88., 12., false, (211,229,255));
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 100., width-28., 42., (46,96,224,255));
            draw_lbl(&mut canvas, "Start countdown", PAD_X+12., body_y + 126., 14., true, (255,255,255));
        }
        REVIEW => {
            if let Some((flow,steps)) = REVIEW_FLOW.lock().as_ref() {
                let i = REVIEW_INDEX.load(Ordering::Acquire).min(steps.len()-1);
                draw_lbl(&mut canvas, &flow.label, PAD_X, body_y + 16., 13., true, (240,245,255));
                draw_lbl(&mut canvas, &flow.process, PAD_X, body_y + 35., 12., false, (170,210,244));
                draw_lbl(&mut canvas, &steps[i], PAD_X, body_y + 63., 13., true, (220,240,255));
                draw_lbl(&mut canvas, &format!("‹ Previous         {} / {}         Next ›", i+1,steps.len()), PAD_X, body_y + 93., 13., true, (158,205,255));
                draw_lbl(&mut canvas, "Replay · focus the app within 4 s", PAD_X, body_y + 141., 13., true, (143,224,207));
                draw_lbl(&mut canvas, "Delete workflow", PAD_X, body_y + 184., 13., true, (250,159,152));
            }
        }
        PAGE_WORKFLOWS => {
            let status = crate::workflows::status();
            paint_pill(&mut canvas, tr, PAD_X, PANEL_TOP + body_y + 8.0, width - PAD_X * 2.0, 34.0, if status.is_some() { (194, 56, 68, 255) } else { (44, 108, 206, 240) });
            draw_lbl(&mut canvas, status.unwrap_or("Record a workflow"), PAD_X + 12.0, body_y + 29.0, 11.5, true, (255, 255, 255));
            let list = crate::workflows::list_workflows();
            if list.is_empty() {
                draw_lbl(&mut canvas, "No saved workflows yet.", PAD_X, body_y + 72.0, 11.2, false, (162, 190, 224));
            } else {
                for (i, wf) in list.iter().take(4).enumerate() {
                    let y = body_y + 52.0 + i as f32 * 42.0;
                    draw_lbl(&mut canvas, &wf.label, PAD_X, y + 17.0, 11.5, true, (238, 245, 255));
                    draw_lbl(&mut canvas, &format!("{} steps · review before replay", wf.steps), PAD_X, y + 32.0, 9.8, false, (162, 190, 224));
                    draw_lbl(&mut canvas, "›", width - 26.0, y + 23.0, 14.0, true, (210, 160, 168));
                }
            }
        }
        PAGE_MORE => {
            let slow = cfg.cursor_glide_ms > 220;
            let items = [
                ("What you can say", "Quick voice examples"),
                ("Instructions", if cfg.custom_instructions.is_empty() { "Add preferences" } else { "Edit saved notes" }),
                ("Slower mouse", if slow { "On — easy to follow" } else { "Off — faster pointer" }),
                ("Reset bar position", "Snap back to top-center"),
                ("Run welcome setup again", "Re-open onboarding cards"),
                ("Updates", concat!("GlideForth · ",env!("GLIDE_VERSION"))),
                ("Quit GlideForth", "Exit tray & floating bar"),
                ("Desktop behavior", "Taskbar, login and position"),
            ];
            for (i, (label, sub)) in items.iter().enumerate() {
                let y = body_y + i as f32 * ROW_H;
                draw_lbl(&mut canvas, label, PAD_X, y + 18.0, 12.4, true, if i == 6 { (255, 168, 168) } else { (238, 245, 255) });
                draw_lbl(&mut canvas, sub, PAD_X, y + 33.0, 10.0, false, (162, 190, 224));
            }
        }
        PAGE_COMMANDS => {
            for (i,(say,desc)) in [
                ("Hide the GlideForth bar", "Local · Hide the floating controls"),
                ("Show the GlideForth bar", "Local · Restore the bar"),
                ("Stop listening", "Local · Turn off voice input"),
                ("Open Notepad and write a summary", "AI · Open an app and create text"),
                ("Actually, use bullet points", "AI · Change the task while it runs"),
                ("Esc", "Keyboard · Stop the current task"),
            ].iter().enumerate() {
                let y = body_y + 6.0 + i as f32 * ROW_H;
                draw_lbl(&mut canvas, say, PAD_X, y+17., 14., true, (238,245,255));
                draw_lbl(&mut canvas, desc, PAD_X, y+35., 12.5, false, (186,210,245));
            }
        }
        PAGE_INSTRUCTIONS => {
            let editing = TYPING_MODE.load(Ordering::Acquire)==2;
            let mut text = INPUT_TEXT.lock().clone();
            let count = text.chars().count();
            if editing {
                let range = NOTES_SELECTION.lock().range();
                if range.is_empty() { text.insert(range.start,'│'); }
                else { text.insert(range.end,'⟧'); text.insert(range.start,'⟦'); }
            } else if text.is_empty() { text = "Add preferences for future tasks…".into(); }
            paint_pill(&mut canvas,tr,14.,PANEL_TOP+body_y+8.,332.,183.,if editing {(26,52,90,255)} else {(20,39,68,255)});
            let mut lines = vec![String::new()];
            let mut line_width = 0.;
            let mut caret_line = 0;
            for ch in text.chars() {
                let advance = char_advance(regular,ch,13.5*scale);
                if ch=='\n' || line_width+advance > 304.*scale {
                    lines.push(String::new());
                    line_width = 0.;
                }
                if ch=='│' || ch=='⟦' { caret_line = lines.len()-1; }
                if ch!='\n' { lines.last_mut()?.push(ch); line_width+=advance; }
            }
            let offset = if editing { caret_line.saturating_sub(7) } else { 0 };
            for (i,line) in lines.iter().skip(offset).take(8).enumerate() {
                draw_lbl(&mut canvas,line,26.,body_y+31.+i as f32*20.,13.5,false,(227,239,255));
            }
            let note = current_toast().filter(|s| s.starts_with("Save failed")).unwrap_or_else(|| format!("{count} / 320   ·   Enter for a new line"));
            draw_lbl(&mut canvas,&note,16.,body_y+212.,12.5,false,(187,212,243));
            for (x,w,label,rgb) in [(14.,129.,"Cancel",(32,56,88,255)),(153.,193.,"Save instructions",(38,88,219,255))] {
                paint_pill(&mut canvas,tr,x,PANEL_TOP+body_y+224.,w,40.,rgb);
                draw_lbl(&mut canvas,label,x+25.,body_y+249.,14.,true,(248,250,255));
            }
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

/// Setup card with a faceted wing, kept clear of the controls.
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
    // GlideForth Midnight sky base
    p.set_color(Color::from_rgba8(5, 14, 36, 250));
    c.fill_path(&shell, &p, FillRule::Winding, tr, None);

    if page == PAGE_WELCOME_1 {
        for (points, shade) in [
            ([(194.,82.),(307.,27.),(239.,75.)], (96,216,255)),
            ([(239.,75.),(307.,27.),(261.,81.)], (61,132,255)),
            ([(222.,96.),(239.,75.),(261.,81.)], (44,78,215)),
            ([(222.,96.),(261.,81.),(242.,94.)], (100,168,255)),
        ] {
            let mut facet = PathBuilder::new();
            facet.move_to(points[0].0, PANEL_TOP + points[0].1);
            for (x,y) in &points[1..] { facet.line_to(*x, PANEL_TOP + *y); }
            facet.close();
            p.set_color_rgba8(shade.0,shade.1,shade.2,255);
            c.fill_path(&facet.finish()?, &p, FillRule::Winding, tr, None);
        }
    }
    p.set_color_rgba8(145,190,244,65);
    c.stroke_path(&shell, &p, &Stroke { width: 1.2, ..Default::default() }, tr, None);

    let txt = |canvas: &mut Pixmap, s: &str, x: f32, y: f32, sz: f32, strong: bool, rgb: (u8, u8, u8)| {
        let f = if strong { bold } else { regular };
        let clipped = truncate_head(s, f, sz * scale, (width - x - 14.0).max(20.0) * scale);
        draw_text(canvas, f, &clipped, sz * scale, (x * scale) as i32, ((PANEL_TOP + y) * scale) as i32, rgb);
    };
    txt(c, "×", width - 26.0, 24.0, 16.0, true, (176, 200, 232));

    match page {
        PAGE_WELCOME_1 => {
            let logo = bua_logo_pixmap();
            let ls = (44.0 * scale) / logo.width() as f32;
            c.draw_pixmap(
                0,
                0,
                logo.as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..PixmapPaint::default()
                },
                Transform::from_scale(ls, ls).post_translate(18.0 * scale, (PANEL_TOP + 22.0) * scale),
                None,
            );
            txt(c, "GlideForth", 18.0, 96.0, 22.0, true, (245, 249, 255));
            txt(c, "Your intent. Effortless execution.", 18.0, 121.0, 12.6, true, (73, 222, 255));
            txt(c, "Drag the left emblem to move the bar.", 18.0, 148.0, 11.0, false, (206, 224, 248));
            txt(c, "Choose where to send requests. Esc stops a task.", 18.0, 166.0, 11.0, false, (182, 206, 236));
            paint_pill(c, tr, 18.0, PANEL_TOP + 222.0, width - 36.0, 36.0, (40, 84, 245, 255));
            txt(c, "Get started", width * 0.5 - 34.0, 244.0, 12.6, true, (255, 255, 255));
        }
        PAGE_WELCOME_2 => {
            txt(c, "Choose your AI", 18.0, 28.0, 18.0, true, (244, 248, 255));
            txt(c, "You can switch anytime in Settings.", 18., 49., 12.5, false, (195,214,244));
            let best = sorted_providers(cfg).into_iter().find(|(_,st,_)| st.as_ref()
                .is_some_and(|p| p.installed && p.signed_in == Some(true) && p.needs_update().is_none()));
            let available = best.map(|(kind,_,_)| format!("{} signed in · usage may apply",kind.display_name()));
            for (i,(title,hint)) in connections::OPTIONS.iter().enumerate() {
                let y = 62.+i as f32*48.;
                let note = if i==0 { available.as_deref().unwrap_or(hint) } else { hint };
                paint_pill(c,tr,18.,PANEL_TOP+y,width-36.,44.,if i==0 && available.is_some() { (32,73,130,255) } else { (26,47,81,255) });
                txt(c,title,30.,y+18.,14.,true,(244,248,255));
                txt(c,note,30.,y+35.,12.5,false,(191,215,248));
            }
            txt(c,"‹  Back",18.,286.,13.,true,(173,213,255));
            txt(c,"Skip for now ›",232.,286.,13.,true,(173,213,255));
        }
        SUMMARY => {
            txt(c,"Review your setup",18.,30.,19.,true,(248,250,255));
            let state = provider_note(&cfg.provider,provider_status(&cfg.provider).as_ref(),cfg).0;
            let speech = if INSTALLING.load(Ordering::Acquire) {
                format!("Installing · {}%",INSTALL_PCT.load(Ordering::Acquire))
            } else if !cfg.voice.enabled { "Voice disabled".into() }
            else if crate::install::voice_runtime_ready(&cfg.voice) && std::path::Path::new(&cfg.voice.stt_model_path).is_file() {
                SpeechModel::from_path(&cfg.voice.stt_model_path).label().to_string()
            } else { "Voice needs setup".into() };
            txt(c,&format!("AI   ·   {}",cfg.provider.display_name()),18.,62.,14.,true,(240,246,255));
            txt(c,&state,18.,82.,12.5,false,(186,212,246));
            txt(c,&speech,18.,112.,14.,true,(240,246,255));
            txt(c,&format!("Language preference   ·   {}",cfg.voice.whisper_language),18.,132.,12.5,false,(186,212,246));
            txt(c,"Press Esc to stop an active task.",18.,165.,13.5,true,(206,227,255));
            paint_pill(c,tr,18.,PANEL_TOP+196.,324.,42.,(27,57,99,255));
            let sample = if PRACTICED.load(Ordering::Acquire) { "Recognized locally · No AI request" } else { "Test locally · Show the GlideForth bar" };
            txt(c,sample,28.,222.,13.,true,(185,227,255));
            txt(c,"‹  Back",18.,279.,13.,true,(173,213,255));
            paint_pill(c,tr,110.,PANEL_TOP+254.,232.,40.,(38,88,218,255));
            txt(c,"Finish setup",176.,279.,14.,true,(255,255,255));
        }
        _ => {
            txt(c, "Choose your voice", 18.0, 28.0, 18.0, true, (244, 248, 255));
            let handy = SpeechModel::ParakeetTdt.installed_path().is_some();
            let sub = if handy {
                "Handy found. Select it to reuse the model."
            } else {
                "Whisper supports Hindi, Hinglish & 99 langs."
            };
            let progress = format!("Installing voice · {}%",INSTALL_PCT.load(Ordering::Acquire));
            let sub = if INSTALLING.load(Ordering::Acquire) { &progress } else { sub };
            txt(c, sub, 18.0, 48.0, 12.5, false, if handy { (126, 232, 186) } else { (176, 204, 238) });
            for (i, &model) in SpeechModel::PRIMARY.iter().enumerate() {
                let y = PANEL_TOP + 64.0 + i as f32 * 38.0;
                let has = model.installed_path().is_some();
                paint_pill(c, tr, 18.0, y, width - 36.0, 33.0, if has { (24, 92, 74, 235) } else { (28, 48, 84, 235) });
                txt(c, model.label(), 28.0, 85.0 + i as f32 * 38.0, 13.0, true, (240, 246, 255));
                let badge = if has {
                    if crate::install::voice_runtime_ready(&cfg.voice) { "Ready" } else { "Reuse" }
                } else {
                    "Download"
                };
                txt(c, badge, width - 78.0, 85.0 + i as f32 * 38.0, 11.5, true, if has { (130, 240, 192) } else { (150, 196, 250) });
            }
            txt(c,"‹  Back",18.,251.,13.,true,(173,213,255));
            paint_pill(c, tr, 110.0, PANEL_TOP + 226.0, 232., 40.0, (40, 84, 245, 255));
            txt(c, "Review setup", 172., 251., 14., true, (255, 255, 255));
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
        ("connections", ROUTES),
        ("api-keys", KEYS),
        ("server", FORM),
        ("local", LOCAL),
        ("all-models", ALL_MODELS),
        ("installed", INSTALLED_MODELS),
        ("runtime", RUNTIME),
        ("consent", CONSENT),
        ("package", PACKAGE),
        ("live", LIVE),
        ("updates", UPDATES),
        ("switch-ai", PAGE_SWITCH_AI),
        ("grok-connection", GROK_CONNECTION),
        ("models", PAGE_MODELS),
        ("voice", PAGE_VOICE),
        ("speech", SPEECH),
        ("microphone", MIC),
        ("language", LANGUAGE),
        ("desktop", DESKTOP),
        ("more-models", PAGE_MORE_MODELS),
        ("ask-before", PAGE_ASK_BEFORE),
        ("approvals-off", PAUSE_APPROVALS),
        ("access", PAGE_ACCESS),
        ("shortcut", PAGE_SHORTCUT),
        ("workflows", PAGE_WORKFLOWS),
        ("record", RECORD),
        ("more", PAGE_MORE),
        ("commands", PAGE_COMMANDS),
        ("instructions", PAGE_INSTRUCTIONS),
        ("welcome-1", PAGE_WELCOME_1),
        ("welcome-2", PAGE_WELCOME_2),
        ("welcome-3", PAGE_WELCOME_3),
        ("setup-summary", SUMMARY),
    ];
    // Deterministic fixtures, independent of the CI runner hardware.
    for (name, memory) in [("low-memory",Some((1400,0))), ("unknown-memory",None)] {
        connections::preview_memory(memory);
        paint(bar,scale,&cfg,LOCAL).ok_or_else(|| anyhow!("Could not render {name}"))?
            .save_png(format!("{stem}-{name}.png"))?;
    }
    connections::preview_memory(Some((7200,0)));
    for (name, page) in shots {
        paint(bar, scale, &cfg, page)
            .ok_or_else(|| anyhow!("Could not render {name}"))?
            .save_png(format!("{stem}-{name}.png"))?;
    }
    Ok(())
}
