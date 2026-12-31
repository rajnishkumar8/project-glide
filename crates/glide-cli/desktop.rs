#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui;
use glide_core::provider::*;
use serde_json::{json, Value};
use std::{io::Read, sync::mpsc, time::Duration};

const SERVICES: [(&str, &str); 3] = [
    ("Ollama", "http://127.0.0.1:11434/v1/chat/completions"),
    ("OpenAI", "https://api.openai.com/v1/chat/completions"),
    ("Groq", "https://api.groq.com/openai/v1/chat/completions"),
];

struct Client {
    service: usize,
    key: String,
}

fn decode(reader: impl Read) -> Result<String, &'static str> {
    let mut data = Vec::new();
    reader.take(1048577).read_to_end(&mut data).map_err(|_| "Read failed")?;
    if data.len() > 1048576 { return Err("Response too large"); }
    let body: Value = serde_json::from_slice(&data).map_err(|_| "Invalid JSON")?;
    body["choices"][0]["message"]["content"].as_str()
        .filter(|s| !s.trim().is_empty()).map(String::from).ok_or("No text in response")
}

impl TextProvider for Client {
    type Error = &'static str;
    fn complete(&mut self, profile: &Profile, prompt: &str) -> Result<String, Self::Error> {
        let (name, url) = SERVICES[self.service];
        if profile.id != name || profile.model.provider != name { return Err("Account mismatch"); }
        let agent = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(60)).build();
        let mut req = agent.post(url);
        if self.service != 0 {
            if !self.key.bytes().all(|b| b.is_ascii_graphic()) || self.key.is_empty() {
                return Err("Check your API key");
            }
            req = req.set("Authorization", &format!("Bearer {}", self.key));
        }
        let result = req.send_json(json!({
            "model": profile.model.model, "stream": false,
            "messages": [{"role": "user", "content": prompt}]
        })).map_err(|e| match e {
            ureq::Error::Status(401 | 403, _) => "Access denied. Check your key and model.",
            ureq::Error::Status(429, _) => "Quota or rate limit reached.",
            ureq::Error::Status(400 | 404, _) => "Check the model ID and endpoint.",
            _ => "Request failed. Check the service or connection.",
        })?;
        if result.status() != 200 { return Err("Unexpected response"); }
        decode(result.into_reader())
    }
}

fn ask(mut client: Client, model: String, prompt: String, paid: bool) -> Result<String, String> {
    let name = SERVICES[client.service].0;
    let local = client.service == 0;
    let profile = Profile {
        id: name.into(), available: true, free_quota_verified: false,
        connection: if local { Connection::SelfHosted } else { Connection::ApiKey },
        model: ModelDescriptor {
            provider: name.into(), model, capabilities: vec![Capability::Text],
            pricing: if local { Pricing::SelfHosted } else { Pricing::Paid },
        },
    };
    let route = Route {
        required: &[Capability::Text], accounts: &[name],
        cost: if paid { CostPolicy::AllowPaid } else { CostPolicy::FreeOnly },
    };
    route.complete_text(&[profile], &mut client, &prompt).map_err(|e| match e {
        TextError::Provider(s) => s.to_owned(),
        _ => "Request blocked by routing policy".into(),
    })
}

#[cfg(windows)]
mod speech {
    use std::{io::Write, os::windows::process::CommandExt, process::{Child, Command, Stdio}};
    pub fn start(text: Option<&str>) -> std::io::Result<Child> {
        let root = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
        let exe = std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let script = if text.is_some() {
            r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; [Console]::InputEncoding=[Text.UTF8Encoding]::new($false); $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak([Console]::In.ReadToEnd())"#
        } else {
            r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $r=New-Object System.Speech.Recognition.SpeechRecognitionEngine; $r.LoadGrammar([System.Speech.Recognition.DictationGrammar]::new()); $r.SetInputToDefaultAudioDevice(); $r.InitialSilenceTimeout=[TimeSpan]::FromSeconds(6); $v=$r.Recognize(); if(!$v){exit 1}; [Console]::Write($v.Text)"#
        };
        let mut child = Command::new(exe).creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        if let Some(value) = text {
            let mut input = child.stdin.take().unwrap();
            let data: String = value.chars().take(3000).collect();
            std::thread::spawn(move || { let _ = input.write_all(data.as_bytes()); });
        }
        Ok(child)
    }
}

#[derive(Default)]
struct Glide {
    service: usize, model: String, key: String, paid: bool,
    prompt: String, answer: String, status: String, overlay: bool,
    pending: Option<mpsc::Receiver<Result<String, String>>>,
    #[cfg(windows)]
    speech: Option<(std::process::Child, bool, std::time::Instant)>,
}

impl Glide {
    fn stop(&mut self) {
        self.pending = None;
        self.overlay = false;
        self.paid = false;
        #[cfg(windows)]
        if let Some((mut child, _, _)) = self.speech.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.status = "Stopped locally. Submitted requests may still finish remotely.".into();
    }

    fn send(&mut self) {
        let client = Client { service: self.service, key: self.key.clone() };
        let model = self.model.trim().to_owned();
        let prompt = self.prompt.clone();
        let paid = std::mem::take(&mut self.paid);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.answer.clear();
        self.overlay = false;
        self.status = format!("Waiting for {}...", SERVICES[self.service].0);
        std::thread::spawn(move || { let _ = tx.send(ask(client, model, prompt, paid)); });
    }

    #[cfg(windows)]
    fn voice(&mut self, dictate: bool) {
        match speech::start(if dictate { None } else { Some(&self.answer) }) {
            Ok(child) => {
                self.speech = Some((child, dictate, std::time::Instant::now()));
                self.status = if dictate { "Listening locally..." } else { "Reading aloud..." }.into();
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
                        if !self.prompt.is_empty() { self.prompt.push(' '); }
                        self.prompt.push_str(text.trim());
                        self.status = "Review your dictation before sending.".into();
                    } else { self.status = "Finished reading.".into(); }
                    return;
                }
                _ => { let _ = child.kill(); let _ = child.wait(); }
            }
            self.status = "Speech failed or timed out. Check Windows speech language and audio devices.".into();
        }
    }

    #[cfg(windows)]
    fn desktop(&mut self, ui: &mut egui::Ui) {
        use glide_core::{Action, App, Engine, Mode, Outcome};
        use glide_platform_windows::WindowsDriver;
        ui.horizontal_wrapped(|ui| {
            for (label, action) in [
                ("List windows locally", Action::ListWindows),
                ("Open Notepad", Action::OpenApp(App::Notepad)),
                ("Open Calculator", Action::OpenApp(App::Calculator)),
            ] {
                if ui.button(label).clicked() {
                    let engine = Engine::default();
                    let mode = if matches!(action, Action::OpenApp(_)) { Mode::Agent } else { Mode::Observe };
                    let session = engine.begin(mode);
                    let result = engine.dispatch(session, &action, &mut WindowsDriver);
                    engine.stop();
                    self.overlay = false;
                    match result {
                        Ok(Outcome::Windows(items)) => {
                            self.answer = items.iter().map(|w| w.title.as_str()).collect::<Vec<_>>().join("\n");
                            self.status = "Local window titles only. Never included in requests.".into();
                        }
                        Ok(Outcome::AppStarted { .. }) => self.status = "Launch requested.".into(),
                        _ => self.status = "Windows action failed.".into(),
                    }
                }
            }
        });
    }
}

impl Drop for Glide { fn drop(&mut self) { self.stop(); } }

impl eframe::App for Glide {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.stop(); }
        if let Some(rx) = self.pending.take() {
            match rx.try_recv() {
                Ok(Ok(answer)) => { self.answer = answer; self.status = "Reply received.".into(); }
                Ok(Err(err)) => self.status = err,
                Err(mpsc::TryRecvError::Empty) => self.pending = Some(rx),
                Err(_) => self.status = "Request interrupted.".into(),
            }
        }
        #[cfg(windows)]
        self.poll_voice();
        let busy = self.pending.is_some();
        #[cfg(windows)]
        let busy = busy || self.speech.is_some();
        if busy { ctx.request_repaint_after(Duration::from_millis(80)); }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
            ui.horizontal(|ui| {
                ui.heading("Glide");
                if ui.button("Stop  ·  Esc").clicked() { self.stop(); }
            });
            ui.label(&self.status);
            ui.separator();
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, (label, _)) in SERVICES.iter().enumerate() {
                        if ui.selectable_value(&mut self.service, index, *label).changed() {
                            self.key.clear();
                            self.model.clear();
                            self.paid = false;
                            self.answer.clear();
                            self.overlay = false;
                            self.status.clear();
                        }
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut self.model).hint_text("Exact model ID").desired_width(f32::INFINITY));
                if self.service != 0 {
                    ui.add(egui::TextEdit::singleline(&mut self.key).password(true).hint_text("API key for this session").desired_width(f32::INFINITY));
                    ui.checkbox(&mut self.paid, "Allow possible charges for this request");
                } else { ui.small("Uses your running Ollama server on 127.0.0.1:11434. Choose an installed local model."); }
                ui.add(egui::TextEdit::multiline(&mut self.prompt).desired_rows(4).desired_width(f32::INFINITY).hint_text("Ask a question or request step-by-step guidance"));
                ui.horizontal_wrapped(|ui| {
                    let ready = !self.prompt.trim().is_empty() && !self.model.trim().is_empty()
                        && (self.service == 0 || (self.paid && !self.key.is_empty()));
                    if ui.add_enabled(ready, egui::Button::new(format!("Send to {}", SERVICES[self.service].0))).clicked() { self.send(); }
                    #[cfg(windows)]
                    if ui.button("Dictate").clicked() { self.voice(true); }
                    if ui.button("Clear").clicked() {
                        self.prompt.clear(); self.answer.clear(); self.key.clear();
                        self.paid = false; self.overlay = false; self.status.clear();
                    }
                });
                #[cfg(windows)]
                self.desktop(ui);
            });
            ui.separator();
            if !self.answer.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.overlay, "Pin above other windows");
                    #[cfg(windows)]
                    if ui.add_enabled(!busy, egui::Button::new("Read aloud")).clicked() { self.voice(false); }
                });
                egui::ScrollArea::vertical().show(ui, |ui| { ui.label(&self.answer); });
            }
        });
        if self.overlay {
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("guide"),
                egui::ViewportBuilder::default().with_title("Glide guide").with_always_on_top()
                    .with_inner_size([360.0, 240.0]), |guide, _| {
                egui::CentralPanel::default().show(guide, |ui| {
                    if ui.button("Dismiss").clicked() || guide.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                        self.overlay = false;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| { ui.label(&self.answer); });
                });
            });
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([620.0, 680.0]).with_min_inner_size([490.0, 550.0]),
        ..Default::default()
    };
    eframe::run_native("Project Glide", options, Box::new(|_| Ok(Box::<Glide>::default())))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn response_limits_and_shape() {
        assert_eq!(decode(&br#"{"choices":[{"message":{"content":"hello"}}]}"#[..]), Ok("hello".into()));
        assert!(decode(&b"{}"[..]).is_err());
        assert!(decode(&b"bad"[..]).is_err());
        assert_eq!(decode(std::io::repeat(0)), Err("Response too large"));
    }
    #[test]
    fn hosted_routes_require_opt_in() {
        for service in [1, 2] {
            let client = Client { service, key: String::new() };
            assert_eq!(ask(client, "demo".into(), "hello".into(), false).unwrap_err(), "Request blocked by routing policy");
        }
    }
    #[test]
    fn stop_discards_late_responses() {
        let (tx, rx) = mpsc::channel();
        let mut app = Glide::default();
        app.pending = Some(rx);
        app.stop();
        assert!(tx.send(Ok("late".into())).is_err());
    }
}
