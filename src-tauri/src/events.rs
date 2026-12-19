use crate::tray;
use juno_core::events::{DomainEvent, EventBus};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

/// Bridges decoupled `juno-core` domain events to Tauri's frontend event bus and tray status item.
pub fn spawn_event_bridge(app: AppHandle, bus: Arc<dyn EventBus>, core: Arc<juno_core::JunoCore>) {
    let mut rx = bus.subscribe();
    tauri::async_runtime::spawn(async move {
        while let Ok(event) = rx.recv().await {
            let needs_tray_refresh = matches!(
                event,
                DomainEvent::ApprovalUpdated { .. } | DomainEvent::JobUpdated { .. }
            );
            let _ = app.emit("juno://domain-event", &event);
            if needs_tray_refresh {
                tray::refresh_status(&app, &core);
            }
        }
    });
}
