use crate::state::AppState;
use base64::Engine as _;
use chrono::Utc;
use juno_core::computer::{
    AiCursorEvent, CaptureResult, ComputerActionInput, ComputerActionRecord,
    ComputerPermissionsStatus, ComputerSessionRecord, ComputerSettings, DisplayInfo, WindowInfo,
};
use juno_core::error::AppError;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State};

fn update_ai_cursor(app: &AppHandle, ev: &AiCursorEvent) {
    if let Some(win) = app.get_webview_window("ai-cursor") {
        let _ = win.set_ignore_cursor_events(true);
        if ev.visible {
            let _ = win.set_position(PhysicalPosition::new(ev.x as i32, ev.y as i32));
            let _ = win.show();
        } else {
            let _ = win.hide();
        }
    }
    let _ = app.emit("juno://ai-cursor", ev);
}

#[tauri::command]
pub async fn get_computer_settings(
    state: State<'_, AppState>,
) -> Result<ComputerSettings, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.computer.load_settings())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_computer_settings(
    state: State<'_, AppState>,
    settings: ComputerSettings,
) -> Result<ComputerSettings, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.computer.save_settings(&settings))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn get_computer_permissions(
    state: State<'_, AppState>,
) -> Result<ComputerPermissionsStatus, AppError> {
    Ok(state.computer_hw.permissions_status())
}

#[tauri::command]
pub async fn request_screen_recording_permission(
    state: State<'_, AppState>,
) -> Result<bool, AppError> {
    state.computer_hw.request_screen_recording()
}

#[tauri::command]
pub async fn request_accessibility_permission(
    state: State<'_, AppState>,
) -> Result<bool, AppError> {
    state.computer_hw.request_accessibility()
}

#[tauri::command]
pub async fn list_computer_displays(
    state: State<'_, AppState>,
) -> Result<Vec<DisplayInfo>, AppError> {
    let hw = state.computer_hw.clone();
    tokio::task::spawn_blocking(move || hw.list_displays())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_computer_windows(
    state: State<'_, AppState>,
) -> Result<Vec<WindowInfo>, AppError> {
    let hw = state.computer_hw.clone();
    tokio::task::spawn_blocking(move || hw.list_windows())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn capture_computer_screen(
    state: State<'_, AppState>,
    display_id: Option<String>,
) -> Result<CaptureResult, AppError> {
    let core = state.core.clone();
    let hw = state.computer_hw.clone();
    tokio::task::spawn_blocking(move || {
        let dir = core.computer.captures_dir();
        std::fs::create_dir_all(&dir)?;
        let tmp_name = format!("cap_{}.png", uuid::Uuid::now_v7());
        let tmp_path = dir.join(&tmp_name);
        let (w, h) = hw.capture_display_png(display_id.as_deref(), &tmp_path)?;
        let bytes = std::fs::read(&tmp_path)?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Ok(CaptureResult {
            display_id: display_id.unwrap_or_else(|| "main".to_owned()),
            rel_path: tmp_name,
            width: w,
            height: h,
            data_url: format!("data:image/png;base64,{b64}"),
            captured_at: Utc::now().to_rfc3339(),
        })
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn start_computer_session(
    state: State<'_, AppState>,
    objective: String,
    display_id: Option<String>,
    project_id: Option<String>,
    agent_id: Option<String>,
) -> Result<ComputerSessionRecord, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.computer
            .start_session(&objective, display_id, project_id, agent_id)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_computer_session_status(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    status: String,
) -> Result<ComputerSessionRecord, AppError> {
    if matches!(
        status.as_str(),
        "paused" | "taken_over" | "stopped" | "completed" | "failed"
    ) {
        update_ai_cursor(
            &app,
            &AiCursorEvent {
                visible: false,
                x: 0.0,
                y: 0.0,
                action: status.clone(),
                label: String::new(),
                clicking: false,
            },
        );
    }
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || {
        core.computer
            .update_session_status(&session_id, &status, None)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn panic_stop_computer_control(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, AppError> {
    update_ai_cursor(
        &app,
        &AiCursorEvent {
            visible: false,
            x: 0.0,
            y: 0.0,
            action: "taken_over".to_owned(),
            label: "User takeover".to_owned(),
            clicking: false,
        },
    );
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.computer.panic_stop_all())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_computer_sessions(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<ComputerSessionRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(20);
    tokio::task::spawn_blocking(move || core.computer.list_sessions(lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_computer_actions(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<ComputerActionRecord>, AppError> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.computer.list_actions(&session_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn execute_computer_action(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ComputerActionInput,
) -> Result<ComputerActionRecord, AppError> {
    let core = state.core.clone();
    let hw = state.computer_hw.clone();
    let app_clone = app.clone();

    tokio::task::spawn_blocking(move || {
        if !core.computer.is_session_runnable(&input.session_id)? {
            return Err(AppError::validation(
                "Computer Control session is paused, stopped, or taken over by the user.",
            ));
        }

        let t0 = Instant::now();
        if let Some(approval_id) = core.computer.require_approval_if_needed(&input)? {
            return core.computer.record_action(
                &input,
                "waiting_approval",
                "skipped",
                None,
                Some(approval_id),
                Some("Awaiting approval in Settings → Security before executing input.".to_owned()),
                t0.elapsed().as_millis() as i64,
            );
        }

        let settings = core.computer.load_settings()?;
        if settings.ai_cursor_enabled
            && let (Some(x), Some(y)) = (input.x, input.y)
        {
            update_ai_cursor(
                &app_clone,
                &AiCursorEvent {
                    visible: true,
                    x,
                    y,
                    action: input.action_type.clone(),
                    label: input
                        .target_label
                        .clone()
                        .unwrap_or_else(|| input.action_type.clone()),
                    clicking: matches!(
                        input.action_type.as_str(),
                        "click" | "double_click" | "right_click"
                    ),
                },
            );
        }

        let exec_res: Result<(), AppError> = match input.action_type.as_str() {
            "move_mouse" => hw.move_mouse(input.x.unwrap_or(0.0), input.y.unwrap_or(0.0)),
            "click" => hw.click(input.x.unwrap_or(0.0), input.y.unwrap_or(0.0), "left", 1),
            "double_click" => hw.click(input.x.unwrap_or(0.0), input.y.unwrap_or(0.0), "left", 2),
            "right_click" => hw.click(input.x.unwrap_or(0.0), input.y.unwrap_or(0.0), "right", 1),
            "scroll" => hw.scroll(input.y.unwrap_or(-3.0) as i32),
            "type_text" => hw.type_text(input.text.as_deref().unwrap_or("")),
            "press_hotkey" => hw.press_hotkey(input.hotkey.as_deref().unwrap_or("")),
            "launch_app" => hw.launch_or_focus_app(input.target_app.as_deref().unwrap_or("")),
            "clipboard_read" => hw.read_clipboard().map(|_| ()),
            "clipboard_write" => hw.write_clipboard(input.text.as_deref().unwrap_or("")),
            "screenshot" => Ok(()),
            other => Err(AppError::validation(format!(
                "Unsupported computer action '{other}'"
            ))),
        };

        let mut screenshot_rel = None;
        let mut verification = "unverified";
        if exec_res.is_ok() && settings.verify_actions_with_screenshot {
            let dir = core.computer.captures_dir();
            let _ = std::fs::create_dir_all(&dir);
            let name = format!("verify_{}.png", uuid::Uuid::now_v7());
            if hw.capture_display_png(None, &dir.join(&name)).is_ok() {
                screenshot_rel = Some(name);
                verification = "verified";
            }
        }

        let dur = t0.elapsed().as_millis() as i64;
        match exec_res {
            Ok(()) => core.computer.record_action(
                &input,
                "completed",
                verification,
                screenshot_rel,
                None,
                None,
                dur,
            ),
            Err(err) => core.computer.record_action(
                &input,
                "failed",
                "failed",
                screenshot_rel,
                None,
                Some(err.message),
                dur,
            ),
        }
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
