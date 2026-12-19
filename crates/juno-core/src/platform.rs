use serde::{Deserialize, Serialize};

/// macOS TCC or OS permission state reported honestly (never guessed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TccStatus {
    Granted,
    Denied,
    NotDetermined,
    Unsupported,
    RequiresNativeCheck,
}

/// Honest descriptor for a single platform-dependent capability.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityDescriptor {
    pub key: String,
    pub label: String,
    pub supported_on_os: bool,
    pub implemented_in_phase: u8,
    pub implemented_now: bool,
    pub status: TccStatus,
    pub note: String,
}

/// Full runtime platform capability snapshot surfaced in Settings -> Advanced & Diagnostics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    pub os: String,
    pub arch: String,
    pub os_version: String,
    pub is_macos: bool,
    pub keychain_available: bool,
    pub keychain_backend: String,
    pub capabilities: Vec<CapabilityDescriptor>,
}

/// Native platform abstraction implemented by `src-tauri/src/platform/{macos,stub}.rs`.
pub trait PlatformBridge: Send + Sync {
    fn capabilities(&self) -> PlatformCapabilities;
    fn check_keychain_available(&self) -> bool;
}
