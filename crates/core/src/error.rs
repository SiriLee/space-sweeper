//! Error envelope shared across the engine boundary.
//!
//! The engine never returns a half-human English sentence for display: UI text
//! lives in locale files and is selected by `code`. `message` is a developer
//! diagnostic that is safe to log, not to render.

use serde::{Deserialize, Serialize};

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[error("{code}: {message}")]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("internal", message)
    }

    pub fn io(context: impl AsRef<str>, error: &std::io::Error) -> Self {
        Self::new("io_error", format!("{}: {}", context.as_ref(), error))
    }

    pub fn rule(rule_id: &str, field: &str, message: impl AsRef<str>) -> Self {
        Self::new(
            "rules_invalid",
            format!("rule {rule_id}, field {field}: {}", message.as_ref()),
        )
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::new("io_error", error.to_string())
    }
}
