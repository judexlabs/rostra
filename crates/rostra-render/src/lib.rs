//! Headless GPU rendering, 2.5D/2D vector compositing, Control Pack export, and `ffmpeg` piping for Rostra.

mod cache;
mod card_25d;
mod control_pack;
mod device;
mod error;
mod ffmpeg;
mod gpu_mesh;
mod inspect;
mod metrics;
mod pass_2d;
mod pass_beauty;
mod pass_gbuffer;
mod pass_pose;
mod pass_pose_draw;
mod pass_record;
mod pipeline;
mod render_exec;
mod text_2d;
mod types;
mod uniforms;
mod vec2d_draw;

pub use cache::{CachedFrame, frame_cache_dir, load_cached_frame, store_cached_frame};
pub use card_25d::rasterize_25d_card_texture;
pub use control_pack::{
    ControlPackFrameEntry, ControlPackManifest, ControlPackShot, ControlPackWriter,
    write_control_pack,
};
pub use device::RenderContext;
pub use error::{
    ENV_FFMPEG_ERROR_CODE, ENV_FONT_ERROR_CODE, ENV_GPU_ERROR_CODE, RenderBackend, RenderError,
};
pub use ffmpeg::{
    FFMPEG_UNAVAILABLE_REASON, FfmpegPipe, FfmpegResolution, VideoEncodingReport,
    build_ffmpeg_args, resolve_ffmpeg_binary, video_codec_for_path,
};
pub use inspect::{
    InspectFrameReport, InspectReport, InspectViewMode, render_inspect_snapshots,
    render_inspect_snapshots_with_assets,
};
pub use metrics::{
    RenderedContrastSample, RenderedFrameStats, compute_rendered_frame_metrics,
    compute_rendered_frame_metrics_with_layer,
};
pub use pass_2d::{
    Composite2dReport, Evaluated2dLayer, TypographyItem, Vector2dItem, build_evaluated_2d_layer,
    composite_2d_pass, composite_2d_pass_with_report,
};
pub use pass_pose::{
    ActorPoseRecord, BODY_18_KEYPOINTS, BODY_18_LIMBS, CameraFrameRecord, Keypoint2d, Keypoint3d,
    PoseFrameRecord, camera_frame_record, project_pose_body18, project_pose_body18_with_assets,
    render_pose_image_rgb,
};
pub use pipeline::{RenderRequest, RenderSummary, render_sequence};
pub use render_exec::render_3d_passes;
pub use types::{
    CardTexture, CardVertex, FrameBuffers3d, GpuAssetBank, GpuMeshAsset, GpuVertex, Puppet2dPose,
};
