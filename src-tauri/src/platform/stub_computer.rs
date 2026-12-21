use super::computer::ComputerHardware;
use juno_core::computer::{ComputerPermissionsStatus, DisplayInfo, WindowInfo};
use juno_core::error::{AppError, AppResult};
use std::path::Path;

pub struct StubComputerHardware;

impl StubComputerHardware {
    pub fn new() -> Self {
        Self
    }
}

fn unsupported() -> AppError {
    AppError::unsupported_platform(
        "Computer Control (ScreenCapture, Accessibility, CGEvent input, and AI Cursor) is macOS-only.",
    )
}

impl ComputerHardware for StubComputerHardware {
    fn permissions_status(&self) -> ComputerPermissionsStatus {
        ComputerPermissionsStatus {
            screen_recording_granted: false,
            accessibility_granted: false,
            platform_supported: false,
            detail: "Computer Control requires macOS 14.0+.".to_owned(),
        }
    }

    fn request_screen_recording(&self) -> AppResult<bool> {
        Err(unsupported())
    }

    fn request_accessibility(&self) -> AppResult<bool> {
        Err(unsupported())
    }

    fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
        Err(unsupported())
    }

    fn list_windows(&self) -> AppResult<Vec<WindowInfo>> {
        Err(unsupported())
    }

    fn capture_display_png(
        &self,
        _display_id: Option<&str>,
        _dest_path: &Path,
    ) -> AppResult<(u32, u32)> {
        Err(unsupported())
    }

    fn move_mouse(&self, _x: f64, _y: f64) -> AppResult<()> {
        Err(unsupported())
    }

    fn click(&self, _x: f64, _y: f64, _button: &str, _count: u32) -> AppResult<()> {
        Err(unsupported())
    }

    fn scroll(&self, _delta_y: i32) -> AppResult<()> {
        Err(unsupported())
    }

    fn type_text(&self, _text: &str) -> AppResult<()> {
        Err(unsupported())
    }

    fn press_hotkey(&self, _chord: &str) -> AppResult<()> {
        Err(unsupported())
    }

    fn launch_or_focus_app(&self, _app_name: &str) -> AppResult<()> {
        Err(unsupported())
    }

    fn read_clipboard(&self) -> AppResult<String> {
        Err(unsupported())
    }

    fn write_clipboard(&self, _text: &str) -> AppResult<()> {
        Err(unsupported())
    }
}
