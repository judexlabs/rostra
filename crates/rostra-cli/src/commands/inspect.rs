//! `rostra inspect` keyframe snapshot renderer and entity bounds/visibility inspector.

use std::collections::BTreeMap;
use std::path::Path;

use rostra_ir::BoundsProvider;
use rostra_render::{
    GpuAssetBank, RenderContext, compute_rendered_frame_metrics, render_3d_passes,
    render_inspect_snapshots_with_assets,
};
use serde::Serialize;

use crate::assets::{LoadedWorkspace, card_only_bank, parse_frame_list};
use crate::cli::InspectArgs;
use crate::error::{CliError, CliExit};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EntityInspectInfo {
    entity_id: String,
    asset_id: String,
    actor_id: Option<String>,
    visible: bool,
    position: [f32; 3],
    world_bounds_min: Option<[f32; 3]>,
    world_bounds_max: Option<[f32; 3]>,
    visibility_ratio: Option<f32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EnrichedFrameReport {
    frame: u32,
    shot_id: String,
    views: BTreeMap<String, String>,
    camera: rostra_render::CameraFrameRecord,
    pose: rostra_render::PoseFrameRecord,
    entities: Vec<EntityInspectInfo>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EnrichedInspectReport {
    mode: String,
    backend: String,
    adapter_id: String,
    out_dir: String,
    frames: Vec<EnrichedFrameReport>,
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

    let mut ctx = RenderContext::new_headless(args.strict_gpu)?;
    let gpu_assets = GpuAssetBank::from_resolved(&ws.bank);
    let base_report = render_inspect_snapshots_with_assets(
        &mut ctx,
        &ws.timeline,
        &gpu_assets,
        &frames,
        args.views.into(),
        &out_dir,
    )?;

    let mut enriched_frames = Vec::with_capacity(base_report.frames.len());
    for rf in base_report.frames {
        let mut vis_map = BTreeMap::new();
        let eval_frame = ws.timeline.frames.iter().find(|f| f.frame == rf.frame);
        if let Some(frame) = eval_frame
            && let Ok(fb) = render_3d_passes(&mut ctx, frame, &card_only_bank(&gpu_assets))
        {
            let stats = compute_rendered_frame_metrics(frame, &fb.beauty_rgba, &fb.mask_rgb, None);
            vis_map = stats.mask_visibility;
        }
        let entities = eval_frame
            .map(|frame| {
                frame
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
                            visibility_ratio: vis_map.get(&e.entity_id).copied(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        enriched_frames.push(EnrichedFrameReport {
            frame: rf.frame,
            shot_id: rf.shot_id,
            views: rf.views,
            camera: rf.camera,
            pose: rf.pose,
            entities,
        });
    }

    let payload = EnrichedInspectReport {
        mode: base_report.mode,
        backend: base_report.backend,
        adapter_id: base_report.adapter_id,
        out_dir: Path::new(&out_dir).display().to_string(),
        frames: enriched_frames,
    };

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
