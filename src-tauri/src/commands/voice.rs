use crate::state::AppState;
use juno_core::error::AppError;
use juno_core::providers::ProviderKind;
use juno_core::voice::{
    AudioDeviceInfo, SttEngineKind, TtsEngineKind, VoiceDescriptor, VoiceLevelFrame,
    VoicePillState, VoiceSessionRecord, VoiceSettings, encode_pcm_wav_16bit,
    providers as voice_providers, select_default_feminine_voice,
};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio_util::sync::CancellationToken;

pub const VOICE_LEVEL_EVENT: &str = "juno://voice-level";

fn emit_level(app: &AppHandle, frame: VoiceLevelFrame) {
    let _ = app.emit(VOICE_LEVEL_EVENT, &frame);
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
    state: State<'_, AppState>,
    settings: VoiceSettings,
) -> Result<VoiceSettings, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.voice.save_settings(&settings))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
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
    if let Some(win) = app.get_webview_window("voice-pill") {
        win.show()
            .map_err(|e| AppError::internal(format!("Failed to show voice pill: {e}")))?;
    }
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

/// Immediately interrupts any in-flight TTS playback or microphone capture (barge-in / Escape).
#[tauri::command]
pub fn cancel_voice_session(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    if let Ok(tok) = state.tts_cancel.read() {
        tok.cancel();
    }
    state.core.voice.cancel_active();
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
    let (session, cancel_token) = state
        .core
        .voice
        .start_session(&mode, conversation_id, true)?;

    if let Some(win) = app.get_webview_window("voice-pill") {
        let _ = win.show();
    }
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
    let max_sec = max_seconds.unwrap_or(30);

    let capture_res = tauri::async_runtime::spawn_blocking(move || {
        hw.capture_microphone(
            input_dev.as_deref(),
            vad_thresh,
            max_sec,
            cancel_token,
            Arc::new(move |frame| emit_level(&app_for_cb, frame)),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Capture task join error: {e}")))?;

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
    let transcript_res = match settings.stt_engine {
        SttEngineKind::CloudOpenai | SttEngineKind::LocalWhisper => {
            let (base_url, api_key) = resolve_stt_endpoint(&state, &settings)?;
            voice_providers::transcribe_openai_compatible(
                &base_url,
                &settings.stt_model,
                Some(&settings.stt_language),
                api_key.as_ref(),
                wav_bytes,
                &state.core.redactor,
            )
            .await
        }
        SttEngineKind::AppleSpeech => Err(AppError::unsupported_platform(
            "On-device Apple SFSpeechRecognizer requires interactive macOS Speech Recognition authorization; configure OpenAI Whisper or a local whisper.cpp HTTP endpoint in Settings → Voice.",
        )),
    };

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
    let chosen = match voice_id {
        Some(v) if !v.trim().is_empty() => Some(v),
        _ => state
            .voice_hw
            .list_system_voices()
            .ok()
            .and_then(|vs| select_default_feminine_voice(&vs).map(|v| v.voice_id.clone())),
    };
    speak_tts_text(
        app,
        state,
        "Hi, I'm Juno. Whenever you're ready, hold Function and talk to me.".to_owned(),
        chosen,
    )
    .await
}

fn resolve_stt_endpoint(
    state: &State<'_, AppState>,
    settings: &VoiceSettings,
) -> Result<(String, Option<secrecy::SecretString>), AppError> {
    if let Some(ref custom) = settings.stt_base_url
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
