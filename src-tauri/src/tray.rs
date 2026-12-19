use juno_core::JunoCore;
use std::sync::Arc;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const TRAY_ID: &str = "juno-tray";
const STATUS_ITEM_ID: &str = "tray_status";
const SHOW_ITEM_ID: &str = "tray_show_hide";
const QUIT_ITEM_ID: &str = "tray_quit";

const TRAY_TEMPLATE_PNG: &[u8] = include_bytes!("../icons/tray-template.png");

pub fn setup_tray(app: &AppHandle, core: Arc<JunoCore>) -> tauri::Result<()> {
    let status_text = format_status_text(&core);
    let status_item = MenuItem::with_id(app, STATUS_ITEM_ID, status_text, false, None::<&str>)?;
    let show_item = MenuItem::with_id(app, SHOW_ITEM_ID, "Show / Hide Juno", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, QUIT_ITEM_ID, "Quit Juno", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&status_item, &separator, &show_item, &quit_item])?;

    let icon = Image::from_bytes(TRAY_TEMPLATE_PNG)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID);
    builder = if cfg!(target_os = "macos") {
        builder.icon_templated(icon)
    } else {
        builder.icon(icon)
    };
    builder = builder
        .tooltip("Juno")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHOW_ITEM_ID => toggle_main_window(app),
            QUIT_ITEM_ID => {
                if let Some(state) = app.try_state::<crate::state::AppState>()
                    && let Err(err) = state.core.shutdown()
                {
                    tracing::warn!(error = %err, "WAL flush failed during tray quit");
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if cfg!(not(target_os = "macos")) {
        builder = builder.title("");
    }

    let _ = builder.build(app)?;
    app.manage(TrayStatusHandle { item: status_item });
    Ok(())
}

pub struct TrayStatusHandle {
    item: MenuItem<tauri::Wry>,
}

pub fn refresh_status(app: &AppHandle, core: &JunoCore) {
    if let Some(handle) = app.try_state::<TrayStatusHandle>()
        && let Err(err) = handle.item.set_text(format_status_text(core))
    {
        tracing::warn!(error = %err, "Failed to update tray status menu text");
    }
}

fn format_status_text(core: &JunoCore) -> String {
    let pending = match core.approvals.pending_count() {
        Ok(n) => n.to_string(),
        Err(err) => {
            tracing::warn!(error = %err, "Failed to read pending approvals count for tray");
            "?".to_owned()
        }
    };
    let jobs = match core.jobs.active_count() {
        Ok(n) => n.to_string(),
        Err(err) => {
            tracing::warn!(error = %err, "Failed to read active jobs count for tray");
            "?".to_owned()
        }
    };
    format!("Status: {jobs} active jobs · {pending} pending approvals")
}

fn toggle_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let visible = match window.is_visible() {
        Ok(v) => v,
        Err(err) => {
            tracing::warn!(error = %err, "Failed to query main window visibility");
            return;
        }
    };
    if visible {
        if let Err(err) = window.hide() {
            tracing::warn!(error = %err, "Failed to hide main window");
        }
    } else {
        if let Err(err) = window.show() {
            tracing::warn!(error = %err, "Failed to show main window");
        }
        if let Err(err) = window.unminimize() {
            tracing::warn!(error = %err, "Failed to unminimize main window");
        }
        if let Err(err) = window.set_focus() {
            tracing::warn!(error = %err, "Failed to focus main window");
        }
    }
}
