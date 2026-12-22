use serde::{Deserialize, Serialize};

/// All 7 floating voice pill states defined in docs/SPEC.md §5.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoicePillState {
    Idle,
    Listening,
    Speaking,
    Processing,
    Responding,
    Completed,
    Error,
}

impl VoicePillState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Speaking => "speaking",
            Self::Processing => "processing",
            Self::Responding => "responding",
            Self::Completed => "completed",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PttMode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttEngineKind {
    CloudOpenai,
    LocalWhisper,
    AppleSpeech,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TtsEngineKind {
    MacosSystem,
    LocalKokoro,
    CloudOpenai,
    CustomHttp,
}

/// All 14 voice settings from docs/SPEC.md §24 persisted in SQLite `settings` under key `"voice"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSettings {
    pub ptt_enabled: bool,
    pub use_fn_key: bool,
    pub fallback_shortcut: String,
    pub ptt_mode: PttMode,
    pub activation_sound: bool,
    pub stt_engine: SttEngineKind,
    pub stt_language: String,
    pub stt_base_url: Option<String>,
    pub stt_model: String,
    pub tts_engine: TtsEngineKind,
    pub tts_voice_id: Option<String>,
    pub tts_base_url: Option<String>,
    pub tts_speed: f32,
    pub tts_volume: f32,
    pub auto_spoken_responses: bool,
    pub continuous_mode_enabled: bool,
    pub vad_threshold: f32,
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            ptt_enabled: true,
            use_fn_key: true,
            fallback_shortcut: "Alt+Space".to_owned(),
            ptt_mode: PttMode::Hold,
            activation_sound: false,
            stt_engine: SttEngineKind::AppleSpeech,
            stt_language: "auto".to_owned(),
            stt_base_url: None,
            stt_model: "whisper-1".to_owned(),
            tts_engine: TtsEngineKind::MacosSystem,
            tts_voice_id: None,
            tts_base_url: None,
            tts_speed: 1.0,
            tts_volume: 0.9,
            auto_spoken_responses: true,
            continuous_mode_enabled: false,
            vad_threshold: 0.04,
            input_device_id: None,
            output_device_id: None,
        }
    }
}

impl VoiceSettings {
    pub fn validate(&self) -> Result<(), crate::error::AppError> {
        if !self.tts_speed.is_finite() || !(0.5..=2.0).contains(&self.tts_speed) {
            return Err(crate::error::AppError::validation(
                "Speech speed must be between 0.5x and 2.0x",
            ));
        }
        if !self.tts_volume.is_finite() || !(0.0..=1.0).contains(&self.tts_volume) {
            return Err(crate::error::AppError::validation(
                "Speech volume must be between 0% and 100%",
            ));
        }
        if !self.vad_threshold.is_finite() || !(0.005..=0.5).contains(&self.vad_threshold) {
            return Err(crate::error::AppError::validation(
                "VAD threshold must be between 0.005 and 0.5",
            ));
        }
        Ok(())
    }
}

/// Real audio analysis payload emitted to the floating Voice Pill window (zero random data).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceLevelFrame {
    pub state: VoicePillState,
    pub source: String, // "mic" | "tts" | "none"
    pub rms: f32,
    pub peak: f32,
    pub bands: [f32; 10],
    pub partial_transcript: Option<String>,
    pub error_message: Option<String>,
}

impl VoiceLevelFrame {
    pub fn idle() -> Self {
        Self {
            state: VoicePillState::Idle,
            source: "none".to_owned(),
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 10],
            partial_transcript: None,
            error_message: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_input: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceDescriptor {
    pub voice_id: String,
    pub display_name: String,
    pub language: String,
    pub gender_hint: String,
    pub quality: String,
    pub engine: TtsEngineKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSessionRecord {
    pub id: String,
    pub conversation_id: Option<String>,
    pub mode: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_ms: Option<i64>,
    pub stt_provider: Option<String>,
    pub tts_provider: Option<String>,
    pub voice_id: Option<String>,
    pub transcript: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
}

/// Picks the warmest natural feminine voice from an installed macOS voice catalog without hardcoding paid APIs.
pub fn select_default_feminine_voice(voices: &[VoiceDescriptor]) -> Option<&VoiceDescriptor> {
    let preferred_names = ["ava", "zoe", "samantha", "karen", "moira", "tessa", "nicky"];
    let quality_rank = |q: &str| match q {
        "neural" => 4,
        "premium" => 3,
        "enhanced" => 2,
        "standard" => 1,
        _ => 0,
    };

    voices
        .iter()
        .filter(|v| {
            v.gender_hint == "feminine" && v.language.to_ascii_lowercase().starts_with("en")
        })
        .max_by_key(|v| {
            let lower = v.display_name.to_ascii_lowercase();
            let pref = preferred_names
                .iter()
                .position(|p| lower.contains(p))
                .map(|idx| (preferred_names.len() - idx) as i32)
                .unwrap_or(0);
            (quality_rank(&v.quality), pref)
        })
        .or_else(|| voices.iter().find(|v| v.gender_hint == "feminine"))
        .or_else(|| voices.first())
}
