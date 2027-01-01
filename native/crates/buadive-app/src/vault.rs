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

// Bind a gateway credential to both the account and its exact endpoint.
// Editing a saved URL must never forward a key to a different server.
fn endpoint_slot(name: String, url: &str) -> String {
    use sha2::{Digest, Sha256};
    if url.is_empty() { name } else {
        format!("{:x}", Sha256::digest(format!("{name}\0{url}").as_bytes()))
    }
}

pub fn restore(cfg: &mut AppConfig) {
    let read = |api: &mut ByokConfig, kind: &ProviderKind, account| {
        if let (Some(target), Some((key, url))) = (slot(kind, account), fields(api, kind)) {
            {
                match WindowsCredentialStore.load(&endpoint_slot(target, url)) {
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
        let mut api = cfg.api().clone();
        let (_, url) = fields(&mut api, &cfg.provider).unwrap();
        WindowsCredentialStore.delete(&endpoint_slot(name, url)).map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    Ok(())
}

pub fn save(cfg: &AppConfig) -> anyhow::Result<()> {
    let name = slot(&cfg.provider, cfg.account_id(&cfg.provider))
        .ok_or_else(|| anyhow::anyhow!("This connection cannot save keys"))?;
    let mut api = cfg.api().clone();
    let (key, url) = fields(&mut api, &cfg.provider).unwrap();
    WindowsCredentialStore.save(&endpoint_slot(name, url), key).map_err(|e| anyhow::anyhow!("{e}"))
}

#[test]
fn vault_roundtrip() {
    let id = Uuid::new_v4();
    let a = slot(&ProviderKind::GeminiByok, Some(id)).unwrap();
    let b = slot(&ProviderKind::OpenAiByok, Some(id)).unwrap();
    assert_ne!(a, b);
    assert_ne!(endpoint_slot(b.clone(), "https://one.test/v1"), endpoint_slot(b.clone(), "https://two.test/v1"));
    let mut store = WindowsCredentialStore;
    store.save(&a, "synthetic-glide-test").unwrap();
    let stored = store.load(&a);
    store.delete(&a).unwrap();
    assert_eq!(stored.unwrap().as_deref(), Some("synthetic-glide-test"));
    assert_eq!(store.load(&a).unwrap(), None);
    assert_eq!(store.load(&b).unwrap(), None);
}
