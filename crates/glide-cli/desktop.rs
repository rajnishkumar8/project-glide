#![cfg_attr(windows, windows_subsystem = "windows")]
mod codex;
#[cfg(windows)]
mod local;
mod plan;
#[cfg(all(test, windows))]
mod subscription_test;
mod voice;

use eframe::egui;
use egui::{Color32 as Color, CornerRadius, Frame, RichText as Text, Stroke};
use glide_core::agent::{Decision, Evidence, Task, Tool};
use glide_core::provider::*;
#[cfg(windows)]
use glide_core::voice::VoiceMode;
use glide_core::voice::{VoiceSession, VoiceState};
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
    ("Codex · ChatGPT", "", "CLI", "codex"),
    ("OpenCode", "", "CLI", "opencode"),
];

#[derive(Default, Clone)]
struct Account {
    model: String,
    key: String,
    endpoint: String,
    selected: bool,
    saved_in_vault: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Assistant,
    Tools,
    Connections,
}

struct Palette {
    bg: Color,
    bar: Color,
    surface: Color,
    surface_alt: Color,
    border: Color,
    text: Color,
    muted: Color,
    accent: Color,
    accent_dim: Color,
    accent_ink: Color,
    danger: Color,
    danger_bg: Color,
    warn: Color,
    warn_bg: Color,
    ok: Color,
    overlay_bg: Color,
}

impl Palette {
    fn dark() -> Self {
        Self {
            bg: Color::from_rgb(11, 15, 20),
            bar: Color::from_rgb(15, 20, 28),
            surface: Color::from_rgb(20, 27, 36),
            surface_alt: Color::from_rgb(27, 36, 48),
            border: Color::from_rgb(40, 52, 68),
            text: Color::from_rgb(237, 242, 247),
            muted: Color::from_rgb(139, 155, 176),
            accent: Color::from_rgb(45, 212, 191),
            accent_dim: Color::from_rgb(17, 56, 54),
            accent_ink: Color::from_rgb(7, 26, 24),
            danger: Color::from_rgb(248, 113, 113),
            danger_bg: Color::from_rgb(56, 24, 28),
            warn: Color::from_rgb(251, 191, 36),
            warn_bg: Color::from_rgb(52, 40, 18),
            ok: Color::from_rgb(52, 211, 153),
            overlay_bg: Color::from_rgba_unmultiplied(15, 21, 30, 232),
        }
    }

    fn light() -> Self {
        Self {
            bg: Color::from_rgb(243, 246, 249),
            bar: Color::from_rgb(255, 255, 255),
            surface: Color::from_rgb(255, 255, 255),
            surface_alt: Color::from_rgb(236, 241, 246),
            border: Color::from_rgb(212, 220, 230),
            text: Color::from_rgb(18, 28, 38),
            muted: Color::from_rgb(92, 108, 125),
            accent: Color::from_rgb(13, 148, 136),
            accent_dim: Color::from_rgb(209, 244, 238),
            accent_ink: Color::WHITE,
            danger: Color::from_rgb(220, 38, 38),
            danger_bg: Color::from_rgb(254, 226, 226),
            warn: Color::from_rgb(180, 115, 8),
            warn_bg: Color::from_rgb(254, 243, 199),
            ok: Color::from_rgb(5, 150, 105),
            overlay_bg: Color::from_rgba_unmultiplied(245, 249, 253, 236),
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
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface_alt;
    visuals.faint_bg_color = p.surface_alt;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent_dim;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.bg_fill = p.surface_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = p.accent_dim;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = p.accent_dim;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    ctx.set_visuals(visuals);
    ctx.style_mut(|s| {
        s.spacing.button_padding = egui::vec2(12.0, 7.0);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.text_edit_width = 240.0;
    });
}

fn card(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(16)
}

fn chip(ui: &mut egui::Ui, label: &str, fg: Color, bg: Color) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(20))
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(Text::new(label).size(11.0).strong().color(fg));
        });
}

fn primary_btn<'a>(label: &str, p: &Palette) -> egui::Button<'a> {
    egui::Button::new(Text::new(label).color(p.accent_ink).strong())
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(9))
        .min_size(egui::vec2(112.0, 34.0))
}

fn ghost_btn<'a>(label: &str, p: &Palette) -> egui::Button<'a> {
    egui::Button::new(Text::new(label).color(p.text))
        .fill(p.surface_alt)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .min_size(egui::vec2(0.0, 32.0))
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
    tab: Tab,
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
}

impl Default for Glide {
    fn default() -> Self {
        Self {
            service: 0,
            accounts: Default::default(),
            cancel: glide_core::input::Stop::default(),
            since: None,
            paid: false,
            tab: Tab::Assistant,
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
        }
    }
}

impl Glide {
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
                self.status = format!("Saved {} key in Windows Credential Manager.", SERVICES[index].0);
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
        self.status = "Stopped locally. Submitted requests may still finish remotely.".into();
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
        self.status = "Thinking…".into();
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
            self.status = "Reply received".into();
            if self.planning {
                match reply.and_then(|text| plan::decide(&self.task, &text)) {
                    Ok(d) if matches!(d.action, Tool::Blocked {} | Tool::Done {}) => {
                        self.status = format!("Model reports {} · {}", d.action.name(), d.purpose);
                        self.local_followup = false;
                    }
                    Ok(d) => {
                        self.next_action = Some(d);
                        self.status = "Review the proposed action".into();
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
            Ok(()) => {
                let model = self
                    .voice_mgr
                    .selected_model_info()
                    .map(|m| m.name.as_str())
                    .unwrap_or("local model");
                self.status = format!(
                    "{} ({model})…",
                    if continuous {
                        "Live voice listening"
                    } else {
                        "Listening"
                    }
                );
            }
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
                voice::WorkerEvent::Listening => {
                    self.status = "Listening… speak into your microphone.".into();
                }
                voice::WorkerEvent::Transcribing => {
                    self.voice_session
                        .apply(glide_core::voice::VoiceEvent::PartialTranscript(
                            "Transcribing locally…".into(),
                        ));
                    self.status = "Transcribing with local speech model…".into();
                }
                voice::WorkerEvent::BackendReady(label) => {
                    self.status = format!("Loaded {label}");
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
                        self.status = "No speech detected. Speak closer to the mic and retry.".into();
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
                        self.status = "Dictation ready. Review before sending.".into();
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
                    self.status = "Finished speaking.".into();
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
        self.overlay = false;
        self.tab = Tab::Assistant;
        self.run = Some(Run {
            decision: None,
            local: false,
            stop: glide_core::input::Stop::default(),
            steps: steps.into(),
            next: std::time::Instant::now() + Duration::from_secs(3),
            active: None,
        });
        self.status = "Switch to the target window · Starting in 3 seconds".into();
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
                            "Local action finished".into()
                        } else {
                            "Outcome recorded locally. Request the next action or change the goal."
                                .into()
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
                    self.status = "Step failed. Remaining steps cancelled.".into();
                    return;
                }
            }
        }
        if run.active.is_none() && !run.steps.is_empty() {
            self.status = format!(
                "Focus the target window · {:.1} s",
                run.next
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs_f32()
            );
        }
        if run.active.is_none() && std::time::Instant::now() >= run.next {
            let Some(step) = run.steps.pop_front() else {
                self.status = "Finished locally".into();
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
    fn render_top_bar(&mut self, ctx: &egui::Context, p: &Palette, busy: bool) {
        egui::TopBottomPanel::top("topbar")
            .frame(
                Frame::new()
                    .fill(p.bar)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .inner_margin(egui::Margin::symmetric(16, 11)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Geometric Glide emblem
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 24.0), egui::Sense::hover());
                    let pt = |x, y| r.min + egui::vec2(x, y);
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![pt(0.0, 11.0), pt(27.0, 1.0), pt(10.0, 15.0)],
                        p.text,
                        Stroke::NONE,
                    ));
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![pt(10.0, 17.0), pt(27.0, 1.0), pt(15.0, 24.0)],
                        p.accent,
                        Stroke::NONE,
                    ));
                    ui.label(Text::new("Glide").size(20.0).strong().color(p.text));
                    chip(ui, "v0.3", p.accent, p.accent_dim);

                    ui.add_space(12.0);
                    for (label, target) in [
                        ("Assistant", Tab::Assistant),
                        ("Tools", Tab::Tools),
                        ("Connections", Tab::Connections),
                    ] {
                        let active = self.tab == target;
                        let btn = egui::Button::new(
                            Text::new(label)
                                .size(13.0)
                                .color(if active { p.accent } else { p.muted })
                                .strong(),
                        )
                        .fill(if active {
                            p.accent_dim
                        } else {
                            Color::TRANSPARENT
                        })
                        .stroke(if active {
                            Stroke::new(1.0_f32, p.accent)
                        } else {
                            Stroke::NONE
                        })
                        .corner_radius(CornerRadius::same(20))
                        .min_size(egui::vec2(0.0, 28.0));
                        if ui.add_enabled(!busy, btn).clicked() {
                            self.tab = target;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let stop_btn = egui::Button::new(
                            Text::new("Stop · Esc").size(12.5).strong().color(p.danger),
                        )
                        .fill(p.danger_bg)
                        .stroke(Stroke::new(1.0_f32, p.danger))
                        .corner_radius(CornerRadius::same(20))
                        .min_size(egui::vec2(86.0, 29.0));
                        if ui.add(stop_btn).clicked() {
                            self.stop();
                        }
                        let theme_label = if self.dark_mode { "Light" } else { "Dark" };
                        if ui
                            .add(
                                egui::Button::new(Text::new(theme_label).size(12.0).color(p.muted))
                                    .fill(p.surface_alt)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(20))
                                    .min_size(egui::vec2(0.0, 29.0)),
                            )
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                            apply_theme(ctx, self.dark_mode);
                        }
                    });
                });
            });
    }

    fn render_status_bar(&self, ctx: &egui::Context, p: &Palette, busy: bool) {
        let voice_label = if self.voice_session.muted() {
            ("Mic muted", p.muted)
        } else {
            match self.voice_session.state() {
                VoiceState::Idle => ("Mic off", p.muted),
                VoiceState::Listening => ("Listening", p.accent),
                VoiceState::Processing => ("Processing", p.warn),
                VoiceState::Speaking => ("Speaking", p.accent),
                VoiceState::Error(_) => ("Voice error", p.danger),
            }
        };
        let dot_color = if busy {
            p.accent
        } else if self.status.starts_with("Stopped") || self.status.contains("failed") {
            p.danger
        } else if self.next_action.is_some() || !self.proposal.is_empty() {
            p.warn
        } else {
            p.ok
        };
        egui::TopBottomPanel::bottom("statusbar")
            .frame(
                Frame::new()
                    .fill(p.bar)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .inner_margin(egui::Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if busy {
                        ui.spinner();
                        if let Some(start) = self.since {
                            ui.label(
                                Text::new(format!("{}s", start.elapsed().as_secs()))
                                    .size(12.0)
                                    .color(p.accent),
                            );
                        }
                    } else {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, dot_color);
                    }
                    let msg = if self.status.is_empty() {
                        "Ready · Screen stays local"
                    } else {
                        &self.status
                    };
                    ui.label(Text::new(msg).size(12.0).color(p.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        chip(ui, voice_label.0, voice_label.1, p.surface_alt);
                    });
                });
            });
    }

    fn render_connections(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.label(Text::new("Connections").size(22.0).strong().color(p.text));
            chip(ui, "BYO Provider", p.accent, p.accent_dim);
        });
        ui.label(
            Text::new("Pick your primary model. API keys stay in memory unless you explicitly save them to Windows Credential Manager.")
                .size(12.5)
                .color(p.muted),
        );
        ui.add_space(6.0);

        // 2-column provider cards grid
        let mut clicked = None;
        for row in [0, 2, 4] {
            ui.columns(2, |cols| {
                for (offset, col) in cols.iter_mut().enumerate().take(2) {
                    let i = row + offset;
                    let (name, _, kind, _) = SERVICES[i];
                    let active = self.service == i;
                    let ready = self.service_ready(i);
                    let included = i < 4 && self.accounts[i].selected;
                    let saved = self.accounts[i].saved_in_vault;
                    let resp = Frame::new()
                        .fill(if active { p.accent_dim } else { p.surface })
                        .stroke(Stroke::new(
                            if active { 1.5_f32 } else { 1.0_f32 },
                            if active { p.accent } else { p.border },
                        ))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(12)
                        .show(col, |ui| {
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(8.0, 8.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    dot.center(),
                                    4.0,
                                    if ready { p.ok } else { p.muted },
                                );
                                ui.label(Text::new(name).strong().color(p.text));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        chip(ui, kind, p.muted, p.surface_alt);
                                    },
                                );
                            });
                            let sub = if saved {
                                "Key saved in vault"
                            } else if ready {
                                "Ready"
                            } else if included {
                                "Compare enabled · Needs setup"
                            } else {
                                "Needs setup"
                            };
                            ui.label(
                                Text::new(sub)
                                    .size(11.5)
                                    .color(if ready { p.accent } else { p.muted }),
                            );
                        });
                    if resp
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        clicked = Some(i);
                    }
                }
            });
        }
        if let Some(i) = clicked {
            self.service = i;
            self.paid = false;
            self.proposal.clear();
            self.next_action = None;
        }

        ui.add_space(6.0);
        let idx = self.service;
        let (svc_name, _, _, _) = SERVICES[idx];
        card(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    Text::new(format!("Configure {svc_name}"))
                        .size(15.5)
                        .strong()
                        .color(p.text),
                );
                if (1..=3).contains(&idx) {
                    let badge = if self.accounts[idx].saved_in_vault {
                        ("Saved in Vault", p.ok, p.accent_dim)
                    } else if !self.accounts[idx].key.is_empty() {
                        ("Memory only", p.warn, p.warn_bg)
                    } else {
                        ("No key", p.muted, p.surface_alt)
                    };
                    chip(ui, badge.0, badge.1, badge.2);
                }
            });
            ui.add_space(4.0);

            if idx == 5 {
                ui.label(
                    Text::new("Uses your existing OpenCode CLI login. Enter an opencode-go/model or opencode/*-free model ID.")
                        .size(12.5)
                        .color(p.muted),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.accounts[5].model)
                        .hint_text("opencode/muse-ember-1.1-free")
                        .desired_width(f32::INFINITY),
                );
                if ui.add(primary_btn("Done", p)).clicked() {
                    self.tab = Tab::Assistant;
                }
                return;
            }
            if idx == 4 {
                ui.label(
                    Text::new("Uses the official Codex CLI and your ChatGPT allowance in a fresh read-only session. No API key fallback.")
                        .size(12.5)
                        .color(p.muted),
                );
                if ui.add(primary_btn("Done", p)).clicked() {
                    self.tab = Tab::Assistant;
                }
                return;
            }

            let a = &mut self.accounts[idx];
            if idx == 3 {
                ui.label(Text::new("Endpoint URL").size(12.0).color(p.muted));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut a.endpoint)
                            .hint_text("https://.../v1/chat/completions")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    a.key.clear();
                    a.saved_in_vault = false;
                    self.paid = false;
                }
            }
            ui.label(Text::new("Model ID").size(12.0).color(p.muted));
            let model_hint = match idx {
                0 => "llama3.2 (installed local model)",
                1 => "gpt-4.1-mini",
                2 => "llama-3.3-70b-versatile",
                _ => "model-id",
            };
            ui.add(
                egui::TextEdit::singleline(&mut a.model)
                    .hint_text(model_hint)
                    .desired_width(f32::INFINITY),
            );
            if idx != 0 {
                ui.label(Text::new("API key").size(12.0).color(p.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut a.key)
                        .password(true)
                        .hint_text("Paste API key (optional for local Custom endpoints)")
                        .desired_width(f32::INFINITY),
                );
                #[cfg(windows)]
                {
                    let can_save = glide_core::credentials::validate_secret(&a.key).is_ok();
                    let was_saved = a.saved_in_vault;
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(can_save, ghost_btn("Save key to Windows Vault", p))
                            .clicked()
                        {
                            self.save_key_to_vault(idx);
                        }
                        if was_saved && ui.add(ghost_btn("Forget saved key", p)).clicked() {
                            self.delete_key_from_vault(idx);
                        }
                    });
                }
                #[cfg(not(windows))]
                {
                    ui.label(
                        Text::new("Persistent OS vault storage activates on Windows via Windows Credential Manager.")
                            .size(11.5)
                            .color(p.muted),
                    );
                }
            } else {
                ui.label(
                    Text::new("Runs locally against Ollama on http://127.0.0.1:11434 — no API key needed.")
                        .size(11.5)
                        .color(p.muted),
                );
            }
            if ui
                .checkbox(
                    &mut self.accounts[idx].selected,
                    "Include when comparing replies across services",
                )
                .changed()
            {
                self.paid = false;
                self.proposal.clear();
                self.next_action = None;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add(primary_btn("Done", p)).clicked() {
                    self.tab = Tab::Assistant;
                }
                if ui.add(ghost_btn("Reset session", p)).clicked() {
                    *self = Self::default();
                    self.tab = Tab::Connections;
                }
            });
        });

        #[cfg(windows)]
        {
            ui.add_space(6.0);
            card(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        Text::new("Local Voice · Handy & Parakeet TDT")
                            .size(15.5)
                            .strong()
                            .color(p.text),
                    );
                    if self.voice_mgr.runtime_ready && !self.voice_mgr.models.is_empty() {
                        chip(ui, "Ready offline", p.ok, p.accent_dim);
                    } else {
                        chip(ui, "Setup needed", p.warn, p.warn_bg);
                    }
                });
                let mic_text = if self.voice_mgr.microphones.is_empty() {
                    "No microphone detected — check Windows Privacy → Microphone.".to_owned()
                } else {
                    format!("Microphone: {}", self.voice_mgr.microphones.join(", "))
                };
                ui.label(
                    Text::new(mic_text).size(12.0).color(
                        if self.voice_mgr.microphones.is_empty() {
                            p.danger
                        } else {
                            p.muted
                        },
                    ),
                );
                let rt_text = if self.voice_mgr.runtime_ready {
                    "Engine: transcribe.cpp (CPU/Vulkan) found"
                } else {
                    "Engine: transcribe.dll missing beside glide.exe — extract the full release ZIP."
                };
                ui.label(
                    Text::new(rt_text)
                        .size(12.0)
                        .color(if self.voice_mgr.runtime_ready {
                            p.ok
                        } else {
                            p.warn
                        }),
                );
                if self.voice_mgr.models.is_empty() {
                    ui.label(
                        Text::new("No .gguf speech model found yet. Install Handy and download Parakeet TDT, or drop any transcribe.cpp .gguf model into Glide's models folder.")
                            .size(12.0)
                            .color(p.muted),
                    );
                } else {
                    for i in 0..self.voice_mgr.models.len() {
                        let m = &self.voice_mgr.models[i];
                        let selected = self.voice_mgr.selected_model == Some(i);
                        let label = format!("{} · {} MB ({})", m.name, m.size_mb, m.source);
                        if ui.selectable_label(selected, label).clicked() {
                            self.voice_mgr.selected_model = Some(i);
                        }
                    }
                }
                ui.horizontal(|ui| {
                    if ui.add(ghost_btn("Rescan models & mics", p)).clicked() {
                        self.voice_mgr.refresh();
                        self.status = format!(
                            "Found {} model(s), {} microphone(s).",
                            self.voice_mgr.models.len(),
                            self.voice_mgr.microphones.len()
                        );
                    }
                    if ui.add(ghost_btn("Open models folder", p)).clicked() {
                        if let Err(e) = self.voice_mgr.open_models_folder() {
                            self.status = e;
                        }
                    }
                });
            });
        }
    }

    fn render_onboarding(&mut self, ui: &mut egui::Ui, p: &Palette) {
        Frame::new()
            .fill(p.accent_dim)
            .stroke(Stroke::new(1.0_f32, p.accent))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(16)
            .show(ui, |ui| {
                ui.label(
                    Text::new("Welcome to Glide")
                        .size(18.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    Text::new("Connect a local Ollama model or an API key once, then chat, dictate, or guide desktop apps with safe review.")
                        .size(12.5)
                        .color(p.muted),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(primary_btn("Set up provider", p)).clicked() {
                        self.tab = Tab::Connections;
                    }
                    if ui.add(ghost_btn("Use local Ollama", p)).clicked() {
                        self.service = 0;
                        self.tab = Tab::Connections;
                    }
                    #[cfg(windows)]
                    if ui.add(ghost_btn("Explore local tools", p)).clicked() {
                        self.tab = Tab::Tools;
                    }
                });
            });
    }

    fn render_composer(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let ids = self.recipients();
        let any_ready = ids.iter().all(|&i| self.service_ready(i));
        if !any_ready && self.answer.is_empty() && self.prompt.is_empty() {
            self.render_onboarding(ui, p);
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(
                Text::new("What’s the goal?")
                    .size(22.0)
                    .strong()
                    .color(p.text),
            );
            #[cfg(windows)]
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.planning {
                    "Desktop agent"
                } else {
                    "Chat mode"
                };
                let btn = egui::Button::new(
                    Text::new(label)
                        .size(12.0)
                        .strong()
                        .color(if self.planning { p.accent } else { p.muted }),
                )
                .fill(if self.planning {
                    p.accent_dim
                } else {
                    p.surface_alt
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if self.planning { p.accent } else { p.border },
                ))
                .corner_radius(CornerRadius::same(20))
                .min_size(egui::vec2(0.0, 27.0));
                if ui.add(btn).clicked() {
                    self.planning = !self.planning;
                    self.proposal.clear();
                    self.next_action = None;
                }
            });
        });

        card(p).show(ui, |ui| {
            if ui
                .add(
                    egui::TextEdit::multiline(&mut self.prompt)
                        .frame(false)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Ask a question, dictate an instruction, or describe a task…"),
                )
                .changed()
            {
                self.proposal.clear();
                self.next_action = None;
            }

            #[cfg(windows)]
            if self.voice_session.state() == &VoiceState::Listening {
                let level = self.voice_mgr.mic_level();
                let model = self
                    .voice_mgr
                    .selected_model_info()
                    .map(|m| m.name.as_str())
                    .unwrap_or("Parakeet");
                Frame::new()
                    .fill(p.accent_dim)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                Text::new(format!("Mic live · {model}"))
                                    .size(12.0)
                                    .strong()
                                    .color(p.accent),
                            );
                            ui.add(
                                egui::ProgressBar::new(level)
                                    .fill(p.accent)
                                    .desired_height(8.0),
                            );
                        });
                    });
            }

            if !self.voice_session.partial().is_empty() {
                Frame::new()
                    .fill(p.accent_dim)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            Text::new(self.voice_session.partial())
                                .size(12.0)
                                .color(p.accent),
                        );
                    });
            }

            ui.separator();

            #[cfg(windows)]
            if self.planning {
                if self.prompt.trim().is_empty() {
                    ui.label(
                        Text::new("Tip: try \"scroll down\" or \"find on screen: invoice\"")
                            .size(12.0)
                            .color(p.muted),
                    );
                }
                if let Some(d) = local::parse(&self.prompt) {
                    ui.horizontal(|ui| {
                        chip(ui, "Local · 0 tokens", p.ok, p.accent_dim);
                        ui.label(Text::new(d.action.name()).strong().color(p.text));
                    });
                    if matches!(&d.action, Tool::Ocr { contains } if !contains.is_empty()) {
                        ui.label(
                            Text::new("Reads the visible window and scrolls up to three pages. Switch to the document within 3 seconds.")
                                .size(12.0)
                                .color(p.muted),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui.add(primary_btn("Run locally", p)).clicked() {
                            self.task.reset(&self.prompt);
                            self.start(vec![d.action.name().into()]);
                            if let Some(run) = &mut self.run {
                                run.local = true;
                                run.decision = Some(d);
                            }
                        }
                        if ui.add(ghost_btn("Clear", p)).clicked() {
                            self.prompt.clear();
                        }
                    });
                    return;
                }
            }

            let names = ids
                .iter()
                .map(|&i| SERVICES[i].0)
                .collect::<Vec<_>>()
                .join(" + ");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            Text::new(format!("{names} · Change"))
                                .size(12.5)
                                .color(p.accent),
                        )
                            .fill(p.surface_alt)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(20))
                            .min_size(egui::vec2(0.0, 26.0)),
                    )
                    .clicked()
                {
                    self.tab = Tab::Connections;
                }
                if ids.contains(&3) && !self.accounts[3].endpoint.is_empty() {
                    ui.label(
                        Text::new(format!("→ {}", self.accounts[3].endpoint))
                            .size(11.5)
                            .color(p.muted),
                    );
                }
                if ids == [5] {
                    ui.label(
                        Text::new(format!("{} · OpenCode", self.accounts[5].model))
                            .size(11.5)
                            .color(p.muted),
                    );
                }
                if ids == [4] {
                    ui.label(
                        Text::new("Uses ChatGPT quota on send")
                            .size(11.5)
                            .color(p.muted),
                    );
                }
            });

            let hosted = ids.iter().any(|&i| (1..=3).contains(&i));
            if hosted {
                Frame::new()
                    .fill(p.warn_bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.checkbox(
                            &mut self.paid,
                            Text::new("Allow possible charges for this send")
                                .size(12.0)
                                .color(p.warn),
                        );
                    });
            }

            if self.planning {
                ui.label(
                    Text::new("Shares your goal and step outcomes. Screen text stays local.")
                        .size(12.0)
                        .color(p.muted),
                );
                if ids == [0] {
                    ui.checkbox(
                        &mut self.local_followup,
                        "Ask Ollama for the next proposal after each reviewed action",
                    );
                }
                if !self.task.history().is_empty() {
                    ui.add_space(4.0);
                    for (d, outcome) in self.task.history() {
                        ui.horizontal(|ui| {
                            let badge_fg = match outcome {
                                Evidence::Verified | Evidence::Matched | Evidence::Observed => p.ok,
                                Evidence::Missing => p.warn,
                                Evidence::Failed => p.danger,
                            };
                            chip(ui, outcome.label(), badge_fg, p.surface_alt);
                            ui.label(
                                Text::new(format!("{} · {}", d.action.name(), d.purpose))
                                    .size(12.0)
                                    .color(p.text),
                            );
                        });
                    }
                    if ui.add(ghost_btn("Forget task history", p)).clicked() {
                        self.task = Task::default();
                        self.next_action = None;
                    }
                }
            }

            if !any_ready {
                ui.label(
                    Text::new("Configure the selected service in Connections to enable sending.")
                        .size(12.0)
                        .color(p.warn),
                );
            }
            if self.planning && ids.len() > 1 {
                ui.label(
                    Text::new("Select one service for desktop planning.")
                        .size(12.0)
                        .color(p.warn),
                );
            }

            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                {
                    if ui.add(ghost_btn("Dictate", p)).clicked() {
                        self.proposal.clear();
                        self.next_action = None;
                        self.start_listening(false);
                    }
                    if ui.add(ghost_btn("Live voice", p)).clicked() {
                        self.proposal.clear();
                        self.next_action = None;
                        self.start_listening(true);
                    }
                    let mut muted = self.voice_session.muted();
                    if ui.checkbox(&mut muted, "Mute").changed() {
                        self.voice_session.set_muted(muted);
                        if muted {
                            self.voice_mgr.stop();
                        }
                    }
                    ui.checkbox(&mut self.voice_session.auto_speak, "Talk back");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_send = any_ready
                        && (!hosted || self.paid)
                        && (!self.planning || ids.len() == 1)
                        && !self.prompt.trim().is_empty();
                    let label = if self.planning {
                        "Request next action"
                    } else {
                        "Send"
                    };
                    if ui.add_enabled(can_send, primary_btn(label, p)).clicked() {
                        self.send();
                    }
                    if ui.add(ghost_btn("Clear", p)).clicked() {
                        self.stop();
                        self.answer.clear();
                        self.prompt.clear();
                        self.status.clear();
                    }
                });
            });
        });
    }

    #[cfg(windows)]
    fn render_review(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if let Some(d) = self.next_action.clone() {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.5_f32, p.warn))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            Text::new("Review next action")
                                .size(17.0)
                                .strong()
                                .color(p.text),
                        );
                        chip(ui, &format!("{:?}", d.action.risk()), p.warn, p.warn_bg);
                    });
                    ui.label(Text::new(&d.purpose).color(p.text));
                    ui.label(
                        Text::new(format!("Action: {}", d.action.name()))
                            .size(12.5)
                            .color(p.muted),
                    );
                    if let Some(check) = d.action.check() {
                        if !check.is_empty() {
                            ui.label(
                                Text::new(format!("Check for {check:?}"))
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        }
                    }
                    match &d.action {
                        Tool::Ocr { .. } => {
                            ui.label(
                                Text::new("Local capture includes overlapping windows.")
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        }
                        Tool::Paint { paths } => {
                            ui.label(
                                Text::new(format!(
                                    "{} strokes on a blank Paint canvas. Move the mouse or press a key to stop.",
                                    paths.len()
                                ))
                                .size(12.0)
                                .color(p.muted),
                            );
                            ui.collapsing("Inspect paths", |ui| {
                                for path in paths {
                                    ui.label(format!("{} {:?}", path.color, path.points));
                                }
                            });
                        }
                        _ => {}
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.add(primary_btn("Run this action", p)).clicked() {
                            self.start(vec![d.action.name().to_owned()]);
                            if let Some(run) = &mut self.run {
                                run.decision = Some(d);
                            }
                        }
                        if ui.add(ghost_btn("Discard", p)).clicked() {
                            self.next_action = None;
                        }
                    });
                });
            return;
        }
        if !self.proposal.is_empty() {
            Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.5_f32, p.warn))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.label(
                        Text::new("Review local plan")
                            .size(17.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.label(Text::new(self.proposal.join("  →  ")).color(p.text));
                    if self.proposal.iter().any(|s| s == "ocr") {
                        ui.label(
                            Text::new("Reads the visible foreground window locally, including overlapping windows.")
                                .size(12.0)
                                .color(p.muted),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui.add(primary_btn("Run these steps", p)).clicked() {
                            self.start(self.proposal.clone());
                        }
                        if ui.add(ghost_btn("Discard plan", p)).clicked() {
                            self.proposal.clear();
                            self.next_action = None;
                            self.status.clear();
                        }
                    });
                });
        }
    }

    fn render_tools(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.label(
                Text::new("Local Desktop Tools")
                    .size(22.0)
                    .strong()
                    .color(p.text),
            );
            chip(ui, "0 tokens · Local only", p.ok, p.accent_dim);
        });
        ui.label(
            Text::new("Direct Windows actions with no model request. Switch to the target window during the 3-second countdown.")
                .size(12.5)
                .color(p.muted),
        );
        ui.add_space(6.0);
        #[cfg(windows)]
        {
            let items = [
                (
                    "Read active window",
                    "Run local OCR on the visible foreground window.",
                    "ocr",
                ),
                (
                    "Inspect focus",
                    "Show metadata for the currently focused UI element.",
                    "focus",
                ),
                (
                    "List windows",
                    "Display visible desktop window titles locally.",
                    "windows",
                ),
                (
                    "Open Notepad",
                    "Launch Windows Notepad via the allowlisted driver.",
                    "notepad",
                ),
                (
                    "Open Calculator",
                    "Launch Windows Calculator via the allowlisted driver.",
                    "calculator",
                ),
            ];
            for chunk in items.chunks(2) {
                ui.columns(2, |cols| {
                    for (idx, (title, desc, step)) in chunk.iter().enumerate() {
                        card(p).show(&mut cols[idx], |ui| {
                            ui.label(Text::new(*title).size(14.5).strong().color(p.text));
                            ui.label(Text::new(*desc).size(12.0).color(p.muted));
                            ui.add_space(4.0);
                            if ui.add(ghost_btn("Run", p)).clicked() {
                                self.start(vec![(*step).into()]);
                            }
                        });
                    }
                });
            }
        }
        #[cfg(not(windows))]
        {
            card(p).show(ui, |ui| {
                ui.label(Text::new("Windows-only native tools").strong().color(p.text));
                ui.label(
                    Text::new("Native window control, OCR, UI Automation, and speech run on Windows. Use the Assistant and Connections tabs on this platform.")
                        .size(12.5)
                        .color(p.muted),
                );
            });
        }
    }

    fn render_answer(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, p: &Palette, busy: bool) {
        if self.answer.is_empty() {
            return;
        }
        card(p).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(Text::new("Response").size(14.0).strong().color(p.accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let copied = self
                        .copied_flash
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(2));
                    if ui
                        .add(ghost_btn(if copied { "Copied" } else { "Copy" }, p))
                        .clicked()
                    {
                        ctx.copy_text(self.answer.clone());
                        self.copied_flash = Some(std::time::Instant::now());
                    }
                    let pin_label = if self.overlay {
                        "Unpin guide"
                    } else {
                        "Pin overlay"
                    };
                    if ui.add(ghost_btn(pin_label, p)).clicked() {
                        self.overlay = !self.overlay;
                    }
                    #[cfg(windows)]
                    if ui
                        .add_enabled(!busy, ghost_btn("Read aloud", p))
                        .clicked()
                    {
                        let text = self.answer.clone();
                        self.speak_text(&text);
                    }
                    let _ = busy;
                });
            });
            ui.separator();
            ui.add(egui::Label::new(Text::new(&self.answer).size(13.5).color(p.text)).selectable(true));
        });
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
        let busy = busy || self.run.is_some() || self.voice_session.is_active();
        if busy || self.copied_flash.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            ctx.request_repaint_after(Duration::from_millis(24));
        }

        self.render_top_bar(ctx, &p, busy);
        self.render_status_bar(ctx, &p, busy);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(20))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 12.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_enabled_ui(!busy, |ui| match self.tab {
                        Tab::Connections => self.render_connections(ui, &p),
                        Tab::Tools => self.render_tools(ui, &p),
                        Tab::Assistant => {
                            if self.next_action.is_none() && self.proposal.is_empty() {
                                self.render_composer(ui, &p);
                            }
                            #[cfg(windows)]
                            self.render_review(ui, &p);
                        }
                    });
                    if self.tab == Tab::Assistant {
                        self.render_answer(ctx, ui, &p, busy);
                    }
                });
            });

        if self.overlay {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("guide"),
                egui::ViewportBuilder::default()
                    .with_title("Glide Guide")
                    .with_always_on_top()
                    .with_transparent(true)
                    .with_inner_size([380.0, 250.0]),
                |guide, _| {
                    egui::CentralPanel::default()
                        .frame(
                            Frame::new()
                                .fill(p.overlay_bg)
                                .stroke(Stroke::new(1.5_f32, p.accent))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(14),
                        )
                        .show(guide, |ui| {
                            ui.horizontal(|ui| {
                                chip(ui, "Glide Guide", p.accent, p.accent_dim);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.add(ghost_btn("Dismiss", &p)).clicked()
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
            .with_inner_size([760.0, 680.0])
            .with_min_inner_size([540.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Project Glide",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx, true);
            Ok(Box::new({
                let mut app = Glide::default();
                app.service = if codex::opencode_path().is_some() {
                    5
                } else {
                    0
                };
                app.accounts[5].model = codex::FREE.into();
                app.planning = cfg!(windows);
                #[cfg(windows)]
                app.load_saved_keys();
                #[cfg(windows)]
                if let [flag, steps] = std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
                    if flag == "--review" {
                        match plan::parse(steps) {
                            Ok(proposal) => {
                                app.proposal = proposal;
                                app.status =
                                    "External proposal · Check every step before running".into();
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
