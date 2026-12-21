pub mod dsp;
pub mod kokoro;
pub mod providers;
pub mod types;

pub use dsp::{
    AudioAnalysis, EnergyVad, SPEECH_BAND_CENTERS_HZ, VadTransition, analyze_pcm_frame,
    encode_pcm_wav_16bit,
};
pub use kokoro::{
    KOKORO_HF_REPO_URL, KokoroDownloadProgress, KokoroModelStatus, delete_kokoro_model,
    download_kokoro_model, inspect_kokoro_status, kokoro_model_dir, kokoro_voice_descriptors,
    synthesize_kokoro_wav,
};
pub use types::*;

use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::events::{DomainEvent, EventBus};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use std::sync::{Arc, RwLock};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const VOICE_SETTINGS_KEY: &str = "voice";

/// Pure-Rust voice engine state machine enforcing:
/// - Explicit activation invariant (never captures audio silently while idle)
/// - Persisted VoiceSettings in SQLite
/// - Real voice session history synced with Chat
/// - Instant barge-in cancellation
#[derive(Clone)]
pub struct VoiceEngine {
    db: Database,
    events: Arc<dyn EventBus>,
    state: Arc<RwLock<VoicePillState>>,
    active_session_id: Arc<RwLock<Option<String>>>,
    cancel_token: Arc<RwLock<CancellationToken>>,
}

impl VoiceEngine {
    pub fn new(db: Database, events: Arc<dyn EventBus>) -> Self {
        Self {
            db,
            events,
            state: Arc::new(RwLock::new(VoicePillState::Idle)),
            active_session_id: Arc::new(RwLock::new(None)),
            cancel_token: Arc::new(RwLock::new(CancellationToken::new())),
        }
    }

    pub fn load_settings(&self) -> AppResult<VoiceSettings> {
        let conn = self.db.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                params![VOICE_SETTINGS_KEY],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str::<VoiceSettings>(&json).unwrap_or_default()),
            None => Ok(VoiceSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &VoiceSettings) -> AppResult<VoiceSettings> {
        settings.validate()?;
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(settings)?;
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![VOICE_SETTINGS_KEY, json, now],
        )?;
        drop(conn);
        self.events.publish(DomainEvent::SettingsUpdated {
            changed_keys: vec![VOICE_SETTINGS_KEY.to_owned()],
        });
        Ok(settings.clone())
    }

    pub fn current_state(&self) -> VoicePillState {
        *self.state.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_capturing(&self) -> bool {
        matches!(
            self.current_state(),
            VoicePillState::Listening | VoicePillState::Speaking
        )
    }

    /// Starts a voice session ONLY when explicitly triggered by the user.
    pub fn start_session(
        &self,
        mode: &str,
        conversation_id: Option<String>,
        explicit_user_trigger: bool,
    ) -> AppResult<(VoiceSessionRecord, CancellationToken)> {
        if !explicit_user_trigger {
            return Err(AppError::permission_denied(
                "Voice capture cannot activate silently without explicit user action.",
            ));
        }
        if !matches!(mode, "ptt_hold" | "ptt_toggle" | "continuous") {
            return Err(AppError::validation(format!("Invalid voice mode '{mode}'")));
        }

        // Cancel any previous active session cleanly (barge-in invariant).
        self.cancel_active();

        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let settings = self.load_settings()?;
        let stt_name = format!("{:?}", settings.stt_engine);
        let tts_name = format!("{:?}", settings.tts_engine);

        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO voice_sessions (
                id, conversation_id, mode, started_at, ended_at, duration_ms,
                stt_provider, tts_provider, voice_id, transcript, status, error_message
             ) VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5, ?6, ?7, NULL, 'active', NULL)",
            params![
                id,
                conversation_id,
                mode,
                now,
                stt_name,
                tts_name,
                settings.tts_voice_id,
            ],
        )?;
        drop(conn);

        let token = CancellationToken::new();
        *self.cancel_token.write().unwrap_or_else(|e| e.into_inner()) = token.clone();
        *self
            .active_session_id
            .write()
            .unwrap_or_else(|e| e.into_inner()) = Some(id.clone());
        self.set_state(VoicePillState::Listening);

        let rec = VoiceSessionRecord {
            id,
            conversation_id,
            mode: mode.to_owned(),
            started_at: now,
            ended_at: None,
            duration_ms: None,
            stt_provider: Some(stt_name),
            tts_provider: Some(tts_name),
            voice_id: settings.tts_voice_id,
            transcript: None,
            status: "active".to_owned(),
            error_message: None,
        };
        Ok((rec, token))
    }

    pub fn set_state(&self, next: VoicePillState) {
        *self.state.write().unwrap_or_else(|e| e.into_inner()) = next;
        self.events.publish(DomainEvent::Custom {
            topic: "voice_state".to_owned(),
            data: serde_json::json!({ "state": next.as_str() }),
        });
    }

    pub fn finish_session(
        &self,
        session_id: &str,
        status: &str,
        transcript: Option<&str>,
        error_message: Option<&str>,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE voice_sessions
             SET status = ?1, transcript = COALESCE(?2, transcript), error_message = ?3, ended_at = ?4
             WHERE id = ?5",
            params![status, transcript, error_message, now, session_id],
        )?;
        drop(conn);

        let mut active = self
            .active_session_id
            .write()
            .unwrap_or_else(|e| e.into_inner());
        if active.as_deref() == Some(session_id) {
            *active = None;
        }
        drop(active);

        let next_state = match status {
            "completed" => VoicePillState::Completed,
            "error" => VoicePillState::Error,
            _ => VoicePillState::Idle,
        };
        self.set_state(next_state);
        Ok(())
    }

    /// Immediately cancels active capture/TTS playback (Escape or barge-in).
    pub fn cancel_active(&self) {
        self.cancel_token
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .cancel();
        let active_id = self
            .active_session_id
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(id) = active_id {
            let _ = self.finish_session(&id, "cancelled", None, Some("Cancelled by user"));
        } else {
            self.set_state(VoicePillState::Idle);
        }
    }

    pub fn list_sessions(&self, limit: u32) -> AppResult<Vec<VoiceSessionRecord>> {
        let clamped = limit.clamp(1, 200) as i64;
        let conn = self.db.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, mode, started_at, ended_at, duration_ms,
                    stt_provider, tts_provider, voice_id, transcript, status, error_message
             FROM voice_sessions ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![clamped], |r| {
            Ok(VoiceSessionRecord {
                id: r.get(0)?,
                conversation_id: r.get(1)?,
                mode: r.get(2)?,
                started_at: r.get(3)?,
                ended_at: r.get(4)?,
                duration_ms: r.get(5)?,
                stt_provider: r.get(6)?,
                tts_provider: r.get(7)?,
                voice_id: r.get(8)?,
                transcript: r.get(9)?,
                status: r.get(10)?,
                error_message: r.get(11)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
