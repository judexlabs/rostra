//! Headless GPU rendering, 2.5D/2D vector compositing, and multi-AOV frame buffers for Rostra.

mod card_25d;
mod device;
mod error;
mod gpu_mesh;
mod pass_beauty;
mod pass_gbuffer;
mod pass_record;
mod render_exec;
mod types;
mod uniforms;

pub use card_25d::rasterize_25d_card_texture;
pub use device::RenderContext;
pub use error::{ENV_GPU_ERROR_CODE, RenderBackend, RenderError};
pub use render_exec::render_3d_passes;
pub use types::{
    CardTexture, CardVertex, FrameBuffers3d, GpuAssetBank, GpuMeshAsset, GpuVertex, Puppet2dPose,
};
