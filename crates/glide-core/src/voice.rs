//! Portable streaming voice contracts, VAD energy helper, and barge-in state machine.
//! Concrete audio backends (persistent Windows speech worker, future WASAPI/realtime API)
//! implement their own I/O against these events without coupling the core to audio drivers.

use crate::input::Stop;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceMode {
    #[default]
    Off,
    SingleUtterance,
    Continuous,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VoiceState {
    #[default]
    Idle,
    Listening,
    Processing,
    Speaking,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    SpeechStart,
    PartialTranscript(String),
    FinalTranscript(String),
    PlaybackStarted,
    PlaybackFinished,
    Stopped,
    Error(String),
}

/// Configuration for local energy-based voice activity detection (VAD).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VadConfig {
    /// Normalized RMS threshold in (0.0, 1.0].
    pub energy_threshold: f32,
    pub silence_hang_ms: u32,
    pub min_speech_ms: u32,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            energy_threshold: 0.02,
            silence_hang_ms: 650,
            min_speech_ms: 180,
        }
    }
}

/// Returns true when the normalized RMS amplitude of a 16-bit PCM frame exceeds `threshold`.
pub fn is_speech_rms(samples: &[i16], threshold: f32) -> bool {
    if samples.is_empty() || !threshold.is_finite() || threshold <= 0.0 {
        return false;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let n = f64::from(s) / f64::from(i16::MAX);
            n * n
        })
        .sum();
    let rms = (sum_sq / samples.len() as f64).sqrt();
    rms >= f64::from(threshold)
}

/// Standard sample rate required by transcribe.cpp and Whisper/Parakeet models.
pub const SPEECH_SAMPLE_RATE: u32 = 16_000;
/// Hard cap of 30 seconds of 16 kHz mono audio so a stuck mic never grows unboundedly.
pub const MAX_CAPTURE_SAMPLES: usize = (SPEECH_SAMPLE_RATE as usize) * 30;

/// Normalized RMS microphone level in `[0.0, 1.0]` scaled for visual metering.
pub fn rms_level(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let n = f64::from(s) / f64::from(i16::MAX);
            n * n
        })
        .sum();
    let rms = (sum_sq / samples.len() as f64).sqrt();
    // Apply gentle gain so normal speech (~0.04–0.20 RMS) reads clearly on a 0–100% bar.
    (rms * 4.5).clamp(0.0, 1.0) as f32
}

/// Converts mono 16-bit PCM into normalized float32 samples in `[-1.0, 1.0]`.
pub fn pcm16_to_f32(samples: &[i16]) -> Vec<f32> {
    samples
        .iter()
        .map(|&s| (f32::from(s) / 32768.0).clamp(-1.0, 1.0))
        .collect()
}

/// Encodes mono 16-bit PCM as a standard 44-byte RIFF/WAVE payload.
pub fn encode_wav_pcm16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechModelInfo {
    pub name: String,
    pub source: String,
    pub path: String,
    pub size_mb: u64,
}

/// Picks the preferred GGUF model index (prefers Parakeet TDT models automatically).
pub fn preferred_model_index(models: &[SpeechModelInfo]) -> Option<usize> {
    if models.is_empty() {
        return None;
    }
    models
        .iter()
        .position(|m| m.name.to_lowercase().contains("parakeet"))
        .or(Some(0))
}

/// Scans a directory recursively (up to depth 5) for `.gguf` speech model files.
/// Skips Hugging Face `blobs` and `.no_exist` directories so only readable filenames match.
pub fn scan_gguf_dir(dir: &std::path::Path, source: &str) -> Vec<SpeechModelInfo> {
    let mut found = Vec::new();
    scan_gguf_recursive(dir, source, 0, &mut found);
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

fn scan_gguf_recursive(
    dir: &std::path::Path,
    source: &str,
    depth: u8,
    found: &mut Vec<SpeechModelInfo>,
) {
    if depth > 5 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| matches!(n, "blobs" | ".no_exist" | "refs"));
            if !skip {
                scan_gguf_recursive(&path, source, depth + 1, found);
            }
        } else if let Some(info) = gguf_info(&path, source) {
            found.push(info);
        }
    }
}

fn gguf_info(path: &std::path::Path, source: &str) -> Option<SpeechModelInfo> {
    let ext = path.extension()?.to_str()?;
    if !ext.eq_ignore_ascii_case("gguf") || !path.is_file() {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    // Ignore tiny/corrupt stub files under 1 MiB.
    if meta.len() < 1_048_576 {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().into_owned();
    Some(SpeechModelInfo {
        name,
        source: source.to_owned(),
        path: path.to_string_lossy().into_owned(),
        size_mb: meta.len() / 1_048_576,
    })
}

/// Splits text into bounded sentence-friendly chunks so TTS can start speaking
/// the first phrase immediately instead of waiting to synthesize the entire reply.
pub fn split_speak_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut current = String::new();
    let push_current = |cur: &mut String, out: &mut Vec<String>| {
        let s = cur.trim();
        if !s.is_empty() {
            out.push(s.to_owned());
        }
        cur.clear();
    };
    for part in trimmed.split_inclusive(['.', '!', '?', '\n']) {
        let clean = part.trim();
        if clean.is_empty() {
            continue;
        }
        let next_len = if current.is_empty() {
            clean.chars().count()
        } else {
            current.chars().count() + 1 + clean.chars().count()
        };
        if !current.is_empty() && next_len > max_chars {
            push_current(&mut current, &mut chunks);
        }
        if clean.chars().count() > max_chars {
            let mut buf = String::new();
            for word in clean.split_whitespace() {
                let wlen = word.chars().count();
                if !buf.is_empty() && buf.chars().count() + 1 + wlen > max_chars {
                    push_current(&mut buf, &mut chunks);
                }
                if !buf.is_empty() {
                    buf.push(' ');
                }
                if wlen > max_chars {
                    let mut chars = word.chars();
                    loop {
                        let piece: String = chars.by_ref().take(max_chars).collect();
                        if piece.is_empty() {
                            break;
                        }
                        if piece.chars().count() == max_chars {
                            chunks.push(piece);
                        } else {
                            buf.push_str(&piece);
                        }
                    }
                } else {
                    buf.push_str(word);
                }
            }
            push_current(&mut buf, &mut chunks);
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(clean);
        }
    }
    push_current(&mut current, &mut chunks);
    chunks
}

/// Coordinates microphone state, partial hypotheses, auto-speak, and barge-in cancellation.
#[derive(Debug, Default)]
pub struct VoiceSession {
    mode: VoiceMode,
    state: VoiceState,
    muted: bool,
    pub auto_speak: bool,
    partial: String,
    active_stop: Stop,
}

impl VoiceSession {
    pub fn mode(&self) -> VoiceMode {
        self.mode
    }
    pub fn state(&self) -> &VoiceState {
        &self.state
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if muted && matches!(self.state, VoiceState::Listening) {
            self.stop();
        }
    }
    pub fn partial(&self) -> &str {
        &self.partial
    }
    pub fn is_active(&self) -> bool {
        matches!(
            self.state,
            VoiceState::Listening | VoiceState::Processing | VoiceState::Speaking
        )
    }

    pub fn begin_listening(&mut self, mode: VoiceMode) -> Result<Stop, &'static str> {
        if self.muted {
            return Err("Microphone is muted");
        }
        if mode == VoiceMode::Off {
            self.stop();
            return Err("Voice mode is off");
        }
        self.active_stop.cancel();
        self.active_stop = Stop::default();
        self.partial.clear();
        self.mode = mode;
        self.state = VoiceState::Listening;
        Ok(self.active_stop.clone())
    }

    pub fn begin_speaking(&mut self) -> Stop {
        self.active_stop.cancel();
        self.active_stop = Stop::default();
        self.partial.clear();
        self.state = VoiceState::Speaking;
        self.active_stop.clone()
    }

    /// Cancels current playback or listening and immediately restarts listening.
    pub fn barge_in(&mut self, mode: VoiceMode) -> Result<Stop, &'static str> {
        self.begin_listening(mode)
    }

    pub fn stop(&mut self) {
        self.active_stop.cancel();
        self.mode = VoiceMode::Off;
        self.state = VoiceState::Idle;
        self.partial.clear();
    }

    /// Applies an event from the audio worker. Returns a finalized transcript when one completes.
    pub fn apply(&mut self, event: VoiceEvent) -> Option<String> {
        match event {
            VoiceEvent::SpeechStart => {
                if self.state == VoiceState::Speaking && !self.muted {
                    self.active_stop.cancel();
                    self.active_stop = Stop::default();
                }
                self.state = VoiceState::Listening;
                None
            }
            VoiceEvent::PartialTranscript(text) => {
                self.partial = text.trim().chars().take(1024).collect();
                if self.state == VoiceState::Idle {
                    self.state = VoiceState::Listening;
                }
                None
            }
            VoiceEvent::FinalTranscript(text) => {
                self.partial.clear();
                let clean: String = text.trim().chars().take(4096).collect();
                if self.mode == VoiceMode::SingleUtterance {
                    self.mode = VoiceMode::Off;
                    self.state = VoiceState::Idle;
                } else if self.mode == VoiceMode::Continuous && !self.muted {
                    self.state = VoiceState::Listening;
                } else {
                    self.state = VoiceState::Idle;
                }
                (!clean.is_empty()).then_some(clean)
            }
            VoiceEvent::PlaybackStarted => {
                self.state = VoiceState::Speaking;
                None
            }
            VoiceEvent::PlaybackFinished => {
                self.state = if self.mode == VoiceMode::Continuous && !self.muted {
                    VoiceState::Listening
                } else {
                    VoiceState::Idle
                };
                None
            }
            VoiceEvent::Stopped => {
                self.stop();
                None
            }
            VoiceEvent::Error(msg) => {
                self.active_stop.cancel();
                self.partial.clear();
                self.mode = VoiceMode::Off;
                self.state = VoiceState::Error(msg);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_vad_distinguishes_silence_from_speech() {
        let silent = vec![0i16; 160];
        let quiet = vec![50i16; 160];
        let loud = vec![4000i16; 160];
        assert!(!is_speech_rms(&[], 0.02));
        assert!(!is_speech_rms(&silent, 0.02));
        assert!(!is_speech_rms(&quiet, 0.02));
        assert!(is_speech_rms(&loud, 0.02));
        assert!(!is_speech_rms(&loud, 0.0));
    }

    #[test]
    fn speak_chunks_split_cleanly_at_sentence_boundaries() {
        let chunks = split_speak_chunks(
            "Opening Excel now. Filtering column B by Q4. Ready to export?",
            38,
        );
        assert_eq!(
            chunks,
            vec![
                "Opening Excel now.",
                "Filtering column B by Q4.",
                "Ready to export?",
            ]
        );
        let chunks_large = split_speak_chunks(
            "Opening Excel now. Filtering column B by Q4. Ready to export?",
            45,
        );
        assert_eq!(
            chunks_large,
            vec![
                "Opening Excel now. Filtering column B by Q4.",
                "Ready to export?",
            ]
        );
        assert!(split_speak_chunks("   ", 50).is_empty());
        let long_word = split_speak_chunks("abcdefghij", 4);
        assert_eq!(long_word, vec!["abcd", "efgh", "ij"]);
    }

    #[test]
    fn barge_in_and_mute_enforce_cancellation() {
        let mut session = VoiceSession::default();
        let speak_stop = session.begin_speaking();
        assert_eq!(session.state(), &VoiceState::Speaking);
        assert!(!speak_stop.cancelled());

        let listen_stop = session.barge_in(VoiceMode::Continuous).unwrap();
        assert!(speak_stop.cancelled());
        assert!(!listen_stop.cancelled());
        assert_eq!(session.state(), &VoiceState::Listening);

        assert_eq!(
            session.apply(VoiceEvent::PartialTranscript("open note".into())),
            None
        );
        assert_eq!(session.partial(), "open note");
        assert_eq!(
            session.apply(VoiceEvent::FinalTranscript("open notepad".into())),
            Some("open notepad".into())
        );
        assert_eq!(session.state(), &VoiceState::Listening);

        session.set_muted(true);
        assert!(listen_stop.cancelled());
        assert_eq!(session.state(), &VoiceState::Idle);
        assert!(session.begin_listening(VoiceMode::SingleUtterance).is_err());
    }

    #[test]
    fn rms_meter_and_wav_header_are_valid() {
        assert_eq!(rms_level(&[]), 0.0);
        assert_eq!(rms_level(&[0; 160]), 0.0);
        let level = rms_level(&[4000; 160]);
        assert!(level > 0.4 && level <= 1.0);
        assert_eq!(pcm16_to_f32(&[0, 16384, -32768]), vec![0.0, 0.5, -1.0]);

        let wav = encode_wav_pcm16(&[100, -100], SPEECH_SAMPLE_RATE);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + 4);
    }

    #[test]
    fn prefers_parakeet_model_automatically() {
        let models = vec![
            SpeechModelInfo {
                name: "whisper-small".into(),
                source: "Handy".into(),
                path: "a.gguf".into(),
                size_mb: 480,
            },
            SpeechModelInfo {
                name: "parakeet-tdt-0.6b-v3-Q8_0".into(),
                source: "Handy".into(),
                path: "b.gguf".into(),
                size_mb: 640,
            },
        ];
        assert_eq!(preferred_model_index(&models), Some(1));
        assert_eq!(preferred_model_index(&[]), None);
    }
}
