//! Explicit connection setup, isolated from the currently working account.
use super::*;
use anyhow::{ensure, Context};
use serde_json::Value;

pub(super) const ROUTES: usize = 14;
pub(super) const KEYS: usize = 15;
pub(super) const FORM: usize = 16;
pub(super) const LOCAL: usize = 17;
pub(super) const LIVE: usize = 18;
pub(super) const UPDATES: usize = 19;
const LOCAL_URL: &str = "http://127.0.0.1:11434/v1";
const MODELS: [(&str, &str); 3] = [
    ("qwen3-vl:2b-instruct-q4_K_M", "2B   ·   1.9 GB"),
    ("qwen3-vl:4b-instruct-q4_K_M", "4B   ·   3.3 GB"),
    ("qwen3-vl:8b-instruct-q4_K_M", "8B   ·   6.2 GB"),
];
pub(super) const OPTIONS: [(&str, &str); 4] = [
    ("Connected apps", "Use an existing account on this device"),
    ("On this PC", "Download or select an Ollama model"),
    ("API key", "Google, OpenAI or Anthropic"),
    ("Your server", "Connect an OpenAI-compatible endpoint"),
];
const PROVIDERS: [ProviderKind; 3] = [
    ProviderKind::GeminiByok, ProviderKind::OpenAiByok, ProviderKind::AnthropicByok,
];
static KIND: Mutex<Option<ProviderKind>> = Mutex::new(None);
static ADDRESS: Mutex<String> = Mutex::new(String::new());
static MODEL: Mutex<String> = Mutex::new(String::new());
static KEY: Mutex<String> = Mutex::new(String::new());
static STATUS: Mutex<String> = Mutex::new(String::new());
static INSTALLED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static BUSY: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicUsize = AtomicUsize::new(0);

pub(super) fn field(mode: u8) -> &'static Mutex<String> {
    match mode { 3 => &ADDRESS, 4 => &MODEL, _ => &KEY }
}

pub(super) fn leave() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    KEY.lock().clear();
}

fn status(message: impl Into<String>) {
    *STATUS.lock() = message.into();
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
        3 => form(None),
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

async fn validate(kind: &ProviderKind, base: &str, key: &str, requested: &str) -> Result<String> {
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
    ensure!(reply.status().is_success(), "Models request failed ({})", reply.status().as_u16());
    let data: Value = reply.json().await.context("Invalid model list")?;
    let models = data["data"].as_array().or_else(|| data["models"].as_array()).context("No model list")?;
    let mut names = models.iter().filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()))
        .map(|id| id.trim_start_matches("models/"));
    if !requested.is_empty() {
        ensure!(names.any(|id| id == requested), "Model missing from server list");
        return Ok(requested.to_owned());
    }
    names.next().map(str::to_owned).context("No models available")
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
        let key = KEY.lock().trim().to_owned();
        if key.is_empty() && base.is_empty() { return status("Enter an API key"); }
        (kind.unwrap_or(ProviderKind::OpenAiByok), base, MODEL.lock().trim().to_owned(), key)
    };
    if BUSY.swap(true, Ordering::AcqRel) { return; }
    let generation = GENERATION.load(Ordering::SeqCst);
    let config = Arc::clone(&st.shared.config);
    status("Checking available models…");
    st.shared.runtime.spawn(async move {
        let checked = validate(&kind, &base, &key, &model).await;
        if GENERATION.load(Ordering::SeqCst) == generation && matches!(PAGE.load(Ordering::Acquire), FORM | LOCAL) {
            match checked.and_then(|id| activate(&config, kind, &base, id, key)) {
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

fn local(st: &NotchWindowState, pull: Option<&'static str>) {
    if BUSY.swap(true, Ordering::AcqRel) { return; }
    status(if pull.is_some() { "Downloading with Ollama…" } else { "Checking Ollama…" });
    st.shared.runtime.spawn(async move {
        let result = async {
            let http = client()?;
            if let Some(model) = pull {
                let reply = http.post("http://127.0.0.1:11434/api/pull")
                    .timeout(Duration::from_secs(7200))
                    .json(&serde_json::json!({"model":model, "stream":false}))
                    .send().await.context("Start Ollama and retry")?;
                let body: Value = reply.json().await.context("Invalid Ollama response")?;
                ensure!(body["status"] == "success", "Download failed. Check storage and retry");
            }
            let data: Value = http.get("http://127.0.0.1:11434/api/tags").send().await
                .context("Start Ollama, then refresh")?.json().await.context("Cannot list installed models")?;
            *INSTALLED.lock() = data["models"].as_array().context("Invalid Ollama model list")?.iter()
                .filter_map(|m| m["name"].as_str().map(str::to_owned)).collect();
            Ok::<_, anyhow::Error>(())
        }.await;
        BUSY.store(false, Ordering::Release);
        status(match result { Ok(()) => "Select a model to download or use".into(), Err(e) => e.to_string() });
    });
}

pub(super) fn click(page: usize, index: usize, st: &NotchWindowState) -> (bool, bool) {
    stop_typing();
    match page {
        ROUTES => route(index, st),
        KEYS => if let Some(kind) = PROVIDERS.get(index) { form(Some(kind.clone())); },
        FORM if index < 3 && !BUSY.load(Ordering::Acquire) => {
            if index != 0 || KIND.lock().is_none() {
                TYPING_MODE.store(index as u8 + 3, Ordering::Release);
                return (true, true);
            }
        }
        FORM if index == 3 => connect(st, None),
        LOCAL if index < MODELS.len() => {
            let tag = MODELS[index].0;
            let installed = INSTALLED.lock().iter().any(|s| s == tag);
            if installed { connect(st, Some(tag)); } else { local(st, Some(tag)); }
        }
        LOCAL if index == 3 => local(st, None),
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
            let address = ADDRESS.lock().clone();
            let editing = TYPING_MODE.load(Ordering::Acquire);
            let value = |v: String, mode| if editing == mode { format!("{v}│") } else { v };
            rows.push(if let Some(kind) = kind { ("Provider".into(),kind.display_name().into()) }
                else { ("Server URL".into(),value(if address.is_empty() { "https://host:port/v1".into() } else { address },3)) });
            rows.push(("Model ID".into(), value(MODEL.lock().clone(),4)));
            rows.push(("API key".into(),value("•".repeat(KEY.lock().len().min(25)),5)));
            rows.push(("Test and use".into(),"Save key in Windows Credential Manager".into()));
        }
        LOCAL => {
            for (tag,label) in MODELS {
                let installed = INSTALLED.lock().iter().any(|s| s == tag);
                rows.push((format!("Qwen3-VL {label}"), if installed { "Use installed model" } else { "Download · Instruct Q4_K_M" }.into()));
            }
            rows.push(("Refresh installed models".into(),"Requires Ollama running on this PC".into()));
        }
        UPDATES => rows.push(("Check for updates".into(), "GlideForth · 0.6.0 preview · manual installation".into())),
        _ => {}
    }
    rows
}

pub(super) fn note(page: usize) -> String {
    match page {
        ROUTES => "Your current connection stays active during setup.".into(),
        KEYS => "Select the provider that issued the key.".into(),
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
