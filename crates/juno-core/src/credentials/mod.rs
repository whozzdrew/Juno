use crate::error::{AppError, AppResult};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::RwLock;

/// Non-sensitive metadata safe to expose over IPC to the renderer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretInfo {
    pub key_ref: String,
    pub exists: bool,
    pub last4: Option<String>,
}

/// Write-only over IPC credential store trait. Raw secret values must NEVER leave Rust.
pub trait SecretStore: Send + Sync {
    fn backend_name(&self) -> &'static str;
    fn is_available(&self) -> bool;
    fn set(&self, key_ref: &str, value: &SecretString) -> AppResult<()>;
    fn delete(&self, key_ref: &str) -> AppResult<()>;
    fn get_internal(&self, key_ref: &str) -> AppResult<Option<SecretString>>;

    fn info(&self, key_ref: &str) -> AppResult<SecretInfo> {
        validate_user_key_ref(key_ref)?;
        let value = self.get_internal(key_ref)?;
        Ok(match value {
            Some(secret) => SecretInfo {
                key_ref: key_ref.to_owned(),
                exists: true,
                last4: compute_last4(secret.expose_secret()),
            },
            None => SecretInfo {
                key_ref: key_ref.to_owned(),
                exists: false,
                last4: None,
            },
        })
    }
}

pub fn compute_last4(secret: &str) -> Option<String> {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() < 12 {
        return None;
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    Some(tail)
}

/// Ephemeral in-memory credential store intended strictly for automated tests.
#[derive(Default)]
pub struct InMemorySecretStore {
    entries: RwLock<HashMap<String, SecretString>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for InMemorySecretStore {
    fn backend_name(&self) -> &'static str {
        "in_memory_test"
    }

    fn is_available(&self) -> bool {
        true
    }

    fn set(&self, key_ref: &str, value: &SecretString) -> AppResult<()> {
        validate_key_ref(key_ref)?;
        let mut map = self
            .entries
            .write()
            .map_err(|_| AppError::internal("SecretStore lock poisoned"))?;
        map.insert(
            key_ref.to_owned(),
            SecretString::from(value.expose_secret().to_owned()),
        );
        Ok(())
    }

    fn delete(&self, key_ref: &str) -> AppResult<()> {
        validate_key_ref(key_ref)?;
        let mut map = self
            .entries
            .write()
            .map_err(|_| AppError::internal("SecretStore lock poisoned"))?;
        map.remove(key_ref);
        Ok(())
    }

    fn get_internal(&self, key_ref: &str) -> AppResult<Option<SecretString>> {
        validate_key_ref(key_ref)?;
        let map = self
            .entries
            .read()
            .map_err(|_| AppError::internal("SecretStore lock poisoned"))?;
        Ok(map
            .get(key_ref)
            .map(|s| SecretString::from(s.expose_secret().to_owned())))
    }
}

/// Honest fallback when OS credential storage is unavailable (e.g., Linux dev VM without macOS Keychain).
/// Never falls back to plaintext files or SQLite storage.
pub struct UnavailableSecretStore {
    reason: String,
}

impl UnavailableSecretStore {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl SecretStore for UnavailableSecretStore {
    fn backend_name(&self) -> &'static str {
        "unavailable"
    }

    fn is_available(&self) -> bool {
        false
    }

    fn set(&self, _key_ref: &str, _value: &SecretString) -> AppResult<()> {
        Err(AppError::unsupported_platform(self.reason.clone()))
    }

    fn delete(&self, _key_ref: &str) -> AppResult<()> {
        Err(AppError::unsupported_platform(self.reason.clone()))
    }

    fn get_internal(&self, _key_ref: &str) -> AppResult<Option<SecretString>> {
        Ok(None)
    }

    fn info(&self, key_ref: &str) -> AppResult<SecretInfo> {
        validate_user_key_ref(key_ref)?;
        Ok(SecretInfo {
            key_ref: key_ref.to_owned(),
            exists: false,
            last4: None,
        })
    }
}

pub const INTERNAL_KEY_PREFIX: &str = "internal:";
pub const RESERVED_USER_KEY_REFS: &[&str] = &["field_dek"];

pub fn is_reserved_internal_key(key_ref: &str) -> bool {
    let lower = key_ref.to_ascii_lowercase();
    lower.starts_with(INTERNAL_KEY_PREFIX)
        || lower.starts_with("_internal:")
        || RESERVED_USER_KEY_REFS.contains(&lower.as_str())
}

pub fn validate_user_key_ref(key_ref: &str) -> AppResult<()> {
    validate_key_ref(key_ref)?;
    if is_reserved_internal_key(key_ref) {
        return Err(AppError::permission_denied(
            "Reserved internal secret reference cannot be accessed via user/IPC APIs",
        ));
    }
    Ok(())
}

pub fn validate_key_ref(key_ref: &str) -> AppResult<()> {
    if key_ref.is_empty() || key_ref.len() > 160 {
        return Err(AppError::validation("Invalid secret key reference length"));
    }
    if !key_ref
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
    {
        return Err(AppError::validation(
            "Secret key reference contains invalid characters",
        ));
    }
    Ok(())
}
