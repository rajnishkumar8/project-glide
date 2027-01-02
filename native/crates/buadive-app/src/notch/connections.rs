//! Explicit connection setup, isolated from the currently working account.
use super::*;
#[path = "catalog.rs"]
pub(super) mod catalog;
pub(super) const ALL_MODELS: usize = 29;
pub(super) const INSTALLED_MODELS: usize = 30;
pub(super) const RUNTIME: usize = 31;
pub(super) const CONSENT: usize = 32;
static CATALOG_PARENT: AtomicUsize = AtomicUsize::new(LOCAL);
pub(super) fn preview_memory(memory: Option<(u64,u64)>) { *MEMORY.lock() = memory; }
pub(super) fn catalog_parent() -> usize { CATALOG_PARENT.load(Ordering::Acquire) }
static PULLING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static LOCAL_STATUS: Mutex<String> = Mutex::new(String::new());
fn local_status(message: impl Into<String>) { *LOCAL_STATUS.lock() = message.into(); wake(); }

use anyhow::{ensure, Context};
use serde_json::Value;

pub(super) const ROUTES: usize = 14;
pub(super) const KEYS: usize = 15;
pub(super) const FORM: usize = 16;
pub(super) const LOCAL: usize = 17;
pub(super) const LIVE: usize = 18;
pub(super) const UPDATES: usize = 19;
pub(super) const LOCAL_URL: &str = "http://127.0.0.1:11434/v1";
const MODELS: [(&str, &str); 6] = [
    ("qwen3-vl:2b-instruct-q4_K_M", "2B   ·   1.9 GB"),
    ("qwen3-vl:4b-instruct-q4_K_M", "4B   ·   3.3 GB"),
    ("qwen3-vl:8b-instruct-q4_K_M", "8B   ·   6.2 GB"),
    ("qwen3-vl:2b-instruct-q8_0", "2B   ·   2.7 GB"),
    ("qwen3-vl:4b-instruct-q8_0", "4B   ·   5.1 GB"),
    ("qwen3-vl:8b-instruct-q8_0", "8B   ·   9.9 GB"),
];
pub(super) const OPTIONS: [(&str, &str); 4] = [
    ("Connected apps", "Use an existing account on this device"),
    ("Model library", "Choose a model for this PC"),
    ("Cloud providers", "OpenAI, Gemini or Anthropic"),
    ("Custom server", "OpenAI-compatible endpoint"),
];
const PROVIDERS: [ProviderKind; 3] = [
    ProviderKind::GeminiByok, ProviderKind::OpenAiByok, ProviderKind::AnthropicByok,
];
static MEMORY: Mutex<Option<(u64,u64)>> = Mutex::new(None);
static SELECTED: AtomicUsize = AtomicUsize::new(0);
static READY: AtomicBool = AtomicBool::new(false);
static KIND: Mutex<Option<ProviderKind>> = Mutex::new(None);
static ADDRESS: Mutex<String> = Mutex::new(String::new());
static DISCOVERED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static OFFSET: AtomicUsize = AtomicUsize::new(0);
const PER_PAGE: usize = 5;
static MODEL: Mutex<String> = Mutex::new(String::new());
static KEY: Mutex<String> = Mutex::new(String::new());
static STATUS: Mutex<String> = Mutex::new(String::new());
static INSTALLED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static BUSY: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicUsize = AtomicUsize::new(0);

pub(super) fn form_editing(index: usize) -> bool {
    let mode = TYPING_MODE.load(Ordering::Acquire);
    if KIND.lock().is_some() { index == 1 && mode == 5 } else { index + 3 == mode as usize }
}

pub(super) fn field(mode: u8) -> &'static Mutex<String> {
    match mode { 3 => &ADDRESS, 4 => &MODEL, _ => &KEY }
}

pub(super) fn leave() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    KEY.lock().clear();
    DISCOVERED.lock().clear();
    OFFSET.store(0, Ordering::Release);
}

fn status(message: impl Into<String>) {
    let message = message.into();
    if matches!(PAGE.load(Ordering::Acquire), PACKAGE | REMOVE | RUNTIME) {
        *LOCAL_STATUS.lock() = message;
    } else { *STATUS.lock() = message; }
    wake();
}

fn form(kind: Option<ProviderKind>) {
    leave();
    *KIND.lock() = kind;
    ADDRESS.lock().clear();
    MODEL.lock().clear();
    STATUS.lock().clear();
    PAGE.store(FORM, Ordering::Release);
}

pub(super) fn route(index: usize, st: &NotchWindowState) {
    stop_typing();
    match index {
        0 => {
            SWITCH_PAGE_IDX.store(0, Ordering::Release);
            PAGE.store(PAGE_SWITCH_AI, Ordering::Release);
            refresh_providers(st);
        }
        1 => {
            PAGE.store(LOCAL, Ordering::Release);
            local(st, None);
        }
        2 => PAGE.store(KEYS, Ordering::Release),
        3 => {
            form(None);
            let cfg = st.shared.config.read();
            if let Some(saved) = cfg.account(&ProviderKind::OpenAiByok)
                .filter(|a| !a.api.openai_base_url.is_empty() && a.api.openai_base_url != LOCAL_URL) {
                *ADDRESS.lock() = saved.api.openai_base_url.clone();
                *MODEL.lock() = saved.model.clone();
                status("Saved key reused only at the same address");
            }
        }
        _ => {}
    }
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .user_agent("GlideForth")
        .build()?)
}

fn endpoint(input: &str) -> Result<String> {
    let url = reqwest::Url::parse(input.trim()).context("Enter a complete server URL")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ensure!(url.scheme() == "https" || (local && url.scheme() == "http"), "Use HTTPS or local HTTP");
    ensure!(url.username().is_empty() && url.password().is_none() && url.query().is_none()
        && url.fragment().is_none(), "Put credentials in the key field");
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

async fn discover(kind: &ProviderKind, base: &str, key: &str) -> Result<Vec<String>> {
    let http = client()?;
    let request = match kind {
        ProviderKind::GeminiByok => http.get("https://generativelanguage.googleapis.com/v1beta/models")
            .header("x-goog-api-key", key),
        ProviderKind::AnthropicByok => http.get("https://api.anthropic.com/v1/models")
            .header("x-api-key", key).header("anthropic-version", "2023-06-01"),
        _ => {
            let url = if base.is_empty() { "https://api.openai.com/v1" } else { base };
            let req = http.get(format!("{url}/models"));
            if key.is_empty() { req } else { req.bearer_auth(key) }
        }
    };
    let reply = request.send().await.context("Connection failed")?;
    match reply.status().as_u16() {
        401 | 403 => anyhow::bail!("Key rejected. Check key and access."),
        429 => anyhow::bail!("Rate limited. Try again later."),
        code => ensure!(reply.status().is_success(), "Models request failed ({code})"),
    }
    let data: Value = reply.json().await.context("Invalid model list")?;
    parse_models(&data)
}

fn parse_models(data: &Value) -> Result<Vec<String>> {
    let models = data["data"].as_array().or_else(|| data["models"].as_array()).context("No model list")?;
    let mut ids: Vec<_> = models.iter()
        .filter(|m| m["supportedGenerationMethods"].as_array().is_none_or(|methods|
            methods.iter().any(|method| method.as_str() == Some("generateContent"))))
        .filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()))
        .map(|id| id.trim_start_matches("models/"))
        .filter(|id| !id.is_empty() && !id.chars().any(char::is_control))
        .map(str::to_owned).collect();
    ids.sort();
    ids.dedup();
    ensure!(!ids.is_empty(), "No available models for this key");
    Ok(ids)
}

#[test]
fn server_addresses_are_scoped_model_lists() {
    assert_eq!(parse_models(&serde_json::json!({"data":[{"id":"z"},{"id":"a"},{"id":"a"}]})).unwrap(), ["a","z"]);
    assert_eq!(parse_models(&serde_json::json!({"models":[{"name":"models/chat"},
        {"name":"models/embed","supportedGenerationMethods":["embedContent"]}]})).unwrap(), ["chat"]);
    assert!(parse_models(&serde_json::json!({"data":[]})).is_err());
}

fn activate(config: &RwLock<AppConfig>, kind: ProviderKind, base: &str, model: String, key: String) -> Result<()> {
    let mut cfg = config.write();
    let mut next = cfg.clone();
    if base.is_empty() {
        next.select_account(kind.clone(), None, &model);
    } else if let Some(id) = next.accounts.iter()
        .find(|a| a.kind == kind && a.api.openai_base_url == base).map(|a| a.id) {
        next.select_account(kind.clone(), Some(id), &model);
    } else {
        let name = if base == LOCAL_URL { "On this PC".to_owned() }
            else { format!("Server {}", next.accounts.len() + 1) };
        next.add_account(kind.clone(), &name, &model)?;
    }
    next.model = model;
    next.save_model();
    let api = next.api_mut();
    match kind {
        ProviderKind::GeminiByok => { api.gemini_base_url.clear(); api.gemini_api_key = key; }
        ProviderKind::AnthropicByok => { api.anthropic_base_url.clear(); api.anthropic_api_key = key; }
        _ => {
            api.openai_base_url = base.into();
            api.openai_api_key = if key.is_empty() { "local".into() } else { key };
        }
    }
    crate::vault::save(&next).context("Credential Manager failed")?;
    next.save().context("Could not save selection")?;
    *cfg = next;
    Ok(())
}

enum ConnectionCheck {
    Choose(Vec<String>),
    Verified(String),
}

fn connect(st: &NotchWindowState, local_model: Option<&str>) {
    let kind = KIND.lock().clone();
    let (kind, base, model, key) = if let Some(tag) = local_model {
        (ProviderKind::OpenAiByok, LOCAL_URL.to_owned(), tag.to_owned(), String::new())
    } else {
        let base = if kind.is_some() { String::new() } else {
            match endpoint(&ADDRESS.lock()) {
                Ok(url) => url,
                Err(e) => return status(e.to_string()),
            }
        };
        let mut key = KEY.lock().trim().to_owned();
        if kind.is_none() && key.is_empty() {
            if let Some(account) = st.shared.config.read().accounts.iter()
                .find(|a| a.kind == ProviderKind::OpenAiByok && a.api.openai_base_url == base) {
                key = account.api.openai_api_key.clone();
            }
        }
        if key.is_empty() && base.is_empty() { return status("Enter an API key"); }
        (kind.unwrap_or(ProviderKind::OpenAiByok), base, MODEL.lock().trim().to_owned(), key)
    };

    if BUSY.swap(true, Ordering::AcqRel) { return; }
    let generation = GENERATION.load(Ordering::SeqCst);
    let config = Arc::clone(&st.shared.config);
    status("Checking available models…");
    st.shared.runtime.spawn(async move {
        let checked = async {
            let ids = discover(&kind, &base, &key).await?;
            if model.is_empty() { return Ok::<_, anyhow::Error>(ConnectionCheck::Choose(ids)); }
            ensure!(ids.contains(&model), "Model missing from server list");
            let id = model;
            if base == LOCAL_URL {
                ensure!(is_installed(&id), "Refresh installed models");
                let response = client()?.post("http://127.0.0.1:11434/api/generate")
                    .timeout(Duration::from_secs(120))
                    .json(&serde_json::json!({"model":id, "stream":false, "options":{"num_ctx":4096}}))
                    .send().await.context("Could not load model")?;
                ensure!(response.status().is_success(), "Load failed. Check available memory.");
            }
            Ok::<_, anyhow::Error>(ConnectionCheck::Verified(id))
        }.await;
        if GENERATION.load(Ordering::SeqCst) == generation && matches!(PAGE.load(Ordering::Acquire), FORM | LOCAL | PACKAGE) {
            let saved = match checked {
                Ok(ConnectionCheck::Choose(ids)) => {
                    *DISCOVERED.lock() = ids;
                    status("Choose a model to save the key.");
                    BUSY.store(false, Ordering::Release);
                    wake();
                    return;
                }
                Ok(ConnectionCheck::Verified(id)) => activate(&config, kind, &base, id, key),
                Err(err) => Err(err),
            };
            match saved {
                Ok(()) => {
                    leave();
                    PAGE.store(connected_page(), Ordering::Release);
                    status("Connected");
                }
                Err(e) => status(e.to_string()),
            }
        }
        BUSY.store(false, Ordering::Release);
        wake();
    });
}

fn device_memory() -> Option<(u64,u64)> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let mut memory = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let mut dedicated = 0;
    unsafe {
        GlobalMemoryStatusEx(&mut memory).ok()?;
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            for i in 0..16 {
                let Ok(adapter) = factory.EnumAdapters1(i) else { break };
                if let Ok(desc) = adapter.GetDesc1() {
                    dedicated = dedicated.max(desc.DedicatedVideoMemory as u64);
                }
            }
        }
    }
    Some((memory.ullAvailPhys >> 20, dedicated >> 20))
}

fn suggestion(free_mb: u64, dedicated_mb: u64) -> Option<usize> {
    if dedicated_mb >= 8192 && free_mb >= 3072 { Some(2) }
    else if free_mb >= 6144 || (dedicated_mb >= 6144 && free_mb >= 2048) { Some(1) }
    else if free_mb >= 3584 { Some(0) }
    else { None }
}

fn install_runtime() -> Result<()> {
    use std::os::windows::process::CommandExt;
    let dir = std::env::var_os("LOCALAPPDATA").context("Missing Windows profile")?;
    let result = std::process::Command::new(std::path::PathBuf::from(dir).join(r"Microsoft\WindowsApps\winget.exe"))
        .args(["install", "--id", "Ollama.Ollama", "--exact", "--source", "winget",
               "--silent", "--disable-interactivity"])
        .creation_flags(0x0800_0000).status().context("Install Windows App Installer and retry")?;
    ensure!(result.success(), "Start or install Ollama, then retry");
    Ok(())
}

async fn refresh(http: &reqwest::Client) -> Result<()> {
    let data: Value = http.get("http://127.0.0.1:11434/api/tags")
        .timeout(Duration::from_secs(2)).send().await.context("Runtime unavailable")?
        .error_for_status()?.json().await.context("Invalid local response")?;
    *INSTALLED.lock() = data["models"].as_array().context("Invalid local model list")?.iter()
        .filter_map(|m| m["name"].as_str().map(str::to_owned)).collect();
    READY.store(true, Ordering::Release);
    Ok(())
}

async fn pull_model(http: &reqwest::Client, model: &str) -> Result<()> {
    let mut reply = http.post("http://127.0.0.1:11434/api/pull")
        .timeout(Duration::from_secs(7200))
        .json(&serde_json::json!({"model":model, "stream":true}))
        .send().await.context("Cannot start download")?.error_for_status()?;
    let mut buffer = Vec::new();
    let mut last = String::new();
    while let Some(chunk) = reply.chunk().await? {
        buffer.extend_from_slice(&chunk);
        ensure!(buffer.len() < 1024*1024, "Unexpected download response");
        while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<_> = buffer.drain(..=end).collect();
            if line.iter().all(u8::is_ascii_whitespace) { continue; }
            let value: Value = serde_json::from_slice(&line)?;
            ensure!(value.get("error").is_none(), "Check storage and connection, then retry");
            if value["status"] == "success" { return Ok(()); }
            let message = match (value["completed"].as_u64(),value["total"].as_u64()) {
                (Some(done),Some(total)) if total > 0 => format!("Downloading layer · {}%",done.saturating_mul(100)/total),
                _ => "Preparing model files…".into(),
            };
            if last != message { local_status(message.clone()); last = message; }
        }
    }
    ensure!(serde_json::from_slice::<Value>(&buffer).ok().is_some_and(|v| v["status"] == "success"), "Download interrupted. Retry to resume.");
    Ok(())
}

fn local(st: &NotchWindowState, pull: Option<&'static str>) {
    local_job(st, pull, false);
}

fn local_job(st: &NotchWindowState, pull: Option<&'static str>, consent: bool) {
    if BUSY.swap(true, Ordering::AcqRel) { return; }
    CANCEL.store(false, Ordering::Release);
    local_status("Checking this PC…");
    st.shared.runtime.spawn(async move {
        let memory = tokio::task::spawn_blocking(device_memory).await.ok().flatten();
        *MEMORY.lock() = memory;
        wake();
        let result = async {
            let http = client()?;
            if refresh(&http).await.is_err() {
                READY.store(false, Ordering::Release);
                INSTALLED.lock().clear();
                if !consent {
                    ensure!(pull.is_none(), "Runtime unavailable. Retry download.");
                    return Ok(String::new());
                }
                local_status("Setting up Ollama…");
                let installed = tokio::task::spawn_blocking(install_runtime).await?;
                for _ in 0..15 {
                    if refresh(&http).await.is_ok() { break; }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                if !READY.load(Ordering::Acquire) {
                    installed?;
                    anyhow::bail!("Start Ollama, then retry download");
                }
            }
            if let Some(tag) = pull {
                if !is_installed(tag) {
                    local_status("Starting download…");
                    PULLING.store(true, Ordering::Release);
                    tokio::select! {
                        result = pull_model(&http,tag) => result?,
                        _ = async {
                            while !CANCEL.load(Ordering::Acquire) {
                                tokio::time::sleep(Duration::from_millis(150)).await;
                            }
                        } => anyhow::bail!("Download stopped. Retry to resume."),
                    }
                    refresh(&http).await?;
                    ensure!(is_installed(tag), "Model missing. Check storage and retry.");
                }
                return Ok("Downloaded · Select Use model to switch".to_owned());
            }
            Ok::<_,anyhow::Error>("".to_owned())
        }.await;
        PULLING.store(false, Ordering::Release);
        BUSY.store(false, Ordering::Release);
        local_status(result.unwrap_or_else(|e| e.to_string()));
    });
}

pub(super) fn click(page: usize, index: usize, st: &NotchWindowState) -> (bool, bool) {
    stop_typing();
    match page {
        FORGET if index < 2 => {
            if index == 1 { forget_key(st); }
            PAGE.store(PAGE_YOUR_AI, Ordering::Release);
        }
        ROUTES => route(index, st),
        KEYS => if let Some(kind) = PROVIDERS.get(index) { form(Some(kind.clone())); },
        FORM if BUSY.load(Ordering::Acquire) => {}
        FORM if !DISCOVERED.lock().is_empty() => {
            let offset = OFFSET.load(Ordering::Acquire);
            let models = DISCOVERED.lock();
            let count = models.len().saturating_sub(offset).min(PER_PAGE);
            if index < count {
                *MODEL.lock() = models[offset + index].clone();
                drop(models);
                connect(st, None);
            } else if index == count && models.len() > PER_PAGE {
                OFFSET.store(if offset + count < models.len() { offset + count } else { 0 }, Ordering::Release);
                wake();
            } else {
                drop(models);
                DISCOVERED.lock().clear();
                MODEL.lock().clear();
                OFFSET.store(0, Ordering::Release);
                status("Edit connection");
            }
        }
        FORM if KIND.lock().is_some() => {
            if index == 1 {
                TYPING_MODE.store(5, Ordering::Release);
                return (true, true);
            }
            if index == 2 { connect(st, None); }
        }
        FORM if index < 3 && !BUSY.load(Ordering::Acquire) => {
            if index != 0 || KIND.lock().is_none() {
                TYPING_MODE.store(index as u8 + 3, Ordering::Release);
                return (true, true);
            }
        }
        FORM if index == 3 => connect(st, None),
        RUNTIME if index == 0 => local(st,None),
        RUNTIME if index == 1 && !READY.load(Ordering::Acquire) => local_job(st,None,true),
        CONSENT if index == 1 => {
            PAGE.store(PACKAGE, Ordering::Release);
            local_job(st,Some(selected()),true);
        }
        CONSENT if index == 2 => PAGE.store(PACKAGE, Ordering::Release),
        PACKAGE if index == 2 && PULLING.load(Ordering::Acquire) => CANCEL.store(true,Ordering::Release),
        PACKAGE if !BUSY.load(Ordering::Acquire) => {
            let tag = selected();
            match index {
                2 if is_installed(tag) => connect(st, Some(tag)),
                2 if READY.load(Ordering::Acquire) => local(st, Some(tag)),
                2 => PAGE.store(CONSENT,Ordering::Release),
                3 if is_installed(tag) => run_check(st, tag),
                4 if is_installed(tag) => PAGE.store(REMOVE, Ordering::Release),
                _ => {}
            }
        }
        REMOVE if index == 1 => remove_package(st, selected()),
        REMOVE if index == 0 => PAGE.store(PACKAGE, Ordering::Release),
        UPDATES if index == 0 => {
            status("Checking GitHub releases…");
            st.shared.runtime.spawn(async move {
                let check = async {
                    let response = client()?.get("https://api.github.com/repos/rajnishkumar8/project-glide/releases/latest")
                        .send().await.context("Cannot reach GitHub")?;
                    ensure!(response.status().is_success(), "Release unavailable");
                    let data: Value = response.json().await.context("Invalid release")?;
                    Ok::<_, anyhow::Error>(format!("Latest stable tag · {}", data["tag_name"].as_str().context("No tag")?))
                }.await;
                status(check.unwrap_or_else(|e| e.to_string()));
            });
        }
        _ => {}
    }
    (true, false)
}

pub(super) fn items(page: usize) -> Vec<(String,String)> {
    let mut rows = Vec::new();
    match page {
        ROUTES => rows.extend(OPTIONS.map(|(title, sub)| (title.to_owned(), sub.to_owned()))),
        KEYS => rows.extend(PROVIDERS.map(|k| (k.display_name().to_owned(), "Use Windows Credential Manager".to_owned()))),
        FORM => {
            let kind = KIND.lock().clone();
            let models = DISCOVERED.lock();
            if !models.is_empty() {
                let offset = OFFSET.load(Ordering::Acquire);
                for id in models.iter().skip(offset).take(PER_PAGE) {
                    rows.push((id.clone(), "Select and connect".into()));
                }
                if models.len() > PER_PAGE {
                    let label = if offset + PER_PAGE < models.len() { "Next models" } else { "First page" };
                    rows.push((label.into(), format!("Page {} of {}", offset / PER_PAGE + 1, models.len().div_ceil(PER_PAGE))));
                }
                rows.push(("Edit connection".into(), "Return to credentials".into()));
                return rows;
            }
            drop(models);
            if let Some(k) = kind.as_ref() {
                rows.push((k.display_name().into(), "Only this provider receives your key".into()));
                let mut mask = "•".repeat(KEY.lock().len().min(25));
                if TYPING_MODE.load(Ordering::Acquire) == 5 { mask.push('│'); }
                if mask.is_empty() { mask.push_str("Paste your key here"); }
                rows.push(("API key".into(), mask));
                rows.push(("Find models".into(), "Verify key and list available models".into()));
                return rows;
            }
            let address = ADDRESS.lock().clone();
            let editing = TYPING_MODE.load(Ordering::Acquire);
            let value = |v: String, mode| if editing == mode { format!("{v}│") } else { v };
            rows.push(if let Some(kind) = kind { ("Provider".into(),kind.display_name().into()) }
                else { ("Server URL".into(),value(if address.is_empty() { "https://host:port/v1".into() } else { address },3)) });
            rows.push(("Model ID · optional".into(), value(MODEL.lock().clone(),4)));
            rows.push(("API key".into(),value("•".repeat(KEY.lock().len().min(25)),5)));
            rows.push(("Test and use".into(),"Save key in Windows Credential Manager".into()));
        }
        FORGET => {
            rows.push(("Keep key".into(), "Return to Intelligence".into()));
            rows.push(("Remove current key".into(), "Delete from Windows Credential Manager".into()));
        }
        REMOVE => {
            rows.push(("Keep model".into(), selected().into()));
            rows.push(("Delete from Ollama".into(),"Applies to every app using this runtime".into()));
        }
        PACKAGE => {
            let tag = selected();
            let index = SELECTED.load(Ordering::Acquire);
            let size = MODELS[index].1;
            let precision = if index < 3 { "Q4_K_M" } else { "Q8_0" };
            rows.push((format!("Qwen3-VL {size}"), format!("Qwen · Apache 2.0 · Instruct {precision}")));
            let budget = [4,6,9,5,8,13][index];
            let low = (*MEMORY.lock()).is_some_and(|(ram,gpu)| ram.max(gpu) < budget * 1024);
            rows.push((format!("Vision included · allow ~{budget} GB memory"),
                if low { "Memory is tight. Loading may fail or be slow." } else { "Estimate only. Context length affects usage." }.into()));
            if PULLING.load(Ordering::Acquire) {
                rows.push(("Stop download".into(), "You can resume this download later".into()));
            } else if is_installed(tag) {
                rows.push(("Use model".into(),"Load locally before changing your selection".into()));
                rows.push(("Test vision locally".into(),"Two sample images · no desktop access".into()));
                rows.push(("Remove…".into(),"Review before deleting from Ollama".into()));
            } else {
                rows.push(("Download".into(), if READY.load(Ordering::Acquire) { "Keep your current model active" }
                    else { "Review required software before installing" }.into()));
            }
        }
        CONSENT => {
            rows.push(("Ollama is required".into(), "Already installed? Start it and retry.".into()));
            rows.push(("Install and download".into(), "Use winget to install Ollama and get the model".into()));
            rows.push(("Cancel".into(), "Keep your current setup".into()));
        }
        RUNTIME => {
            rows.push(("Check installed models".into(), if READY.load(Ordering::Acquire) { "Ollama is running locally" } else { "Ollama is not responding" }.into()));
            if !READY.load(Ordering::Acquire) {
                rows.push(("Install Ollama".into(),"Use Windows Package Manager".into()));
            }
        }
        UPDATES => rows.push(("Check for updates".into(), concat!("Installed · ",env!("GLIDE_VERSION")).into())),
        _ => {}
    }
    rows
}

pub(super) fn note(page: usize) -> String {
    match page {
        ROUTES => "Your current connection stays active during setup.".into(),
        KEYS => "Select the provider that issued the key.".into(),
        CONSENT => "Only this download will be started.".into(),
        RUNTIME | PACKAGE | REMOVE => LOCAL_STATUS.lock().clone(),
        _ => STATUS.lock().clone(),
    }
}

#[test]
fn server_addresses_are_scoped() {
    assert!(endpoint("https://example.org:8443/v1").is_ok());
    assert!(endpoint("http://127.0.0.1:11434/v1").is_ok());
    assert!(endpoint("http://example.org").is_err());
    assert!(endpoint("https://key@example.org").is_err());
}

#[test]
fn local_recommendation_never_counts_shared_memory_twice() {
    assert_eq!(suggestion(1200, 0), None);
    assert_eq!(suggestion(3900, 0), Some(0));
    assert_eq!(suggestion(7000, 0), Some(1));
    assert_eq!(suggestion(5000, 16384), Some(2));
    assert_eq!(MODELS.len(), 6);
}

fn selected() -> &'static str {
    MODELS[SELECTED.load(Ordering::Acquire)].0
}

fn is_installed(tag: &str) -> bool {
    INSTALLED.lock().iter().any(|s| s == tag)
}

fn remove_package(st: &NotchWindowState, tag: &'static str) {
    if st.shared.config.read().model == tag { return status("Switch models before removing this one"); }
    if BUSY.swap(true, Ordering::AcqRel) { return; }
    status("Removing from Ollama…");
    st.shared.runtime.spawn(async move {
        let result = async {
            let reply = client()?.delete("http://127.0.0.1:11434/api/delete")
                .json(&serde_json::json!({"model":tag})).send().await.context("Cannot reach Ollama")?;
            ensure!(reply.status().is_success(), "Removal failed. Refresh and retry.");
            INSTALLED.lock().retain(|s| s != tag);
            let _ = PAGE.compare_exchange(REMOVE, LOCAL, Ordering::AcqRel, Ordering::Acquire);
            Ok::<_, anyhow::Error>("Removed from Ollama".to_owned())
        }.await;
        BUSY.store(false, Ordering::Release);
        status(result.unwrap_or_else(|e| e.to_string()));
    });
}

fn sample_buttons(target: usize) -> Result<String> {
    use base64::Engine;
    let mut image = Pixmap::new(420, 120).context("Could not allocate sample")?;
    image.fill(Color::from_rgba8(246,248,252,255));
    let font = inter(true).context("No sample font")?;
    for i in 0..3 {
        let x = 15 + i * 136;
        let mut paint = Paint::default();
        if i == target { paint.set_color_rgba8(25,80,230,255); }
        else { paint.set_color_rgba8(60,75,95,255); }
        let path = rounded_rect(x as f32, 32., 118., 56., 8.).context("Invalid button")?;
        image.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        let label = if i == target { "Apply" } else { "Cancel" };
        draw_text(&mut image, font, label, 20., x as i32 + 27, 67, (255,255,255));
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(image.encode_png()?))
}

fn run_check(st: &NotchWindowState, tag: &'static str) {
    if BUSY.swap(true, Ordering::AcqRel) { return; }
    status("Testing two local images…");
    st.shared.runtime.spawn(async move {
        let result = async {
            let http = client()?;
            let mut times = Vec::new();
            let mut correct = 0;
            for target in [2, 0] {
                let image = sample_buttons(target)?;
                let start = Instant::now();
                let data: Value = http.post("http://127.0.0.1:11434/api/generate")
                    .timeout(Duration::from_secs(120))
                    .json(&serde_json::json!({"model":tag,"images":[image],"stream":false,
                        "prompt":"Which button says Apply? Answer only 1 for left, 2 for middle or 3 for right.",
                        "options":{"num_ctx":4096,"temperature":0,"num_predict":8}}))
                    .send().await.context("Local test timed out")?.json().await.context("Invalid test response")?;
                times.push(start.elapsed().as_secs_f32());
                let answer = data["response"].as_str().context("Vision test failed")?;
                if answer.trim().parse::<usize>().ok() == Some(target+1) { correct += 1; }
            }
            Ok::<_, anyhow::Error>(format!("Buttons {correct}/2 · first {:.1}s · next {:.1}s", times[0], times[1]))
        }.await;
        BUSY.store(false, Ordering::Release);
        status(result.unwrap_or_else(|e| e.to_string()));
    });
}

#[test]
fn local_recommendation_fixture_changes_target() {
    assert_ne!(sample_buttons(0).unwrap(), sample_buttons(2).unwrap());
}
