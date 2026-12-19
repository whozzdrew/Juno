use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// Canonical error categories surfaced across Rust services and typed TS IPC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    Configuration,
    Security,
    Permission,
    Approval,
    Platform,
    Validation,
    NotFound,
    Network,
    RateLimit,
    ControlFlow,
    Storage,
    Internal,
}

/// Canonical error codes matching `PROJECT.md` interface contracts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ErrorCode {
    ProviderNotConfigured,
    SecretMissing,
    PermissionDenied,
    ApprovalRequired,
    UnsupportedPlatform,
    Validation,
    NotFound,
    Network,
    RateLimited,
    Cancelled,
    Timeout,
    Internal,
}

/// Structured error envelope returned over IPC — never leaks raw panics or secrets.
#[derive(Debug, Clone, Serialize, Deserialize, Error)]
#[error("[{code:?}] {message}")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub category: ErrorCategory,
    pub recoverable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(
        code: ErrorCode,
        category: ErrorCategory,
        message: impl Into<String>,
        recoverable: bool,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            category,
            recoverable,
            details: None,
        }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn provider_not_configured(msg: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::ProviderNotConfigured,
            ErrorCategory::Configuration,
            msg,
            true,
        )
    }

    pub fn secret_missing(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::SecretMissing, ErrorCategory::Security, msg, true)
    }

    pub fn permission_denied(msg: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::PermissionDenied,
            ErrorCategory::Permission,
            msg,
            true,
        )
    }

    pub fn approval_required(msg: impl Into<String>, approval_id: Option<&str>) -> Self {
        let mut err = Self::new(
            ErrorCode::ApprovalRequired,
            ErrorCategory::Approval,
            msg,
            true,
        );
        if let Some(id) = approval_id {
            err.details = Some(serde_json::json!({ "approval_id": id }));
        }
        err
    }

    pub fn unsupported_platform(msg: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::UnsupportedPlatform,
            ErrorCategory::Platform,
            msg,
            false,
        )
    }

    pub fn validation(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::Validation, ErrorCategory::Validation, msg, true)
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, ErrorCategory::NotFound, msg, false)
    }

    pub fn network(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::Network, ErrorCategory::Network, msg, true)
    }

    pub fn rate_limited(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::RateLimited, ErrorCategory::RateLimit, msg, true)
    }

    pub fn cancelled(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::Cancelled, ErrorCategory::ControlFlow, msg, true)
    }

    pub fn timeout(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::Timeout, ErrorCategory::ControlFlow, msg, true)
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, ErrorCategory::Internal, msg, false)
    }

    pub fn storage(msg: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, ErrorCategory::Storage, msg, true)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        AppError::storage(format!("Database error: {err}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::storage(format!("Filesystem error: {err}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::validation(format!("JSON serialization error: {err}"))
    }
}
