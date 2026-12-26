//! Error types and backend descriptors for headless `rostra-render`.

use thiserror::Error;

/// Stable environment error code emitted when `--strict-gpu` finds no hardware GPU adapter.
pub const ENV_GPU_ERROR_CODE: &str = "RST-ENV-002";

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

/// Errors produced by device setup, 2.5D card rasterization, and 3D render passes.
#[derive(Debug, Error)]
pub enum RenderError {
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
}
