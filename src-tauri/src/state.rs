use juno_core::JunoCore;
use juno_core::platform::PlatformBridge;
use std::sync::Arc;
use tracing_appender::non_blocking::WorkerGuard;

/// Managed Tauri application state shared across thin command wrappers and menu bar tray.
pub struct AppState {
    pub core: Arc<JunoCore>,
    pub platform: Arc<dyn PlatformBridge>,
    pub _log_guard: Option<WorkerGuard>,
}
