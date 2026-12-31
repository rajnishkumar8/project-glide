//! Local voice controller for Windows:
//! - Captures 16 kHz mono PCM directly via winmm.dll with live RMS level metering.
//! - Transcribes offline via transcribe.cpp reusing Handy's Parakeet TDT .gguf models.
//! - Speaks replies via Windows SpeechSynthesizer (sentence-chunked, instant Stop).

#[cfg(windows)]
mod platform {
    use glide_core::input::Stop;
    use glide_core::voice::{
        preferred_model_index, split_speak_chunks, SpeechModelInfo, VadConfig,
    };
    use glide_platform_windows::audio::{list_microphones, record_utterance};
    use glide_platform_windows::transcribe::{
        discover_models, find_runtime_dir, glide_models_dir, TranscribeEngine,
    };
    use std::{
        collections::VecDeque,
        io::Write,
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Child, Command, Stdio},
        sync::{
            atomic::{AtomicU32, Ordering},
            mpsc, Arc, Mutex,
        },
        thread,
        time::Duration,
    };

    #[derive(Debug, Clone)]
    pub enum WorkerEvent {
        Listening,
        Transcribing,
        FinalText(String),
        NoSpeech,
        BackendReady(String),
        Error(String),
        SpeakDone,
    }

    pub struct VoiceManager {
        pub models: Vec<SpeechModelInfo>,
        pub selected_model: Option<usize>,
        pub microphones: Vec<String>,
        pub runtime_ready: bool,
        pub backend_label: String,
        level_bits: Arc<AtomicU32>,
        engine: Arc<Mutex<Option<TranscribeEngine>>>,
        active_stop: Option<Stop>,
        rx: Option<mpsc::Receiver<WorkerEvent>>,
        tts_child: Option<Child>,
        tts_queue: VecDeque<String>,
    }

    impl Default for VoiceManager {
        fn default() -> Self {
            let mut mgr = Self {
                models: Vec::new(),
                selected_model: None,
                microphones: Vec::new(),
                runtime_ready: false,
                backend_label: String::new(),
                level_bits: Arc::new(AtomicU32::new(0.0f32.to_bits())),
                engine: Arc::new(Mutex::new(None)),
                active_stop: None,
                rx: None,
                tts_child: None,
                tts_queue: VecDeque::new(),
            };
            mgr.refresh();
            mgr
        }
    }

    impl VoiceManager {
        pub fn refresh(&mut self) {
            self.microphones = list_microphones();
            self.runtime_ready = find_runtime_dir().is_some();
            self.models = discover_models();
            self.selected_model = preferred_model_index(&self.models);
        }

        pub fn mic_level(&self) -> f32 {
            f32::from_bits(self.level_bits.load(Ordering::Acquire)).clamp(0.0, 1.0)
        }

        pub fn selected_model_info(&self) -> Option<&SpeechModelInfo> {
            self.selected_model.and_then(|i| self.models.get(i))
        }

        pub fn open_models_folder(&self) -> Result<(), String> {
            let dir = glide_models_dir().ok_or("Cannot locate %APPDATA% folder.")?;
            std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create folder: {e}"))?;
            Command::new("explorer.exe")
                .arg(&dir)
                .spawn()
                .map_err(|e| format!("Could not open Explorer: {e}"))?;
            Ok(())
        }

        /// Starts capturing one utterance via winmm.dll and transcribing it via transcribe.cpp.
        pub fn start_listen(&mut self, stop: Stop) -> Result<(), String> {
            self.stop_tts();
            if self.microphones.is_empty() {
                return Err(
                    "No microphone detected. Check Windows Sound settings and Privacy → Microphone."
                        .into(),
                );
            }
            if !self.runtime_ready {
                return Err(
                    "transcribe.dll runtime missing beside glide.exe. Re-extract the full Windows release ZIP."
                        .into(),
                );
            }
            let model_info = self
                .selected_model_info()
                .cloned()
                .ok_or_else(|| {
                    "No local .gguf speech model found. Open Connections → Voice to see where Handy or Glide models go."
                        .to_owned()
                })?;

            self.active_stop = Some(stop.clone());
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);

            let level_bits = Arc::clone(&self.level_bits);
            let engine_slot = Arc::clone(&self.engine);
            let vad = VadConfig::default();

            thread::spawn(move || {
                let _ = tx.send(WorkerEvent::Listening);
                let pcm = match record_utterance(
                    &stop,
                    &level_bits,
                    vad.energy_threshold,
                    Duration::from_millis(u64::from(vad.silence_hang_ms)),
                    Duration::from_secs(10),
                ) {
                    Ok(samples) => samples,
                    Err(e) => {
                        let _ = tx.send(WorkerEvent::Error(e));
                        return;
                    }
                };
                if pcm.is_empty() {
                    let _ = tx.send(WorkerEvent::NoSpeech);
                    return;
                }
                if stop.cancelled() {
                    return;
                }
                let _ = tx.send(WorkerEvent::Transcribing);

                let model_path = PathBuf::from(&model_info.path);
                let mut guard = match engine_slot.lock() {
                    Ok(g) => g,
                    Err(_) => {
                        let _ = tx.send(WorkerEvent::Error("Speech engine lock failed.".into()));
                        return;
                    }
                };
                let needs_load = guard
                    .as_ref()
                    .is_none_or(|eng| eng.loaded_model() != model_path.as_path());
                if needs_load {
                    match TranscribeEngine::load(&model_path) {
                        Ok(eng) => {
                            let label = format!("{} · {}", model_info.name, eng.backend_name());
                            let _ = tx.send(WorkerEvent::BackendReady(label));
                            *guard = Some(eng);
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Error(e));
                            return;
                        }
                    }
                }
                if let Some(eng) = guard.as_mut() {
                    match eng.transcribe_pcm16(&pcm, &stop) {
                        Ok(text) if text.trim().is_empty() => {
                            let _ = tx.send(WorkerEvent::NoSpeech);
                        }
                        Ok(text) => {
                            let _ = tx.send(WorkerEvent::FinalText(text));
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerEvent::Error(e));
                        }
                    }
                }
            });
            Ok(())
        }

        pub fn speak(&mut self, text: &str) -> Result<(), String> {
            self.stop_tts();
            let capped: String = text.chars().take(3000).collect();
            for chunk in split_speak_chunks(&capped, 240) {
                self.tts_queue.push_back(chunk);
            }
            self.start_next_tts()
        }

        fn start_next_tts(&mut self) -> Result<(), String> {
            let Some(chunk) = self.tts_queue.pop_front() else {
                return Ok(());
            };
            let root = std::env::var_os("SystemRoot").ok_or("SystemRoot missing")?;
            let exe = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let script = r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; [Console]::InputEncoding=[Text.UTF8Encoding]::new($false); $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak([Console]::In.ReadToEnd())"#;
            let mut child = Command::new(exe)
                .creation_flags(0x08000000)
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Speech playback unavailable: {e}"))?;
            if let Some(mut stdin) = child.stdin.take() {
                thread::spawn(move || {
                    let _ = stdin.write_all(chunk.as_bytes());
                });
            }
            self.tts_child = Some(child);
            Ok(())
        }

        pub fn stop_tts(&mut self) {
            self.tts_queue.clear();
            if let Some(mut child) = self.tts_child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        pub fn stop(&mut self) {
            if let Some(s) = self.active_stop.take() {
                s.cancel();
            }
            self.rx = None;
            self.level_bits.store(0.0f32.to_bits(), Ordering::Release);
            self.stop_tts();
        }

        pub fn poll(&mut self) -> Vec<WorkerEvent> {
            let mut out = Vec::new();
            if let Some(rx) = &self.rx {
                while let Ok(ev) = rx.try_recv() {
                    if let WorkerEvent::BackendReady(ref label) = ev {
                        self.backend_label = label.clone();
                    }
                    out.push(ev);
                }
            }
            if let Some(mut child) = self.tts_child.take() {
                match child.try_wait() {
                    Ok(None) => self.tts_child = Some(child),
                    Ok(Some(_)) if !self.tts_queue.is_empty() => {
                        if let Err(e) = self.start_next_tts() {
                            out.push(WorkerEvent::Error(e));
                        }
                    }
                    _ => out.push(WorkerEvent::SpeakDone),
                }
            }
            out
        }
    }

    impl Drop for VoiceManager {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(windows)]
pub use platform::{VoiceManager, WorkerEvent};
