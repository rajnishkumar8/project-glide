#![cfg_attr(windows, windows_subsystem = "windows")]
mod backdrop;
mod codex;
#[cfg(windows)]
mod local;
mod plan;
#[cfg(all(test, windows))]
mod subscription_test;
mod voice;

use eframe::egui;
use egui::{Color32 as Color, CornerRadius, Frame, Pos2, Rect, RichText as Text, Stroke, Vec2};
#[cfg(any(windows, test))]
use glide_core::agent::Evidence;
use glide_core::agent::{Decision, Task, Tool};
use glide_core::provider::*;
#[cfg(windows)]
use glide_core::voice::{VoiceMode, VoiceState};
use glide_core::voice::VoiceSession;
use serde_json::{json, Value};
use std::{io::Read, sync::mpsc, time::Duration};

const SERVICES: [(&str, &str, &str, &str); 6] = [
    (
        "Ollama",
        "http://127.0.0.1:11434/v1/chat/completions",
        "Local",
        "ollama",
    ),
    (
        "OpenAI",
        "https://api.openai.com/v1/chat/completions",
        "API",
        "openai",
    ),
    (
        "Groq",
        "https://api.groq.com/openai/chat/completions",
        "API",
        "groq",
    ),
    ("Custom", "", "API", "custom"),
    ("Codex · ChatGPT", "", "Account", "codex"),
    ("OpenCode", "", "Account", "opencode"),
];

#[derive(Default, Clone)]
struct Account {
    model: String,
    key: String,
    endpoint: String,
    selected: bool,
    #[cfg_attr(not(windows), allow(dead_code))]
    saved_in_vault: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Screen {
    #[default]
    SetupChooseAi,
    SetupConfigure,
    SetupVoice,
    Bar,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum SetupChoice {
    #[default]
    Account,
    Local,
    ApiKey,
    CustomServer,
}

struct Palette {
    glass: Color,
    glass_hover: Color,
    glass_strong: Color,
    border: Color,
    hero: Color,
    hero_badge: Color,
    text: Color,
    muted: Color,
    accent: Color,
    accent_dim: Color,
    white_btn: Color,
    white_btn_ink: Color,
    ok: Color,
    warn: Color,
    danger: Color,
    danger_bg: Color,
}

impl Palette {
    fn dark() -> Self {
        Self {
            glass: Color::from_rgba_unmultiplied(20, 38, 58, 200),
            glass_hover: Color::from_rgba_unmultiplied(30, 56, 84, 220),
            glass_strong: Color::from_rgba_unmultiplied(15, 28, 44, 232),
            border: Color::from_rgba_unmultiplied(148, 190, 224, 52),
            hero: Color::from_rgb(29, 118, 232),
            hero_badge: Color::from_rgba_unmultiplied(255, 255, 255, 42),
            text: Color::from_rgb(242, 247, 252),
            muted: Color::from_rgb(176, 198, 218),
            accent: Color::from_rgb(52, 211, 180),
            accent_dim: Color::from_rgba_unmultiplied(45, 212, 191, 38),
            white_btn: Color::from_rgb(242, 247, 252),
            white_btn_ink: Color::from_rgb(12, 26, 40),
            ok: Color::from_rgb(52, 211, 153),
            warn: Color::from_rgb(251, 191, 36),
            danger: Color::from_rgb(248, 113, 113),
            danger_bg: Color::from_rgba_unmultiplied(248, 113, 113, 34),
        }
    }

    fn light() -> Self {
        Self {
            glass: Color::from_rgba_unmultiplied(255, 255, 255, 215),
            glass_hover: Color::from_rgba_unmultiplied(238, 246, 252, 235),
            glass_strong: Color::from_rgba_unmultiplied(255, 255, 255, 242),
            border: Color::from_rgba_unmultiplied(30, 58, 86, 42),
            hero: Color::from_rgb(22, 110, 224),
            hero_badge: Color::from_rgba_unmultiplied(255, 255, 255, 58),
            text: Color::from_rgb(16, 30, 44),
            muted: Color::from_rgb(80, 102, 124),
            accent: Color::from_rgb(13, 148, 136),
            accent_dim: Color::from_rgba_unmultiplied(13, 148, 136, 30),
            white_btn: Color::from_rgb(16, 30, 44),
            white_btn_ink: Color::WHITE,
            ok: Color::from_rgb(5, 150, 105),
            warn: Color::from_rgb(180, 110, 8),
            danger: Color::from_rgb(220, 38, 38),
            danger_bg: Color::from_rgba_unmultiplied(220, 38, 38, 24),
        }
    }
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    let p = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = Color::TRANSPARENT;
    visuals.window_fill = p.glass_strong;
    visuals.extreme_bg_color = p.glass_strong;
    visuals.faint_bg_color = p.glass;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent_dim;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.inactive.bg_fill = p.glass;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);
    visuals.widgets.hovered.bg_fill = p.glass_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);
    visuals.widgets.active.bg_fill = p.glass_hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);
    ctx.set_visuals(visuals);
    ctx.style_mut(|s| {
        s.spacing.button_padding = egui::vec2(12.0, 8.0);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
    });
}

fn frosted(p: &Palette, pad: i8) -> Frame {
    Frame::new()
        .fill(p.glass)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(pad)
}

fn frosted_strong(p: &Palette, pad: i8) -> Frame {
    Frame::new()
        .fill(p.glass_strong)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(pad)
}

fn check_dot(ui: &mut egui::Ui, ok: bool, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
    let c = rect.center();
    if ok {
        ui.painter().circle_filled(c, 10.5, p.ok);
        let pts = [
            Pos2::new(c.x - 4.5, c.y + 0.2),
            Pos2::new(c.x - 1.2, c.y + 3.6),
            Pos2::new(c.x + 4.8, c.y - 3.3),
        ];
        ui.painter().line_segment(
            [pts[0], pts[1]],
            Stroke::new(2.0_f32, Color::from_rgb(8, 28, 22)),
        );
        ui.painter().line_segment(
            [pts[1], pts[2]],
            Stroke::new(2.0_f32, Color::from_rgb(8, 28, 22)),
        );
    } else {
        ui.painter()
            .circle_stroke(c, 10.0, Stroke::new(1.6_f32, p.muted));
    }
}

fn pill_btn<'a>(label: &str, fg: Color, bg: Color, border: Stroke) -> egui::Button<'a> {
    egui::Button::new(Text::new(label).size(13.0).strong().color(fg))
        .fill(bg)
        .stroke(border)
        .corner_radius(CornerRadius::same(12))
        .min_size(egui::vec2(0.0, 34.0))
}

fn cta_btn<'a>(label: &str, p: &Palette) -> egui::Button<'a> {
    egui::Button::new(Text::new(label).size(13.5).strong().color(p.white_btn_ink))
        .fill(p.white_btn)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(12))
        .min_size(egui::vec2(124.0, 40.0))
}

fn probe_ollama_models() -> Vec<String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_millis(900))
        .build();
    let Ok(resp) = agent.get("http://127.0.0.1:11434/api/tags").call() else {
        return Vec::new();
    };
    let Ok(body) = resp.into_json::<Value>() else {
        return Vec::new();
    };
    body["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["name"].as_str().map(String::from))
                .take(12)
                .collect()
        })
        .unwrap_or_default()
}

fn endpoint(raw: &str) -> Result<String, &'static str> {
    let u = url::Url::parse(raw.trim()).map_err(|_| "Enter a full chat completions URL")?;
    let local = matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
        || u.query().is_some()
        || !(u.scheme() == "https" || (local && u.scheme() == "http"))
    {
        return Err("Use HTTPS or loopback HTTP without embedded credentials or query parameters");
    }
    Ok(u.into())
}

struct Client {
    endpoint: String,
    service: usize,
    key: String,
}

fn decode(reader: impl Read) -> Result<String, &'static str> {
    let mut data = Vec::new();
    reader
        .take(1048577)
        .read_to_end(&mut data)
        .map_err(|_| "Read failed")?;
    if data.len() > 1048576 {
        return Err("Response too large");
    }
    let body: Value = serde_json::from_slice(&data).map_err(|_| "Invalid JSON")?;
    body["choices"][0]["message"]["content"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .ok_or("No text in response")
}

impl TextProvider for Client {
    type Error = &'static str;
    fn complete(&mut self, profile: &Profile, prompt: &str) -> Result<String, Self::Error> {
        let (name, url, _, _) = SERVICES[self.service];
        if profile.id != name || profile.model.provider != name {
            return Err("Account mismatch");
        }
        let url = if self.service == 3 {
            endpoint(&self.endpoint)?
        } else {
            url.to_owned()
        };
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_secs(60))
            .build();
        let mut req = agent.post(&url);
        if self.service != 0 && (self.service != 3 || !self.key.is_empty()) {
            if !self.key.bytes().all(|b| b.is_ascii_graphic()) || self.key.is_empty() {
                return Err("Check your API key");
            }
            req = req.set("Authorization", &format!("Bearer {}", self.key));
        }
        let result = req
            .send_json(json!({
                "model": profile.model.model, "stream": false,
                "messages": [{"role": "user", "content": prompt}]
            }))
            .map_err(|e| match e {
                ureq::Error::Status(401 | 403, _) => "Access denied. Check your key and model.",
                ureq::Error::Status(429, _) => "Quota or rate limit reached.",
                ureq::Error::Status(400 | 404, _) => "Check the model ID and endpoint.",
                _ => "Request failed. Check the service or connection.",
            })?;
        if result.status() != 200 {
            return Err("Unexpected response");
        }
        decode(result.into_reader())
    }
}

fn ask(mut client: Client, model: String, prompt: String, paid: bool) -> Result<String, String> {
    let name = SERVICES[client.service].0;
    let local = client.service == 0;
    let profile = Profile {
        id: name.into(),
        available: true,
        free_quota_verified: false,
        connection: if local {
            Connection::SelfHosted
        } else {
            Connection::ApiKey
        },
        model: ModelDescriptor {
            provider: name.into(),
            model,
            capabilities: vec![Capability::Text],
            pricing: if local {
                Pricing::SelfHosted
            } else {
                Pricing::Paid
            },
        },
    };
    let route = Route {
        required: &[Capability::Text],
        accounts: &[name],
        cost: if paid {
            CostPolicy::AllowPaid
        } else {
            CostPolicy::FreeOnly
        },
    };
    route
        .complete_text(&[profile], &mut client, &prompt)
        .map_err(|e| match e {
            TextError::Provider(s) => s.to_owned(),
            _ => "Request blocked by routing policy".into(),
        })
}

struct Glide {
    service: usize,
    accounts: [Account; 6],
    cancel: glide_core::input::Stop,
    since: Option<std::time::Instant>,
    paid: bool,
    screen: Screen,
    setup_choice: SetupChoice,
    show_settings: bool,
    dark_mode: bool,
    planning: bool,
    proposal: Vec<String>,
    task: Task,
    next_action: Option<Decision>,
    local_followup: bool,
    voice_session: VoiceSession,
    #[cfg(windows)]
    voice_mgr: voice::VoiceManager,
    #[cfg(windows)]
    run: Option<Run>,
    prompt: String,
    answer: String,
    status: String,
    copied_flash: Option<std::time::Instant>,
    overlay: bool,
    pending: Vec<(&'static str, mpsc::Receiver<Result<String, String>>)>,
    // Hardware & local model discovery
    ram_gb: u64,
    disk_gb: f64,
    ollama_models: Vec<String>,
    ollama_probe: Option<mpsc::Receiver<Vec<String>>>,
}

impl Default for Glide {
    fn default() -> Self {
        Self {
            service: 0,
            accounts: Default::default(),
            cancel: glide_core::input::Stop::default(),
            since: None,
            paid: false,
            screen: Screen::SetupChooseAi,
            setup_choice: SetupChoice::Account,
            show_settings: false,
            dark_mode: true,
            planning: false,
            proposal: Vec::new(),
            task: Task::default(),
            next_action: None,
            local_followup: false,
            voice_session: VoiceSession::default(),
            #[cfg(windows)]
            voice_mgr: voice::VoiceManager::default(),
            #[cfg(windows)]
            run: None,
            prompt: String::new(),
            answer: String::new(),
            status: String::new(),
            copied_flash: None,
            overlay: false,
            pending: Vec::new(),
            ram_gb: 0,
            disk_gb: 0.0,
            ollama_models: Vec::new(),
            ollama_probe: None,
        }
    }
}

impl Glide {
    fn refresh_hardware(&mut self) {
        #[cfg(windows)]
        {
            self.ram_gb = glide_platform_windows::system::total_memory_gb();
            let dir = glide_platform_windows::transcribe::glide_models_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("C:\\"));
            self.disk_gb = glide_platform_windows::system::free_disk_gb(&dir);
        }
        let (tx, rx) = mpsc::channel();
        self.ollama_probe = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(probe_ollama_models());
        });
    }

    fn poll_hardware(&mut self) {
        if let Some(rx) = &self.ollama_probe {
            if let Ok(models) = rx.try_recv() {
                self.ollama_models = models;
                if self.accounts[0].model.trim().is_empty() {
                    if let Some(first) = self.ollama_models.first() {
                        self.accounts[0].model = first.clone();
                    }
                }
                self.ollama_probe = None;
            }
        }
    }

    #[cfg(windows)]
    fn load_saved_keys(&mut self) {
        use glide_core::credentials::CredentialStore;
        let store = glide_platform_windows::credentials::WindowsCredentialStore;
        for (i, (_, _, _, slug)) in SERVICES.iter().enumerate() {
            if !(1..=3).contains(&i) {
                continue;
            }
            if let Ok(Some(key)) = store.load(slug) {
                self.accounts[i].key = key;
                self.accounts[i].saved_in_vault = true;
            }
        }
    }

    #[cfg(windows)]
    fn save_key_to_vault(&mut self, index: usize) {
        use glide_core::credentials::CredentialStore;
        let mut store = glide_platform_windows::credentials::WindowsCredentialStore;
        let slug = SERVICES[index].3;
        match store.save(slug, &self.accounts[index].key) {
            Ok(()) => {
                self.accounts[index].saved_in_vault = true;
                self.status = format!("Saved {} key on this PC.", SERVICES[index].0);
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    #[cfg(windows)]
    fn delete_key_from_vault(&mut self, index: usize) {
        use glide_core::credentials::CredentialStore;
        let mut store = glide_platform_windows::credentials::WindowsCredentialStore;
        let slug = SERVICES[index].3;
        match store.delete(slug) {
            Ok(()) => {
                self.accounts[index].saved_in_vault = false;
                self.accounts[index].key.clear();
                self.status = format!("Removed saved {} key.", SERVICES[index].0);
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn stop(&mut self) {
        self.cancel.cancel();
        self.since = None;
        self.pending.clear();
        self.task = Task::default();
        self.local_followup = false;
        self.proposal.clear();
        self.next_action = None;
        self.voice_session.stop();
        #[cfg(windows)]
        {
            self.voice_mgr.stop();
            self.run = None;
        }
        self.overlay = false;
        self.paid = false;
        self.status = "Stopped.".into();
    }

    fn recipients(&self) -> Vec<usize> {
        if self.service >= 4 {
            return vec![self.service];
        }
        (0..4)
            .filter(|&i| i == self.service || self.accounts[i].selected)
            .collect()
    }

    fn service_ready(&self, i: usize) -> bool {
        if i == 5 {
            return codex::opencode_path().is_some()
                && codex::allowed(self.accounts[5].model.trim());
        }
        if i == 4 {
            return codex::executable().is_some();
        }
        let a = &self.accounts[i];
        !a.model.trim().is_empty()
            && match i {
                0 => true,
                3 => endpoint(&a.endpoint).is_ok(),
                _ => !a.key.is_empty(),
            }
    }

    fn send(&mut self) {
        self.cancel = glide_core::input::Stop::default();
        self.since = Some(std::time::Instant::now());
        if self.task.goal() != self.prompt || !self.planning {
            self.task.reset(&self.prompt);
        }
        self.proposal.clear();
        self.next_action = None;
        self.answer.clear();
        self.show_settings = false;
        self.overlay = false;
        let paid = std::mem::take(&mut self.paid);
        for i in self.recipients() {
            let a = &self.accounts[i];
            let client = Client {
                service: i,
                key: a.key.clone(),
                endpoint: a.endpoint.clone(),
            };
            let model = a.model.trim().to_owned();
            let prompt = if self.planning {
                plan::prompt(&self.task)
            } else {
                self.prompt.clone()
            };
            let (tx, rx) = mpsc::channel();
            self.pending.push((SERVICES[i].0, rx));
            let cancel = self.cancel.clone();
            std::thread::spawn(move || {
                let _ = tx.send(if i == 5 {
                    codex::opencode(&model, &prompt, &cancel)
                } else if i == 4 {
                    codex::request(&prompt, &cancel)
                } else {
                    ask(client, model, prompt, paid)
                });
            });
        }
        self.status = "Working on it…".into();
    }

    fn poll(&mut self) {
        for (name, rx) in std::mem::take(&mut self.pending) {
            let reply = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => {
                    self.pending.push((name, rx));
                    continue;
                }
                Err(_) => Err("Request interrupted".into()),
            };
            self.since = None;
            self.status = "Done".into();
            if self.planning {
                match reply.and_then(|text| plan::decide(&self.task, &text)) {
                    Ok(d) if matches!(d.action, Tool::Blocked {} | Tool::Done {}) => {
                        self.status = format!("{} · {}", d.action.name(), d.purpose);
                        self.local_followup = false;
                    }
                    Ok(d) => {
                        self.next_action = Some(d);
                        self.status = "Review before allowing".into();
                    }
                    Err(error) => self.status = error,
                }
            } else {
                let text = reply.unwrap_or_else(|e| e);
                self.answer.push_str(&format!("{name}\n{text}\n\n"));
                #[cfg(windows)]
                if self.voice_session.auto_speak && self.pending.is_empty() {
                    self.speak_text(&text);
                }
            }
        }
    }

    #[cfg(windows)]
    fn start_listening(&mut self, continuous: bool) {
        let mode = if continuous {
            VoiceMode::Continuous
        } else {
            VoiceMode::SingleUtterance
        };
        let stop = match self.voice_session.barge_in(mode) {
            Ok(s) => s,
            Err(msg) => {
                self.status = msg.into();
                return;
            }
        };
        match self.voice_mgr.start_listen(stop) {
            Ok(()) => self.status = "Listening…".into(),
            Err(msg) => {
                self.voice_session.stop();
                self.status = msg;
            }
        }
    }

    #[cfg(windows)]
    fn speak_text(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.voice_session.begin_speaking();
        match self.voice_mgr.speak(text) {
            Ok(()) => self.status = "Speaking…".into(),
            Err(msg) => {
                self.voice_session.stop();
                self.status = msg;
            }
        }
    }

    #[cfg(windows)]
    fn poll_voice(&mut self) {
        for ev in self.voice_mgr.poll() {
            match ev {
                voice::WorkerEvent::Listening => self.status = "Listening…".into(),
                voice::WorkerEvent::Transcribing => {
                    self.voice_session
                        .apply(glide_core::voice::VoiceEvent::PartialTranscript(
                            "Turning speech into text…".into(),
                        ));
                    self.status = "Turning speech into text…".into();
                }
                voice::WorkerEvent::BackendReady(label) => {
                    self.status = format!("Voice ready · {label}");
                }
                voice::WorkerEvent::NoSpeech => {
                    self.voice_session
                        .apply(glide_core::voice::VoiceEvent::PartialTranscript(String::new()));
                    if self.voice_session.mode() == VoiceMode::Continuous
                        && !self.voice_session.muted()
                    {
                        self.start_listening(true);
                    } else {
                        self.voice_session.stop();
                        self.status = "Didn't catch that. Try speaking closer to the mic.".into();
                    }
                }
                voice::WorkerEvent::FinalText(text) => {
                    if let Some(final_text) =
                        self.voice_session
                            .apply(glide_core::voice::VoiceEvent::FinalTranscript(text))
                    {
                        if !self.prompt.is_empty() {
                            self.prompt.push(' ');
                        }
                        self.prompt.push_str(&final_text);
                        self.next_action = None;
                        self.task = Task::default();
                        self.status = "Ready to send".into();
                        if self.voice_session.mode() == VoiceMode::Continuous
                            && !self.voice_session.muted()
                        {
                            self.start_listening(true);
                        }
                    }
                }
                voice::WorkerEvent::SpeakDone => {
                    self.voice_session
                        .apply(glide_core::voice::VoiceEvent::PlaybackFinished);
                    self.status = "Ready".into();
                }
                voice::WorkerEvent::Error(msg) => {
                    self.voice_session
                        .apply(glide_core::voice::VoiceEvent::Error(msg.clone()));
                    self.status = msg;
                }
            }
        }
    }

    #[cfg(windows)]
    fn start(&mut self, steps: Vec<String>) {
        self.proposal.clear();
        self.next_action = None;
        self.answer.clear();
        self.show_settings = false;
        self.overlay = false;
        self.screen = Screen::Bar;
        self.run = Some(Run {
            decision: None,
            local: false,
            stop: glide_core::input::Stop::default(),
            steps: steps.into(),
            next: std::time::Instant::now() + Duration::from_secs(3),
            active: None,
        });
        self.status = "Switch to the window you want · Starting in 3 seconds".into();
    }

    #[cfg(windows)]
    fn tick(&mut self) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        if glide_platform_windows::perception::escape_pressed() {
            self.stop();
            return;
        }
        if let Some(rx) = &run.active {
            match rx.try_recv() {
                Ok(Ok((text, evidence))) => {
                    if let Some(d) = run.decision.take() {
                        if self.task.record(d, evidence).is_err() {
                            self.stop();
                            return;
                        }
                        self.answer = format!("{}\n{}\n{}", self.answer, evidence.label(), text);
                        self.status = if run.local {
                            "Done".into()
                        } else {
                            "Step finished. Ready for the next one.".into()
                        };
                        if !run.local
                            && self.local_followup
                            && self.recipients() == [0]
                            && evidence != Evidence::Failed
                        {
                            let answer = std::mem::take(&mut self.answer);
                            self.send();
                            self.answer = answer;
                        }
                        return;
                    }
                    self.answer.push_str(&format!("{text}\n\n"));
                    run.active = None;
                    run.next = std::time::Instant::now() + Duration::from_millis(850);
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Ok(Err(error)) => {
                    if let Some(d) = run.decision.take() {
                        let _ = self.task.record(d, Evidence::Failed);
                    }
                    self.status = format!("Stopped · {error}");
                    return;
                }
                _ => {
                    self.status = "Stopped after an error.".into();
                    return;
                }
            }
        }
        if run.active.is_none() && !run.steps.is_empty() {
            self.status = format!(
                "Switch to your target window · {:.1}s",
                run.next
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs_f32()
            );
        }
        if run.active.is_none() && std::time::Instant::now() >= run.next {
            let Some(step) = run.steps.pop_front() else {
                self.status = "Done".into();
                return;
            };
            self.status = format!("Running {step} · Esc to stop");
            self.answer.push_str(&format!("{step}\n"));
            let (tx, rx) = mpsc::channel();
            run.active = Some(rx);
            let stop = run.stop.clone();
            let decision = run.decision.clone();
            let local = run.local;
            std::thread::spawn(move || {
                let result = if let Some(d) = decision {
                    if local {
                        local::run(&d, stop)
                    } else {
                        plan::perform(&d, stop)
                    }
                } else if stop.cancelled() {
                    Err("Stopped".into())
                } else {
                    plan::execute(&step).map(|text| (text, Evidence::Observed))
                };
                let _ = tx.send(result);
            });
        }
        self.run = Some(run);
    }
}

#[cfg(windows)]
impl Drop for Run {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

#[cfg(windows)]
struct Run {
    decision: Option<Decision>,
    local: bool,
    stop: glide_core::input::Stop,
    steps: std::collections::VecDeque<String>,
    next: std::time::Instant,
    active: Option<mpsc::Receiver<Result<(String, Evidence), String>>>,
}

impl Drop for Glide {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Glide {
    fn paint_step_rail(&self, ui: &mut egui::Ui, p: &Palette, active_step: usize) {
        ui.vertical(|ui| {
            ui.add_space(76.0);
            for i in 0..3 {
                let w = if i == active_step { 22.0 } else { 11.0 };
                let col = if i == active_step { p.text } else { p.border };
                let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::hover());
                let y = r.center().y;
                ui.painter().line_segment(
                    [Pos2::new(r.left(), y), Pos2::new(r.left() + w, y)],
                    Stroke::new(if i == active_step { 2.5_f32 } else { 1.5_f32 }, col),
                );
            }
        });
    }

    fn render_setup_choose_ai(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            Text::new("Choose your AI")
                .size(34.0)
                .strong()
                .color(p.text),
        );
        ui.label(
            Text::new("It reads your screen and works out the steps. You can switch any time.")
                .size(14.5)
                .color(p.muted),
        );
        ui.add_space(22.0);

        ui.columns(2, |cols| {
            // Hero primary card
            let selected = self.setup_choice == SetupChoice::Account;
            let hero_resp = Frame::new()
                .fill(p.hero)
                .stroke(Stroke::new(
                    if selected { 2.0_f32 } else { 1.0_f32 },
                    if selected {
                        Color::WHITE
                    } else {
                        Color::TRANSPARENT
                    },
                ))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(24)
                .show(&mut cols[0], |ui| {
                    ui.set_min_height(264.0);
                    ui.horizontal(|ui| {
                        backdrop::paint_logo(ui, Vec2::new(28.0, 24.0), Color::WHITE, p.accent);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            Frame::new()
                                .fill(p.hero_badge)
                                .corner_radius(CornerRadius::same(20))
                                .inner_margin(egui::Margin::symmetric(10, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        Text::new("Best for most people")
                                            .size(11.5)
                                            .strong()
                                            .color(Color::WHITE),
                                    );
                                });
                        });
                    });
                    ui.add_space(92.0);
                    ui.label(
                        Text::new("Use ChatGPT")
                            .size(26.0)
                            .strong()
                            .color(Color::WHITE),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        Text::new("Use the account you already have.\nNo API key to copy.")
                            .size(13.5)
                            .color(Color::from_rgba_unmultiplied(238, 246, 255, 225)),
                    );
                });
            if hero_resp
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.setup_choice = SetupChoice::Account;
            }

            // Three calm stacked secondary cards
            let options = [
                (
                    SetupChoice::Local,
                    "Keep it on this PC",
                    "Private and free. Uses your local models.",
                ),
                (
                    SetupChoice::ApiKey,
                    "Use an API key",
                    "OpenAI, Groq and other services.",
                ),
                (
                    SetupChoice::CustomServer,
                    "Connect your own server",
                    "On your network or online.",
                ),
            ];
            for (choice, title, desc) in options {
                let active = self.setup_choice == choice;
                let card_resp = Frame::new()
                    .fill(if active { p.glass_hover } else { p.glass })
                    .stroke(Stroke::new(
                        if active { 1.6_f32 } else { 1.0_f32 },
                        if active { p.accent } else { p.border },
                    ))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(18)
                    .show(&mut cols[1], |ui| {
                        ui.set_min_height(60.0);
                        ui.label(Text::new(title).size(16.0).strong().color(p.text));
                        ui.label(Text::new(desc).size(12.5).color(p.muted));
                    });
                if card_resp
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.setup_choice = choice;
                }
                cols[1].add_space(6.0);
            }
        });

        ui.add_space(26.0);
        ui.horizontal(|ui| {
            if ui
                .add(pill_btn(
                    "Skip setup",
                    p.muted,
                    p.glass,
                    Stroke::new(1.0_f32, p.border),
                ))
                .clicked()
            {
                self.screen = Screen::Bar;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(cta_btn("Continue", p)).clicked() {
                    match self.setup_choice {
                        SetupChoice::Local => {
                            self.service = 0;
                            self.refresh_hardware();
                        }
                        SetupChoice::ApiKey => {
                            if !(1..=2).contains(&self.service) {
                                self.service = 1;
                            }
                        }
                        SetupChoice::CustomServer => self.service = 3,
                        SetupChoice::Account => {
                            self.service = if codex::executable().is_some() { 4 } else { 5 };
                        }
                    }
                    self.screen = Screen::SetupConfigure;
                }
            });
        });
    }

    fn render_setup_configure(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let (headline, sub) = match self.setup_choice {
            SetupChoice::Local => (
                "Private on this PC",
                "Your screen and voice stay here. Works offline once ready.",
            ),
            SetupChoice::Account => (
                "Use your existing account",
                "Glide connects through the official app already signed in on your PC.",
            ),
            SetupChoice::ApiKey => (
                "Use an API key",
                "Stored encrypted in Windows Credential Manager only if you save it.",
            ),
            SetupChoice::CustomServer => (
                "Connect your own server",
                "Works with any OpenAI-compatible HTTPS or local address.",
            ),
        };
        ui.label(Text::new(headline).size(34.0).strong().color(p.text));
        ui.label(Text::new(sub).size(14.5).color(p.muted));
        ui.add_space(22.0);

        frosted(p, 22).show(ui, |ui| match self.setup_choice {
            SetupChoice::Local => {
                let ram_ok = self.ram_gb >= 8;
                let disk_ok = self.disk_gb >= 3.0;
                ui.horizontal(|ui| {
                    check_dot(ui, ram_ok || self.ram_gb == 0, p);
                    ui.vertical(|ui| {
                        ui.label(Text::new("Enough memory").size(15.0).strong().color(p.text));
                        ui.label(Text::new("Recommended: 8 GB").size(12.0).color(p.muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let txt = if self.ram_gb > 0 {
                            format!("{} GB", self.ram_gb)
                        } else {
                            "Check on Windows".into()
                        };
                        ui.label(Text::new(txt).size(14.0).color(p.muted));
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    check_dot(ui, disk_ok || self.disk_gb == 0.0, p);
                    ui.vertical(|ui| {
                        ui.label(
                            Text::new("Enough storage")
                                .size(15.0)
                                .strong()
                                .color(p.text),
                        );
                        ui.label(Text::new("Needs 3 GB free").size(12.0).color(p.muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let txt = if self.disk_gb > 0.0 {
                            format!("{:.1} GB free", self.disk_gb)
                        } else {
                            "Check on Windows".into()
                        };
                        ui.label(Text::new(txt).size(14.0).color(p.muted));
                    });
                });
                ui.separator();
                let has_model = !self.ollama_models.is_empty();
                ui.horizontal(|ui| {
                    check_dot(ui, has_model, p);
                    ui.vertical(|ui| {
                        ui.label(
                            Text::new("Local AI model (Ollama)")
                                .size(15.0)
                                .strong()
                                .color(p.text),
                        );
                        let desc = if has_model {
                            "Pick one of your installed models below."
                        } else {
                            "Start Ollama with a downloaded model, or enter a model name."
                        };
                        ui.label(Text::new(desc).size(12.0).color(p.muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(pill_btn(
                                "Check again",
                                p.text,
                                p.glass_hover,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            self.refresh_hardware();
                        }
                    });
                });
                if has_model {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for name in &self.ollama_models {
                            let active = self.accounts[0].model == *name;
                            if ui
                                .add(pill_btn(
                                    name,
                                    if active { p.white_btn_ink } else { p.text },
                                    if active { p.accent } else { p.glass_strong },
                                    Stroke::new(1.0_f32, p.border),
                                ))
                                .clicked()
                            {
                                self.accounts[0].model = name.clone();
                            }
                        }
                    });
                } else {
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.accounts[0].model)
                            .hint_text("Model name (e.g. llama3.2)")
                            .desired_width(f32::INFINITY),
                    );
                }
            }
            SetupChoice::Account => {
                let codex_ok = codex::executable().is_some();
                let open_ok = codex::opencode_path().is_some();
                for (idx, title, desc, ok) in [
                    (
                        4,
                        "ChatGPT (via Codex)",
                        "Uses your signed-in ChatGPT plan in a read-only session.",
                        codex_ok,
                    ),
                    (
                        5,
                        "OpenCode",
                        "Uses your OpenCode login (includes free models).",
                        open_ok,
                    ),
                ] {
                    let active = self.service == idx;
                    let row = Frame::new()
                        .fill(if active {
                            p.glass_hover
                        } else {
                            Color::TRANSPARENT
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if active { p.accent } else { p.border },
                        ))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                check_dot(ui, ok, p);
                                ui.vertical(|ui| {
                                    ui.label(Text::new(title).size(15.0).strong().color(p.text));
                                    ui.label(Text::new(desc).size(12.0).color(p.muted));
                                });
                            });
                        });
                    if row
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.service = idx;
                    }
                    ui.add_space(6.0);
                }
                if self.service == 5 {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.accounts[5].model)
                            .hint_text("opencode/muse-ember-1.1-free")
                            .desired_width(f32::INFINITY),
                    );
                }
            }
            SetupChoice::ApiKey => {
                ui.horizontal(|ui| {
                    for (idx, label) in [(1, "OpenAI"), (2, "Groq")] {
                        let active = self.service == idx;
                        if ui
                            .add(pill_btn(
                                label,
                                if active { p.white_btn_ink } else { p.text },
                                if active { p.accent } else { p.glass_strong },
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            self.service = idx;
                        }
                    }
                });
                ui.add_space(6.0);
                let idx = if (1..=2).contains(&self.service) {
                    self.service
                } else {
                    1
                };
                self.service = idx;
                ui.add(
                    egui::TextEdit::singleline(&mut self.accounts[idx].model)
                        .hint_text(if idx == 1 {
                            "Model (e.g. gpt-4.1-mini)"
                        } else {
                            "Model (e.g. llama-3.3-70b-versatile)"
                        })
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.accounts[idx].key)
                        .password(true)
                        .hint_text("Paste your API key")
                        .desired_width(f32::INFINITY),
                );
                #[cfg(windows)]
                {
                    let can_save =
                        glide_core::credentials::validate_secret(&self.accounts[idx].key).is_ok();
                    let was_saved = self.accounts[idx].saved_in_vault;
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                can_save,
                                pill_btn(
                                    "Save key on this PC",
                                    p.text,
                                    p.glass_strong,
                                    Stroke::new(1.0_f32, p.border),
                                ),
                            )
                            .clicked()
                        {
                            self.save_key_to_vault(idx);
                        }
                        if was_saved
                            && ui
                                .add(pill_btn(
                                    "Forget saved key",
                                    p.danger,
                                    p.danger_bg,
                                    Stroke::new(1.0_f32, p.danger),
                                ))
                                .clicked()
                        {
                            self.delete_key_from_vault(idx);
                        }
                    });
                }
            }
            SetupChoice::CustomServer => {
                ui.add(
                    egui::TextEdit::singleline(&mut self.accounts[3].endpoint)
                        .hint_text("https://your-server/v1/chat/completions")
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.accounts[3].model)
                        .hint_text("Model name")
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.accounts[3].key)
                        .password(true)
                        .hint_text("API key (optional for local servers)")
                        .desired_width(f32::INFINITY),
                );
            }
        });

        ui.add_space(26.0);
        ui.horizontal(|ui| {
            if ui
                .add(pill_btn(
                    "Back",
                    p.text,
                    p.glass,
                    Stroke::new(1.0_f32, p.border),
                ))
                .clicked()
            {
                self.screen = Screen::SetupChooseAi;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(cta_btn("Next: Voice", p)).clicked() {
                    #[cfg(windows)]
                    self.voice_mgr.refresh();
                    self.screen = Screen::SetupVoice;
                }
            });
        });
    }

    fn render_setup_voice(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            Text::new("Talk to Glide")
                .size(34.0)
                .strong()
                .color(p.text),
        );
        ui.label(
            Text::new("Your voice stays on this PC. Reuses Handy's Parakeet TDT automatically.")
                .size(14.5)
                .color(p.muted),
        );
        ui.add_space(22.0);

        frosted(p, 22).show(ui, |ui| {
            #[cfg(windows)]
            {
                let mic_ok = !self.voice_mgr.microphones.is_empty();
                let model_ok = self.voice_mgr.runtime_ready && !self.voice_mgr.models.is_empty();
                ui.horizontal(|ui| {
                    check_dot(ui, mic_ok, p);
                    ui.vertical(|ui| {
                        ui.label(Text::new("Microphone").size(15.0).strong().color(p.text));
                        let desc = if mic_ok {
                            self.voice_mgr.microphones.join(", ")
                        } else {
                            "Plug in a mic and allow access in Windows Privacy settings.".into()
                        };
                        ui.label(Text::new(desc).size(12.0).color(p.muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let listening = self.voice_session.state() == &VoiceState::Listening;
                        backdrop::paint_voice_bars(
                            ui,
                            self.voice_mgr.mic_level(),
                            listening,
                            p.accent,
                            p.border,
                        );
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    check_dot(ui, model_ok, p);
                    ui.vertical(|ui| {
                        ui.label(
                            Text::new("Local speech model")
                                .size(15.0)
                                .strong()
                                .color(p.text),
                        );
                        let desc = if let Some(m) = self.voice_mgr.selected_model_info() {
                            format!("Found {} ({}, {} MB)", m.name, m.source, m.size_mb)
                        } else {
                            "Install Handy or drop a Parakeet TDT .gguf file into Glide's models folder."
                                .into()
                        };
                        ui.label(Text::new(desc).size(12.0).color(p.muted));
                    });
                });
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let listening = self.voice_session.state() == &VoiceState::Listening;
                    if ui
                        .add(pill_btn(
                            if listening { "Stop test" } else { "Test mic" },
                            if listening { p.danger } else { p.text },
                            if listening {
                                p.danger_bg
                            } else {
                                p.glass_strong
                            },
                            Stroke::new(1.0_f32, if listening { p.danger } else { p.border }),
                        ))
                        .clicked()
                    {
                        if listening {
                            self.stop();
                        } else {
                            self.start_listening(false);
                        }
                    }
                    if ui
                        .add(pill_btn(
                            "Open models folder",
                            p.text,
                            p.glass_strong,
                            Stroke::new(1.0_f32, p.border),
                        ))
                        .clicked()
                    {
                        if let Err(e) = self.voice_mgr.open_models_folder() {
                            self.status = e;
                        }
                    }
                    if ui
                        .add(pill_btn(
                            "Check again",
                            p.text,
                            p.glass_strong,
                            Stroke::new(1.0_f32, p.border),
                        ))
                        .clicked()
                    {
                        self.voice_mgr.refresh();
                    }
                });
                if !self.status.is_empty() {
                    ui.add_space(6.0);
                    ui.label(Text::new(&self.status).size(12.5).color(p.accent));
                }
            }
            #[cfg(not(windows))]
            {
                ui.horizontal(|ui| {
                    check_dot(ui, false, p);
                    ui.vertical(|ui| {
                        ui.label(
                            Text::new("Windows offline voice")
                                .size(15.0)
                                .strong()
                                .color(p.text),
                        );
                        ui.label(
                            Text::new("Native microphone capture and Handy Parakeet TDT run on Windows.")
                                .size(12.5)
                                .color(p.muted),
                        );
                    });
                });
            }
        });

        ui.add_space(26.0);
        ui.horizontal(|ui| {
            if ui
                .add(pill_btn(
                    "Back",
                    p.text,
                    p.glass,
                    Stroke::new(1.0_f32, p.border),
                ))
                .clicked()
            {
                self.screen = Screen::SetupConfigure;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(cta_btn("Start using Glide", p)).clicked() {
                    self.screen = Screen::Bar;
                    self.status.clear();
                }
            });
        });
    }

    fn render_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, p: &Palette, busy: bool) {
        let ids = self.recipients();
        let hosted = ids.iter().any(|&i| (1..=3).contains(&i));
        let ready = ids.iter().all(|&i| self.service_ready(i));
        #[cfg(windows)]
        let listening = self.voice_session.state() == &VoiceState::Listening;
        #[cfg(not(windows))]
        let listening = false;
        #[cfg(windows)]
        let level = self.voice_mgr.mic_level();
        #[cfg(not(windows))]
        let level = 0.0;

        ui.add_space(10.0);

        // Main sleek floating command bar
        frosted_strong(p, 12).show(ui, |ui| {
            ui.horizontal(|ui| {
                backdrop::paint_logo(ui, Vec2::new(26.0, 22.0), p.text, p.accent);
                ui.add_space(4.0);

                if listening {
                    backdrop::paint_voice_bars(ui, level, true, p.accent, p.border);
                }

                let input = egui::TextEdit::singleline(&mut self.prompt)
                    .frame(false)
                    .hint_text(if listening {
                        "Listening… speak or type"
                    } else if self.planning {
                        "Ask Glide to do something…"
                    } else {
                        "Ask Glide anything…"
                    })
                    .desired_width((ui.available_width() - 230.0).max(160.0));
                let resp = ui.add(input);
                if resp.changed() {
                    self.proposal.clear();
                    self.next_action = None;
                }
                if resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && ready
                    && (!hosted || self.paid)
                    && (!self.planning || ids.len() == 1)
                    && !self.prompt.trim().is_empty()
                {
                    self.send();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if busy || listening {
                        if ui
                            .add(pill_btn(
                                "Stop",
                                p.danger,
                                p.danger_bg,
                                Stroke::new(1.0_f32, p.danger),
                            ))
                            .clicked()
                        {
                            self.stop();
                        }
                    } else {
                        let can_send = ready
                            && (!hosted || self.paid)
                            && (!self.planning || ids.len() == 1)
                            && !self.prompt.trim().is_empty();
                        if ui
                            .add_enabled(
                                can_send,
                                egui::Button::new(
                                    Text::new("Send").size(13.0).strong().color(p.white_btn_ink),
                                )
                                .fill(p.white_btn)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(12))
                                .min_size(Vec2::new(66.0, 32.0)),
                            )
                            .clicked()
                        {
                            self.send();
                        }
                    }
                    #[cfg(windows)]
                    if ui
                        .add(pill_btn(
                            "Mic",
                            if listening { p.accent } else { p.text },
                            if listening { p.accent_dim } else { p.glass },
                            Stroke::new(1.0_f32, if listening { p.accent } else { p.border }),
                        ))
                        .clicked()
                    {
                        if listening {
                            self.stop();
                        } else {
                            self.start_listening(false);
                        }
                    }
                    if ui
                        .add(pill_btn(
                            "Settings",
                            if self.show_settings { p.accent } else { p.muted },
                            if self.show_settings {
                                p.accent_dim
                            } else {
                                p.glass
                            },
                            Stroke::new(
                                1.0_f32,
                                if self.show_settings {
                                    p.accent
                                } else {
                                    p.border
                                },
                            ),
                        ))
                        .clicked()
                    {
                        self.show_settings = !self.show_settings;
                    }
                });
            });
        });

        // Subtle status / hosted-consent row right beneath the bar
        ui.horizontal_wrapped(|ui| {
            let active_name = ids
                .iter()
                .map(|&i| SERVICES[i].0)
                .collect::<Vec<_>>()
                .join(" + ");
            if busy {
                ui.spinner();
            }
            let status_txt = if !self.status.is_empty() {
                self.status.as_str()
            } else if !ready {
                "Finish setup in Settings to start chatting"
            } else {
                active_name.as_str()
            };
            ui.label(Text::new(status_txt).size(12.0).color(p.muted));

            if hosted {
                ui.checkbox(
                    &mut self.paid,
                    Text::new("Allow charges for this send")
                        .size(12.0)
                        .color(p.warn),
                );
            }
            if !self.voice_session.partial().is_empty() {
                ui.label(
                    Text::new(self.voice_session.partial())
                        .size(12.0)
                        .color(p.accent),
                );
            }
        });

        // Local quick action suggestion in agent mode
        #[cfg(windows)]
        if self.planning && !self.prompt.trim().is_empty() {
            if let Some(d) = local::parse(&self.prompt) {
                frosted(p, 14).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                Text::new(format!("Run locally: {}", d.action.name()))
                                    .size(14.5)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(
                                Text::new("Runs on your PC without sending anything to an AI.")
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(cta_btn("Run", p)).clicked() {
                                self.task.reset(&self.prompt);
                                self.start(vec![d.action.name().into()]);
                                if let Some(run) = &mut self.run {
                                    run.local = true;
                                    run.decision = Some(d);
                                }
                            }
                        });
                    });
                });
            }
        }

        // Action approval sheet (plain English!)
        #[cfg(windows)]
        if let Some(d) = self.next_action.clone() {
            frosted_strong(p, 18).show(ui, |ui| {
                ui.label(
                    Text::new("Allow this step?")
                        .size(16.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(Text::new(&d.purpose).size(13.5).color(p.text));
                ui.label(
                    Text::new(format!("Action: {}", d.action.name()))
                        .size(12.0)
                        .color(p.muted),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(cta_btn("Allow", p)).clicked() {
                        self.start(vec![d.action.name().to_owned()]);
                        if let Some(run) = &mut self.run {
                            run.decision = Some(d);
                        }
                    }
                    if ui
                        .add(pill_btn(
                            "Cancel",
                            p.muted,
                            p.glass,
                            Stroke::new(1.0_f32, p.border),
                        ))
                        .clicked()
                    {
                        self.next_action = None;
                    }
                });
            });
        }

        #[cfg(windows)]
        if !self.proposal.is_empty() {
            frosted_strong(p, 18).show(ui, |ui| {
                ui.label(
                    Text::new("Review steps")
                        .size(16.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    Text::new(self.proposal.join("  ->  "))
                        .size(13.0)
                        .color(p.text),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(cta_btn("Run steps", p)).clicked() {
                        self.start(self.proposal.clone());
                    }
                    if ui
                        .add(pill_btn(
                            "Cancel",
                            p.muted,
                            p.glass,
                            Stroke::new(1.0_f32, p.border),
                        ))
                        .clicked()
                    {
                        self.proposal.clear();
                    }
                });
            });
        }

        // Settings drawer
        if self.show_settings {
            frosted_strong(p, 18).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(Text::new("Settings").size(16.5).strong().color(p.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(pill_btn(
                                if self.dark_mode { "Daylight" } else { "Midnight" },
                                p.text,
                                p.glass,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                            apply_theme(ctx, self.dark_mode);
                        }
                        if ui
                            .add(pill_btn(
                                "Change AI",
                                p.white_btn_ink,
                                p.white_btn,
                                Stroke::NONE,
                            ))
                            .clicked()
                        {
                            self.show_settings = false;
                            self.screen = Screen::SetupChooseAi;
                        }
                    });
                });
                ui.separator();
                #[cfg(windows)]
                {
                    ui.checkbox(&mut self.planning, "Desktop actions mode (review every step)");
                    ui.checkbox(&mut self.voice_session.auto_speak, "Speak replies aloud");
                    let mut muted = self.voice_session.muted();
                    if ui.checkbox(&mut muted, "Mute microphone").changed() {
                        self.voice_session.set_muted(muted);
                        if muted {
                            self.voice_mgr.stop();
                        }
                    }
                    ui.separator();
                    ui.label(Text::new("Quick actions").size(13.0).strong().color(p.muted));
                    ui.horizontal_wrapped(|ui| {
                        for (title, step) in [
                            ("List windows", "windows"),
                            ("Read active window", "ocr"),
                            ("Inspect focus", "focus"),
                            ("Open Notepad", "notepad"),
                            ("Open Calculator", "calculator"),
                        ] {
                            if ui
                                .add(pill_btn(
                                    title,
                                    p.text,
                                    p.glass,
                                    Stroke::new(1.0_f32, p.border),
                                ))
                                .clicked()
                            {
                                self.start(vec![step.into()]);
                            }
                        }
                    });
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(pill_btn(
                                "Open voice models folder",
                                p.text,
                                p.glass,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            if let Err(e) = self.voice_mgr.open_models_folder() {
                                self.status = e;
                            }
                        }
                        if ui
                            .add(pill_btn(
                                "Rescan mic & Handy models",
                                p.text,
                                p.glass,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            self.voice_mgr.refresh();
                            self.status = format!(
                                "Found {} model(s), {} mic(s).",
                                self.voice_mgr.models.len(),
                                self.voice_mgr.microphones.len()
                            );
                        }
                    });
                }
                #[cfg(not(windows))]
                {
                    ui.label(
                        Text::new("Desktop actions and local voice run on Windows.")
                            .size(12.5)
                            .color(p.muted),
                    );
                }
            });
        }

        // Reply sheet
        if !self.answer.is_empty() {
            frosted_strong(p, 18).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(Text::new("Glide").size(13.5).strong().color(p.accent));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(pill_btn(
                                "Close",
                                p.muted,
                                p.glass,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            self.answer.clear();
                            self.overlay = false;
                        }
                        let copied = self
                            .copied_flash
                            .is_some_and(|t| t.elapsed() < Duration::from_secs(2));
                        if ui
                            .add(pill_btn(
                                if copied { "Copied" } else { "Copy" },
                                p.text,
                                p.glass,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            ctx.copy_text(self.answer.clone());
                            self.copied_flash = Some(std::time::Instant::now());
                        }
                        if ui
                            .add(pill_btn(
                                if self.overlay { "Unpin" } else { "Pin" },
                                p.text,
                                p.glass,
                                Stroke::new(1.0_f32, p.border),
                            ))
                            .clicked()
                        {
                            self.overlay = !self.overlay;
                        }
                        #[cfg(windows)]
                        if ui
                            .add_enabled(
                                !busy,
                                pill_btn(
                                    "Speak",
                                    p.text,
                                    p.glass,
                                    Stroke::new(1.0_f32, p.border),
                                ),
                            )
                            .clicked()
                        {
                            let text = self.answer.clone();
                            self.speak_text(&text);
                        }
                    });
                });
                ui.separator();
                ui.add(
                    egui::Label::new(Text::new(&self.answer).size(13.5).color(p.text))
                        .selectable(true),
                );
            });
        }
    }
}

impl eframe::App for Glide {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = if self.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.stop();
        }
        self.poll();
        self.poll_hardware();
        #[cfg(windows)]
        {
            if (!self.pending.is_empty() || self.voice_session.is_active())
                && glide_platform_windows::perception::escape_pressed()
            {
                self.stop();
            }
            self.poll_voice();
            self.tick();
        }
        let busy = !self.pending.is_empty();
        #[cfg(windows)]
        let busy = busy || self.run.is_some();
        #[cfg(windows)]
        let voice_active = self.voice_session.is_active();
        #[cfg(not(windows))]
        let voice_active = false;

        if busy
            || voice_active
            || self.ollama_probe.is_some()
            || self
                .copied_flash
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            ctx.request_repaint_after(Duration::from_millis(32));
        }

        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let full_rect: Rect = ui.max_rect();
                backdrop::paint_sky(ui, full_rect, self.dark_mode);

                let margin = egui::Margin::symmetric(34, 28);
                egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        match self.screen {
                            Screen::SetupChooseAi | Screen::SetupConfigure | Screen::SetupVoice => {
                                let step = match self.screen {
                                    Screen::SetupChooseAi => 0,
                                    Screen::SetupConfigure => 1,
                                    _ => 2,
                                };
                                ui.horizontal_top(|ui| {
                                    self.paint_step_rail(ui, &p, step);
                                    ui.add_space(18.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width(680.0);
                                        match self.screen {
                                            Screen::SetupChooseAi => {
                                                self.render_setup_choose_ai(ui, &p)
                                            }
                                            Screen::SetupConfigure => {
                                                self.render_setup_configure(ui, &p)
                                            }
                                            Screen::SetupVoice => self.render_setup_voice(ui, &p),
                                            Screen::Bar => {}
                                        }
                                    });
                                });
                            }
                            Screen::Bar => {
                                self.render_bar(ctx, ui, &p, busy);
                            }
                        }
                    });
                });
            });

        if self.overlay {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("guide"),
                egui::ViewportBuilder::default()
                    .with_title("Glide Guide")
                    .with_always_on_top()
                    .with_transparent(true)
                    .with_inner_size([380.0, 240.0]),
                |guide, _| {
                    egui::CentralPanel::default()
                        .frame(
                            Frame::new()
                                .fill(p.glass_strong)
                                .stroke(Stroke::new(1.5_f32, p.accent))
                                .corner_radius(CornerRadius::same(16))
                                .inner_margin(16),
                        )
                        .show(guide, |ui| {
                            ui.horizontal(|ui| {
                                backdrop::paint_logo(
                                    ui,
                                    Vec2::new(20.0, 17.0),
                                    p.text,
                                    p.accent,
                                );
                                ui.label(Text::new("Glide").size(13.5).strong().color(p.text));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(pill_btn(
                                                "Close",
                                                p.muted,
                                                p.glass,
                                                Stroke::new(1.0_f32, p.border),
                                            ))
                                            .clicked()
                                            || guide.input(|i| {
                                                i.viewport().close_requested()
                                                    || i.key_pressed(egui::Key::Escape)
                                            })
                                        {
                                            self.overlay = false;
                                        }
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        Text::new(&self.answer).size(13.0).color(p.text),
                                    )
                                    .selectable(true),
                                );
                            });
                        });
                },
            );
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([840.0, 620.0])
            .with_min_inner_size([560.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Project Glide",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx, true);
            Ok(Box::new({
                let mut app = Glide::default();
                app.service = if codex::executable().is_some() {
                    4
                } else if codex::opencode_path().is_some() {
                    5
                } else {
                    0
                };
                app.accounts[5].model = codex::FREE.into();
                app.planning = cfg!(windows);
                #[cfg(windows)]
                app.load_saved_keys();
                app.refresh_hardware();
                #[cfg(windows)]
                if let [flag, steps] = std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
                    if flag == "--review" {
                        match plan::parse(steps) {
                            Ok(proposal) => {
                                app.proposal = proposal;
                                app.screen = Screen::Bar;
                                app.status = "Review these steps before running".into();
                            }
                            Err(e) => app.status = e,
                        }
                    }
                }
                app
            }))
        }),
    )
}

#[cfg(test)]
mod desktop_tests;
