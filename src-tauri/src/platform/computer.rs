use juno_core::computer::{ComputerPermissionsStatus, DisplayInfo, WindowInfo};
use juno_core::error::AppResult;
use std::path::Path;

/// Platform abstraction for macOS Computer Control (ScreenCapture, AX, CGEvent, Apps, Clipboard).
/// Non-macOS hosts implement honest `UnsupportedPlatform` errors.
pub trait ComputerHardware: Send + Sync {
    fn permissions_status(&self) -> ComputerPermissionsStatus;
    fn request_screen_recording(&self) -> AppResult<bool>;
    fn request_accessibility(&self) -> AppResult<bool>;
    fn list_displays(&self) -> AppResult<Vec<DisplayInfo>>;
    fn list_windows(&self) -> AppResult<Vec<WindowInfo>>;
    fn capture_display_png(
        &self,
        display_id: Option<&str>,
        dest_path: &Path,
    ) -> AppResult<(u32, u32)>;
    fn move_mouse(&self, x: f64, y: f64) -> AppResult<()>;
    fn click(&self, x: f64, y: f64, button: &str, count: u32) -> AppResult<()>;
    fn scroll(&self, delta_y: i32) -> AppResult<()>;
    fn type_text(&self, text: &str) -> AppResult<()>;
    fn press_hotkey(&self, chord: &str) -> AppResult<()>;
    fn launch_or_focus_app(&self, app_name: &str) -> AppResult<()>;
    fn read_clipboard(&self) -> AppResult<String>;
    fn write_clipboard(&self, text: &str) -> AppResult<()>;
}
