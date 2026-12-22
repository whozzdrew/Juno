mod commands;
mod events;
mod logging;
mod platform;
mod state;
mod tray;

use juno_core::security::SecretRedactor;
use juno_core::settings::LogLevel;
use juno_core::{CoreConfig, JunoCore};
use state::AppState;
use std::sync::{Arc, RwLock};
use tauri::{Manager, RunEvent, WindowEvent};
use tokio_util::sync::CancellationToken;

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
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data directory: {e}"))?;

            // Initialize redacted file logging BEFORE booting JunoCore so boot failures are logged.
            let redactor = Arc::new(SecretRedactor::new());
            let log_controller = logging::init_logging(
                &app_data_dir.join("logs"),
                redactor.clone(),
                LogLevel::Info,
            );

            let platform = platform::create_platform_bundle();
            let core = Arc::new(
                JunoCore::boot_with_redactor(
                    CoreConfig::new(&app_data_dir),
                    platform.secrets,
                    redactor,
                )
                .map_err(|e| {
                    tracing::error!(error = %e, "Juno failed to initialize database and core services");
                    format!("Juno failed to initialize database and core services: {e}")
                })?,
            );

            // Apply persisted log verbosity immediately after SQLite settings load (respecting RUST_LOG).
            let saved_log_level = core
                .settings
                .load()
                .map(|s| s.advanced.log_level)
                .unwrap_or(LogLevel::Info);
            if let Err(err) = log_controller.apply_level(saved_log_level) {
                tracing::warn!(error = %err, "Could not apply persisted log_level");
            }

            tracing::info!(
                version = env!("CARGO_PKG_VERSION"),
                app_data = %core.files.root().display(),
                keychain = %core.secrets.backend_name(),
                log_level = %log_controller.status().active_level,
                env_log_override = log_controller.status().env_override,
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
                crypto_secrets: platform.crypto_secrets,
                platform: platform.bridge,
                voice_hw: platform.voice_hw,
                computer_hw: platform.computer_hw,
                tts_cancel: Arc::new(RwLock::new(CancellationToken::new())),
                mic_stop: Arc::new(RwLock::new(CancellationToken::new())),
                logging: log_controller,
            });

            // Start native macOS Fn/Globe push-to-talk listener (CGEventTap).
            commands::voice::spawn_fn_ptt_bridge(app.handle().clone());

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
            commands::settings::get_log_status,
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
            commands::storage::export_all_user_data,
            commands::storage::wipe_all_user_data,
            commands::storage::save_export_file,
            commands::providers::list_providers,
            commands::providers::create_provider,
            commands::providers::update_provider,
            commands::providers::delete_provider,
            commands::providers::test_provider_connection,
            commands::providers::list_models,
            commands::providers::add_manual_model,
            commands::providers::set_default_model,
            commands::providers::delete_model,
            commands::providers::get_router_config,
            commands::providers::save_router_config,
            commands::providers::preview_route,
            commands::projects::list_projects,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::memory::list_memories,
            commands::memory::create_memory,
            commands::memory::update_memory,
            commands::memory::delete_memory,
            commands::memory::export_memories_json,
            commands::chat::list_slash_commands,
            commands::chat::list_chat_folders,
            commands::chat::create_chat_folder,
            commands::chat::delete_chat_folder,
            commands::chat::list_conversations,
            commands::chat::create_conversation,
            commands::chat::update_conversation,
            commands::chat::delete_conversation,
            commands::chat::list_messages,
            commands::chat::edit_message_content,
            commands::chat::branch_conversation,
            commands::chat::send_chat_message,
            commands::chat::compare_chat_models,
            commands::chat::regenerate_chat_reply,
            commands::chat::stop_chat_stream,
            commands::chat::add_chat_attachment,
            commands::chat::list_chat_attachments,
            commands::chat::list_saved_responses,
            commands::chat::save_chat_response,
            commands::chat::delete_saved_response,
            commands::chat::export_conversation_markdown,
            commands::chat::export_conversation_json,
            commands::voice::get_voice_settings,
            commands::voice::save_voice_settings,
            commands::voice::list_audio_devices,
            commands::voice::list_tts_voices,
            commands::voice::show_voice_pill,
            commands::voice::hide_voice_pill,
            commands::voice::request_macos_voice_permissions,
            commands::voice::list_voice_sessions,
            commands::voice::finish_voice_capture,
            commands::voice::cancel_voice_session,
            commands::voice::capture_and_transcribe_voice,
            commands::voice::speak_tts_text,
            commands::voice::preview_tts_voice,
            commands::voice::get_kokoro_model_status,
            commands::voice::download_kokoro_tts_model,
            commands::voice::delete_kokoro_tts_model,
            commands::agents::list_builtin_agent_tools,
            commands::agents::get_agent_defaults,
            commands::agents::save_agent_defaults,
            commands::agents::list_agents,
            commands::agents::create_agent,
            commands::agents::update_agent,
            commands::agents::clone_agent,
            commands::agents::delete_agent,
            commands::agents::list_agent_versions,
            commands::agents::rollback_agent_version,
            commands::agents::export_agent_bundle,
            commands::agents::import_agent_bundle,
            commands::agents::run_agent,
            commands::agents::cancel_agent_run,
            commands::agents::list_agent_runs,
            commands::orchestration::create_swarm,
            commands::orchestration::list_swarms,
            commands::orchestration::get_swarm_detail,
            commands::orchestration::run_swarm,
            commands::orchestration::pause_swarm,
            commands::orchestration::resume_swarm,
            commands::orchestration::cancel_swarm,
            commands::orchestration::post_swarm_message,
            commands::orchestration::list_chain_node_catalog,
            commands::orchestration::list_chains,
            commands::orchestration::save_chain,
            commands::orchestration::delete_chain,
            commands::orchestration::generate_chain_from_nl,
            commands::orchestration::run_chain,
            commands::orchestration::list_chain_runs,
            commands::computer::get_computer_settings,
            commands::computer::save_computer_settings,
            commands::computer::get_computer_permissions,
            commands::computer::request_screen_recording_permission,
            commands::computer::request_accessibility_permission,
            commands::computer::list_computer_displays,
            commands::computer::list_computer_windows,
            commands::computer::capture_computer_screen,
            commands::computer::start_computer_session,
            commands::computer::update_computer_session_status,
            commands::computer::panic_stop_computer_control,
            commands::computer::list_computer_sessions,
            commands::computer::list_computer_actions,
            commands::computer::execute_computer_action,
            commands::browser::list_browser_profiles,
            commands::browser::create_browser_profile,
            commands::browser::update_browser_profile_domains,
            commands::browser::list_browser_tabs,
            commands::browser::open_browser_tab,
            commands::browser::navigate_browser_tab,
            commands::browser::close_browser_tab,
            commands::browser::open_browser_webview_window,
            commands::browser::list_browser_bookmarks,
            commands::browser::add_browser_bookmark,
            commands::browser::delete_browser_bookmark,
            commands::browser::list_browser_history,
            commands::browser::list_browser_downloads,
            commands::browser::extract_browser_page_dom,
            commands::browser::download_browser_url,
            commands::browser::request_browser_form_submit_approval,
            commands::ecosystem::list_mcp_servers,
            commands::ecosystem::create_mcp_server,
            commands::ecosystem::delete_mcp_server,
            commands::ecosystem::discover_mcp_tools,
            commands::ecosystem::list_mcp_tools,
            commands::ecosystem::list_mcp_logs,
            commands::ecosystem::call_mcp_tool,
            commands::ecosystem::list_skills,
            commands::ecosystem::import_skill_from_local,
            commands::ecosystem::import_skill_from_git,
            commands::ecosystem::author_skill,
            commands::ecosystem::review_skill,
            commands::ecosystem::delete_skill,
            commands::ecosystem::list_integrations,
            commands::ecosystem::create_integration,
            commands::ecosystem::list_api_endpoints,
            commands::ecosystem::call_rest_endpoint,
            commands::ecosystem::get_devenv_capabilities,
            commands::ecosystem::run_dev_command,
            commands::ecosystem::get_git_status,
            commands::ecosystem::list_dev_traces,
            commands::productivity::list_tasks,
            commands::productivity::create_task,
            commands::productivity::update_task_status,
            commands::productivity::list_calendar_events,
            commands::productivity::create_calendar_event,
            commands::productivity::list_notes,
            commands::productivity::create_note,
            commands::productivity::list_contacts,
            commands::productivity::create_contact,
            commands::productivity::get_daily_briefing,
            commands::productivity::list_comm_accounts,
            commands::productivity::add_comm_account,
            commands::productivity::queue_outbound_message,
            commands::productivity::list_comm_messages,
            commands::productivity::list_research_sessions,
            commands::productivity::create_research_session,
            commands::productivity::ingest_research_url,
            commands::productivity::add_research_claim,
            commands::productivity::list_research_sources,
            commands::productivity::list_research_claims,
            commands::productivity::save_creative_artifact,
            commands::productivity::list_creative_artifacts,
            commands::productivity::list_workflows,
            commands::productivity::save_workflow,
            commands::productivity::run_workflow,
            commands::productivity::list_workflow_runs,
        ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building Juno desktop application");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit)
            && let Some(state) = app_handle.try_state::<AppState>()
            && let Err(err) = state.core.shutdown()
        {
            tracing::warn!(error = %err, "WAL flush failed during application exit");
        }
    });
}
