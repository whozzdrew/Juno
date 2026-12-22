use crate::platform::voice::{
    CapturedAudio, LevelCallback, PttEnabledPredicate, PttEventCallback, VoiceHardware,
};
use juno_core::error::{AppError, AppResult};
use juno_core::voice::{AudioDeviceInfo, VoiceDescriptor};
use tokio_util::sync::CancellationToken;

/// Honest non-macOS voice hardware stub used during Linux CI compilation.
pub struct StubVoiceHardware;

impl StubVoiceHardware {
    pub fn new() -> Self {
        Self
    }
}

impl Default for StubVoiceHardware {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceHardware for StubVoiceHardware {
    fn list_audio_devices(&self) -> AppResult<Vec<AudioDeviceInfo>> {
        Ok(Vec::new())
    }

    fn list_system_voices(&self) -> AppResult<Vec<VoiceDescriptor>> {
        Ok(Vec::new())
    }

    fn capture_microphone(
        &self,
        _input_device_id: Option<&str>,
        _vad_threshold: Option<f32>,
        _max_seconds: u32,
        _cancel: CancellationToken,
        _on_level: LevelCallback,
    ) -> AppResult<CapturedAudio> {
        Err(AppError::unsupported_platform(
            "CoreAudio microphone capture is macOS-only.",
        ))
    }

    fn speak_system_tts(
        &self,
        _text: &str,
        _voice_id: Option<&str>,
        _speed: f32,
        _volume: f32,
        _output_device_id: Option<&str>,
        _cancel: CancellationToken,
        _on_level: LevelCallback,
    ) -> AppResult<()> {
        Err(AppError::unsupported_platform(
            "macOS speech synthesis and CoreAudio playback are macOS-only.",
        ))
    }

    fn play_wav_bytes(
        &self,
        _wav_bytes: &[u8],
        _volume: f32,
        _output_device_id: Option<&str>,
        _cancel: CancellationToken,
        _on_level: LevelCallback,
    ) -> AppResult<()> {
        Err(AppError::unsupported_platform(
            "CoreAudio playback is macOS-only.",
        ))
    }

    fn request_input_monitoring_permission(&self) -> AppResult<bool> {
        Err(AppError::unsupported_platform(
            "macOS Input Monitoring TCC is macOS-only.",
        ))
    }

    fn set_globe_emoji_suppressed(&self, _suppressed: bool) -> AppResult<()> {
        Ok(())
    }

    fn transcribe_wav_apple_speech(
        &self,
        _wav_bytes: &[u8],
        _language: Option<&str>,
    ) -> AppResult<String> {
        Err(AppError::unsupported_platform(
            "macOS Speech.framework on-device STT is macOS-only.",
        ))
    }

    fn start_fn_ptt_listener(
        &self,
        _should_intercept: PttEnabledPredicate,
        _on_event: PttEventCallback,
    ) {
        // No-op on non-macOS hosts.
    }
}
