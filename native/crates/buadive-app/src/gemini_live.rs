//! Explicit opt-in Gemini Live microphone session (Option A: text replies only, no speaker echo).
//! Never sends screenshots, desktop tools, or raw WebSocket URLs to logs.
use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use buadive_core::SteeringHub;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

const ERROR_WINHTTP_TIMEOUT: u32 = 12002;
const MAX_TRANSCRIPT_BYTES: usize = 4096;
const KEEP_TRANSCRIPT_BYTES: usize = 2048;
const MAX_SESSION_SECS: u64 = 1800; // 30-min safety cap
const MAX_RECONNECTS: usize = 3;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static EPOCH: AtomicU64 = AtomicU64::new(0);
static TEXT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static STATUS: Mutex<String> = Mutex::new(String::new());

pub fn active() -> bool {
    ACTIVE.load(SeqCst)
}

pub fn stop() {
    EPOCH.fetch_add(1, SeqCst);
    ACTIVE.store(false, SeqCst);
    *STATUS.lock() = String::new();
}

pub fn transcript() -> (String, String) {
    TEXT.lock().clone()
}

pub fn status_note() -> String {
    STATUS.lock().clone()
}

fn normalized_model(model: &str) -> String {
    let trimmed = model.trim().trim_start_matches("models/");
    match trimmed {
        "gemini-3.8-live" | "gemini-4-live" => format!("models/{trimmed}"),
        "" => "models/gemini-4-live".to_string(),
        other if other.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) => {
            format!("models/{other}")
        }
        _ => "models/gemini-4-live".to_string(),
    }
}

fn setup(model: &str, resume_handle: Option<&str>) -> Value {
    let mut cfg = json!({
        "model": normalized_model(model),
        "generationConfig": { "responseModalities": ["AUDIO"] },
        "inputAudioTranscription": {},
        "outputAudioTranscription": {},
        "contextWindowCompression": { "slidingWindow": {} },
        "realtimeInputConfig": {
            "automaticActivityDetection": { "silenceDurationMs": 260 }
        },
        "systemInstruction": {
            "parts": [{
                "text": "Answer briefly. Replies are displayed only as text. You have no voice output and cannot access the desktop or perform actions. Never claim otherwise."
            }]
        }
    });
    if let Some(handle) = resume_handle.filter(|h| !h.is_empty()) {
        cfg["sessionResumption"] = json!({ "handle": handle });
    } else {
        cfg["sessionResumption"] = json!({});
    }
    json!({ "setup": cfg })
}

fn audio(pcm: &[f32]) -> Value {
    let bytes: Vec<_> = pcm
        .iter()
        .flat_map(|v| ((v.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())
        .collect();
    json!({
        "realtimeInput": {
            "audio": { "mimeType": "audio/pcm;rate=16000", "data": STANDARD.encode(bytes) }
        }
    })
}

/// Appends text while keeping the most recent UTF-8 slice instead of wiping the whole transcript.
fn append_rolling(buf: &mut String, part: &str) {
    for ch in part.chars().take(1024) {
        buf.push(ch);
    }
    if buf.len() > MAX_TRANSCRIPT_BYTES {
        let mut drop_to = buf.len() - KEEP_TRANSCRIPT_BYTES;
        while drop_to < buf.len() && !buf.is_char_boundary(drop_to) {
            drop_to += 1;
        }
        buf.drain(..drop_to);
    }
}

fn receive_text(packet: &Value, out: &mut (String, String)) {
    let content = &packet["serverContent"];
    if content["interrupted"] == true {
        // Mark the cut-off reply instead of leaving a misleading half-answer.
        if !out.1.is_empty() && !out.1.ends_with(" [cut off]") {
            append_rolling(&mut out.1, " [cut off]");
        }
    }
    for (key, buf) in [
        ("inputTranscription", &mut out.0),
        ("outputTranscription", &mut out.1),
    ] {
        if let Some(part) = content[key]["text"].as_str() {
            append_rolling(buf, part);
        }
    }
}

fn update_resume_handle(packet: &Value, handle: &mut Option<String>) {
    if let Some(upd) = packet.get("sessionResumptionUpdate") {
        if upd.get("resumable") == Some(&Value::Bool(true)) {
            if let Some(h) = upd.get("newHandle").and_then(Value::as_str) {
                if !h.is_empty() {
                    *handle = Some(h.to_string());
                }
            }
        }
    }
}

pub fn start(key: String, model: String, device: Option<String>, hub: SteeringHub) -> Result<()> {
    ensure!(
        !key.is_empty() && key.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)),
        "Set a Google API key under Your AI first"
    );
    ensure!(!ACTIVE.swap(true, SeqCst), "Live is already active");
    let epoch = EPOCH.fetch_add(1, SeqCst) + 1;
    let cancel = hub.cancel_epoch();
    *TEXT.lock() = (String::new(), String::new());
    *STATUS.lock() = "Connecting…".to_string();
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(MAX_SESSION_SECS);
        let allowed = || {
            active()
                && EPOCH.load(SeqCst) == epoch
                && hub.cancel_epoch() == cancel
                && Instant::now() < until
        };
        let mut resume_handle: Option<String> = None;
        let mut reconnects = 0usize;
        let mut final_note = String::new();

        while allowed() {
            match session(&key, &model, device.as_deref(), &mut resume_handle, allowed) {
                Ok(SessionExit::Stopped) => break,
                Ok(SessionExit::GoAway) => {
                    if reconnects >= MAX_RECONNECTS || !allowed() {
                        final_note = "Live session expired. Tap Start to continue.".into();
                        break;
                    }
                    reconnects += 1;
                    *STATUS.lock() = format!("Reconnecting ({reconnects}/{MAX_RECONNECTS})…");
                    std::thread::sleep(Duration::from_millis(300));
                }
                Err(e) => {
                    // Drop potentially invalid resume handle (e.g. 1007 / unknown session) once.
                    if resume_handle.take().is_some() && reconnects < MAX_RECONNECTS && allowed() {
                        reconnects += 1;
                        *STATUS.lock() = "Reconnecting cleanly…".into();
                        std::thread::sleep(Duration::from_millis(300));
                        continue;
                    }
                    if allowed() {
                        final_note = format!("Live ended ({}). Check mic, key & model.", safe_reason(&e));
                    }
                    break;
                }
            }
        }
        if EPOCH.load(SeqCst) == epoch {
            *STATUS.lock() = final_note;
            ACTIVE.store(false, SeqCst);
        }
    });
    Ok(())
}

/// Never leak query strings or raw API keys into UI errors or logs.
fn safe_reason(err: &anyhow::Error) -> String {
    let msg = err.to_string();
    if msg.contains("?key=") || msg.contains("BidiGenerateContent") {
        "connection error".into()
    } else {
        msg.chars().take(64).collect()
    }
}

enum SessionExit {
    Stopped,
    GoAway,
}

enum RecvOutcome {
    Message(Value),
    Timeout,
    Closed,
}

fn session(
    key: &str,
    model: &str,
    device: Option<&str>,
    resume_handle: &mut Option<String>,
    allowed: impl Fn() -> bool + Sync,
) -> Result<SessionExit> {
    let socket = Socket::connect(key)?;
    if !allowed() {
        return Ok(SessionExit::Stopped);
    }
    socket.send(setup(model, resume_handle.as_deref()))?;
    let first = match socket.receive()? {
        RecvOutcome::Message(v) => v,
        RecvOutcome::Timeout => anyhow::bail!("setup timed out"),
        RecvOutcome::Closed => anyhow::bail!("closed during setup"),
    };
    ensure!(first.get("setupComplete").is_some(), "setup rejected");
    if !allowed() {
        return Ok(SessionExit::Stopped);
    }
    *STATUS.lock() = format!("Live · {}", model.trim_start_matches("models/"));
    let ended = AtomicBool::new(false);
    let go_away = AtomicBool::new(false);
    let mut next_handle = resume_handle.clone();

    let res = std::thread::scope(|scope| {
        // One sender and one receiver. WinHTTP handles stay alive until both join cleanly.
        let sender = scope.spawn(|| {
            let mut block = Vec::with_capacity(1600);
            let result = buadive_voice::capture::stream_voice(device, |samples| {
                if !allowed() || ended.load(SeqCst) {
                    return Ok(false);
                }
                block.extend_from_slice(samples);
                if block.len() >= 1600 {
                    let msg = audio(&block);
                    if !allowed() || ended.load(SeqCst) {
                        return Ok(false);
                    }
                    socket.send(msg)?;
                    block.clear();
                }
                Ok(true)
            });
            ended.store(true, SeqCst);
            socket.shutdown();
            result
        });

        let recv_result = (|| -> Result<()> {
            while allowed() && !ended.load(SeqCst) {
                match socket.receive()? {
                    // Normal quiet pause: keep waiting as long as the session is active.
                    RecvOutcome::Timeout => continue,
                    RecvOutcome::Closed => break,
                    RecvOutcome::Message(event) => {
                        if event.get("goAway").is_some() {
                            go_away.store(true, SeqCst);
                            break;
                        }
                        if event.get("error").is_some() {
                            anyhow::bail!("server error");
                        }
                        update_resume_handle(&event, &mut next_handle);
                        let mut text = TEXT.lock();
                        if allowed() {
                            receive_text(&event, &mut text);
                        }
                    }
                }
            }
            Ok(())
        })();

        ended.store(true, SeqCst);
        let send_result = sender.join().map_err(|_| anyhow::anyhow!("audio capture stopped"))?;
        if go_away.load(SeqCst) {
            return Ok(SessionExit::GoAway);
        }
        if !allowed() {
            return Ok(SessionExit::Stopped);
        }
        send_result?;
        recv_result?;
        Ok(SessionExit::Stopped)
    });
    *resume_handle = next_handle;
    res
}

// WinHTTP synchronous WebSocket API. RAII owns each handle exactly once.
// Short 2-second receive timeout lets idle silence loop cleanly AND lets Stop exit promptly.
// No redirects, no logs of request URLs, no certificate validation overrides.
#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> usize;
    fn WinHttpSetTimeouts(h: usize, resolve: i32, connect: i32, send: i32, read: i32) -> i32;
    fn WinHttpConnect(h: usize, host: *const u16, port: u16, reserved: u32) -> usize;
    fn WinHttpOpenRequest(h: usize, verb: *const u16, path: *const u16, ver: *const u16, refer: *const u16, accept: *const *const u16, flags: u32) -> usize;
    fn WinHttpSetOption(h: usize, opt: u32, buf: *const u8, len: u32) -> i32;
    fn WinHttpSendRequest(h: usize, headers: *const u16, n: u32, data: *const u8, len: u32, total: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(h: usize, reserved: usize) -> i32;
    fn WinHttpWebSocketCompleteUpgrade(h: usize, ctx: usize) -> usize;
    fn WinHttpWebSocketSend(h: usize, kind: i32, buf: *const u8, len: u32) -> u32;
    fn WinHttpWebSocketReceive(h: usize, buf: *mut u8, len: u32, n: *mut u32, kind: *mut i32) -> u32;
    fn WinHttpWebSocketShutdown(h: usize, code: u16, reason: *const u8, len: u32) -> u32;
    fn WinHttpCloseHandle(h: usize) -> i32;
}

struct Handle(usize);
impl Handle {
    fn own(h: usize) -> Result<Self> {
        ensure!(h != 0, "WinHTTP failed");
        Ok(Self(h))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

struct Socket {
    ws: Handle,
    _conn: Handle,
    _session: Handle,
}

impl Socket {
    fn connect(key: &str) -> Result<Self> {
        use std::ptr::null;
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let url = wide(&format!(
            "/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent?key={key}"
        ));
        unsafe {
            let session = Handle::own(WinHttpOpen(wide("ProjectGlide").as_ptr(), 4, null(), null(), 0))?;
            // 2s read timeout: silence loops cleanly without killing the session and Stop wakes quickly.
            ensure!(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 2000) != 0);
            let conn = Handle::own(WinHttpConnect(
                session.0,
                wide("generativelanguage.googleapis.com").as_ptr(),
                443,
                0,
            ))?;
            let req = Handle::own(WinHttpOpenRequest(
                conn.0,
                null(),
                url.as_ptr(),
                null(),
                null(),
                null(),
                0x00800000,
            ))?;
            ensure!(WinHttpSetOption(req.0, 88, 0u32.to_ne_bytes().as_ptr(), 4) != 0);
            ensure!(WinHttpSetOption(req.0, 114, null(), 0) != 0);
            ensure!(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) != 0);
            ensure!(WinHttpReceiveResponse(req.0, 0) != 0);
            let ws = Handle::own(WinHttpWebSocketCompleteUpgrade(req.0, 0))?;
            Ok(Self { ws, _conn: conn, _session: session })
        }
    }

    fn send(&self, v: Value) -> Result<()> {
        let bytes = serde_json::to_vec(&v)?;
        ensure!(
            unsafe { WinHttpWebSocketSend(self.ws.0, 2, bytes.as_ptr(), bytes.len().try_into()?) } == 0
        );
        Ok(())
    }

    fn shutdown(&self) {
        unsafe {
            WinHttpWebSocketShutdown(self.ws.0, 1000, std::ptr::null(), 0);
        }
    }

    fn receive(&self) -> Result<RecvOutcome> {
        let mut data = Vec::new();
        loop {
            let (mut buf, mut n, mut kind) = ([0u8; 16384], 0u32, 0i32);
            let rc = unsafe {
                WinHttpWebSocketReceive(
                    self.ws.0,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut n,
                    &mut kind,
                )
            };
            if rc == ERROR_WINHTTP_TIMEOUT {
                if data.is_empty() {
                    return Ok(RecvOutcome::Timeout);
                }
                continue;
            }
            ensure!(rc == 0, "socket receive error ({rc})");
            if kind == 4 || n == 0 {
                return Ok(RecvOutcome::Closed);
            }
            ensure!(data.len() + n as usize <= 2_097_152, "frame too large");
            data.extend_from_slice(&buf[..n as usize]);
            if kind == 0 || kind == 2 {
                return Ok(RecvOutcome::Message(serde_json::from_slice(&data)?));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_protocol() {
        let init = setup("gemini-4-live", None);
        assert!(init["setup"].get("tools").is_none());
        assert_eq!(init["setup"]["model"], "models/gemini-4-live");
        assert!(init["setup"].get("contextWindowCompression").is_some());
        assert!(init["setup"].get("sessionResumption").is_some());

        let alt = setup("gemini-3.8-live", Some("tok-123"));
        assert_eq!(alt["setup"]["model"], "models/gemini-3.8-live");
        assert_eq!(alt["setup"]["sessionResumption"]["handle"], "tok-123");

        assert_eq!(audio(&[0., 1.])["realtimeInput"]["audio"]["data"], "AAD/fw==");

        let mut text = (String::new(), String::new());
        receive_text(
            &json!({"serverContent":{"inputTranscription":{"text":"नमस्ते"},"outputTranscription":{"text":"Hello"}}}),
            &mut text,
        );
        assert_eq!(text.0, "नमस्ते");
        assert_eq!(text.1, "Hello");

        receive_text(&json!({"serverContent":{"interrupted":true}}), &mut text);
        assert!(text.1.ends_with("[cut off]"));

        // Rolling trim must preserve the newest characters instead of clearing everything.
        let mut rolling = String::new();
        for _ in 0..8 {
            append_rolling(&mut rolling, &"नमस्ते ".repeat(100));
        }
        assert!(rolling.len() <= MAX_TRANSCRIPT_BYTES);
        assert!(!rolling.is_empty());

        let mut handle = None;
        update_resume_handle(
            &json!({"sessionResumptionUpdate":{"resumable":true,"newHandle":"h-abc"}}),
            &mut handle,
        );
        assert_eq!(handle.as_deref(), Some("h-abc"));
    }

    #[test]
    fn safe_reason_redacts_keys() {
        let e = anyhow::anyhow!("failed wss://generativelanguage.googleapis.com/ws/BidiGenerateContent?key=SECRET");
        assert!(!safe_reason(&e).contains("SECRET"));
    }
}
