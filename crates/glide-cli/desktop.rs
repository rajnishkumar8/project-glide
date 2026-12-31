#![cfg_attr(windows, windows_subsystem = "windows")]
mod plan;
use eframe::egui;
use glide_core::provider::*;
use serde_json::{json, Value};
use std::{io::Read, sync::mpsc, time::Duration};

const SERVICES: [(&str, &str); 4] = [
    ("Ollama", "http://127.0.0.1:11434/v1/chat/completions"),
    ("OpenAI", "https://api.openai.com/v1/chat/completions"),
    ("Groq", "https://api.groq.com/openai/v1/chat/completions"),
    ("Custom", ""),
];

#[derive(Default, Clone)]
struct Account {
    model: String,
    key: String,
    endpoint: String,
    selected: bool,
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
        let (name, url) = SERVICES[self.service];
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

#[cfg(windows)]
mod speech {
    use std::{
        io::Write,
        os::windows::process::CommandExt,
        process::{Child, Command, Stdio},
    };
    pub fn start(text: Option<&str>) -> std::io::Result<Child> {
        let root = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
        let exe =
            std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let script = if text.is_some() {
            r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; [Console]::InputEncoding=[Text.UTF8Encoding]::new($false); $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak([Console]::In.ReadToEnd())"#
        } else {
            r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $r=New-Object System.Speech.Recognition.SpeechRecognitionEngine; $r.LoadGrammar([System.Speech.Recognition.DictationGrammar]::new()); $r.SetInputToDefaultAudioDevice(); $r.InitialSilenceTimeout=[TimeSpan]::FromSeconds(6); $v=$r.Recognize(); if(!$v){exit 1}; [Console]::Write($v.Text)"#
        };
        let mut child = Command::new(exe)
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(value) = text {
            let mut input = child.stdin.take().unwrap();
            let data: String = value.chars().take(3000).collect();
            std::thread::spawn(move || {
                let _ = input.write_all(data.as_bytes());
            });
        }
        Ok(child)
    }
}

#[derive(Default)]
struct Glide {
    service: usize,
    accounts: [Account; 4],
    paid: bool,
    config: bool,
    planning: bool,
    proposal: Vec<String>,
    continuous: bool,
    #[cfg(windows)]
    run: Option<Run>,
    prompt: String,
    answer: String,
    status: String,
    overlay: bool,
    pending: Vec<(&'static str, mpsc::Receiver<Result<String, String>>)>,
    #[cfg(windows)]
    speech: Option<(std::process::Child, bool, std::time::Instant)>,
}

impl Glide {
    fn stop(&mut self) {
        self.pending.clear();
        self.proposal.clear();
        self.continuous = false;
        #[cfg(windows)]
        {
            self.run = None;
        }
        self.overlay = false;
        self.paid = false;
        #[cfg(windows)]
        if let Some((mut child, _, _)) = self.speech.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.status = "Stopped locally. Submitted requests may still finish remotely.".into();
    }

    fn recipients(&self) -> Vec<usize> {
        (0..4)
            .filter(|&i| i == self.service || self.accounts[i].selected)
            .collect()
    }
    fn send(&mut self) {
        self.proposal.clear();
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
                format!("{}{}", plan::INSTRUCTION, self.prompt)
            } else {
                self.prompt.clone()
            };
            let (tx, rx) = mpsc::channel();
            self.pending.push((SERVICES[i].0, rx));
            std::thread::spawn(move || {
                let _ = tx.send(ask(client, model, prompt, paid));
            });
        }
        self.status = "Waiting for a reply…".into();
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
            self.status = "Reply received".into();
            if self.planning {
                match reply.and_then(|text| plan::parse(&text)) {
                    Ok(steps) => {
                        self.proposal = steps;
                        self.status = "Review every step before running".into();
                    }
                    Err(error) => self.status = error,
                }
            } else {
                self.answer
                    .push_str(&format!("{name}\n{}\n\n", reply.unwrap_or_else(|e| e)));
            }
        }
    }
    #[cfg(windows)]
    fn voice(&mut self, dictate: bool) {
        match speech::start(if dictate { None } else { Some(&self.answer) }) {
            Ok(child) => {
                self.speech = Some((child, dictate, std::time::Instant::now()));
                self.status = if dictate {
                    "Listening locally..."
                } else {
                    "Reading aloud..."
                }
                .into();
            }
            Err(_) => self.status = "Windows speech unavailable".into(),
        }
    }

    #[cfg(windows)]
    fn poll_voice(&mut self) {
        if let Some((mut child, dictate, start)) = self.speech.take() {
            match child.try_wait() {
                Ok(None) if start.elapsed().as_secs() < if dictate { 25 } else { 300 } => {
                    self.speech = Some((child, dictate, start));
                    return;
                }
                Ok(Some(code)) if code.success() => {
                    if dictate {
                        let mut text = String::new();
                        if let Some(out) = child.stdout.take() {
                            let _ = out.take(8192).read_to_string(&mut text);
                        }
                        if !self.prompt.is_empty() {
                            self.prompt.push(' ');
                        }
                        self.prompt.push_str(text.trim());
                        self.status = "Review your dictation before sending.".into();
                        if self.continuous {
                            self.voice(true);
                        }
                    } else {
                        self.status = "Finished reading.".into();
                    }
                    return;
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            self.continuous = false;
            self.status =
                "Speech failed or timed out. Check Windows speech language and audio devices."
                    .into();
        }
    }

    #[cfg(windows)]
    fn start(&mut self, steps: Vec<String>) {
        self.proposal.clear();
        self.answer.clear();
        self.overlay = false;
        self.run = Some(Run {
            steps: steps.into(),
            next: std::time::Instant::now() + Duration::from_secs(3),
            active: None,
        });
        self.status = "Switch windows now · Starting in 3 seconds".into();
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
                Ok(Ok(text)) => {
                    self.answer.push_str(&format!("{text}\n\n"));
                    run.active = None;
                    run.next = std::time::Instant::now() + Duration::from_millis(850);
                }
                Err(mpsc::TryRecvError::Empty) => {}
                _ => {
                    self.status = "Step failed. Remaining steps cancelled.".into();
                    return;
                }
            }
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
            std::thread::spawn(move || {
                let _ = tx.send(plan::execute(&step));
            });
        }
        self.run = Some(run);
    }
}
#[cfg(windows)]
struct Run {
    steps: std::collections::VecDeque<String>,
    next: std::time::Instant,
    active: Option<mpsc::Receiver<Result<String, String>>>,
}
impl Drop for Glide {
    fn drop(&mut self) {
        self.stop()
    }
}

use egui::{Color32 as Color, Frame, RichText as Text};
const INK: Color = Color::from_rgb(23, 42, 76);
const BLUE: Color = Color::from_rgb(40, 83, 206);
const PAPER: Color = Color::from_rgb(241, 245, 252);
fn primary(label: &str) -> egui::Button<'_> {
    egui::Button::new(Text::new(label).color(Color::WHITE).strong())
        .fill(BLUE)
        .min_size(egui::vec2(112., 36.))
}
impl Glide {
    fn connections(&mut self, ui: &mut egui::Ui) {
        if self.config {
            ui.heading("Connections");
            ui.label("Select a primary service. Add others to compare replies. Keys stay in memory until reset or exit.");
            ui.horizontal_wrapped(|ui| {
                for (i, (name, _)) in SERVICES.iter().enumerate() {
                    if ui.selectable_value(&mut self.service, i, *name).changed() {
                        self.paid = false;
                        self.proposal.clear();
                    }
                }
            });
            let a = &mut self.accounts[self.service];
            if self.service == 3
                && ui
                    .add(
                        egui::TextEdit::singleline(&mut a.endpoint)
                            .hint_text("Full chat completions URL")
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
            {
                a.key.clear();
                self.paid = false;
            }
            ui.add(
                egui::TextEdit::singleline(&mut a.model)
                    .hint_text("Model ID")
                    .desired_width(f32::INFINITY),
            );
            if self.service != 0 {
                ui.add(
                    egui::TextEdit::singleline(&mut a.key)
                        .password(true)
                        .hint_text("Session API key (optional for Custom)")
                        .desired_width(f32::INFINITY),
                );
            }
            if ui
                .checkbox(&mut a.selected, "Include when using other services")
                .changed()
            {
                self.paid = false;
                self.proposal.clear();
            }
            ui.horizontal(|ui| {
                if ui.add(primary("Done")).clicked() {
                    self.config = false;
                }
                if ui.button("Reset all").clicked() {
                    *self = Self::default();
                }
            });
            ui.separator();
        }
    }
    fn composer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                Text::new("What should we do?")
                    .size(24.)
                    .strong()
                    .color(INK),
            );
            #[cfg(windows)]
            if ui
                .checkbox(&mut self.planning, "Draft a desktop plan")
                .changed()
            {
                self.proposal.clear();
            }
        });
        Frame::new()
            .fill(Color::WHITE)
            .corner_radius(14)
            .inner_margin(16)
            .show(ui, |ui| {
                if ui
                    .add(
                        egui::TextEdit::multiline(&mut self.prompt)
                            .frame(false)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .hint_text("Type an instruction or dictate it…"),
                    )
                    .changed()
                {
                    self.proposal.clear();
                }
                ui.separator();
                let ids = self.recipients();
                let names = ids
                    .iter()
                    .map(|&i| SERVICES[i].0)
                    .collect::<Vec<_>>()
                    .join(" + ");
                if ui.link(format!("Send to {names}")).clicked() {
                    self.config = true;
                }
                let hosted = ids.iter().any(|&i| i != 0);
                if ids.contains(&3) {
                    ui.label(format!(
                        "Custom destination · {}",
                        self.accounts[3].endpoint
                    ));
                }
                if hosted {
                    ui.checkbox(&mut self.paid, "Allow possible charges for this send");
                }
                let ready = ids.iter().all(|&i| {
                    let a = &self.accounts[i];
                    !a.model.trim().is_empty()
                        && match i {
                            0 => true,
                            3 => endpoint(&a.endpoint).is_ok(),
                            _ => !a.key.is_empty(),
                        }
                });
                if !ready {
                    ui.label("Open Connections to configure each selected service.");
                }
                if self.planning && ids.len() > 1 {
                    ui.label("Choose one service for planning.");
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            ready
                                && (!hosted || self.paid)
                                && (!self.planning || ids.len() == 1)
                                && !self.prompt.trim().is_empty(),
                            primary(if self.planning { "Draft plan" } else { "Send" }),
                        )
                        .clicked()
                    {
                        self.send();
                    }
                    #[cfg(windows)]
                    {
                        if ui.button("Dictate").clicked() {
                            self.proposal.clear();
                            self.voice(true);
                        }
                        if ui.button("Live dictation").clicked() {
                            self.proposal.clear();
                            self.continuous = true;
                            self.voice(true);
                        }
                    }
                    if ui.button("Clear").clicked() {
                        *self = Self::default();
                    }
                });
            });
    }
    #[cfg(windows)]
    fn local_controls(&mut self, ui: &mut egui::Ui) {
        {
            if !self.proposal.is_empty() {
                ui.heading("Review local actions");
                ui.label(self.proposal.join("  →  "));
                if self.proposal.iter().any(|s| s == "ocr") {
                    ui.label("Reads the visible foreground window region locally, including any overlapping windows.");
                }
                if ui.button("Discard plan").clicked() {
                    self.proposal.clear();
                    self.status.clear();
                    return;
                }
                if ui.add(primary("Run these steps")).clicked() {
                    self.start(self.proposal.clone());
                }
            }
            ui.add_space(5.);
            ui.strong("On this PC");
            ui.horizontal_wrapped(|ui| {
                for (title, step) in [
                    ("Read active window", "ocr"),
                    ("Inspect focus", "focus"),
                    ("List windows", "windows"),
                    ("Open Notepad", "notepad"),
                    ("Open Calculator", "calculator"),
                ] {
                    if ui.button(title).clicked() {
                        self.start(vec![step.into()]);
                    }
                }
            });
            ui.small(
                "Local actions start after 3 seconds. Screen text may contain private information.",
            );
        }
    }
}
impl eframe::App for Glide {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.stop();
        }
        self.poll();
        #[cfg(windows)]
        {
            if (self.speech.is_some() || !self.pending.is_empty())
                && glide_platform_windows::perception::escape_pressed()
            {
                self.stop();
            }
            self.poll_voice();
            self.tick();
        }
        let busy = !self.pending.is_empty();
        #[cfg(windows)]
        let busy = busy || self.run.is_some() || self.speech.is_some();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(24));
        }
        egui::TopBottomPanel::top("bar")
            .frame(Frame::new().fill(INK).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36., 32.), egui::Sense::hover());
                    let p = |x, y| r.min + egui::vec2(x, y);
                    for (pts, color) in [
                        (vec![p(0., 14.), p(34., 2.), p(12., 19.)], Color::WHITE),
                        (
                            vec![p(12., 22.), p(34., 2.), p(18., 31.)],
                            Color::from_rgb(98, 211, 240),
                        ),
                    ] {
                        ui.painter().add(egui::Shape::convex_polygon(
                            pts,
                            color,
                            egui::Stroke::NONE,
                        ));
                    }
                    ui.label(Text::new("Glide").size(25.).strong().color(Color::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(Text::new("Stop   Esc").strong().color(INK))
                                    .fill(Color::from_rgb(255, 190, 174)),
                            )
                            .clicked()
                        {
                            self.stop();
                        }
                        if ui
                            .add_enabled(!busy, egui::Button::new("Connections"))
                            .clicked()
                        {
                            self.config = !self.config;
                        }
                    });
                });
            });
        egui::TopBottomPanel::bottom("status")
            .frame(Frame::new().fill(Color::WHITE).inner_margin(12))
            .show(ctx, |ui| {
                ui.label(if self.status.is_empty() {
                    "Ready · Screen and microphone off"
                } else {
                    &self.status
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(PAPER).inner_margin(22))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10., 12.);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        self.connections(ui);
                        self.composer(ui);
                        #[cfg(windows)]
                        self.local_controls(ui);
                    });
                    if !self.answer.is_empty() {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.overlay, "Pin above other windows");
                            #[cfg(windows)]
                            if ui
                                .add_enabled(!busy, egui::Button::new("Read aloud"))
                                .clicked()
                            {
                                self.voice(false);
                            }
                        });
                        ui.label(&self.answer);
                    }
                });
            });
        if self.overlay {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("guide"),
                egui::ViewportBuilder::default()
                    .with_title("Glide guide")
                    .with_always_on_top()
                    .with_transparent(true)
                    .with_inner_size([360.0, 240.0]),
                |guide, _| {
                    egui::CentralPanel::default()
                        .frame(
                            Frame::new()
                                .fill(Color::from_rgba_unmultiplied(238, 245, 255, 224))
                                .inner_margin(16),
                        )
                        .show(guide, |ui| {
                            if ui.button("Dismiss").clicked()
                                || guide.input(|i| {
                                    i.viewport().close_requested()
                                        || i.key_pressed(egui::Key::Escape)
                                })
                            {
                                self.overlay = false;
                            }
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                ui.label(&self.answer);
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
            .with_inner_size([800.0, 720.0])
            .with_min_inner_size([490.0, 550.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Project Glide",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            cc.egui_ctx.style_mut(|s| {
                s.spacing.button_padding = egui::vec2(12., 8.);
                s.visuals.override_text_color = Some(INK);
            });
            Ok(Box::new({
                let mut app = Glide::default();
                app.service = 1;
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
mod tests {
    use super::*;
    #[test]
    fn response_limits_and_shape() {
        assert_eq!(
            decode(&br#"{"choices":[{"message":{"content":"hello"}}]}"#[..]),
            Ok("hello".into())
        );
        assert!(decode(&b"{}"[..]).is_err());
        assert!(decode(&b"bad"[..]).is_err());
        assert_eq!(decode(std::io::repeat(0)), Err("Response too large"));
    }
    #[test]
    fn hosted_routes_require_opt_in() {
        for service in [1, 2] {
            let client = Client {
                endpoint: String::new(),
                service,
                key: String::new(),
            };
            assert_eq!(
                ask(client, "demo".into(), "hello".into(), false).unwrap_err(),
                "Request blocked by routing policy"
            );
        }
    }
    #[test]
    fn stop_discards_late_responses() {
        let (tx, rx) = mpsc::channel();
        let mut app = Glide::default();
        app.pending.push(("demo", rx));
        app.stop();
        assert!(tx.send(Ok("late".into())).is_err());
    }
}
#[test]
fn private_endpoints() {
    assert!(endpoint("http://127.0.0.1:8080/v1/chat/completions").is_ok());
    for invalid in [
        "http://example.com",
        "https://key@example.com",
        "file:///tmp",
        "https://host/?token=foo",
    ] {
        assert!(endpoint(invalid).is_err());
    }
}
#[test]
fn comparison_deduplicates() {
    let mut app = Glide::default();
    app.accounts[0].selected = true;
    app.accounts[2].selected = true;
    assert_eq!(app.recipients(), [0, 2]);
}
#[cfg(windows)]
#[test]
fn stop_drops_delayed_desktop_work() {
    let mut app = Glide::default();
    for _ in 0..100 {
        app.start(vec!["windows".into(), "foreground".into()]);
        let started = std::time::Instant::now();
        app.stop();
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(app.run.is_none());
    }
}

#[test]
fn concurrent_replies_keep_source_and_never_run() {
    let mut app = Glide::default();
    let (a, ra) = mpsc::channel();
    let (b, rb) = mpsc::channel();
    app.pending = vec![("one", ra), ("two", rb)];
    b.send(Ok("second".into())).unwrap();
    app.poll();
    assert_eq!(app.pending.len(), 1);
    a.send(Ok("[\"calculator\"]".into())).unwrap();
    app.poll();
    assert!(app.answer.starts_with("two\nsecond"));
    assert!(app.answer.contains("one\n"));
    assert!(app.proposal.is_empty());
}
