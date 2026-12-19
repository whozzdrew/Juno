use crate::tray;
use juno_core::events::{DomainEvent, EventBus};
use juno_core::notifications::{NotificationSeverity, evaluate_native_notification};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

pub const DOMAIN_EVENT_NAME: &str = "juno://domain-event";
pub const EVENTS_LAGGED_NAME: &str = "juno://events-lagged";

/// Pumps domain events continuously, surviving `RecvError::Lagged` bursts until the sender closes.
pub(crate) async fn pump_domain_events<F, L>(
    mut rx: broadcast::Receiver<DomainEvent>,
    mut on_event: F,
    mut on_lagged: L,
) where
    F: FnMut(DomainEvent),
    L: FnMut(u64),
{
    loop {
        match rx.recv().await {
            Ok(event) => on_event(event),
            Err(RecvError::Lagged(missed)) => on_lagged(missed),
            Err(RecvError::Closed) => break,
        }
    }
}

/// Bridges decoupled `juno-core` domain events to Tauri's frontend event bus, tray, and OS alerts.
pub fn spawn_event_bridge(app: AppHandle, bus: Arc<dyn EventBus>, core: Arc<juno_core::JunoCore>) {
    let rx = bus.subscribe();
    tauri::async_runtime::spawn(async move {
        pump_domain_events(
            rx,
            |event| {
                let needs_tray_refresh = matches!(
                    event,
                    DomainEvent::ApprovalUpdated { .. } | DomainEvent::JobUpdated { .. }
                );
                if let DomainEvent::NotificationCreated {
                    ref category,
                    ref severity,
                    ref title,
                    ref body,
                    ..
                } = event
                {
                    maybe_dispatch_native_notification(
                        &app, &core, category, severity, title, body,
                    );
                }
                if let Err(err) = app.emit(DOMAIN_EVENT_NAME, &event) {
                    tracing::warn!(error = %err, "Failed to emit domain event to renderer");
                }
                if needs_tray_refresh {
                    tray::refresh_status(&app, &core);
                }
            },
            |missed| {
                tracing::warn!(missed, "Domain event bridge lagged; emitting resync signal");
                if let Err(err) =
                    app.emit(EVENTS_LAGGED_NAME, serde_json::json!({ "missed": missed }))
                {
                    tracing::warn!(error = %err, "Failed to emit events-lagged signal");
                }
                tray::refresh_status(&app, &core);
            },
        )
        .await;
    });
}

fn maybe_dispatch_native_notification(
    app: &AppHandle,
    core: &juno_core::JunoCore,
    category: &str,
    severity_raw: &str,
    title: &str,
    body: &str,
) {
    let settings = match core.settings.load() {
        Ok(s) => s,
        Err(err) => {
            tracing::warn!(error = %err, "Could not load settings for native notification check");
            return;
        }
    };
    let severity = NotificationSeverity::parse(severity_raw).unwrap_or(NotificationSeverity::Info);
    let decision = evaluate_native_notification(
        &settings.notifications,
        severity,
        chrono::Local::now().time(),
    );
    if !decision.show {
        return;
    }

    use tauri_plugin_notification::NotificationExt;
    let mut builder = app.notification().builder().title(title).body(body);
    if decision.play_sound {
        // Note: on desktop, tauri-plugin-notification 2.8.1 forwards sound to notify-rust ->
        // NSUserNotificationCenter maybe_sound; actual playback depends on macOS System Settings.
        builder = builder.sound("default");
    }
    if let Err(err) = builder.show() {
        tracing::warn!(category = %category, error = %err, "Native notification delivery failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use juno_core::events::BroadcastEventBus;

    #[tokio::test]
    async fn pump_domain_events_recovers_from_lag_and_delivers_subsequent_events() {
        let bus = Arc::new(BroadcastEventBus::new(16));
        let rx = bus.subscribe();

        // Publish more than channel capacity before polling so RecvError::Lagged fires.
        for i in 0..40 {
            bus.publish(DomainEvent::Custom {
                topic: format!("burst-{i}"),
                data: serde_json::json!({ "i": i }),
            });
        }

        let bus_for_task = bus.clone();
        let lagged = Arc::new(std::sync::Mutex::new(Vec::<u64>::new()));
        let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let lagged_cb = lagged.clone();
        let seen_cb = seen.clone();

        let task = tokio::spawn(async move {
            pump_domain_events(
                rx,
                move |ev| {
                    if let DomainEvent::Custom { topic, .. } = ev {
                        seen_cb.lock().expect("lock").push(topic);
                    }
                },
                move |missed| {
                    lagged_cb.lock().expect("lock").push(missed);
                },
            )
            .await;
        });

        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        bus_for_task.publish(DomainEvent::Custom {
            topic: "after-lag".to_owned(),
            data: serde_json::json!({}),
        });
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        drop(bus_for_task);
        drop(bus);
        task.await.expect("pump task exited cleanly");

        let missed_events = lagged.lock().expect("lock").clone();
        let seen_topics = seen.lock().expect("lock").clone();
        assert!(!missed_events.is_empty(), "expected lag recovery callback");
        assert!(missed_events.iter().any(|&m| m > 0));
        assert!(seen_topics.iter().any(|t| t == "after-lag"));
    }
}
