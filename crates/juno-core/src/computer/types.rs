use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerSettings {
    pub ai_cursor_enabled: bool,
    pub show_action_labels: bool,
    pub capture_retention_hours: u32,
    pub verify_actions_with_screenshot: bool,
    pub max_action_retries: u32,
    pub panic_hotkey: String,
    pub require_approval_for_input: bool,
}

impl Default for ComputerSettings {
    fn default() -> Self {
        Self {
            ai_cursor_enabled: true,
            show_action_labels: true,
            capture_retention_hours: 24,
            verify_actions_with_screenshot: true,
            max_action_retries: 2,
            panic_hotkey: "CommandOrControl+Shift+Escape".to_owned(),
            require_approval_for_input: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub is_main: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub app_name: String,
    pub window_title: String,
    pub is_frontmost: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerPermissionsStatus {
    pub screen_recording_granted: bool,
    pub accessibility_granted: bool,
    pub platform_supported: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureResult {
    pub display_id: String,
    pub rel_path: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
    pub captured_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerSessionRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub agent_id: Option<String>,
    pub status: String,
    pub active_display_id: Option<String>,
    pub active_app: Option<String>,
    pub objective: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerActionInput {
    pub session_id: String,
    pub action_type: String,
    pub target_app: Option<String>,
    pub target_label: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub x2: Option<f64>,
    pub y2: Option<f64>,
    pub text: Option<String>,
    pub hotkey: Option<String>,
    pub sensitive: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerActionRecord {
    pub id: String,
    pub session_id: String,
    pub seq: i64,
    pub action_type: String,
    pub target_app: Option<String>,
    pub target_label: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub x2: Option<f64>,
    pub y2: Option<f64>,
    pub payload_redacted_json: Value,
    pub screenshot_rel_path: Option<String>,
    pub verification_status: String,
    pub approval_id: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub duration_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiCursorEvent {
    pub visible: bool,
    pub x: f64,
    pub y: f64,
    pub action: String,
    pub label: String,
    pub clicking: bool,
}
