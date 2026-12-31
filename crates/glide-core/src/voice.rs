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
}
