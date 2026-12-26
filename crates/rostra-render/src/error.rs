//! Error types and backend descriptors for headless `rostra-render`.

use thiserror::Error;

/// Stable environment error code emitted when `--strict-env` finds no usable `ffmpeg`.
pub const ENV_FFMPEG_ERROR_CODE: &str = "RST-ENV-001";

/// Stable environment error code emitted when `--strict-gpu` finds no hardware GPU adapter.
pub const ENV_GPU_ERROR_CODE: &str = "RST-ENV-002";

/// Stable environment error code re-exported from `rostra-geom` for strict font resolution.
pub use rostra_geom::ENV_FONT_ERROR_CODE;

/// Active rendering backend selected during headless initialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderBackend {
    /// Physical hardware GPU adapter (Metal, Vulkan, or DirectX 12) paired with `vello_hybrid`.
    Hardware,
    /// CPU software adapter fallback paired with `vello_cpu`.
    Software,
}

impl RenderBackend {
    /// Canonical lowercase identifier written into manifests and reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hardware => "hardware",
            Self::Software => "software",
        }
    }
}

/// Errors produced by device setup, 2.5D/2D rasterization, encoding, cache, and Control Pack IO.
#[derive(Debug, Error)]
pub enum RenderError {
    /// Missing or unusable `ffmpeg` binary (under `strict_env`).
    #[error("{code}: {message}")]
    EnvFfmpeg { code: &'static str, message: String },
    /// Missing hardware GPU adapter (under `strict_gpu`) or no usable adapter at all.
    #[error("{code}: {message}")]
    EnvGpu { code: &'static str, message: String },
    /// Failed to request a `wgpu::Device` or `wgpu::Queue`.
    #[error("failed to create wgpu device: {0}")]
    DeviceCreation(String),
    /// Invalid render dimensions, camera parameters, or asset input.
    #[error("invalid render input: {0}")]
    InvalidInput(String),
    /// `vello_hybrid` GPU 2D rasterizer error.
    #[error("vello_hybrid render error: {0}")]
    VelloHybrid(String),
    /// Puppet variant resolution error.
    #[error("puppet 2d error: {0}")]
    Puppet(String),
    /// GPU buffer mapping or polling failure during texture readback.
    #[error("gpu readback failed: {0}")]
    Readback(String),
    /// `ffmpeg` pipe or process execution error.
    #[error("ffmpeg error: {0}")]
    Ffmpeg(String),
    /// PNG encoding or decoding failure.
    #[error("image error: {0}")]
    Image(String),
    /// Filesystem IO failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization or deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    /// Scene IR evaluation error.
    #[error("ir error: {0}")]
    Ir(#[from] rostra_ir::IrError),
    /// Geometry or font resolution error.
    #[error("geometry/font error: {0}")]
    Geom(#[from] rostra_geom::GeomError),
}
