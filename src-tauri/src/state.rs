use crate::logging::LogController;
use juno_core::JunoCore;
use juno_core::credentials::SecretStore;
use juno_core::platform::PlatformBridge;
use std::sync::Arc;

/// Managed Tauri application state shared across thin command wrappers and menu bar tray.
pub struct AppState {
    pub core: Arc<JunoCore>,
    /// Separate Keychain/SecretStore namespace strictly for internal crypto material (e.g., DEK).
    #[allow(dead_code)]
    pub crypto_secrets: Arc<dyn SecretStore>,
    pub platform: Arc<dyn PlatformBridge>,
    pub logging: LogController,
}
