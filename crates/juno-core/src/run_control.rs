use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// Snapshot of a registered run's cooperative control flags.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunControlSnapshot {
    pub run_id: String,
    pub kind: String,
    pub cancelled: bool,
    pub paused: bool,
    pub user_takeover: bool,
}

/// Cooperative cancellation, pause/resume, and takeover handle shared with running tasks.
#[derive(Clone)]
pub struct RunHandle {
    pub run_id: String,
    pub kind: String,
    pub cancel_token: CancellationToken,
    pause_tx: Arc<watch::Sender<bool>>,
    pause_rx: watch::Receiver<bool>,
    takeover_flag: Arc<AtomicBool>,
}

impl RunHandle {
    pub fn new(run_id: impl Into<String>, kind: impl Into<String>) -> Self {
        let (pause_tx, pause_rx) = watch::channel(false);
        Self {
            run_id: run_id.into(),
            kind: kind.into(),
            cancel_token: CancellationToken::new(),
            pause_tx: Arc::new(pause_tx),
            pause_rx,
            takeover_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancel_token.cancel();
        // Wake paused waiters immediately so they observe cancellation.
        let _ = self.pause_tx.send(false);
    }

    pub fn pause(&self) {
        let _ = self.pause_tx.send(true);
    }

    pub fn resume(&self) {
        let _ = self.pause_tx.send(false);
    }

    pub fn trigger_takeover(&self) {
        self.takeover_flag.store(true, Ordering::SeqCst);
        self.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_token.is_cancelled()
    }

    pub fn is_paused(&self) -> bool {
        *self.pause_rx.borrow()
    }

    pub fn is_taken_over(&self) -> bool {
        self.takeover_flag.load(Ordering::SeqCst)
    }

    pub fn snapshot(&self) -> RunControlSnapshot {
        RunControlSnapshot {
            run_id: self.run_id.clone(),
            kind: self.kind.clone(),
            cancelled: self.is_cancelled(),
            paused: self.is_paused(),
            user_takeover: self.is_taken_over(),
        }
    }

    /// Awaits until unpaused or cancelled. Returns `false` if cancelled before resuming.
    pub async fn wait_if_paused(&self) -> bool {
        let mut rx = self.pause_rx.clone();
        loop {
            if self.is_cancelled() {
                return false;
            }
            if !*rx.borrow() {
                return true;
            }
            tokio::select! {
                _ = self.cancel_token.cancelled() => return false,
                changed = rx.changed() => {
                    if changed.is_err() {
                        return !self.is_cancelled();
                    }
                }
            }
        }
    }
}

/// Thread-safe registry of active runs supporting cancel, pause, resume, and panic takeover.
#[derive(Default)]
pub struct RunControlRegistry {
    handles: DashMap<String, RunHandle>,
}

impl RunControlRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, run_id: impl Into<String>, kind: impl Into<String>) -> RunHandle {
        let id = run_id.into();
        let handle = RunHandle::new(id.clone(), kind);
        self.handles.insert(id, handle.clone());
        handle
    }

    pub fn get(&self, run_id: &str) -> Option<RunHandle> {
        self.handles.get(run_id).map(|h| h.value().clone())
    }

    pub fn remove(&self, run_id: &str) -> Option<RunHandle> {
        self.handles.remove(run_id).map(|(_, h)| h)
    }

    pub fn cancel(&self, run_id: &str) -> bool {
        if let Some(handle) = self.handles.get(run_id) {
            handle.cancel();
            true
        } else {
            false
        }
    }

    pub fn pause(&self, run_id: &str) -> bool {
        if let Some(handle) = self.handles.get(run_id) {
            handle.pause();
            true
        } else {
            false
        }
    }

    pub fn resume(&self, run_id: &str) -> bool {
        if let Some(handle) = self.handles.get(run_id) {
            handle.resume();
            true
        } else {
            false
        }
    }

    pub fn takeover(&self, run_id: &str) -> bool {
        if let Some(handle) = self.handles.get(run_id) {
            handle.trigger_takeover();
            true
        } else {
            false
        }
    }

    pub fn cancel_by_kind(&self, kind: &str) -> usize {
        let mut count = 0;
        for entry in self.handles.iter() {
            if entry.value().kind == kind {
                entry.value().trigger_takeover();
                count += 1;
            }
        }
        count
    }

    pub fn cancel_all(&self) -> usize {
        let mut count = 0;
        for entry in self.handles.iter() {
            entry.value().cancel();
            count += 1;
        }
        count
    }

    pub fn active_snapshots(&self) -> Vec<RunControlSnapshot> {
        self.handles
            .iter()
            .map(|entry| entry.value().snapshot())
            .collect()
    }
}
