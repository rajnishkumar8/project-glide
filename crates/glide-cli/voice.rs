//! Low-latency persistent speech worker for Windows.
//! Keeps one warm System.Speech process alive across turns instead of cold-starting
//! PowerShell on every utterance, supports partial hypotheses, sentence-chunked TTS,
//! and instant barge-in / cancellation. Drops cleanly with no surviving child process.

/// Minimal RFC 4648 base64 encoder so arbitrary UTF-8 lines never break framing.
#[cfg(any(windows, test))]
pub(crate) fn b64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(any(windows, test))]
pub(crate) fn b64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a' + 26)),
            b'0'..=b'9' => Some(u32::from(b - b'0' + 52)),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Some(Vec::new());
    }
    if !clean.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let pad_c = chunk[2] == b'=';
        let pad_d = chunk[3] == b'=';
        if pad_c && !pad_d {
            return None;
        }
        let c = if pad_c { 0 } else { val(chunk[2])? };
        let d = if pad_d { 0 } else { val(chunk[3])? };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xff) as u8);
        if !pad_c {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if !pad_d {
            out.push((n & 0xff) as u8);
        }
    }
    Some(out)
}

#[cfg(windows)]
mod platform {
    use super::{b64_decode, b64_encode};
    use glide_core::voice::{split_speak_chunks, VoiceEvent};
    use std::{
        collections::VecDeque,
        io::{BufRead, BufReader, Write},
        os::windows::process::CommandExt,
        process::{Child, ChildStdin, Command, Stdio},
        sync::mpsc,
        thread,
    };

    const WORKER_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
function Emit([string]$line) { [Console]::WriteLine($line); [Console]::Out.Flush() }
function Enc([string]$text) { [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($text)) }
function Dec([string]$b64) { [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($b64)) }

$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth.SetOutputToDefaultAudioDevice()
$rec = $null
$recErr = $null
try {
    $rec = New-Object System.Speech.Recognition.SpeechRecognitionEngine
    $rec.LoadGrammar([System.Speech.Recognition.DictationGrammar]::new())
    $rec.SetInputToDefaultAudioDevice()
    $rec.InitialSilenceTimeout = [TimeSpan]::FromSeconds(8)
    $rec.EndSilenceTimeout = [TimeSpan]::FromMilliseconds(800)
} catch {
    $rec = $null
    $recErr = $_.Exception.Message
}

Emit 'READY'

while ($true) {
    $line = [Console]::In.ReadLine()
    if ($null -eq $line -or $line -eq 'QUIT') { break }
    if ($line -eq 'STOP') {
        $synth.SpeakAsyncCancelAll()
        Emit 'STOPPED'
    }
    elseif ($line -eq 'LISTEN') {
        if ($null -eq $rec) {
            $msg = 'Microphone or Windows speech recognition unavailable'
            if ($recErr) { $msg = $msg + ': ' + $recErr }
            Emit ('ERR ' + (Enc $msg))
        } else {
            $synth.SpeakAsyncCancelAll()
            Emit 'SPEECH_START'
            try {
                $result = $rec.Recognize([TimeSpan]::FromSeconds(12))
                if ($null -ne $result -and $result.Text) {
                    Emit ('FINAL ' + (Enc $result.Text))
                } else {
                    Emit 'FINAL '
                }
            } catch {
                Emit ('ERR ' + (Enc ('Speech error: ' + $_.Exception.Message)))
            }
        }
    }
    elseif ($line.StartsWith('SPEAK ')) {
        $payload = $line.Substring(6)
        try {
            $text = Dec $payload
            if ($text.Length -gt 0) {
                Emit 'SPEAKING'
                $synth.Speak($text)
            }
            Emit 'SPEAK_DONE'
        } catch {
            Emit ('ERR ' + (Enc ('Speech playback error: ' + $_.Exception.Message)))
        }
    }
}

$synth.SpeakAsyncCancelAll()
if ($null -ne $rec) { $rec.Dispose() }
$synth.Dispose()
"#;

    pub struct VoiceWorker {
        child: Child,
        stdin: ChildStdin,
        events: mpsc::Receiver<VoiceEvent>,
        speak_queue: VecDeque<String>,
        speaking: bool,
        warm: bool,
    }

    impl VoiceWorker {
        pub fn spawn() -> std::io::Result<Self> {
            let root = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
            let exe = std::path::PathBuf::from(root)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let mut child = Command::new(exe)
                .creation_flags(0x08000000)
                .args(["-NoProfile", "-NonInteractive", "-Command", WORKER_SCRIPT])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            let stdin = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
            let stdout = child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
            let stderr = child.stderr.take();
            let (tx, rx) = mpsc::channel();
            let tx_err = tx.clone();
            if let Some(err_stream) = stderr {
                thread::spawn(move || {
                    let reader = BufReader::new(err_stream);
                    for line in reader.lines().map_while(Result::ok) {
                        let msg = line.trim();
                        if !msg.is_empty() {
                            let _ = tx_err.send(VoiceEvent::Error(format!("Speech worker: {msg}")));
                            break;
                        }
                    }
                });
            }
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let ev = if line == "READY" {
                        continue;
                    } else if line == "SPEECH_START" {
                        VoiceEvent::SpeechStart
                    } else if line == "SPEAKING" {
                        VoiceEvent::PlaybackStarted
                    } else if line == "SPEAK_DONE" {
                        VoiceEvent::PlaybackFinished
                    } else if line == "STOPPED" {
                        VoiceEvent::Stopped
                    } else if line == "LISTEN_END" {
                        continue;
                    } else if let Some(b64) = line.strip_prefix("PARTIAL ") {
                        let text = b64_decode(b64)
                            .and_then(|b| String::from_utf8(b).ok())
                            .unwrap_or_default();
                        VoiceEvent::PartialTranscript(text)
                    } else if let Some(b64) = line.strip_prefix("FINAL ") {
                        let text = b64_decode(b64)
                            .and_then(|b| String::from_utf8(b).ok())
                            .unwrap_or_default();
                        VoiceEvent::FinalTranscript(text)
                    } else if let Some(b64) = line.strip_prefix("ERR ") {
                        let text = b64_decode(b64)
                            .and_then(|b| String::from_utf8(b).ok())
                            .unwrap_or_else(|| "Windows speech error".into());
                        VoiceEvent::Error(text)
                    } else {
                        continue;
                    };
                    if tx.send(ev).is_err() {
                        break;
                    }
                }
            });
            Ok(Self {
                child,
                stdin,
                events: rx,
                speak_queue: VecDeque::new(),
                speaking: false,
                warm: true,
            })
        }

        pub fn is_alive(&mut self) -> bool {
            self.warm && matches!(self.child.try_wait(), Ok(None))
        }

        #[allow(dead_code)]
        pub fn is_speaking(&self) -> bool {
            self.speaking
        }

        fn send_line(&mut self, line: &str) -> bool {
            writeln!(self.stdin, "{line}").is_ok() && self.stdin.flush().is_ok()
        }

        pub fn listen(&mut self) -> bool {
            self.speak_queue.clear();
            self.speaking = false;
            self.send_line("LISTEN")
        }

        /// Splits reply into short sentence chunks so speech starts immediately.
        pub fn speak(&mut self, text: &str) -> bool {
            self.speak_queue.clear();
            let capped: String = text.chars().take(3000).collect();
            for chunk in split_speak_chunks(&capped, 220) {
                self.speak_queue.push_back(chunk);
            }
            self.next_chunk()
        }

        fn next_chunk(&mut self) -> bool {
            let Some(chunk) = self.speak_queue.pop_front() else {
                self.speaking = false;
                return true;
            };
            let encoded = b64_encode(chunk.as_bytes());
            let ok = self.send_line(&format!("SPEAK {encoded}"));
            self.speaking = ok;
            ok
        }

        pub fn stop(&mut self) {
            self.speak_queue.clear();
            self.speaking = false;
            self.warm = false;
            let _ = self.child.kill();
            let _ = self.child.wait();
        }

        pub fn poll(&mut self) -> Vec<VoiceEvent> {
            let mut out = Vec::new();
            while let Ok(ev) = self.events.try_recv() {
                if matches!(ev, VoiceEvent::PlaybackFinished) && !self.speak_queue.is_empty() {
                    if !self.next_chunk() {
                        out.push(VoiceEvent::Error("Speech worker disconnected".into()));
                    }
                    continue;
                }
                if matches!(ev, VoiceEvent::PlaybackFinished) {
                    self.speaking = false;
                }
                out.push(ev);
            }
            out
        }
    }

    impl Drop for VoiceWorker {
        fn drop(&mut self) {
            self.warm = false;
            let _ = self.send_line("QUIT");
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[cfg(windows)]
pub use platform::VoiceWorker;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_handles_utf8_and_padding() {
        for sample in ["", "a", "ab", "abc", "Hello, Glide!", "Open Excel 🚀"] {
            let enc = b64_encode(sample.as_bytes());
            let dec = b64_decode(&enc).unwrap();
            assert_eq!(String::from_utf8(dec).unwrap(), sample);
        }
        assert!(b64_decode("abc").is_none());
        assert!(b64_decode("aa=a").is_none());
    }
}
