use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Openai,
    Anthropic,
    Gemini,
    Openrouter,
    NvidiaNim,
    Ollama,
    CustomOpenai,
}

impl ProviderKind {
    pub const ALL: &'static [ProviderKind] = &[
        Self::Openai,
        Self::Anthropic,
        Self::Gemini,
        Self::Openrouter,
        Self::NvidiaNim,
        Self::Ollama,
        Self::CustomOpenai,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::Openrouter => "openrouter",
            Self::NvidiaNim => "nvidia_nim",
            Self::Ollama => "ollama",
            Self::CustomOpenai => "custom_openai",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "openai" => Some(Self::Openai),
            "anthropic" => Some(Self::Anthropic),
            "gemini" => Some(Self::Gemini),
            "openrouter" => Some(Self::Openrouter),
            "nvidia_nim" => Some(Self::NvidiaNim),
            "ollama" => Some(Self::Ollama),
            "custom_openai" => Some(Self::CustomOpenai),
            _ => None,
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Openai => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::Openrouter => "https://openrouter.ai/api/v1",
            Self::NvidiaNim => "https://integrate.api.nvidia.com/v1",
            Self::Ollama => "http://127.0.0.1:11434",
            Self::CustomOpenai => "",
        }
    }

    pub fn requires_api_key(self) -> bool {
        !matches!(self, Self::Ollama | Self::CustomOpenai)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Openai => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Google Gemini",
            Self::Openrouter => "OpenRouter",
            Self::NvidiaNim => "NVIDIA NIM",
            Self::Ollama => "Ollama (Local)",
            Self::CustomOpenai => "Custom OpenAI-Compatible",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderHealth {
    Unknown,
    Healthy,
    Degraded,
    Offline,
    AuthError,
}

impl ProviderHealth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Offline => "offline",
            Self::AuthError => "auth_error",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "healthy" => Self::Healthy,
            "degraded" => Self::Degraded,
            "offline" => Self::Offline,
            "auth_error" => Self::AuthError,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PricingSource {
    Provider,
    Manual,
    CatalogEst,
    Unknown,
}

impl PricingSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Manual => "manual",
            Self::CatalogEst => "catalog_est",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "provider" => Self::Provider,
            "manual" => Self::Manual,
            "catalog_est" => Self::CatalogEst,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRecord {
    pub id: String,
    pub kind: ProviderKind,
    pub display_name: String,
    pub base_url: Option<String>,
    pub secret_ref: Option<String>,
    pub secret_last4: Option<String>,
    pub has_secret: bool,
    pub enabled: bool,
    pub health_status: ProviderHealth,
    pub last_latency_ms: Option<i64>,
    pub last_checked_at: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProviderInput {
    pub kind: ProviderKind,
    pub display_name: String,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProviderInput {
    pub id: String,
    pub display_name: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub clear_api_key: Option<bool>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRecord {
    pub id: String,
    pub provider_id: String,
    pub model_key: String,
    pub display_name: String,
    pub context_window: Option<i64>,
    pub supports_tools: bool,
    pub supports_vision: bool,
    pub supports_reasoning: bool,
    pub supports_streaming: bool,
    pub supports_structured_output: bool,
    pub input_cost_per_mtok: Option<f64>,
    pub output_cost_per_mtok: Option<f64>,
    pub pricing_source: PricingSource,
    pub is_manual: bool,
    pub is_default: bool,
    pub enabled: bool,
    pub discovered_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddManualModelInput {
    pub provider_id: String,
    pub model_key: String,
    pub display_name: String,
    pub context_window: Option<i64>,
    pub supports_tools: bool,
    pub supports_vision: bool,
    pub supports_reasoning: bool,
    pub supports_streaming: bool,
    pub supports_structured_output: bool,
    pub input_cost_per_mtok: Option<f64>,
    pub output_cost_per_mtok: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTestResult {
    pub provider_id: String,
    pub health_status: ProviderHealth,
    pub latency_ms: Option<i64>,
    pub discovered_models: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredModel {
    pub model_key: String,
    pub display_name: String,
    pub context_window: Option<i64>,
    pub supports_tools: bool,
    pub supports_vision: bool,
    pub supports_reasoning: bool,
    pub supports_streaming: bool,
    pub supports_structured_output: bool,
    pub input_cost_per_mtok: Option<f64>,
    pub output_cost_per_mtok: Option<f64>,
    pub pricing_source: PricingSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmImagePart {
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub images: Vec<LlmImagePart>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionRequest {
    pub model_key: String,
    pub messages: Vec<LlmMessage>,
    pub system_prompt: Option<String>,
    pub temperature: Option<f64>,
    pub max_tokens: Option<u32>,
    pub reasoning_mode: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageStats {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_tokens: i64,
    pub confirmed_cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResult {
    pub content: String,
    pub usage: UsageStats,
    pub latency_ms: i64,
    pub duration_ms: i64,
    pub finished_reason: Option<String>,
}

/// Checks if a URL resolves syntactically to a loopback host (safe under local-only mode).
pub fn is_loopback_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    match parsed.host_str() {
        Some("localhost") | Some("127.0.0.1") | Some("::1") | Some("[::1]") => true,
        Some(host) => host.ends_with(".localhost"),
        None => false,
    }
}

pub fn validate_base_url(kind: ProviderKind, raw: &str) -> Result<String, crate::error::AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        let def = kind.default_base_url();
        if def.is_empty() {
            return Err(crate::error::AppError::validation(
                "A base URL is required for custom OpenAI-compatible endpoints",
            ));
        }
        return Ok(def.to_owned());
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| crate::error::AppError::validation(format!("Invalid base URL: {e}")))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(crate::error::AppError::validation(
            "Provider base URL must use http:// or https://",
        ));
    }
    if parsed.host_str().is_none() {
        return Err(crate::error::AppError::validation(
            "Provider base URL must include a host",
        ));
    }
    Ok(trimmed.to_owned())
}
