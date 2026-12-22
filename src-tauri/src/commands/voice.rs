use crate::platform::voice::PttHardwareEvent;
use crate::state::AppState;
use juno_core::JunoCore;
use juno_core::error::AppError;
use juno_core::providers::ProviderKind;
use juno_core::voice::{
    AudioDeviceInfo, KokoroModelStatus, PttMode, SttEngineKind, TtsEngineKind, VoiceDescriptor,
    VoiceLevelFrame, VoicePillState, VoiceSessionRecord, VoiceSettings, delete_kokoro_model,
    download_kokoro_model, encode_pcm_wav_16bit, inspect_kokoro_status, kokoro_voice_descriptors,
    providers as voice_providers, select_default_feminine_voice, synthesize_kokoro_wav,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Position, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tokio_util::sync::CancellationToken;

pub const VOICE_LEVEL_EVENT: &str = "juno://voice-level";
pub const VOICE_TRANSCRIPT_EVENT: &str = "juno://voice-transcript";
pub const KOKORO_PROGRESS_EVENT: &str = "juno://kokoro-download-progress";

#[derive(Debug, Clone, serde::Serialize)]
pub struct VoiceTranscriptPayload {
    pub session_id: String,
    pub transcript: String,
}

fn emit_level(app: &AppHandle, frame: VoiceLevelFrame) {
    let is_idle = frame.state == VoicePillState::Idle;
    let _ = app.emit(VOICE_LEVEL_EVENT, &frame);
    if is_idle && let Some(win) = app.get_webview_window("voice-pill") {
        let _ = win.hide();
    }
}

fn position_voice_pill(app: &AppHandle) {
    let Some(win) = app.get_webview_window("voice-pill") else {
        return;
    };
    let _ = win.set_visible_on_all_workspaces(true);
    if let Ok(Some(monitor)) = win.primary_monitor().or_else(|_| win.current_monitor()) {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let scale = monitor.scale_factor();
        let pill_w = (260.0 * scale).round() as i32;
        let pill_h = (68.0 * scale).round() as i32;
        let bottom_margin = (76.0 * scale).round() as i32;
        let x = mon_pos.x + ((mon_size.width as i32 - pill_w) / 2);
        let y = mon_pos.y + (mon_size.height as i32 - pill_h - bottom_margin);
        let _ = win.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

fn position_and_show_voice_pill(app: &AppHandle, recenter: bool) {
    let Some(win) = app.get_webview_window("voice-pill") else {
        return;
    };
    let _ = win.set_visible_on_all_workspaces(true);
    if recenter {
        position_voice_pill(app);
    }
    let _ = win.show();
}

struct ActivePttCapture {
    stop_token: CancellationToken,
    aborted: Arc<AtomicBool>,
}

/// Wires the native macOS `CGEventTap` Fn/Globe listener to live Voice Pill + microphone capture.
/// Consumes bare Fn/Globe transitions when enabled so macOS does not open the Emoji picker.
pub fn spawn_fn_ptt_bridge(app: AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let core = state.core.clone();
    let voice_hw = state.voice_hw.clone();
    let active: Arc<Mutex<Option<ActivePttCapture>>> = Arc::new(Mutex::new(None));

    let core_pred = core.clone();
    let should_intercept = Arc::new(move || {
        core_pred
            .voice
            .load_settings()
            .map(|s| s.ptt_enabled && s.use_fn_key)
            .unwrap_or(false)
    });

    let app_for_cb = app.clone();
    let active_for_cb = active.clone();
    let on_event = Arc::new(move |ev: PttHardwareEvent| match ev {
        PttHardwareEvent::FnDown => {
            let Some(st) = app_for_cb.try_state::<AppState>() else {
                return;
            };
            let settings = match st.core.voice.load_settings() {
                Ok(s) => s,
                Err(_) => return,
            };
            if !settings.ptt_enabled || !settings.use_fn_key {
                return;
            }

            if let Ok(mut guard) = active_for_cb.lock() {
                if let Some(existing) = guard.as_ref() {
                    if settings.ptt_mode == PttMode::Toggle {
                        // Second press in toggle mode finishes recording and triggers transcription.
                        existing.stop_token.cancel();
                    }
                    return;
                }

                // Start a new capture session.
                let stop_token = CancellationToken::new();
                let aborted = Arc::new(AtomicBool::new(false));
                *guard = Some(ActivePttCapture {
                    stop_token: stop_token.clone(),
                    aborted: aborted.clone(),
                });
                drop(guard);

                let app_run = app_for_cb.clone();
                let active_run = active_for_cb.clone();
                tauri::async_runtime::spawn(async move {
                    run_ptt_capture_and_transcribe(app_run, stop_token, aborted).await;
                    if let Ok(mut g) = active_run.lock() {
                        *g = None;
                    }
                });
            }
        }
        PttHardwareEvent::FnUp => {
            let Some(st) = app_for_cb.try_state::<AppState>() else {
                return;
            };
            let mode = st
                .core
                .voice
                .load_settings()
                .map(|s| s.ptt_mode)
                .unwrap_or(PttMode::Hold);
            if mode == PttMode::Hold
                && let Ok(guard) = active_for_cb.lock()
                && let Some(existing) = guard.as_ref()
            {
                existing.stop_token.cancel();
            }
        }
        PttHardwareEvent::EscapeCancel => {
            if let Ok(guard) = active_for_cb.lock()
                && let Some(existing) = guard.as_ref()
            {
                existing.aborted.store(true, Ordering::Release);
                existing.stop_token.cancel();
            }
            if let Some(st) = app_for_cb.try_state::<AppState>() {
                if let Ok(tok) = st.tts_cancel.read() {
                    tok.cancel();
                }
                st.core.voice.cancel_active();
            }
            emit_level(&app_for_cb, VoiceLevelFrame::idle());
        }
    });

    voice_hw.start_fn_ptt_listener(should_intercept, on_event.clone());

    // Sync initial settings: pre-position Voice Pill at bottom-center (stays hidden until active),
    // suppress Globe Emoji picker if Fn is enabled, and register fallback global shortcut.
    position_voice_pill(&app);
    if let Ok(initial) = core.voice.load_settings() {
        if initial.ptt_enabled && initial.use_fn_key {
            let _ = voice_hw.set_globe_emoji_suppressed(true);
        }
        let shortcut_str = initial.fallback_shortcut.trim().to_owned();
        if !shortcut_str.is_empty() {
            let cb_sc = on_event;
            let _ =
                app.global_shortcut()
                    .on_shortcut(shortcut_str.as_str(), move |_app, _sc, ev| match ev.state {
                        ShortcutState::Pressed => cb_sc(PttHardwareEvent::FnDown),
                        ShortcutState::Released => cb_sc(PttHardwareEvent::FnUp),
                    });
        }
    }
}

async fn run_ptt_capture_and_transcribe(
    app: AppHandle,
    stop_token: CancellationToken,
    aborted: Arc<AtomicBool>,
) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };

    // Barge-in: stop any playing TTS immediately.
    if let Ok(tok) = state.tts_cancel.read() {
        tok.cancel();
    }

    let settings = match state.core.voice.load_settings() {
        Ok(s) => s,
        Err(_) => return,
    };

    let (session, session_cancel) = match state.core.voice.start_session("ptt", None, true) {
        Ok(pair) => pair,
        Err(_) => return,
    };

    if let Ok(mut stop_guard) = state.mic_stop.write() {
        *stop_guard = stop_token.clone();
    }

    // Link session cancellation (e.g. Escape / cancel_voice_session) to stop_token.
    let stop_linked = stop_token.clone();
    let aborted_linked = aborted.clone();
    tauri::async_runtime::spawn(async move {
        session_cancel.cancelled().await;
        aborted_linked.store(true, Ordering::Release);
        stop_linked.cancel();
    });

    position_and_show_voice_pill(&app, false);
    emit_level(
        &app,
        VoiceLevelFrame {
            state: VoicePillState::Listening,
            source: "mic".to_owned(),
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
            partial_transcript: None,
            error_message: None,
        },
    );

    let hw = state.voice_hw.clone();
    let app_cb = app.clone();
    let input_dev = settings.input_device_id.clone();
    let capture_res = tauri::async_runtime::spawn_blocking(move || {
        hw.capture_microphone(
            input_dev.as_deref(),
            None,
            60,
            stop_token,
            Arc::new(move |frame| emit_level(&app_cb, frame)),
        )
    })
    .await;

    if aborted.load(Ordering::Acquire) {
        let _ = state
            .core
            .voice
            .finish_session(&session.id, "cancelled", None, None);
        emit_level(&app, VoiceLevelFrame::idle());
        return;
    }

    let captured = match capture_res {
        Ok(Ok(c)) => c,
        Ok(Err(err)) => {
            let _ = state
                .core
                .voice
                .finish_session(&session.id, "error", None, Some(&err.message));
            emit_level(
                &app,
                VoiceLevelFrame {
                    state: VoicePillState::Error,
                    source: "none".to_owned(),
                    rms: 0.0,
                    peak: 0.0,
                    bands: [0.0; 10],
                    partial_transcript: None,
                    error_message: Some(err.message),
                },
            );
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            emit_level(&app, VoiceLevelFrame::idle());
            return;
        }
        Err(_) => {
            emit_level(&app, VoiceLevelFrame::idle());
            return;
        }
    };

    if captured.samples.len() < (captured.sample_rate as usize / 6) {
        // Very brief accidental tap (<160ms) — return smoothly to idle without an error.
        let _ = state
            .core
            .voice
            .finish_session(&session.id, "cancelled", None, None);
        emit_level(&app, VoiceLevelFrame::idle());
        return;
    }

    state.core.voice.set_state(VoicePillState::Processing);
    emit_level(
        &app,
        VoiceLevelFrame {
            state: VoicePillState::Processing,
            source: "none".to_owned(),
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
            partial_transcript: None,
            error_message: None,
        },
    );

    let wav_bytes = encode_pcm_wav_16bit(&captured.samples, captured.sample_rate);
    let transcript_res =
        transcribe_wav_smart(&state.core, state.voice_hw.clone(), &settings, wav_bytes).await;

    match transcript_res {
        Ok(tr) if !tr.text.is_empty() => {
            let _ = state
                .core
                .voice
                .finish_session(&session.id, "completed", Some(&tr.text), None);
            emit_level(
                &app,
                VoiceLevelFrame {
                    state: VoicePillState::Completed,
                    source: "none".to_owned(),
                    rms: 0.0,
                    peak: 0.0,
                    bands: [0.0; 10],
                    partial_transcript: Some(tr.text.clone()),
                    error_message: None,
                },
            );
            let _ = app.emit(
                VOICE_TRANSCRIPT_EVENT,
                &VoiceTranscriptPayload {
                    session_id: session.id,
                    transcript: tr.text,
                },
            );
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            emit_level(&app, VoiceLevelFrame::idle());
        }
        Ok(_) => {
            let _ = state
                .core
                .voice
                .finish_session(&session.id, "completed", Some(""), None);
            emit_level(&app, VoiceLevelFrame::idle());
        }
        Err(err) => {
            let _ = state
                .core
                .voice
                .finish_session(&session.id, "error", None, Some(&err.message));
            emit_level(
                &app,
                VoiceLevelFrame {
                    state: VoicePillState::Error,
                    source: "none".to_owned(),
                    rms: 0.0,
                    peak: 0.0,
                    bands: [0.0; 10],
                    partial_transcript: None,
                    error_message: Some(err.message),
                },
            );
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            emit_level(&app, VoiceLevelFrame::idle());
        }
    }
}

#[tauri::command]
pub async fn get_voice_settings(state: State<'_, AppState>) -> Result<VoiceSettings, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.voice.load_settings())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_voice_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: VoiceSettings,
) -> Result<VoiceSettings, AppError> {
    let core = state.core.clone();
    let hw = state.voice_hw.clone();
    let use_fn = settings.ptt_enabled && settings.use_fn_key;
    let saved = tauri::async_runtime::spawn_blocking(move || {
        if use_fn {
            let _ = hw.set_globe_emoji_suppressed(true);
        }
        core.voice.save_settings(&settings)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))??;
    if !saved.ptt_enabled
        && let Some(win) = app.get_webview_window("voice-pill")
    {
        let _ = win.hide();
    }
    Ok(saved)
}

#[tauri::command]
pub async fn list_audio_devices(
    state: State<'_, AppState>,
) -> Result<Vec<AudioDeviceInfo>, AppError> {
    let hw = state.voice_hw.clone();
    tauri::async_runtime::spawn_blocking(move || hw.list_audio_devices())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_tts_voices(state: State<'_, AppState>) -> Result<Vec<VoiceDescriptor>, AppError> {
    let hw = state.voice_hw.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut voices = hw.list_system_voices()?;
        // Include Kokoro-82M local neural voices (https://huggingface.co/hexgrad/Kokoro-82M).
        voices.extend(kokoro_voice_descriptors());
        // Also expose standard OpenAI neural feminine voices when CloudOpenai TTS is chosen.
        voices.push(VoiceDescriptor {
            voice_id: "nova".to_owned(),
            display_name: "Nova (OpenAI)".to_owned(),
            language: "en-US".to_owned(),
            gender_hint: "feminine".to_owned(),
            quality: "neural".to_owned(),
            engine: TtsEngineKind::CloudOpenai,
        });
        voices.push(VoiceDescriptor {
            voice_id: "shimmer".to_owned(),
            display_name: "Shimmer (OpenAI)".to_owned(),
            language: "en-US".to_owned(),
            gender_hint: "feminine".to_owned(),
            quality: "neural".to_owned(),
            engine: TtsEngineKind::CloudOpenai,
        });
        voices.push(VoiceDescriptor {
            voice_id: "coral".to_owned(),
            display_name: "Coral (OpenAI)".to_owned(),
            language: "en-US".to_owned(),
            gender_hint: "feminine".to_owned(),
            quality: "neural".to_owned(),
            engine: TtsEngineKind::CloudOpenai,
        });
        Ok(voices)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn show_voice_pill(app: AppHandle) -> Result<(), AppError> {
    position_and_show_voice_pill(&app, true);
    Ok(())
}

#[tauri::command]
pub async fn hide_voice_pill(app: AppHandle) -> Result<(), AppError> {
    if let Some(win) = app.get_webview_window("voice-pill") {
        win.hide()
            .map_err(|e| AppError::internal(format!("Failed to hide voice pill: {e}")))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn request_macos_voice_permissions(state: State<'_, AppState>) -> Result<bool, AppError> {
    let hw = state.voice_hw.clone();
    tauri::async_runtime::spawn_blocking(move || hw.request_input_monitoring_permission())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_voice_sessions(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<VoiceSessionRecord>, AppError> {
    let core = state.core.clone();
    let lim = limit.unwrap_or(50);
    tauri::async_runtime::spawn_blocking(move || core.voice.list_sessions(lim))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

/// Stops active microphone recording cleanly so captured speech is transcribed and sent to Juno.
#[tauri::command]
pub fn finish_voice_capture(state: State<'_, AppState>) -> Result<(), AppError> {
    if let Ok(tok) = state.mic_stop.read() {
        tok.cancel();
    }
    Ok(())
}

/// Immediately interrupts any in-flight TTS playback or microphone capture (barge-in / Escape).
#[tauri::command]
pub fn cancel_voice_session(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    if let Ok(tok) = state.tts_cancel.read() {
        tok.cancel();
    }
    state.core.voice.cancel_active();
    if let Ok(tok) = state.mic_stop.read() {
        tok.cancel();
    }
    emit_level(&app, VoiceLevelFrame::idle());
    Ok(())
}

/// Captures speech from the real microphone, transcribes via configured STT provider, and returns transcript.
#[tauri::command]
pub async fn capture_and_transcribe_voice(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
    conversation_id: Option<String>,
    max_seconds: Option<u32>,
) -> Result<VoiceSessionRecord, AppError> {
    // Barge-in: stop any ongoing TTS immediately before listening.
    if let Ok(tok) = state.tts_cancel.read() {
        tok.cancel();
    }

    let settings = state.core.voice.load_settings()?;
    let (session, session_cancel) = state
        .core
        .voice
        .start_session(&mode, conversation_id, true)?;

    let stop_token = CancellationToken::new();
    let aborted = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.mic_stop.write() {
        *guard = stop_token.clone();
    }
    let stop_linked = stop_token.clone();
    let aborted_linked = aborted.clone();
    tauri::async_runtime::spawn(async move {
        session_cancel.cancelled().await;
        aborted_linked.store(true, Ordering::Release);
        stop_linked.cancel();
    });

    position_and_show_voice_pill(&app, false);
    emit_level(
        &app,
        VoiceLevelFrame {
            state: VoicePillState::Listening,
            source: "mic".to_owned(),
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
            partial_transcript: None,
            error_message: None,
        },
    );

    let hw = state.voice_hw.clone();
    let app_for_cb = app.clone();
    let input_dev = settings.input_device_id.clone();
    let vad_thresh = if mode == "continuous" {
        Some(settings.vad_threshold)
    } else {
        None
    };
    let max_sec = max_seconds.unwrap_or(20);

    let capture_res = tauri::async_runtime::spawn_blocking(move || {
        hw.capture_microphone(
            input_dev.as_deref(),
            vad_thresh,
            max_sec,
            stop_token,
            Arc::new(move |frame| emit_level(&app_for_cb, frame)),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Capture task join error: {e}")))?;

    if aborted.load(Ordering::Acquire) {
        let _ = state
            .core
            .voice
            .finish_session(&session.id, "cancelled", None, None);
        emit_level(&app, VoiceLevelFrame::idle());
        return Err(AppError::cancelled("Voice capture cancelled."));
    }

    let captured = match capture_res {
        Ok(c) => c,
        Err(err) => {
            let _ = state
                .core
                .voice
                .finish_session(&session.id, "error", None, Some(&err.message));
            emit_level(
                &app,
                VoiceLevelFrame {
                    state: VoicePillState::Error,
                    source: "none".to_owned(),
                    rms: 0.0,
                    peak: 0.0,
                    bands: [0.0; 10],
                    partial_transcript: None,
                    error_message: Some(err.message.clone()),
                },
            );
            return Err(err);
        }
    };

    if captured.samples.is_empty() {
        let msg = "No audio captured from microphone.";
        let _ = state
            .core
            .voice
            .finish_session(&session.id, "error", None, Some(msg));
        emit_level(
            &app,
            VoiceLevelFrame {
                state: VoicePillState::Error,
                source: "none".to_owned(),
                rms: 0.0,
                peak: 0.0,
                bands: [0.0; 10],
                partial_transcript: None,
                error_message: Some(msg.to_owned()),
            },
        );
        return Err(AppError::validation(msg));
    }

    state.core.voice.set_state(VoicePillState::Processing);
    emit_level(
        &app,
        VoiceLevelFrame {
            state: VoicePillState::Processing,
            source: "none".to_owned(),
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
            partial_transcript: None,
            error_message: None,
        },
    );

    let wav_bytes = encode_pcm_wav_16bit(&captured.samples, captured.sample_rate);
    let transcript_res =
        transcribe_wav_smart(&state.core, state.voice_hw.clone(), &settings, wav_bytes).await;

    match transcript_res {
        Ok(tr) => {
            state
                .core
                .voice
                .finish_session(&session.id, "completed", Some(&tr.text), None)?;
            emit_level(
                &app,
                VoiceLevelFrame {
                    state: VoicePillState::Completed,
                    source: "none".to_owned(),
                    rms: 0.0,
                    peak: 0.0,
                    bands: [0.0; 10],
                    partial_transcript: Some(tr.text.clone()),
                    error_message: None,
                },
            );
            if session.conversation_id.is_none() && !tr.text.trim().is_empty() {
                let _ = app.emit(
                    VOICE_TRANSCRIPT_EVENT,
                    &VoiceTranscriptPayload {
                        session_id: session.id.clone(),
                        transcript: tr.text.clone(),
                    },
                );
            }
            let app_reset = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                emit_level(&app_reset, VoiceLevelFrame::idle());
            });
            Ok(VoiceSessionRecord {
                transcript: Some(tr.text),
                status: "completed".to_owned(),
                ..session
            })
        }
        Err(err) => {
            let _ = state
                .core
                .voice
                .finish_session(&session.id, "error", None, Some(&err.message));
            emit_level(
                &app,
                VoiceLevelFrame {
                    state: VoicePillState::Error,
                    source: "none".to_owned(),
                    rms: 0.0,
                    peak: 0.0,
                    bands: [0.0; 10],
                    partial_transcript: None,
                    error_message: Some(err.message.clone()),
                },
            );
            Err(err)
        }
    }
}

/// Speaks text using the configured feminine default voice (macOS system or cloud OpenAI TTS)
/// while streaming real 10-band playback amplitude frames to the floating Voice Pill.
#[tauri::command]
pub async fn speak_tts_text(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
    voice_id_override: Option<String>,
) -> Result<(), AppError> {
    let settings = state.core.voice.load_settings()?;
    let cancel = CancellationToken::new();
    if let Ok(mut guard) = state.tts_cancel.write() {
        guard.cancel();
        *guard = cancel.clone();
    }

    state.core.voice.set_state(VoicePillState::Responding);
    position_and_show_voice_pill(&app, false);
    let voice_id = voice_id_override.or(settings.tts_voice_id.clone());
    let speed = settings.tts_speed;
    let volume = settings.tts_volume;
    let output_dev = settings.output_device_id.clone();
    let app_cb = app.clone();
    let on_level: Arc<dyn Fn(VoiceLevelFrame) + Send + Sync> =
        Arc::new(move |frame| emit_level(&app_cb, frame));

    let res = match settings.tts_engine {
        TtsEngineKind::MacosSystem => {
            let hw = state.voice_hw.clone();
            tauri::async_runtime::spawn_blocking(move || {
                hw.speak_system_tts(
                    &text,
                    voice_id.as_deref(),
                    speed,
                    volume,
                    output_dev.as_deref(),
                    cancel,
                    on_level,
                )
            })
            .await
            .map_err(|e| AppError::internal(format!("TTS task join error: {e}")))?
        }
        TtsEngineKind::LocalKokoro => {
            let app_root = state.core.files.root().to_path_buf();
            let chosen = voice_id.unwrap_or_else(|| "af_heart".to_owned());
            let wav = tauri::async_runtime::spawn_blocking(move || {
                synthesize_kokoro_wav(&app_root, &text, Some(&chosen), speed)
            })
            .await
            .map_err(|e| AppError::internal(format!("Kokoro TTS task join error: {e}")))??;
            let hw = state.voice_hw.clone();
            tauri::async_runtime::spawn_blocking(move || {
                hw.play_wav_bytes(&wav, volume, output_dev.as_deref(), cancel, on_level)
            })
            .await
            .map_err(|e| AppError::internal(format!("Playback task join error: {e}")))?
        }
        TtsEngineKind::CloudOpenai | TtsEngineKind::CustomHttp => {
            let (base_url, api_key) = resolve_tts_endpoint(&state, &settings)?;
            let chosen = voice_id.unwrap_or_else(|| "nova".to_owned());
            let wav = voice_providers::synthesize_openai_compatible(
                &base_url,
                &chosen,
                speed,
                &text,
                api_key.as_ref(),
                settings.tts_engine,
                &state.core.redactor,
            )
            .await?;
            let hw = state.voice_hw.clone();
            tauri::async_runtime::spawn_blocking(move || {
                hw.play_wav_bytes(&wav, volume, output_dev.as_deref(), cancel, on_level)
            })
            .await
            .map_err(|e| AppError::internal(format!("Playback task join error: {e}")))?
        }
    };

    state.core.voice.set_state(VoicePillState::Idle);
    emit_level(&app, VoiceLevelFrame::idle());
    res
}

#[tauri::command]
pub async fn preview_tts_voice(
    app: AppHandle,
    state: State<'_, AppState>,
    voice_id: Option<String>,
) -> Result<(), AppError> {
    let settings = state.core.voice.load_settings()?;
    let chosen = match voice_id {
        Some(v) if !v.trim().is_empty() => Some(v),
        _ => match settings.tts_engine {
            TtsEngineKind::LocalKokoro => Some("af_heart".to_owned()),
            TtsEngineKind::CloudOpenai | TtsEngineKind::CustomHttp => Some("nova".to_owned()),
            TtsEngineKind::MacosSystem => state
                .voice_hw
                .list_system_voices()
                .ok()
                .and_then(|vs| select_default_feminine_voice(&vs).map(|v| v.voice_id.clone())),
        },
    };
    speak_tts_text(
        app,
        state,
        "Hi, I'm Juno. Whenever you're ready, hold Function and talk to me.".to_owned(),
        chosen,
    )
    .await
}

#[tauri::command]
pub async fn get_kokoro_model_status(
    state: State<'_, AppState>,
) -> Result<KokoroModelStatus, AppError> {
    let root = state.core.files.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || Ok(inspect_kokoro_status(&root)))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn download_kokoro_tts_model(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<KokoroModelStatus, AppError> {
    let root = state.core.files.root().to_path_buf();
    let app_cb = app.clone();
    let cancel = CancellationToken::new();
    download_kokoro_model(&root, cancel, move |progress| {
        let _ = app_cb.emit(KOKORO_PROGRESS_EVENT, &progress);
    })
    .await
}

#[tauri::command]
pub async fn delete_kokoro_tts_model(
    state: State<'_, AppState>,
) -> Result<KokoroModelStatus, AppError> {
    let root = state.core.files.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || delete_kokoro_model(&root))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

async fn transcribe_wav_smart(
    core: &JunoCore,
    hw: Arc<dyn crate::platform::voice::VoiceHardware>,
    settings: &VoiceSettings,
    wav_bytes: Vec<u8>,
) -> Result<voice_providers::SttTranscript, AppError> {
    match settings.stt_engine {
        SttEngineKind::AppleSpeech => {
            let lang = settings.stt_language.clone();
            let text = tauri::async_runtime::spawn_blocking(move || {
                hw.transcribe_wav_apple_speech(&wav_bytes, Some(&lang))
            })
            .await
            .map_err(|e| AppError::internal(format!("Apple Speech join error: {e}")))??;
            Ok(voice_providers::SttTranscript {
                text,
                language: Some(settings.stt_language.clone()),
            })
        }
        SttEngineKind::CloudOpenai | SttEngineKind::LocalWhisper => {
            match resolve_stt_endpoint_core(core, settings) {
                Ok((base_url, api_key)) => {
                    voice_providers::transcribe_openai_compatible(
                        &base_url,
                        &settings.stt_model,
                        Some(&settings.stt_language),
                        api_key.as_ref(),
                        wav_bytes,
                        &core.redactor,
                    )
                    .await
                }
                Err(_) => {
                    // Automatic zero-key fallback to built-in macOS Speech.framework so voice works
                    // out of the box even when using OpenRouter, Ollama, Gemini, or Anthropic.
                    let lang = settings.stt_language.clone();
                    let text = tauri::async_runtime::spawn_blocking(move || {
                        hw.transcribe_wav_apple_speech(&wav_bytes, Some(&lang))
                    })
                    .await
                    .map_err(|e| AppError::internal(format!("Apple Speech join error: {e}")))??;
                    Ok(voice_providers::SttTranscript {
                        text,
                        language: Some(settings.stt_language.clone()),
                    })
                }
            }
        }
    }
}

fn resolve_stt_endpoint_core(
    core: &JunoCore,
    settings: &VoiceSettings,
) -> Result<(String, Option<secrecy::SecretString>), AppError> {
    if let Some(ref custom) = settings.stt_base_url
        && !custom.trim().is_empty()
    {
        core.providers.enforce_network_policy(custom)?;
        return Ok((custom.trim().to_owned(), None));
    }
    let providers = core.providers.list_providers()?;
    if let Some(p) = providers
        .iter()
        .find(|p| p.enabled && matches!(p.kind, ProviderKind::Openai | ProviderKind::CustomOpenai))
    {
        let base = p
            .base_url
            .clone()
            .unwrap_or_else(|| p.kind.default_base_url().to_owned());
        core.providers.enforce_network_policy(&base)?;
        let key = core.providers.load_api_key(p)?;
        return Ok((base, key));
    }
    Err(AppError::provider_not_configured(
        "No STT provider configured. Connect an OpenAI provider or set a local Whisper HTTP server URL in Settings → Voice.",
    ))
}

fn resolve_tts_endpoint(
    state: &State<'_, AppState>,
    settings: &VoiceSettings,
) -> Result<(String, Option<secrecy::SecretString>), AppError> {
    if let Some(ref custom) = settings.tts_base_url
        && !custom.trim().is_empty()
    {
        state.core.providers.enforce_network_policy(custom)?;
        return Ok((custom.trim().to_owned(), None));
    }
    let providers = state.core.providers.list_providers()?;
    if let Some(p) = providers
        .iter()
        .find(|p| p.enabled && matches!(p.kind, ProviderKind::Openai | ProviderKind::CustomOpenai))
    {
        let base = p
            .base_url
            .clone()
            .unwrap_or_else(|| p.kind.default_base_url().to_owned());
        state.core.providers.enforce_network_policy(&base)?;
        let key = state.core.providers.load_api_key(p)?;
        return Ok((base, key));
    }
    Err(AppError::provider_not_configured(
        "No cloud TTS provider configured. Use macOS System voices (default) or connect OpenAI in Settings → AI Providers.",
    ))
}
