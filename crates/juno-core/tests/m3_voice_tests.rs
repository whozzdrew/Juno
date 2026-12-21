use std::sync::Arc;

use juno_core::{
    CoreConfig, JunoCore,
    credentials::InMemorySecretStore,
    voice::{
        EnergyVad, PttMode, SttEngineKind, TtsEngineKind, VadTransition, VoiceDescriptor,
        VoicePillState, VoiceSettings, analyze_pcm_frame, encode_pcm_wav_16bit,
        providers::{synthesize_openai_compatible, transcribe_openai_compatible},
        select_default_feminine_voice,
    },
};
use secrecy::SecretString;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn new_core() -> (TempDir, JunoCore) {
    let dir = TempDir::new().expect("tempdir");
    let cfg = CoreConfig {
        app_data_dir: dir.path().to_path_buf(),
        db_filename: "juno.db".to_owned(),
    };
    let core = JunoCore::boot(cfg, Arc::new(InMemorySecretStore::new())).expect("boot core");
    (dir, core)
}

#[test]
fn dsp_silence_returns_exact_zeros_and_sine_lights_matching_band() {
    let silence = vec![0.0_f32; 1024];
    let silent = analyze_pcm_frame(&silence, 16_000.0);
    assert_eq!(silent.rms, 0.0);
    assert_eq!(silent.peak, 0.0);
    assert_eq!(silent.bands, [0.0; 10]);

    // Generate a 720 Hz sine wave (exact center of speech band index 4).
    let sr = 16_000.0_f32;
    let tone: Vec<f32> = (0..1024)
        .map(|i| (2.0 * std::f32::consts::PI * 720.0 * (i as f32) / sr).sin() * 0.5)
        .collect();
    let active = analyze_pcm_frame(&tone, 16_000.0);
    assert!(active.rms > 0.25);
    assert!(active.peak > 0.45);
    assert!(
        active.bands[4] > 0.4,
        "720 Hz tone should strongly excite band 4: {:?}",
        active.bands
    );
    let max_idx = active
        .bands
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .map(|(i, _)| i)
        .unwrap();
    assert_eq!(
        max_idx, 4,
        "720 Hz tone should peak at band 4: {:?}",
        active.bands
    );
}

#[test]
fn energy_vad_triggers_speech_start_and_end_without_false_silence_trigger() {
    let mut vad = EnergyVad::new(0.05, 200, 80);
    assert_eq!(vad.push_frame(0.0, 50), VadTransition::None);
    assert!(!vad.is_speaking());
    assert_eq!(vad.push_frame(0.2, 50), VadTransition::None);
    assert_eq!(vad.push_frame(0.2, 50), VadTransition::SpeechStarted);
    assert!(vad.is_speaking());
    assert_eq!(vad.push_frame(0.01, 100), VadTransition::None);
    assert_eq!(vad.push_frame(0.01, 100), VadTransition::SpeechEnded);
    assert!(!vad.is_speaking());
}

#[test]
fn wav_encoder_writes_valid_riff_wave_header_and_samples() {
    let samples = vec![0.0_f32, 0.5, -0.5, 1.0, -1.0];
    let wav = encode_pcm_wav_16bit(&samples, 16_000);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(&wav[36..40], b"data");
    let data_len = u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize;
    assert_eq!(data_len, samples.len() * 2);
}

#[test]
fn feminine_default_voice_prefers_warm_natural_english_feminine_voice() {
    let voices = vec![
        VoiceDescriptor {
            voice_id: "Alex".into(),
            display_name: "Alex".into(),
            language: "en_US".into(),
            gender_hint: "masculine".into(),
            quality: "premium".into(),
            engine: TtsEngineKind::MacosSystem,
        },
        VoiceDescriptor {
            voice_id: "Samantha".into(),
            display_name: "Samantha".into(),
            language: "en_US".into(),
            gender_hint: "feminine".into(),
            quality: "standard".into(),
            engine: TtsEngineKind::MacosSystem,
        },
        VoiceDescriptor {
            voice_id: "Ava (Premium)".into(),
            display_name: "Ava (Premium)".into(),
            language: "en_US".into(),
            gender_hint: "feminine".into(),
            quality: "premium".into(),
            engine: TtsEngineKind::MacosSystem,
        },
    ];
    let chosen = select_default_feminine_voice(&voices).expect("should select feminine voice");
    assert_eq!(chosen.voice_id, "Ava (Premium)");
}

#[test]
fn voice_engine_settings_explicit_trigger_barge_in_and_history_persist() {
    let (_dir, core) = new_core();

    // Starts strictly idle — never activates silently.
    assert_eq!(core.voice.current_state(), VoicePillState::Idle);
    assert!(!core.voice.is_capturing());
    assert!(core.voice.start_session("ptt_hold", None, false).is_err());

    // Persist voice settings and verify reload.
    let updated = VoiceSettings {
        ptt_enabled: true,
        use_fn_key: true,
        fallback_shortcut: "CommandOrControl+Shift+V".into(),
        ptt_mode: PttMode::Toggle,
        stt_engine: SttEngineKind::CloudOpenai,
        tts_engine: TtsEngineKind::MacosSystem,
        tts_voice_id: Some("Ava (Premium)".into()),
        tts_speed: 1.15,
        tts_volume: 0.85,
        ..VoiceSettings::default()
    };
    let saved = core.voice.save_settings(&updated).expect("save settings");
    assert_eq!(saved.tts_voice_id.as_deref(), Some("Ava (Premium)"));
    assert_eq!(
        core.voice.load_settings().expect("get").ptt_mode,
        PttMode::Toggle
    );

    // Invalid speed is rejected.
    let mut bad = updated.clone();
    bad.tts_speed = 9.0;
    assert!(core.voice.save_settings(&bad).is_err());

    // Explicit trigger transitions Idle -> Listening -> Processing -> Responding.
    let (s1, tok1) = core
        .voice
        .start_session("ptt_hold", None, true)
        .expect("start s1");
    assert_eq!(core.voice.current_state(), VoicePillState::Listening);
    assert!(core.voice.is_capturing());

    core.voice.set_state(VoicePillState::Processing);
    core.voice.set_state(VoicePillState::Responding);
    assert_eq!(core.voice.current_state(), VoicePillState::Responding);

    // Barge-in starts a new session and immediately cancels the prior token.
    let (s2, _tok2) = core
        .voice
        .start_session("ptt_toggle", None, true)
        .expect("start s2");
    assert!(tok1.is_cancelled());
    assert_ne!(s1.id, s2.id);
    assert_eq!(core.voice.current_state(), VoicePillState::Listening);

    core.voice
        .finish_session(&s2.id, "completed", Some("Check my notes"), None)
        .expect("finish s2");
    assert_eq!(core.voice.current_state(), VoicePillState::Completed);

    let history = core.voice.list_sessions(10).expect("list sessions");
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].transcript.as_deref(), Some("Check my notes"));
    assert_eq!(history[0].status, "completed");
}

#[tokio::test]
async fn cloud_stt_and_tts_clients_work_against_local_openai_compatible_server() {
    let (_dir, core) = new_core();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for _ in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.starts_with("POST /v1/audio/transcriptions") {
                let body = r#"{"text":"hello from mock stt","language":"en"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            } else if req.starts_with("POST /v1/audio/speech") {
                let wav = encode_pcm_wav_16bit(&[0.0, 0.25, -0.25, 0.0], 16_000);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    wav.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(&wav).await;
            }
        }
    });

    let base_url = format!("http://{addr}/v1");
    let key = SecretString::from("sk-voice-test-123".to_owned());
    let wav = encode_pcm_wav_16bit(&[0.0, 0.1, -0.1, 0.0], 16_000);

    let transcript = transcribe_openai_compatible(
        &base_url,
        "whisper-1",
        Some("en"),
        Some(&key),
        wav,
        &core.redactor,
    )
    .await
    .expect("stt");
    assert_eq!(transcript.text, "hello from mock stt");
    assert_eq!(transcript.language.as_deref(), Some("en"));

    let audio = synthesize_openai_compatible(
        &base_url,
        "shimmer",
        1.0,
        "Hi there",
        Some(&key),
        TtsEngineKind::CloudOpenai,
        &core.redactor,
    )
    .await
    .expect("tts");
    assert_eq!(&audio[0..4], b"RIFF");

    server.abort();
}
