use juno_core::credentials::{SecretStore, validate_key_ref};
use juno_core::error::{AppError, AppResult};
use juno_core::platform::{CapabilityDescriptor, PlatformBridge, PlatformCapabilities, TccStatus};
use secrecy::{ExposeSecret, SecretString};
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};
use std::process::Command;

const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_DUPLICATE_ITEM: i32 = -25299;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
}

/// Real macOS Keychain backend using `security-framework` (works cleanly with ad-hoc or Developer ID signing).
pub struct MacosKeychainStore {
    service: String,
}

impl MacosKeychainStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

impl SecretStore for MacosKeychainStore {
    fn backend_name(&self) -> &'static str {
        "macos_keychain"
    }

    fn is_available(&self) -> bool {
        true
    }

    fn set(&self, key_ref: &str, value: &SecretString) -> AppResult<()> {
        validate_key_ref(key_ref)?;
        let secret_bytes = value.expose_secret().as_bytes();
        match set_generic_password(&self.service, key_ref, secret_bytes) {
            Ok(()) => Ok(()),
            Err(err) if err.code() == ERR_SEC_DUPLICATE_ITEM => {
                let _ = delete_generic_password(&self.service, key_ref);
                set_generic_password(&self.service, key_ref, secret_bytes)
                    .map_err(|e| AppError::storage(format!("macOS Keychain write failed: {e}")))
            }
            Err(err) => Err(AppError::storage(format!(
                "macOS Keychain write failed (code {}): {err}",
                err.code()
            ))),
        }
    }

    fn delete(&self, key_ref: &str) -> AppResult<()> {
        validate_key_ref(key_ref)?;
        match delete_generic_password(&self.service, key_ref) {
            Ok(()) => Ok(()),
            Err(err) if err.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
            Err(err) => Err(AppError::storage(format!(
                "macOS Keychain delete failed (code {}): {err}",
                err.code()
            ))),
        }
    }

    fn get_internal(&self, key_ref: &str) -> AppResult<Option<SecretString>> {
        validate_key_ref(key_ref)?;
        match get_generic_password(&self.service, key_ref) {
            Ok(bytes) => {
                let text = String::from_utf8(bytes)
                    .map_err(|_| AppError::internal("Keychain item is not valid UTF-8"))?;
                Ok(Some(SecretString::from(text)))
            }
            Err(err) if err.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
            Err(err) => Err(AppError::permission_denied(format!(
                "macOS Keychain read denied or unavailable (code {}): {err}",
                err.code()
            ))),
        }
    }
}

/// Real macOS capability and silent TCC preflight inspector.
pub struct MacosPlatformBridge;

impl MacosPlatformBridge {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MacosPlatformBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformBridge for MacosPlatformBridge {
    fn capabilities(&self) -> PlatformCapabilities {
        // Silent preflight checks — never trigger unexpected OS permission prompts during diagnostics.
        let accessibility_trusted = unsafe { AXIsProcessTrusted() };
        let input_monitoring = unsafe { CGPreflightListenEventAccess() };
        let screen_capture = unsafe { CGPreflightScreenCaptureAccess() };

        PlatformCapabilities {
            os: "macos".to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            os_version: detect_macos_version(),
            is_macos: true,
            keychain_available: true,
            keychain_backend: "macos_keychain".to_owned(),
            capabilities: vec![
                CapabilityDescriptor {
                    key: "keychain".to_owned(),
                    label: "macOS Keychain".to_owned(),
                    supported_on_os: true,
                    implemented_in_phase: 1,
                    implemented_now: true,
                    status: TccStatus::Granted,
                    note: "Backed by Security.framework generic passwords under service 'app.juno.desktop'.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "menu_bar_tray".to_owned(),
                    label: "Menu Bar Icon".to_owned(),
                    supported_on_os: true,
                    implemented_in_phase: 1,
                    implemented_now: true,
                    status: TccStatus::Granted,
                    note: "Uses Juno monochrome template icon tinted automatically by macOS.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "fn_ptt".to_owned(),
                    label: "Fn Push-to-Talk & Input Monitoring".to_owned(),
                    supported_on_os: true,
                    implemented_in_phase: 3,
                    implemented_now: false,
                    status: if input_monitoring {
                        TccStatus::Granted
                    } else {
                        TccStatus::Denied
                    },
                    note: "Preflighted via CGPreflightListenEventAccess. Global CGEventTap Fn listener lands in Phase 3.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "microphone".to_owned(),
                    label: "Microphone Capture".to_owned(),
                    supported_on_os: true,
                    implemented_in_phase: 3,
                    implemented_now: false,
                    status: TccStatus::RequiresNativeCheck,
                    note: "Audio capture and AVAudioEngine/CoreAudio permission checks land in Phase 3.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "accessibility".to_owned(),
                    label: "Accessibility (AXUIElement)".to_owned(),
                    supported_on_os: true,
                    implemented_in_phase: 6,
                    implemented_now: false,
                    status: if accessibility_trusted {
                        TccStatus::Granted
                    } else {
                        TccStatus::Denied
                    },
                    note: "Preflighted via AXIsProcessTrusted. Native accessibility control lands in Phase 6.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "screen_capture".to_owned(),
                    label: "Screen Recording (ScreenCaptureKit)".to_owned(),
                    supported_on_os: true,
                    implemented_in_phase: 6,
                    implemented_now: false,
                    status: if screen_capture {
                        TccStatus::Granted
                    } else {
                        TccStatus::Denied
                    },
                    note: "Preflighted via CGPreflightScreenCaptureAccess. ScreenCaptureKit integration lands in Phase 6.".to_owned(),
                },
            ],
        }
    }

    fn check_keychain_available(&self) -> bool {
        true
    }
}

fn detect_macos_version() -> String {
    Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| format!("macOS {}", s.trim()))
        .unwrap_or_else(|| "macOS (version unavailable)".to_owned())
}
