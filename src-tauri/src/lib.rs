mod commands;
mod events;
mod logging;
mod platform;
mod state;
mod tray;

use juno_core::{CoreConfig, JunoCore};
use state::AppState;
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_os::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data directory: {e}"))?;

            let platform = platform::create_platform_bundle();
            let core = Arc::new(
                JunoCore::boot(CoreConfig::new(&app_data_dir), platform.secrets).map_err(|e| {
                    format!("Juno failed to initialize database and core services: {e}")
                })?,
            );

            let log_guard =
                logging::init_logging(&core.files.subdir("logs"), core.redactor.clone());
            tracing::info!(
                version = env!("CARGO_PKG_VERSION"),
                app_data = %core.files.root().display(),
                keychain = %core.secrets.backend_name(),
                interrupted_jobs = core.recovery.interrupted_jobs,
                expired_approvals = core.recovery.expired_approvals,
                "Juno Phase 1 foundation booted"
            );

            events::spawn_event_bridge(app.handle().clone(), core.events.clone(), core.clone());

            if let Err(err) = tray::setup_tray(app.handle(), core.clone()) {
                tracing::warn!(error = %err, "Tray icon could not be initialized on this host");
            }

            app.manage(AppState {
                core,
                platform: platform.bridge,
                _log_guard: log_guard,
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                let hide_to_tray = window
                    .app_handle()
                    .try_state::<AppState>()
                    .and_then(|s| s.core.settings.load().ok())
                    .map(|s| s.general.hide_to_tray_on_close)
                    .unwrap_or(false);

                // Only hide-to-tray if tray exists and preference is enabled (otherwise quit cleanly).
                if hide_to_tray && window.app_handle().tray_by_id("juno-tray").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::shell::get_shell_overview,
            commands::shell::get_platform_capabilities,
            commands::shell::get_recovery_report,
            commands::shell::search_global,
            commands::shell::get_analytics_summary,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::reset_settings,
            commands::settings::export_settings_json,
            commands::security::list_permission_domains,
            commands::security::list_permission_rules,
            commands::security::set_domain_policy,
            commands::security::revoke_permission_rule,
            commands::security::list_approvals,
            commands::security::decide_approval,
            commands::security::list_audit_logs,
            commands::security::verify_audit_chain,
            commands::security::get_secret_info,
            commands::notifications::list_notifications,
            commands::notifications::unread_notifications_count,
            commands::notifications::mark_notification_read,
            commands::notifications::mark_all_notifications_read,
            commands::notifications::dismiss_notification,
            commands::jobs::list_jobs,
            commands::jobs::cancel_job,
            commands::storage::get_storage_stats,
            commands::storage::create_backup,
            commands::storage::list_backups,
            commands::storage::vacuum_db,
            commands::storage::export_diagnostics_json,
        ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building Juno desktop application");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit)
            && let Some(state) = app_handle.try_state::<AppState>()
        {
            state.core.shutdown();
        }
    });
}
