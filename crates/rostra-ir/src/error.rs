use std::path::PathBuf;

use thiserror::Error;

/// Error type returned by `rostra-ir` parsing, governance, and timeline evaluation.
#[derive(Debug, Error)]
pub enum IrError {
    /// Malformed JSON, unsupported `schemaVersion`, or invalid Scene IR contract.
    #[error("[{code}] {message}")]
    Parse { code: &'static str, message: String },
    /// Malformed `rostra.toml` or governance rule violation.
    #[error("[{code}] {message}")]
    Config { code: &'static str, message: String },
    /// Invalid timeline duration, fps, or shot specification.
    #[error("[{code}] {message}")]
    Timeline { code: &'static str, message: String },
    /// Filesystem read/write failure while loading IR or config.
    #[error("[RST-IO-001] failed to read {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl IrError {
    /// Stable diagnostic code suitable for CLI/MCP reporting.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Parse { code, .. } | Self::Config { code, .. } | Self::Timeline { code, .. } => {
                code
            }
            Self::Io { .. } => "RST-IO-001",
        }
    }

    pub(crate) fn parse(message: impl Into<String>) -> Self {
        Self::Parse {
            code: "RST-PARSE-001",
            message: message.into(),
        }
    }

    pub(crate) fn config(message: impl Into<String>) -> Self {
        Self::Config {
            code: "RST-CONFIG-001",
            message: message.into(),
        }
    }

    pub(crate) fn governance(message: impl Into<String>) -> Self {
        Self::Config {
            code: "RST-GOV-001",
            message: message.into(),
        }
    }

    pub(crate) fn timeline(message: impl Into<String>) -> Self {
        Self::Timeline {
            code: "RST-TIME-001",
            message: message.into(),
        }
    }
}
