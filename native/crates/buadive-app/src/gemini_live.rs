//! A microphone-only, explicit Windows Live session. No images or tools in this transport.
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use buadive_core::SteeringHub;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static EPOCH: AtomicU64 = AtomicU64::new(0);
static TEXT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
pub fn active() -> bool { ACTIVE.load(SeqCst) }
pub fn stop() {
    EPOCH.fetch_add(1, SeqCst);
    ACTIVE.store(false, SeqCst);
}
pub fn transcript() -> (String, String) { TEXT.lock().clone() }

fn setup() -> Value {
    json!({"setup":{
        "model":"models/gemini-4-live",
        "generationConfig":{"responseModalities":["AUDIO"]},
        "inputAudioTranscription":{}, "outputAudioTranscription":{},
        "systemInstruction":{"parts":[{"text":"Answer briefly. Replies are displayed as text. You cannot access the desktop or perform actions. Never claim otherwise."}]}
    }})
}

fn audio(pcm: &[f32]) -> Value {
    let bytes: Vec<_> = pcm.iter().flat_map(|v| ((v.clamp(-1.,1.) * 32767.) as i16).to_le_bytes()).collect();
    json!({"realtimeInput":{"audio":{"mimeType":"audio/pcm;rate=16000","data":STANDARD.encode(bytes)}}})
}

fn receive_text(packet: &Value, out: &mut (String,String)) {
    let content = &packet["serverContent"];
    if content["interrupted"] == true { out.1.clear(); }
    for (key, buf) in [("inputTranscription", &mut out.0), ("outputTranscription", &mut out.1)] {
        if let Some(part) = content[key]["text"].as_str() {
            if buf.len() + part.len() > 4096 { buf.clear(); }
            buf.extend(part.chars().take(1024));
        }
    }
}

pub fn start(key: String, device: Option<String>, hub: SteeringHub) -> Result<()> {
    ensure!(!key.is_empty() && key.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)),
        "Set a Google API key under Your AI first");
    ensure!(!ACTIVE.swap(true, SeqCst), "Live is already active");
    let epoch = EPOCH.fetch_add(1, SeqCst) + 1;
    let cancel = hub.cancel_epoch();
    *TEXT.lock() = (String::new(), String::new());
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(300);
        let allowed = || active() && EPOCH.load(SeqCst) == epoch && hub.cancel_epoch() == cancel && Instant::now() < until;
        let result = session(&key, device.as_deref(), allowed);
        let mut text = TEXT.lock();
        if EPOCH.load(SeqCst) == epoch {
            if result.is_err() && allowed() { text.1.push_str(" Live ended. Check the microphone, Google key and model access."); }
            ACTIVE.store(false, SeqCst);
        }
    });
    Ok(())
}

fn session(key: &str, device: Option<&str>, allowed: impl Fn() -> bool + Sync) -> Result<()> {
    let socket = Socket::connect(key)?;
    if !allowed() { return Ok(()); }
    socket.send(setup())?;
    let first = socket.receive()?;
    ensure!(first.get("setupComplete").is_some(), "Setup rejected");
    if !allowed() { return Ok(()); }
    let ended = AtomicBool::new(false);
    std::thread::scope(|scope| {
        // One sender and one receiver. Handles stay alive until both join.
        let sender = scope.spawn(|| {
            let mut block = Vec::with_capacity(1600);
            let result = buadive_voice::capture::stream_voice(device, |samples| {
                if !allowed() || ended.load(SeqCst) { return Ok(false); }
                block.extend_from_slice(samples);
                if block.len() >= 1600 {
                    let msg = audio(&block);
                    if !allowed() { return Ok(false); }
                    socket.send(msg)?;
                    block.clear();
                }
                Ok(true)
            });
            ended.store(true, SeqCst);
            socket.shutdown();
            result
        });
        let result = (|| -> Result<()> {
            while allowed() && !ended.load(SeqCst) {
                let event = socket.receive()?;
                ensure!(event.get("goAway").is_none() && event.get("error").is_none(), "Session closed");
                let mut text = TEXT.lock();
                if allowed() { receive_text(&event, &mut text); }
            }
            Ok(())
        })();
        ended.store(true, SeqCst);
        sender.join().map_err(|_| anyhow::anyhow!("Audio capture stopped"))??;
        result
    })
}

// WinHTTP synchronous WebSocket API. RAII owns each handle exactly once.
// No redirects, no logs of request URLs, no certificate validation overrides.
#[link(name="winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(agent:*const u16, access:u32, proxy:*const u16, bypass:*const u16, flags:u32)->usize;
    fn WinHttpSetTimeouts(h:usize,resolve:i32,connect:i32,send:i32,read:i32)->i32;
    fn WinHttpConnect(h:usize,host:*const u16,port:u16,reserved:u32)->usize;
    fn WinHttpOpenRequest(h:usize,verb:*const u16,path:*const u16,ver:*const u16,refer:*const u16,accept:*const *const u16,flags:u32)->usize;
    fn WinHttpSetOption(h:usize,opt:u32,buf:*const u8,len:u32)->i32;
    fn WinHttpSendRequest(h:usize,headers:*const u16,n:u32,data:*const u8,len:u32,total:u32,ctx:usize)->i32;
    fn WinHttpReceiveResponse(h:usize,reserved:usize)->i32;
    fn WinHttpWebSocketCompleteUpgrade(h:usize,ctx:usize)->usize;
    fn WinHttpWebSocketSend(h:usize,kind:i32,buf:*const u8,len:u32)->u32;
    fn WinHttpWebSocketReceive(h:usize,buf:*mut u8,len:u32,n:*mut u32,kind:*mut i32)->u32;
    fn WinHttpWebSocketShutdown(h:usize,code:u16,reason:*const u8,len:u32)->u32;
    fn WinHttpCloseHandle(h:usize)->i32;
}
struct Handle(usize);
impl Handle {
    fn own(h:usize)->Result<Self> { ensure!(h!=0,"WinHTTP failed"); Ok(Self(h)) }
}
impl Drop for Handle { fn drop(&mut self) { unsafe { WinHttpCloseHandle(self.0); } } }
struct Socket { ws:Handle, _conn:Handle, _session:Handle }
impl Socket {
    fn connect(key:&str)->Result<Self> {
        use std::ptr::null;
        let wide = |s:&str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let url = wide(&format!("/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent?key={key}"));
        unsafe {
            let session = Handle::own(WinHttpOpen(wide("ProjectGlide").as_ptr(),4,null(),null(),0))?;
            ensure!(WinHttpSetTimeouts(session.0,5000,5000,5000,15000)!=0);
            let conn = Handle::own(WinHttpConnect(session.0,wide("generativelanguage.googleapis.com").as_ptr(),443,0))?;
            let req = Handle::own(WinHttpOpenRequest(conn.0,null(),url.as_ptr(),null(),null(),null(),0x00800000))?;
            ensure!(WinHttpSetOption(req.0,88,0u32.to_ne_bytes().as_ptr(),4)!=0);
            ensure!(WinHttpSetOption(req.0,114,null(),0)!=0);
            ensure!(WinHttpSendRequest(req.0,null(),0,null(),0,0,0)!=0);
            ensure!(WinHttpReceiveResponse(req.0,0)!=0);
            let ws = Handle::own(WinHttpWebSocketCompleteUpgrade(req.0,0))?;
            Ok(Self { ws, _conn:conn, _session:session })
        }
    }
    fn send(&self,v:Value)->Result<()> {
        let bytes=serde_json::to_vec(&v)?;
        ensure!(unsafe { WinHttpWebSocketSend(self.ws.0,2,bytes.as_ptr(),bytes.len().try_into()?) }==0);
        Ok(())
    }
    fn shutdown(&self) { unsafe { WinHttpWebSocketShutdown(self.ws.0,1000,std::ptr::null(),0); } }
    fn receive(&self)->Result<Value> {
        let mut data=Vec::new();
        loop {
            let (mut buf,mut n,mut kind)=([0u8;16384],0,0);
            ensure!(unsafe { WinHttpWebSocketReceive(self.ws.0,buf.as_mut_ptr(),buf.len() as u32,&mut n,&mut kind) }==0);
            ensure!(kind!=4 && n>0 && data.len()+n as usize<=2_097_152);
            data.extend_from_slice(&buf[..n as usize]);
            if kind==0 || kind==2 { return Ok(serde_json::from_slice(&data)?); }
        }
    }
}

#[test]
fn live_protocol() {
    let init=setup();
    assert!(init["setup"].get("tools").is_none());
    assert_eq!(audio(&[0.,1.])["realtimeInput"]["audio"]["data"], "AAD/fw==");
    let mut text=(String::new(),String::new());
    receive_text(&json!({"serverContent":{"inputTranscription":{"text":"नमस्ते"},"outputTranscription":{"text":"Hello"}}}), &mut text);
    assert_eq!(text.0,"नमस्ते");
    receive_text(&json!({"serverContent":{"interrupted":true}}),&mut text);
    assert!(text.1.is_empty());
}
