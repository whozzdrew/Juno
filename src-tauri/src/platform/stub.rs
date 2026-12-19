use juno_core::platform::{CapabilityDescriptor, PlatformBridge, PlatformCapabilities, TccStatus};

/// Honest non-macOS platform adapter used during Linux development and CI checks.
/// Reports exact OS details and marks macOS-native features honestly as unsupported.
pub struct StubPlatformBridge;

impl StubPlatformBridge {
    pub fn new() -> Self {
        Self
    }
}

impl Default for StubPlatformBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformBridge for StubPlatformBridge {
    fn capabilities(&self) -> PlatformCapabilities {
        let os = std::env::consts::OS.to_owned();
        let os_version = detect_linux_version().unwrap_or_else(|| os.clone());

        PlatformCapabilities {
            os,
            arch: std::env::consts::ARCH.to_owned(),
            os_version,
            is_macos: false,
            keychain_available: false,
            keychain_backend: "unavailable".to_owned(),
            capabilities: vec![
                CapabilityDescriptor {
                    key: "keychain".to_owned(),
                    label: "macOS Keychain".to_owned(),
                    supported_on_os: false,
                    implemented_in_phase: 1,
                    implemented_now: true,
                    status: TccStatus::Unsupported,
                    note: "Juno targets macOS only. Keychain storage is unavailable on this host; secrets are never written to plaintext files.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "menu_bar_tray".to_owned(),
                    label: "Menu Bar Icon".to_owned(),
                    supported_on_os: false,
                    implemented_in_phase: 1,
                    implemented_now: true,
                    status: TccStatus::Unsupported,
                    note: "macOS template tray icon runs natively on macOS; Linux uses AppIndicator if present.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "fn_ptt".to_owned(),
                    label: "Fn Push-to-Talk & Input Monitoring".to_owned(),
                    supported_on_os: false,
                    implemented_in_phase: 3,
                    implemented_now: false,
                    status: TccStatus::Unsupported,
                    note: "Native CGEventTap Fn listener is macOS-only and lands in Phase 3.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "microphone".to_owned(),
                    label: "Microphone Capture".to_owned(),
                    supported_on_os: false,
                    implemented_in_phase: 3,
                    implemented_now: false,
                    status: TccStatus::Unsupported,
                    note: "CoreAudio mic capture is macOS-only and lands in Phase 3.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "accessibility".to_owned(),
                    label: "Accessibility (AXUIElement)".to_owned(),
                    supported_on_os: false,
                    implemented_in_phase: 6,
                    implemented_now: false,
                    status: TccStatus::Unsupported,
                    note: "AXUIElement inspection is macOS-only and lands in Phase 6.".to_owned(),
                },
                CapabilityDescriptor {
                    key: "screen_capture".to_owned(),
                    label: "Screen Recording (ScreenCaptureKit)".to_owned(),
                    supported_on_os: false,
                    implemented_in_phase: 6,
                    implemented_now: false,
                    status: TccStatus::Unsupported,
                    note: "ScreenCaptureKit capture is macOS-only and lands in Phase 6.".to_owned(),
                },
            ],
        }
    }

    fn check_keychain_available(&self) -> bool {
        false
    }
}

fn detect_linux_version() -> Option<String> {
    let contents = std::fs::read_to_string("/etc/os-release").ok()?;
    for line in contents.lines() {
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            return Some(rest.trim_matches('"').to_owned());
        }
    }
    None
}
