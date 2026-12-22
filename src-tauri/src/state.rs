use crate::logging::LogController;
use crate::platform::computer::ComputerHardware;
use crate::platform::voice::VoiceHardware;
use juno_core::JunoCore;
use juno_core::credentials::SecretStore;
use juno_core::platform::PlatformBridge;
use std::sync::{Arc, RwLock};
use tokio_util::sync::CancellationToken;

/// Managed Tauri application state shared across thin command wrappers and menu bar tray.
pub struct AppState {
    pub core: Arc<JunoCore>,
    /// Separate Keychain/SecretStore namespace strictly for internal crypto material (e.g., DEK).
    #[allow(dead_code)]
    pub crypto_secrets: Arc<dyn SecretStore>,
    pub platform: Arc<dyn PlatformBridge>,
    pub voice_hw: Arc<dyn VoiceHardware>,
    pub computer_hw: Arc<dyn ComputerHardware>,
    pub tts_cancel: Arc<RwLock<CancellationToken>>,
    pub mic_stop: Arc<RwLock<CancellationToken>>,
    pub logging: LogController,
}
