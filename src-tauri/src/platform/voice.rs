use juno_core::error::AppResult;
use juno_core::voice::{AudioDeviceInfo, VoiceDescriptor, VoiceLevelFrame};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

pub type LevelCallback = Arc<dyn Fn(VoiceLevelFrame) + Send + Sync>;

/// Hardware push-to-talk events emitted by the native macOS `CGEventTap` Fn/Globe listener.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PttHardwareEvent {
    FnDown,
    FnUp,
    EscapeCancel,
}

pub type PttEventCallback = Arc<dyn Fn(PttHardwareEvent) + Send + Sync>;
pub type PttEnabledPredicate = Arc<dyn Fn() -> bool + Send + Sync>;

/// Result of a completed microphone recording (mono f32 PCM + sample rate).
pub struct CapturedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

/// Cross-platform hardware boundary for real audio capture, playback, TTS synthesis, and Fn PTT.
/// Implemented natively on macOS (`macos_voice.rs`) and honestly stubbed on non-macOS (`stub_voice.rs`).
pub trait VoiceHardware: Send + Sync {
    fn list_audio_devices(&self) -> AppResult<Vec<AudioDeviceInfo>>;
    fn list_system_voices(&self) -> AppResult<Vec<VoiceDescriptor>>;

    /// Captures mono PCM from the selected microphone (or OS default) until `cancel` is triggered
    /// or `max_seconds` elapses, emitting real 10-band `VoiceLevelFrame` updates at ~30 Hz.
    fn capture_microphone(
        &self,
        input_device_id: Option<&str>,
        vad_threshold: Option<f32>,
        max_seconds: u32,
        cancel: CancellationToken,
        on_level: LevelCallback,
    ) -> AppResult<CapturedAudio>;

    /// Synthesizes text with macOS system speech (`say -o` WAV) and plays it through the selected
    /// output device while emitting real 10-band playback amplitude frames. Supports instant cancel.
    #[allow(clippy::too_many_arguments)]
    fn speak_system_tts(
        &self,
        text: &str,
        voice_id: Option<&str>,
        speed: f32,
        volume: f32,
        output_device_id: Option<&str>,
        cancel: CancellationToken,
        on_level: LevelCallback,
    ) -> AppResult<()>;

    /// Plays arbitrary WAV bytes (e.g., from cloud OpenAI TTS) through the selected output device
    /// while emitting real 10-band playback amplitude frames.
    fn play_wav_bytes(
        &self,
        wav_bytes: &[u8],
        volume: f32,
        output_device_id: Option<&str>,
        cancel: CancellationToken,
        on_level: LevelCallback,
    ) -> AppResult<()>;

    /// Requests macOS Input Monitoring, Accessibility, and Microphone permissions and returns granted status.
    fn request_input_monitoring_permission(&self) -> AppResult<bool>;

    /// Sets macOS `com.apple.HIToolbox` `AppleFnUsageType` to `0` ("Do Nothing") when `suppressed`
    /// is true so pressing Fn/Globe does not open the macOS Emoji & Symbols picker.
    fn set_globe_emoji_suppressed(&self, suppressed: bool) -> AppResult<()>;

    /// Transcribes 16-bit PCM WAV bytes on-device via macOS `Speech.framework` (`SFSpeechRecognizer`)
    /// with zero API key required.
    fn transcribe_wav_apple_speech(
        &self,
        wav_bytes: &[u8],
        language: Option<&str>,
    ) -> AppResult<String>;

    /// Starts the background OS-level Fn/Globe key listener (`NSEvent` + `CGEventTap` on macOS).
    /// `should_intercept` is checked on every Fn/Globe transition so events are only consumed
    /// when Push-to-Talk + Fn key are enabled in settings.
    fn start_fn_ptt_listener(
        &self,
        should_intercept: PttEnabledPredicate,
        on_event: PttEventCallback,
    );
}
