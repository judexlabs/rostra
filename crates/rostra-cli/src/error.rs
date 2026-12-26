//! Error classification and deterministic CLI exit-code mapping (`0`/`1`/`2`).

use std::process::ExitCode;

use rostra_gate::GateError;
use rostra_geom::GeomError;
use rostra_ir::IrError;
use rostra_render::RenderError;
use thiserror::Error;

use crate::sandbox::SandboxError;

/// Deterministic process exit codes specified in Spec §8.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliExit {
    /// Gate passed and command succeeded.
    Pass = 0,
    /// Gate reported errors, exceeded `--max-warnings`, or watertight export gate rejected output.
    GateFail = 1,
    /// Parse error, missing asset, strict-env/gpu error, governance violation, or sandbox escape.
    EnvOrInput = 2,
}

impl CliExit {
    /// Convert into `std::process::ExitCode`.
    pub fn into_process_code(self) -> ExitCode {
        ExitCode::from(self as u8)
    }
}

/// Top-level error type produced by CLI subcommands and shared workspace loaders.
#[derive(Debug, Error)]
pub enum CliError {
    /// Deterministic gate/export rejection mapped to exit code `1`.
    #[error("{0}")]
    Gate(String),
    /// Input, missing asset, environment, governance, or security error mapped to exit code `2`.
    #[error("{0}")]
    EnvOrInput(String),
    #[error(transparent)]
    Ir(#[from] IrError),
    #[error(transparent)]
    Geom(#[from] GeomError),
    #[error(transparent)]
    GateFormat(#[from] GateError),
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    #[error("io error for '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

impl CliError {
    /// Map this error to the contract exit code (`1` or `2`).
    pub fn exit_code(&self) -> CliExit {
        match self {
            Self::Gate(_) => CliExit::GateFail,
            Self::Geom(GeomError::NonManifold { .. }) => CliExit::GateFail,
            Self::EnvOrInput(_)
            | Self::Ir(_)
            | Self::Geom(_)
            | Self::GateFormat(_)
            | Self::Render(_)
            | Self::Sandbox(_)
            | Self::Io { .. }
            | Self::Json(_) => CliExit::EnvOrInput,
        }
    }

    /// Construct an exit-2 error with a specific message.
    pub fn input(msg: impl Into<String>) -> Self {
        Self::EnvOrInput(msg.into())
    }

    /// Construct an exit-1 gate/export failure error.
    pub fn gate(msg: impl Into<String>) -> Self {
        Self::Gate(msg.into())
    }

    /// Attach a file path to an `std::io::Error`.
    pub fn io(path: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
