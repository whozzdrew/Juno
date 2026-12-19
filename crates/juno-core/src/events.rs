use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;

/// Domain events emitted by `juno-core` services, decoupled from Tauri's `AppHandle`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum DomainEvent {
    SettingsUpdated {
        changed_keys: Vec<String>,
    },
    PermissionChanged {
        domain: String,
    },
    ApprovalUpdated {
        approval_id: String,
        status: String,
    },
    AuditAppended {
        audit_id: String,
        domain: String,
        decision: String,
    },
    NotificationCreated {
        notification_id: String,
        category: String,
        severity: String,
        title: String,
        body: String,
    },
    NotificationsChanged {
        unread_count: u64,
    },
    JobUpdated {
        job_id: String,
        status: String,
        progress: f64,
    },
    RecoveryCompleted {
        interrupted_jobs: u64,
        expired_approvals: u64,
    },
    Custom {
        topic: String,
        data: Value,
    },
}

/// Abstract publish/subscribe bus implemented independently of any UI framework.
pub trait EventBus: Send + Sync {
    fn publish(&self, event: DomainEvent);
    fn subscribe(&self) -> broadcast::Receiver<DomainEvent>;
}

/// In-process broadcast event bus backed by `tokio::sync::broadcast`.
pub struct BroadcastEventBus {
    tx: broadcast::Sender<DomainEvent>,
}

impl BroadcastEventBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _rx) = broadcast::channel(capacity.max(16));
        Self { tx }
    }
}

impl Default for BroadcastEventBus {
    fn default() -> Self {
        Self::new(1024)
    }
}

impl EventBus for BroadcastEventBus {
    fn publish(&self, event: DomainEvent) {
        // Zero active subscribers is normal during headless tests or shutdown.
        let _ = self.tx.send(event);
    }

    fn subscribe(&self) -> broadcast::Receiver<DomainEvent> {
        self.tx.subscribe()
    }
}
