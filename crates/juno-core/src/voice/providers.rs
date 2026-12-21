use super::types::TtsEngineKind;
use crate::error::{AppError, AppResult};
use crate::providers::client::build_http_client;
use crate::security::SecretRedactor;
use reqwest::multipart::{Form, Part};
use secrecy::{ExposeSecret, SecretString};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SttTranscript {
    pub text: String,
    pub language: Option<String>,
}

/// Transcribes mono 16-bit WAV bytes via an OpenAI-compatible `/audio/transcriptions` endpoint.
/// Works with OpenAI cloud Whisper, Groq, or a local whisper.cpp HTTP server.
pub async fn transcribe_openai_compatible(
    base_url: &str,
    model: &str,
    language: Option<&str>,
    api_key: Option<&SecretString>,
    wav_bytes: Vec<u8>,
    redactor: &SecretRedactor,
) -> AppResult<SttTranscript> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(AppError::provider_not_configured(
            "Configure an STT endpoint URL or OpenAI API key in Settings → Voice.",
        ));
    }
    let url = format!("{base}/audio/transcriptions");
    let file_part = Part::bytes(wav_bytes)
        .file_name("audio.wav")
        .mime_str("audio/wav")
        .map_err(|e| AppError::internal(format!("Failed to build audio multipart: {e}")))?;
    let mut form = Form::new()
        .part("file", file_part)
        .text("model", model.to_owned());
    if let Some(lang) = language
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "auto")
    {
        form = form.text("language", lang.to_owned());
    }

    let client = build_http_client(Duration::from_secs(60))?;
    let mut req = client.post(url).multipart(form);
    if let Some(k) = api_key {
        req = req.bearer_auth(k.expose_secret());
    }

    let resp = req.send().await.map_err(|e| {
        AppError::network(format!(
            "STT request failed: {}",
            redactor.redact(&e.to_string())
        ))
    })?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let safe = redactor.redact(&body.chars().take(300).collect::<String>());
        return Err(AppError::network(format!(
            "STT provider returned HTTP {}: {safe}",
            status.as_u16()
        )));
    }
    let json: Value = serde_json::from_str(&body)
        .map_err(|e| AppError::network(format!("Invalid STT JSON response: {e}")))?;
    let text = json
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_owned();
    let detected_lang = json
        .get("language")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(SttTranscript {
        text,
        language: detected_lang,
    })
}

/// Synthesizes speech bytes via an OpenAI-compatible `/audio/speech` endpoint (returns WAV/MP3 bytes).
pub async fn synthesize_openai_compatible(
    base_url: &str,
    voice_id: &str,
    speed: f32,
    text: &str,
    api_key: Option<&SecretString>,
    engine: TtsEngineKind,
    redactor: &SecretRedactor,
) -> AppResult<Vec<u8>> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(AppError::provider_not_configured(
            "Configure a TTS endpoint URL or OpenAI API key in Settings → Voice.",
        ));
    }
    let url = format!("{base}/audio/speech");
    let model = match engine {
        TtsEngineKind::CloudOpenai => "gpt-4o-mini-tts",
        _ => "tts-1",
    };
    let client = build_http_client(Duration::from_secs(60))?;
    let mut req = client.post(url).json(&serde_json::json!({
        "model": model,
        "voice": voice_id,
        "input": text,
        "speed": speed.clamp(0.5, 2.0),
        "response_format": "wav",
    }));
    if let Some(k) = api_key {
        req = req.bearer_auth(k.expose_secret());
    }
    let resp = req.send().await.map_err(|e| {
        AppError::network(format!(
            "TTS request failed: {}",
            redactor.redact(&e.to_string())
        ))
    })?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let safe = redactor.redact(&body.chars().take(300).collect::<String>());
        return Err(AppError::network(format!(
            "TTS provider returned HTTP {}: {safe}",
            status.as_u16()
        )));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::network(format!("TTS audio download failed: {e}")))?;
    Ok(bytes.to_vec())
}
