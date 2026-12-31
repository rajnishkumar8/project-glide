//! Portable credential naming, validation, and storage trait.
//! Secret values are never included in error messages or logs.

pub const TARGET_PREFIX: &str = "ProjectGlide/";
pub const MAX_SECRET_BYTES: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialError {
    InvalidTarget,
    InvalidSecret,
    NotFound,
    Unsupported,
    Os(String),
}

impl std::fmt::Display for CredentialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidTarget => f.write_str("Invalid credential account name"),
            Self::InvalidSecret => f.write_str("Invalid API key format"),
            Self::NotFound => f.write_str("No saved credential found"),
            Self::Unsupported => f.write_str("Credential storage unavailable on this platform"),
            Self::Os(msg) => f.write_str(msg),
        }
    }
}

/// Maps a provider identifier to a scoped OS vault target name.
/// Rejects empty names, path separators, whitespace, and control characters.
pub fn target_name(provider_id: &str) -> Result<String, CredentialError> {
    let id = provider_id.trim();
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(CredentialError::InvalidTarget);
    }
    Ok(format!("{TARGET_PREFIX}{id}"))
}

/// Validates a secret before saving to or after loading from a credential vault.
pub fn validate_secret(secret: &str) -> Result<(), CredentialError> {
    if secret.is_empty()
        || secret.len() > MAX_SECRET_BYTES
        || !secret.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(CredentialError::InvalidSecret);
    }
    Ok(())
}

/// Platform-neutral interface for OS-encrypted credential storage.
pub trait CredentialStore {
    fn save(&mut self, provider_id: &str, secret: &str) -> Result<(), CredentialError>;
    fn load(&self, provider_id: &str) -> Result<Option<String>, CredentialError>;
    fn delete(&mut self, provider_id: &str) -> Result<(), CredentialError>;
}

/// In-memory vault for unit tests and platforms without a native adapter.
#[derive(Default)]
pub struct MemoryStore {
    entries: std::collections::BTreeMap<String, String>,
}

impl CredentialStore for MemoryStore {
    fn save(&mut self, provider_id: &str, secret: &str) -> Result<(), CredentialError> {
        let target = target_name(provider_id)?;
        validate_secret(secret)?;
        self.entries.insert(target, secret.to_owned());
        Ok(())
    }

    fn load(&self, provider_id: &str) -> Result<Option<String>, CredentialError> {
        let target = target_name(provider_id)?;
        Ok(self.entries.get(&target).cloned())
    }

    fn delete(&mut self, provider_id: &str) -> Result<(), CredentialError> {
        let target = target_name(provider_id)?;
        self.entries.remove(&target);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_names_are_scoped_and_validated() {
        assert_eq!(target_name("openai").unwrap(), "ProjectGlide/openai");
        assert_eq!(
            target_name("custom_1.local-dev").unwrap(),
            "ProjectGlide/custom_1.local-dev"
        );
        for bad in ["", " ", "../secret", "a/b", "a\\b", "openai key", "a\nb"] {
            assert_eq!(target_name(bad), Err(CredentialError::InvalidTarget));
        }
        assert_eq!(
            target_name(&"a".repeat(65)),
            Err(CredentialError::InvalidTarget)
        );
    }

    #[test]
    fn secret_validation_rejects_blank_control_and_oversized() {
        assert!(validate_secret("sk-test-12345").is_ok());
        assert_eq!(validate_secret(""), Err(CredentialError::InvalidSecret));
        assert_eq!(
            validate_secret("sk test"),
            Err(CredentialError::InvalidSecret)
        );
        assert_eq!(
            validate_secret("sk\ntest"),
            Err(CredentialError::InvalidSecret)
        );
        assert_eq!(
            validate_secret(&"x".repeat(MAX_SECRET_BYTES + 1)),
            Err(CredentialError::InvalidSecret)
        );
    }

    #[test]
    fn memory_store_roundtrip_and_idempotent_delete() {
        let mut store = MemoryStore::default();
        assert_eq!(store.load("groq").unwrap(), None);
        store.save("groq", "gsk_example").unwrap();
        assert_eq!(store.load("groq").unwrap().as_deref(), Some("gsk_example"));
        store.delete("groq").unwrap();
        assert_eq!(store.load("groq").unwrap(), None);
        // Deleting again should be a harmless no-op.
        store.delete("groq").unwrap();
    }
}
