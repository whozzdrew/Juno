#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(not(target_os = "macos"))]
pub mod stub;

use juno_core::credentials::SecretStore;
use juno_core::platform::PlatformBridge;
use std::sync::Arc;

pub struct PlatformBundle {
    pub bridge: Arc<dyn PlatformBridge>,
    pub secrets: Arc<dyn SecretStore>,
    /// Dedicated namespace for internal cryptographic material (never exposed over IPC).
    pub crypto_secrets: Arc<dyn SecretStore>,
}

pub fn create_platform_bundle() -> PlatformBundle {
    #[cfg(target_os = "macos")]
    {
        PlatformBundle {
            bridge: Arc::new(macos::MacosPlatformBridge::new()),
            secrets: Arc::new(macos::MacosKeychainStore::new("app.juno.desktop")),
            crypto_secrets: Arc::new(macos::MacosKeychainStore::new("app.juno.desktop.crypto")),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let reason = "OS credential storage (macOS Keychain) is unavailable on this non-macOS host. Secrets are never written to plaintext files or SQLite.";
        PlatformBundle {
            bridge: Arc::new(stub::StubPlatformBridge::new()),
            secrets: Arc::new(juno_core::credentials::UnavailableSecretStore::new(reason)),
            crypto_secrets: Arc::new(juno_core::credentials::UnavailableSecretStore::new(reason)),
        }
    }
}
