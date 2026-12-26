//! `rostra inspect` single-pass keyframe snapshot renderer and refined visibility inspector.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use glam::Vec3;
use image::{RgbaImage, codecs::png::PngEncoder};
use rostra_geom::FontRegistry;
use rostra_ir::{BoundsProvider, CameraMode};
use rostra_render::{
    CameraFrameRecord, GpuAssetBank, InspectViewMode, PoseFrameRecord, RenderContext,
    camera_frame_record, project_pose_body18_with_assets, render_3d_passes,
};
use serde::Serialize;

use crate::assets::{LoadedWorkspace, parse_frame_list};
use crate::cli::InspectArgs;
use crate::error::{CliError, CliExit};
use crate::metrics_bridge::{card_only_bank, compute_refined_frame_metrics, render_frame_with_2d};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EntityInspectInfo {
    entity_id: String,
    asset_id: String,
    actor_id: Option<String>,
    visible: bool,
    position: [f32; 3],
    world_bounds_min: Option<[f32; 3]>,
    world_bounds_max: Option<[f32; 3]>,
    visibility_ratio: Option<f32>,
    occluders: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EnrichedInspectReport {
    pub(crate) mode: String,
    pub(crate) backend: String,
    pub(crate) adapter_id: String,
    pub(crate) out_dir: String,
    pub(crate) frames: Vec<EnrichedFrameReport>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EnrichedFrameReport {
    pub(crate) frame: u32,
    pub(crate) shot_id: String,
    pub(crate) views: BTreeMap<String, String>,
    pub(crate) camera: CameraFrameRecord,
    pub(crate) pose: PoseFrameRecord,
    pub(crate) entities: Vec<EntityInspectInfo>,
}

pub fn run(args: InspectArgs) -> Result<CliExit, CliError> {
    let ws = LoadedWorkspace::load(
        &args.scene,
        args.config.as_deref(),
        None,
        args.mode.map(Into::into),
    )?;
    let frames = parse_frame_list(&args.frames)?;
    let out_dir = match args.out_dir.as_deref() {
        Some(p) => ws.resolve_output_path(p)?,
        None => ws
            .sandbox
            .resolve_write(&ws.base_dir.join(".rostra/inspect"))?,
    };
    let payload = inspect_workspace(&ws, &frames, args.views.into(), &out_dir, args.strict_gpu)?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        println!(
            "rostra inspect ({}, backend={}): {} frame(s) -> {}",
            payload.mode,
            payload.backend,
            payload.frames.len(),
            payload.out_dir
        );
    }
    Ok(CliExit::Pass)
}

pub(crate) fn inspect_workspace(
    ws: &LoadedWorkspace,
    frames: &[u32],
    view_mode: InspectViewMode,
    out_dir: &Path,
    strict_gpu: bool,
) -> Result<EnrichedInspectReport, CliError> {
    let out_dir = crate::assets::refuse_symlink_output(&ws.sandbox, out_dir)?;
    fs::create_dir_all(&out_dir).map_err(|e| CliError::io(out_dir.display().to_string(), e))?;
    let out_dir = out_dir.as_path();

    let mut ctx = RenderContext::new_headless(strict_gpu)?;
    let gpu_assets = GpuAssetBank::from_resolved(&ws.bank);
    let card_bank = card_only_bank(&gpu_assets);
    let font_dirs = ws.collect_font_dirs()?;
    let fonts = FontRegistry::new(&font_dirs);

    let mut enriched_frames = Vec::with_capacity(frames.len());
    for &frame_idx in frames {
        let frame = ws
            .timeline
            .frames
            .iter()
            .find(|f| f.frame == frame_idx)
            .ok_or_else(|| {
                CliError::input(format!(
                    "inspect frame {frame_idx} out of range (total={})",
                    ws.timeline.total_frames
                ))
            })?;

        let w = frame.resolution[0];
        let h = frame.resolution[1];
        // Render camera pass once with 3D + 2.5D + pure-2D compositing and reuse for both PNG and metrics.
        let bundle = render_frame_with_2d(
            &mut ctx,
            ws,
            frame,
            &gpu_assets,
            &card_bank,
            &font_dirs,
            &fonts,
            false,
        )?;
        let metrics =
            compute_refined_frame_metrics(frame, &ws.scene, &bundle.fb, &bundle.layer_2d, &ws.bank);
        let cam_fb = bundle.fb;

        let mut views = BTreeMap::new();
        let cam_path = crate::assets::refuse_symlink_output(
            &ws.sandbox,
            &out_dir.join(format!("frame_{frame_idx:06}_camera.png")),
        )?;
        write_rgba_png(&cam_path, w, h, &cam_fb.beauty_rgba)?;
        views.insert("camera".to_owned(), cam_path.display().to_string());

        if view_mode == InspectViewMode::FourView {
            let target = frame.camera.target;
            let dist = (frame.camera.position - target).length().max(1.5);
            let ortho_specs = [
                ("front", target + Vec3::new(0.0, 0.25 * dist, dist), Vec3::Y),
                ("side", target + Vec3::new(dist, 0.25 * dist, 0.0), Vec3::Y),
                (
                    "top",
                    target + Vec3::new(0.0, dist * 1.15, 0.0),
                    Vec3::NEG_Z,
                ),
            ];
            let mut tiles = Vec::with_capacity(4);
            for (name, pos, up) in ortho_specs {
                let mut vf = frame.clone();
                vf.camera.mode = CameraMode::Static;
                vf.camera.position = pos;
                vf.camera.target = target;
                vf.camera.up = up;
                let fb = render_3d_passes(&mut ctx, &vf, &card_bank)?;
                let tile_path = crate::assets::refuse_symlink_output(
                    &ws.sandbox,
                    &out_dir.join(format!("frame_{frame_idx:06}_{name}.png")),
                )?;
                write_rgba_png(&tile_path, w, h, &fb.beauty_rgba)?;
                views.insert(name.to_owned(), tile_path.display().to_string());
                tiles.push(fb.beauty_rgba);
            }
            tiles.push(cam_fb.beauty_rgba);
            let grid = stitch_2x2_rgba(&tiles, w, h);
            let grid_path = crate::assets::refuse_symlink_output(
                &ws.sandbox,
                &out_dir.join(format!("frame_{frame_idx:06}_4view.png")),
            )?;
            write_rgba_png(&grid_path, w * 2, h * 2, &grid)?;
            views.insert("grid".to_owned(), grid_path.display().to_string());
        }

        let entities = frame
            .entities
            .values()
            .map(|e| {
                let bounds = ws.bank.local_bounds(&e.asset_id).map(|b| b.world_aabb(e));
                EntityInspectInfo {
                    entity_id: e.entity_id.clone(),
                    asset_id: e.asset_id.clone(),
                    actor_id: e.actor_id.clone(),
                    visible: e.visible,
                    position: e.position.to_array(),
                    world_bounds_min: bounds.map(|(lo, _)| lo.to_array()),
                    world_bounds_max: bounds.map(|(_, hi)| hi.to_array()),
                    visibility_ratio: metrics.mask_visibility.get(&e.entity_id).copied(),
                    occluders: metrics
                        .mask_occluders
                        .get(&e.entity_id)
                        .cloned()
                        .unwrap_or_default(),
                }
            })
            .collect();

        enriched_frames.push(EnrichedFrameReport {
            frame: frame.frame,
            shot_id: frame.shot_id.clone(),
            views,
            camera: camera_frame_record(frame),
            pose: project_pose_body18_with_assets(frame, &gpu_assets, w, h),
            entities,
        });
    }

    let payload = EnrichedInspectReport {
        mode: view_mode.as_str().to_owned(),
        backend: ctx.backend.as_str().to_owned(),
        adapter_id: ctx.adapter_id,
        out_dir: out_dir.display().to_string(),
        frames: enriched_frames,
    };
    let report_json = serde_json::to_vec_pretty(&payload)?;
    let report_path =
        crate::assets::refuse_symlink_output(&ws.sandbox, &out_dir.join("inspect-report.json"))?;
    fs::write(&report_path, &report_json)
        .map_err(|e| CliError::io(report_path.display().to_string(), e))?;

    Ok(payload)
}

pub(crate) fn write_rgba_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), CliError> {
    crate::assets::check_not_symlink(path)?;
    let img = RgbaImage::from_raw(w, h, rgba.to_vec())
        .ok_or_else(|| CliError::input(format!("invalid RGBA buffer size for {w}x{h}")))?;
    let file = fs::File::create(path).map_err(|e| CliError::io(path.display().to_string(), e))?;
    let encoder = PngEncoder::new(file);
    img.write_with_encoder(encoder)
        .map_err(|e| CliError::input(format!("failed to encode '{}': {e}", path.display())))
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
