//! Keyframe `camera` and `4view` snapshot renderer for `rostra inspect`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use glam::Vec3;
use rostra_ir::{CameraMode, EvaluatedTimeline};
use serde::{Deserialize, Serialize};

use crate::cache::write_rgba8_png;
use crate::device::RenderContext;
use crate::error::RenderError;
use crate::pass_pose::{
    CameraFrameRecord, PoseFrameRecord, camera_frame_record, project_pose_body18_with_assets,
};
use crate::render_exec::render_3d_passes;
use crate::types::GpuAssetBank;

/// Snapshot camera mode for `rostra inspect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InspectViewMode {
    Camera,
    FourView,
}

impl InspectViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::FourView => "4view",
        }
    }
}

/// Per-frame output entry recorded inside `inspect-report.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectFrameReport {
    pub frame: u32,
    pub shot_id: String,
    pub views: BTreeMap<String, String>,
    pub visible_entities: Vec<String>,
    pub camera: CameraFrameRecord,
    pub pose: PoseFrameRecord,
}

/// Complete report emitted by [`render_inspect_snapshots`] / [`render_inspect_snapshots_with_assets`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectReport {
    pub mode: String,
    pub backend: String,
    pub adapter_id: String,
    pub frames: Vec<InspectFrameReport>,
}

/// Render keyframe snapshots with an empty asset bank (matches Task 8 interface contract).
pub fn render_inspect_snapshots(
    ctx: &mut RenderContext,
    scene: &EvaluatedTimeline,
    frames: &[u32],
    mode: InspectViewMode,
    out_dir: &Path,
) -> Result<InspectReport, RenderError> {
    let empty = GpuAssetBank::new();
    render_inspect_snapshots_with_assets(ctx, scene, &empty, frames, mode, out_dir)
}

/// Render keyframe `camera` or `4view` (`front`, `side`, `top`, `perspective` + `2x2` sheet)
/// snapshots using full 3D/2.5D assets and write `inspect-report.json`.
pub fn render_inspect_snapshots_with_assets(
    ctx: &mut RenderContext,
    scene: &EvaluatedTimeline,
    assets: &GpuAssetBank,
    frames: &[u32],
    mode: InspectViewMode,
    out_dir: &Path,
) -> Result<InspectReport, RenderError> {
    fs::create_dir_all(out_dir)?;
    let mut report_frames = Vec::new();
    let targets: Vec<u32> = if frames.is_empty() {
        scene
            .frames
            .first()
            .map(|f| vec![f.frame])
            .unwrap_or_default()
    } else {
        frames.to_vec()
    };

    for frame_idx in targets {
        let Some(frame) = scene.frames.iter().find(|f| f.frame == frame_idx) else {
            return Err(RenderError::InvalidInput(format!(
                "inspect frame {frame_idx} out of range (total={})",
                scene.total_frames
            )));
        };
        let mut views = BTreeMap::new();
        let w = frame.resolution[0];
        let h = frame.resolution[1];

        match mode {
            InspectViewMode::Camera => {
                let fb = render_3d_passes(ctx, frame, assets)?;
                let path = out_dir.join(format!("frame_{frame_idx:06}_camera.png"));
                write_rgba8_png(&path, w, h, &fb.beauty_rgba)?;
                views.insert("camera".to_owned(), path.display().to_string());
            }
            InspectViewMode::FourView => {
                let target = frame.camera.target;
                let dist = (frame.camera.position - target).length().max(1.5);
                let specs = [
                    ("front", target + Vec3::new(0.0, 0.25 * dist, dist), Vec3::Y),
                    ("side", target + Vec3::new(dist, 0.25 * dist, 0.0), Vec3::Y),
                    (
                        "top",
                        target + Vec3::new(0.0, dist * 1.15, 0.0),
                        Vec3::NEG_Z,
                    ),
                    ("camera", frame.camera.position, frame.camera.up),
                ];
                let mut tiles = Vec::with_capacity(4);
                for (name, pos, up) in specs {
                    let mut view_frame = frame.clone();
                    view_frame.camera.mode = if name == "camera" {
                        frame.camera.mode
                    } else {
                        CameraMode::Static
                    };
                    view_frame.camera.position = pos;
                    view_frame.camera.target = target;
                    view_frame.camera.up = up;
                    let fb = render_3d_passes(ctx, &view_frame, assets)?;
                    let tile_path = out_dir.join(format!("frame_{frame_idx:06}_{name}.png"));
                    write_rgba8_png(&tile_path, w, h, &fb.beauty_rgba)?;
                    views.insert(name.to_owned(), tile_path.display().to_string());
                    tiles.push(fb.beauty_rgba);
                }
                let grid_rgba = stitch_2x2_rgba(&tiles, w, h);
                let grid_path = out_dir.join(format!("frame_{frame_idx:06}_4view.png"));
                write_rgba8_png(&grid_path, w * 2, h * 2, &grid_rgba)?;
                views.insert("grid".to_owned(), grid_path.display().to_string());
            }
        }

        let visible_entities = frame
            .entities
            .values()
            .filter(|e| e.visible)
            .map(|e| e.entity_id.clone())
            .collect();
        let camera = camera_frame_record(frame);
        let pose = project_pose_body18_with_assets(frame, assets, w, h);
        report_frames.push(InspectFrameReport {
            frame: frame.frame,
            shot_id: frame.shot_id.clone(),
            views,
            visible_entities,
            camera,
            pose,
        });
    }

    let report = InspectReport {
        mode: mode.as_str().to_owned(),
        backend: ctx.backend.as_str().to_owned(),
        adapter_id: ctx.adapter_id.clone(),
        frames: report_frames,
    };
    let json = serde_json::to_vec_pretty(&report)?;
    fs::write(out_dir.join("inspect-report.json"), json)?;
    Ok(report)
}

fn stitch_2x2_rgba(tiles: &[Vec<u8>], w: u32, h: u32) -> Vec<u8> {
    let gw = (w * 2) as usize;
    let gh = (h * 2) as usize;
    let tw = w as usize;
    let th = h as usize;
    let mut out = vec![0u8; gw * gh * 4];
    for (ti, tile) in tiles.iter().take(4).enumerate() {
        let ox = (ti % 2) * tw;
        let oy = (ti / 2) * th;
        for y in 0..th {
            let src_start = y * tw * 4;
            let dst_start = ((oy + y) * gw + ox) * 4;
            let row_bytes = tw * 4;
            if src_start + row_bytes <= tile.len() && dst_start + row_bytes <= out.len() {
                out[dst_start..dst_start + row_bytes]
                    .copy_from_slice(&tile[src_start..src_start + row_bytes]);
            }
        }
    }
    out
}
