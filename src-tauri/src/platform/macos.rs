use core_foundation::base::{CFType, TCFType};
use core_foundation::data::CFData;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;
use juno_core::credentials::{SecretStore, validate_key_ref};
use juno_core::error::{AppError, AppResult};
use juno_core::platform::{CapabilityDescriptor, PlatformBridge, PlatformCapabilities, TccStatus};
use secrecy::{ExposeSecret, SecretString};
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};
use security_framework_sys::item::{
    kSecAttrAccount, kSecAttrService, kSecClass, kSecClassGenericPassword, kSecValueData,
};
use std::process::Command;

const ERR_SEC_SUCCESS: i32 = 0;
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_DUPLICATE_ITEM: i32 = -25299;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecItemUpdate(query: CFDictionaryRef, attributes_to_update: CFDictionaryRef) -> i32;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGPreflightScreenCaptureAccess() -> bool;
}

/// Real macOS Keychain backend using `Security.framework` (works cleanly with ad-hoc or Developer ID signing).
pub struct MacosKeychainStore {
    service: String,
}

impl MacosKeychainStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    /// Atomically updates an existing generic password via `SecItemUpdate` so failed updates
    /// never delete or lose the previously stored secret.
    fn update_existing(&self, key_ref: &str, secret_bytes: &[u8]) -> i32 {
        unsafe {
            let class_key = CFString::wrap_under_get_rule(kSecClass);
            let service_key = CFString::wrap_under_get_rule(kSecAttrService);
            let account_key = CFString::wrap_under_get_rule(kSecAttrAccount);
            let value_key = CFString::wrap_under_get_rule(kSecValueData);

            let class_val: CFType =
                CFString::wrap_under_get_rule(kSecClassGenericPassword).as_CFType();
            let service_val: CFType = CFString::new(&self.service).as_CFType();
            let account_val: CFType = CFString::new(key_ref).as_CFType();
            let value_val: CFType = CFData::from_buffer(secret_bytes).as_CFType();

            let query = CFDictionary::from_CFType_pairs(&[
                (class_key, class_val),
                (service_key, service_val),
                (account_key, account_val),
            ]);
            let attrs = CFDictionary::from_CFType_pairs(&[(value_key, value_val)]);

            SecItemUpdate(query.as_concrete_TypeRef(), attrs.as_concrete_TypeRef())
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
                let status = self.update_existing(key_ref, secret_bytes);
                if status == ERR_SEC_SUCCESS {
                    Ok(())
                } else if status == ERR_SEC_ITEM_NOT_FOUND {
                    // Concurrent delete race: retry insert once.
                    set_generic_password(&self.service, key_ref, secret_bytes).map_err(|e| {
                        AppError::storage(format!(
                            "macOS Keychain write failed after concurrent delete (code {}): {e}",
                            e.code()
                        ))
                    })
                } else {
                    Err(AppError::storage(format!(
                        "macOS Keychain atomic update failed (code {status}); existing secret preserved"
                    )))
                }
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
                    note: "Backed by Security.framework generic passwords: 'app.juno.desktop' for user/provider keys and 'app.juno.desktop.crypto' for internal encryption keys (never exposed over IPC).".to_owned(),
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
                    note: "Preflighted via CGPreflightListenEventAccess (boolean API cannot distinguish Not Determined from Denied). Global CGEventTap Fn listener lands in Phase 3.".to_owned(),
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
                    note: "Preflighted via AXIsProcessTrusted (boolean API cannot distinguish Not Determined from Denied). Native accessibility control lands in Phase 6.".to_owned(),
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
                    note: "Preflighted via CGPreflightScreenCaptureAccess (boolean API cannot distinguish Not Determined from Denied). ScreenCaptureKit integration lands in Phase 6.".to_owned(),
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
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(|s| format!("macOS {s}"))
        .unwrap_or_else(|| "macOS (version unavailable)".to_owned())
}
