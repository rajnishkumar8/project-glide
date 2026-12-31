//! Only explicit saves persist. A provider account never inherits another account's key.
mod credentials;
mod windows;

use buadive_core::{AppConfig, ByokConfig, ProviderKind, Uuid};
use credentials::CredentialStore;
use windows::WindowsCredentialStore;

fn slot(kind: &ProviderKind, id: Option<Uuid>) -> Option<String> {
    let service = match kind {
        ProviderKind::OpenAiByok => "openai",
        ProviderKind::AnthropicByok => "anthropic",
        ProviderKind::GeminiByok => "gemini",
        _ => return None,
    };
    Some(format!("native-{service}-{}", id.map_or_else(|| "default".into(), |v| v.to_string())))
}

fn fields<'a>(api: &'a mut ByokConfig, kind: &ProviderKind) -> Option<(&'a mut String, &'a str)> {
    match kind {
        ProviderKind::OpenAiByok => Some((&mut api.openai_api_key, &api.openai_base_url)),
        ProviderKind::AnthropicByok => Some((&mut api.anthropic_api_key, &api.anthropic_base_url)),
        ProviderKind::GeminiByok => Some((&mut api.gemini_api_key, &api.gemini_base_url)),
        _ => None,
    }
}

pub fn restore(cfg: &mut AppConfig) {
    let read = |api: &mut ByokConfig, kind: &ProviderKind, account| {
        if let (Some(target), Some((key, url))) = (slot(kind, account), fields(api, kind)) {
            if url.trim().is_empty() {
                match WindowsCredentialStore.load(&target) {
                    Ok(Some(value)) => *key = value,
                    Ok(None) => (),
                    Err(_) => tracing::warn!("Credential Manager unavailable"),
                }
            }
        }
    };
    for kind in [ProviderKind::OpenAiByok, ProviderKind::AnthropicByok, ProviderKind::GeminiByok] {
        read(&mut cfg.byok, &kind, None);
    }
    for account in &mut cfg.accounts {
        read(&mut account.api, &account.kind, Some(account.id));
    }
}

pub fn forget(cfg: &AppConfig) -> anyhow::Result<()> {
    if let Some(name) = slot(&cfg.provider, cfg.account_id(&cfg.provider)) {
        WindowsCredentialStore.delete(&name).map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    Ok(())
}

pub fn save(cfg: &AppConfig) -> anyhow::Result<()> {
    let name = slot(&cfg.provider, cfg.account_id(&cfg.provider))
        .ok_or_else(|| anyhow::anyhow!("This connection cannot save keys"))?;
    let mut api = cfg.api().clone();
    let (key, url) = fields(&mut api, &cfg.provider).unwrap();
    anyhow::ensure!(url.trim().is_empty(), "Custom server keys are session only");
    WindowsCredentialStore.save(&name, key).map_err(|e| anyhow::anyhow!("{e}"))
}

#[test]
fn vault_roundtrip() {
    let id = Uuid::new_v4();
    let a = slot(&ProviderKind::GeminiByok, Some(id)).unwrap();
    let b = slot(&ProviderKind::OpenAiByok, Some(id)).unwrap();
    assert_ne!(a, b);
    let mut store = WindowsCredentialStore;
    store.save(&a, "synthetic-glide-test").unwrap();
    let stored = store.load(&a);
    store.delete(&a).unwrap();
    assert_eq!(stored.unwrap().as_deref(), Some("synthetic-glide-test"));
    assert_eq!(store.load(&a).unwrap(), None);
    assert_eq!(store.load(&b).unwrap(), None);
}
