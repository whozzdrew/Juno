use super::computer::ComputerHardware;
use juno_core::computer::{ComputerPermissionsStatus, DisplayInfo, WindowInfo};
use juno_core::error::{AppError, AppResult};
use std::ffi::c_void;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGMainDisplayID() -> u32;
    fn CGGetActiveDisplayList(max_displays: u32, active: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> CGRect;
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        position: CGPoint,
        mouse_button: u32,
    ) -> *mut c_void;
    fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
    fn CGEventCreateScrollWheelEvent(
        source: *const c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
    ) -> *mut c_void;
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CFRelease(cf: *const c_void);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_MOUSE_EVENT_CLICK_STATE: u32 = 1;

pub struct MacosComputerHardware;

impl MacosComputerHardware {
    pub fn new() -> Self {
        Self
    }

    fn require_accessibility(&self) -> AppResult<()> {
        let trusted = unsafe { AXIsProcessTrusted() };
        if !trusted {
            return Err(AppError::permission_denied(
                "macOS Accessibility permission is required for mouse/keyboard input. Enable Juno in System Settings → Privacy & Security → Accessibility.",
            ));
        }
        Ok(())
    }
}

impl ComputerHardware for MacosComputerHardware {
    fn permissions_status(&self) -> ComputerPermissionsStatus {
        let screen = unsafe { CGPreflightScreenCaptureAccess() };
        let ax = unsafe { AXIsProcessTrusted() };
        let detail = if screen && ax {
            "Screen Recording and Accessibility permissions are granted.".to_owned()
        } else {
            "Grant missing macOS permissions in System Settings → Privacy & Security (rebuilding an ad-hoc app resets TCC grants).".to_owned()
        };
        ComputerPermissionsStatus {
            screen_recording_granted: screen,
            accessibility_granted: ax,
            platform_supported: true,
            detail,
        }
    }

    fn request_screen_recording(&self) -> AppResult<bool> {
        Ok(unsafe { CGRequestScreenCaptureAccess() })
    }

    fn request_accessibility(&self) -> AppResult<bool> {
        // Open macOS Privacy → Accessibility pane honestly so the user can grant trust.
        let _ = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .status();
        Ok(unsafe { AXIsProcessTrusted() })
    }

    fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
        let main_id = unsafe { CGMainDisplayID() };
        let mut ids = [0u32; 16];
        let mut count = 0u32;
        let err = unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
        if err != 0 {
            return Err(AppError::internal(format!(
                "CGGetActiveDisplayList failed with status {err}"
            )));
        }
        let mut out = Vec::new();
        for (idx, &id) in ids[..(count as usize).min(16)].iter().enumerate() {
            let bounds = unsafe { CGDisplayBounds(id) };
            out.push(DisplayInfo {
                id: id.to_string(),
                name: if id == main_id {
                    format!("Display {} (Main)", idx + 1)
                } else {
                    format!("Display {}", idx + 1)
                },
                x: bounds.origin.x,
                y: bounds.origin.y,
                width: bounds.size.width,
                height: bounds.size.height,
                is_main: id == main_id,
            });
        }
        Ok(out)
    }

    fn list_windows(&self) -> AppResult<Vec<WindowInfo>> {
        let script = r#"tell application "System Events"
            set frontName to name of first application process whose frontmost is true
            set appNames to name of every application process whose background only is false
            return frontName & "\n" & (appNames as text)
        end tell"#;
        let output = Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|e| AppError::internal(format!("Failed to query macOS apps: {e}")))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(AppError::permission_denied(format!(
                "Unable to enumerate macOS windows (grant Automation/Accessibility): {stderr}"
            )));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut lines = stdout.lines();
        let front = lines.next().unwrap_or("").trim().to_owned();
        let rest = lines.next().unwrap_or("");
        let mut out = Vec::new();
        for app in rest.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            out.push(WindowInfo {
                app_name: app.to_owned(),
                window_title: app.to_owned(),
                is_frontmost: app == front,
            });
        }
        Ok(out)
    }

    fn capture_display_png(
        &self,
        display_id: Option<&str>,
        dest_path: &Path,
    ) -> AppResult<(u32, u32)> {
        if !unsafe { CGPreflightScreenCaptureAccess() } {
            return Err(AppError::permission_denied(
                "macOS Screen Recording permission is not granted. Enable Juno in System Settings → Privacy & Security → Screen Recording.",
            ));
        }
        let mut cmd = Command::new("screencapture");
        cmd.arg("-x").arg("-t").arg("png");
        if let Some(d) = display_id
            && let Ok(displays) = self.list_displays()
            && let Some(pos) = displays.iter().position(|x| x.id == d)
        {
            cmd.arg("-D").arg((pos + 1).to_string());
        }
        cmd.arg(dest_path);
        let status = cmd
            .status()
            .map_err(|e| AppError::internal(format!("screencapture failed: {e}")))?;
        if !status.success() || !dest_path.exists() {
            return Err(AppError::internal(
                "Screen capture failed. Verify macOS Screen Recording permission is granted.",
            ));
        }
        // Parse PNG IHDR width/height from bytes 16..24.
        let bytes = std::fs::read(dest_path)?;
        let (w, h) = if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
            (
                u32::from_be_bytes(bytes[16..20].try_into().unwrap_or([0; 4])),
                u32::from_be_bytes(bytes[20..24].try_into().unwrap_or([0; 4])),
            )
        } else {
            (0, 0)
        };
        Ok((w, h))
    }

    fn move_mouse(&self, x: f64, y: f64) -> AppResult<()> {
        self.require_accessibility()?;
        unsafe {
            let ev = CGEventCreateMouseEvent(
                std::ptr::null(),
                K_CG_EVENT_MOUSE_MOVED,
                CGPoint { x, y },
                0,
            );
            if !ev.is_null() {
                CGEventPost(K_CG_HID_EVENT_TAP, ev);
                CFRelease(ev);
            }
        }
        Ok(())
    }

    fn click(&self, x: f64, y: f64, button: &str, count: u32) -> AppResult<()> {
        self.require_accessibility()?;
        let (down_ty, up_ty, btn_id) = if button == "right" {
            (K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_EVENT_RIGHT_MOUSE_UP, 1u32)
        } else {
            (K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_EVENT_LEFT_MOUSE_UP, 0u32)
        };
        let clicks = count.clamp(1, 3);
        unsafe {
            for c in 1..=clicks {
                let down =
                    CGEventCreateMouseEvent(std::ptr::null(), down_ty, CGPoint { x, y }, btn_id);
                let up = CGEventCreateMouseEvent(std::ptr::null(), up_ty, CGPoint { x, y }, btn_id);
                if !down.is_null() {
                    CGEventSetIntegerValueField(down, K_CG_MOUSE_EVENT_CLICK_STATE, c as i64);
                    CGEventPost(K_CG_HID_EVENT_TAP, down);
                    CFRelease(down);
                }
                if !up.is_null() {
                    CGEventSetIntegerValueField(up, K_CG_MOUSE_EVENT_CLICK_STATE, c as i64);
                    CGEventPost(K_CG_HID_EVENT_TAP, up);
                    CFRelease(up);
                }
            }
        }
        Ok(())
    }

    fn scroll(&self, delta_y: i32) -> AppResult<()> {
        self.require_accessibility()?;
        unsafe {
            let ev = CGEventCreateScrollWheelEvent(std::ptr::null(), 1, 1, delta_y);
            if !ev.is_null() {
                CGEventPost(K_CG_HID_EVENT_TAP, ev);
                CFRelease(ev);
            }
        }
        Ok(())
    }

    fn type_text(&self, text: &str) -> AppResult<()> {
        self.require_accessibility()?;
        let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("tell application \"System Events\" to keystroke \"{escaped}\"");
        let out = Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|e| AppError::internal(format!("Failed to synthesize typing: {e}")))?;
        if !out.status.success() {
            return Err(AppError::permission_denied(format!(
                "Typing failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(())
    }

    fn press_hotkey(&self, chord: &str) -> AppResult<()> {
        self.require_accessibility()?;
        let parts: Vec<&str> = chord
            .split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let Some(&key) = parts.last() else {
            return Err(AppError::validation("Hotkey chord cannot be empty"));
        };
        let mut mods = Vec::new();
        for &m in &parts[..parts.len() - 1] {
            match m.to_ascii_lowercase().as_str() {
                "cmd" | "command" | "meta" | "commandorcontrol" => mods.push("command down"),
                "shift" => mods.push("shift down"),
                "alt" | "option" => mods.push("option down"),
                "ctrl" | "control" => mods.push("control down"),
                _ => {}
            }
        }
        let mod_clause = if mods.is_empty() {
            String::new()
        } else {
            format!(" using {{{}}}", mods.join(", "))
        };
        let escaped = key.replace('\\', "\\\\").replace('"', "\\\"");
        let script =
            format!("tell application \"System Events\" to keystroke \"{escaped}\"{mod_clause}");
        let out = Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|e| AppError::internal(format!("Failed to send hotkey: {e}")))?;
        if !out.status.success() {
            return Err(AppError::permission_denied(format!(
                "Hotkey failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(())
    }

    fn launch_or_focus_app(&self, app_name: &str) -> AppResult<()> {
        let trimmed = app_name.trim();
        if trimmed.is_empty() {
            return Err(AppError::validation("Application name cannot be empty"));
        }
        let status = Command::new("open")
            .arg("-a")
            .arg(trimmed)
            .status()
            .map_err(|e| AppError::internal(format!("Failed to launch '{trimmed}': {e}")))?;
        if !status.success() {
            return Err(AppError::not_found(format!(
                "macOS application '{trimmed}' could not be launched or focused."
            )));
        }
        Ok(())
    }

    fn read_clipboard(&self) -> AppResult<String> {
        let out = Command::new("pbpaste")
            .output()
            .map_err(|e| AppError::internal(format!("pbpaste failed: {e}")))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn write_clipboard(&self, text: &str) -> AppResult<()> {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| AppError::internal(format!("pbcopy failed: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes())?;
        }
        let _ = child.wait();
        Ok(())
    }
}
