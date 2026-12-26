//! Media rendering and watertight 3D export MCP tool handlers.

use std::fs;
use std::path::Path;

use rostra_geom::{FontRegistry, build_parametric_3d, export_glb, export_obj, export_stl_binary};
use rostra_ir::{AssetSpec, evaluate_timeline};
use rostra_render::{
    GpuAssetBank, RenderContext, RenderRequest, project_pose_body18_with_assets,
    render_pose_image_rgb, render_sequence,
};
use serde_json::{Map, Value, json};

use crate::assets::parse_frame_range;
use crate::commands::inspect::write_rgba_png;
use crate::error::CliError;
use crate::metrics_bridge::{card_only_bank, compute_refined_frame_metrics, render_frame_with_2d};
use crate::sandbox::WorkspaceSandbox;

use super::workspace::{
    ToolFailure, load_mcp_workspace, opt_bool, opt_str, opt_u32, opt_u32_opt, reject_unknown,
    req_str, write_l16_png, write_rgb_png,
};

pub(super) fn tool_render_preview(
    sandbox: &WorkspaceSandbox,
    args: &Map<String, Value>,
) -> Result<Value, ToolFailure> {
    reject_unknown(
        args,
        &[
            "path",
            "scene",
            "configPath",
            "mode",
            "frame",
            "width",
            "height",
            "outDir",
            "strictGpu",
            "strictEnv",
        ],
    )?;
    let mut loaded = load_mcp_workspace(sandbox, args, false)?;
    let frame_idx = opt_u32(args, "frame", 0)?;
    let req_w = opt_u32_opt(args, "width")?;
    let req_h = opt_u32_opt(args, "height")?;
    let strict_gpu = opt_bool(args, "strictGpu", false)?;
    let strict_env = opt_bool(args, "strictEnv", false)?;
    let out_dir = match opt_str(args, "outDir")? {
        Some(raw) => sandbox
            .resolve_write(Path::new(raw))
            .map_err(CliError::from)?,
        None => sandbox
            .resolve_write(&loaded.ws.base_dir.join(".rostra/preview"))
            .map_err(CliError::from)?,
    };
    fs::create_dir_all(&out_dir).map_err(|e| CliError::io(out_dir.display().to_string(), e))?;

    let (orig_w, orig_h) = (
        loaded.ws.scene.project.resolution[0].max(1),
        loaded.ws.scene.project.resolution[1].max(1),
    );
    let (pw, ph) = compute_preview_size(orig_w, orig_h, req_w, req_h)?;
    if [pw, ph] != loaded.ws.scene.project.resolution {
        loaded.ws.scene.project.pixels_per_unit *= (pw as f32) / (orig_w as f32);
        loaded.ws.scene.project.resolution = [pw, ph];
        loaded.ws.timeline =
            evaluate_timeline(&loaded.ws.scene, &loaded.ws.bank).map_err(CliError::from)?;
    }

    let frame = loaded
        .ws
        .timeline
        .frames
        .iter()
        .find(|f| f.frame == frame_idx)
        .ok_or_else(|| {
            CliError::input(format!(
                "preview frame {frame_idx} out of range (total={})",
                loaded.ws.timeline.total_frames
            ))
        })?;
    let mut ctx = RenderContext::new_headless(strict_gpu).map_err(CliError::from)?;
    let gpu_bank = GpuAssetBank::from_resolved(&loaded.ws.bank);
    let card_bank = card_only_bank(&gpu_bank);
    let font_dirs = loaded.ws.collect_font_dirs()?;
    let fonts = FontRegistry::new(&font_dirs);
    let bundle = render_frame_with_2d(
        &mut ctx, &loaded.ws, frame, &gpu_bank, &card_bank, &font_dirs, &fonts, strict_env,
    )?;
    let metrics = compute_refined_frame_metrics(
        frame,
        &loaded.ws.scene,
        &bundle.fb,
        &bundle.layer_2d,
        &loaded.ws.bank,
    );
    let pose = project_pose_body18_with_assets(frame, &gpu_bank, pw, ph);
    let pose_rgb = render_pose_image_rgb(&pose);

    let beauty_p = out_dir.join(format!("frame_{frame_idx:06}_beauty.png"));
    let depth_p = out_dir.join(format!("frame_{frame_idx:06}_depth.png"));
    let mask_p = out_dir.join(format!("frame_{frame_idx:06}_mask.png"));
    let pose_p = out_dir.join(format!("frame_{frame_idx:06}_pose.png"));
    write_rgba_png(&beauty_p, pw, ph, &bundle.fb.beauty_rgba)?;
    write_l16_png(&depth_p, pw, ph, &bundle.fb.depth_u16)?;
    write_rgb_png(&mask_p, pw, ph, &bundle.fb.mask_rgb)?;
    write_rgb_png(&pose_p, pw, ph, &pose_rgb)?;

    Ok(json!({
        "frame": frame_idx,
        "shotId": frame.shot_id,
        "resolution": [pw, ph],
        "backend": ctx.backend.as_str(),
        "adapterId": ctx.adapter_id,
        "paths": {
            "beauty": beauty_p.display().to_string(),
            "depth": depth_p.display().to_string(),
            "mask": mask_p.display().to_string(),
            "pose": pose_p.display().to_string(),
        },
        "metrics": metrics,
    }))
}

pub(super) fn tool_render_video(
    sandbox: &WorkspaceSandbox,
    args: &Map<String, Value>,
) -> Result<Value, ToolFailure> {
    reject_unknown(
        args,
        &[
            "path",
            "scene",
            "configPath",
            "mode",
            "outPath",
            "controlPackDir",
            "cacheDir",
            "onlyFrames",
            "noCache",
            "strictEnv",
            "strictGpu",
        ],
    )?;
    let loaded = load_mcp_workspace(sandbox, args, false)?;
    let out_raw = req_str(args, "outPath")?;
    let out_path = sandbox
        .resolve_write(Path::new(out_raw))
        .map_err(CliError::from)?;
    let cp_dir = match opt_str(args, "controlPackDir")? {
        Some(raw) => Some(
            sandbox
                .resolve_write(Path::new(raw))
                .map_err(CliError::from)?,
        ),
        None if loaded.ws.scene.outputs.control_pack.enabled => {
            let def = Path::new(&loaded.ws.scene.outputs.control_pack.dir);
            let joined = if def.is_absolute() {
                def.to_path_buf()
            } else {
                loaded.ws.base_dir.join(def)
            };
            Some(sandbox.resolve_write(&joined).map_err(CliError::from)?)
        }
        None => None,
    };
    let cache_dir = match opt_str(args, "cacheDir")? {
        Some(raw) => sandbox
            .resolve_write(Path::new(raw))
            .map_err(CliError::from)?,
        None => loaded.ws.cache_dir()?,
    };
    let only_frames = match opt_str(args, "onlyFrames")? {
        Some(raw) => Some(parse_frame_range(raw)?),
        None => None,
    };
    let font_dirs = loaded.ws.collect_font_dirs()?;
    let ffmpeg_path = loaded.ws.config_ffmpeg_path();
    let gpu_assets = GpuAssetBank::from_resolved(&loaded.ws.bank);
    let mut ctx =
        RenderContext::new_headless(opt_bool(args, "strictGpu", false)?).map_err(CliError::from)?;
    let summary = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &loaded.ws.scene,
            timeline: &loaded.ws.timeline,
            assets: &gpu_assets,
            vector_assets: &loaded.ws.vector_scenes,
            base_dir: &loaded.ws.base_dir,
            out_path: &out_path,
            control_pack_dir: cp_dir.as_deref(),
            cache_dir: &cache_dir,
            only_frames,
            no_cache: opt_bool(args, "noCache", false)?,
            strict_env: opt_bool(args, "strictEnv", false)?,
            ffmpeg_path: ffmpeg_path.as_deref(),
            font_dirs: &font_dirs,
            compute_metrics: true,
        },
    )
    .map_err(CliError::from)?;
    Ok(serde_json::to_value(summary).map_err(CliError::from)?)
}

pub(super) fn tool_export_model(
    sandbox: &WorkspaceSandbox,
    args: &Map<String, Value>,
) -> Result<Value, ToolFailure> {
    reject_unknown(
        args,
        &["path", "scene", "configPath", "mode", "assetId", "outPath"],
    )?;
    let loaded = load_mcp_workspace(sandbox, args, false)?;
    let asset_id = req_str(args, "assetId")?;
    let out_path = sandbox
        .resolve_write(Path::new(req_str(args, "outPath")?))
        .map_err(CliError::from)?;
    let asset = loaded
        .ws
        .scene
        .assets
        .iter()
        .find(|a| a.id() == asset_id)
        .ok_or_else(|| CliError::input(format!("missing asset '{asset_id}'")))?;
    let mesh = match asset {
        AssetSpec::Parametric3d(spec) => build_parametric_3d(spec).map_err(CliError::from)?.mesh,
        AssetSpec::StylizedHumanoid(_) | AssetSpec::GltfVrm(_) => loaded
            .ws
            .bank
            .characters
            .get(asset_id)
            .map(|c| c.mesh.clone())
            .ok_or_else(|| CliError::input(format!("character '{asset_id}' failed to load")))?,
        _ => {
            return Err(
                CliError::input(format!("asset '{asset_id}' is not a 3D mesh asset")).into(),
            );
        }
    };
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "glb" => export_glb(&mesh, &out_path).map_err(CliError::from)?,
        "stl" => export_stl_binary(&mesh, &out_path).map_err(CliError::from)?,
        "obj" => export_obj(&mesh, &out_path).map_err(CliError::from)?,
        _ => {
            return Err(CliError::input(format!(
                "unsupported model export extension '.{ext}' (expected .glb, .stl, or .obj)"
            ))
            .into());
        }
    }
    Ok(json!({
        "assetId": asset_id,
        "outPath": out_path.display().to_string(),
        "format": ext,
        "triangles": mesh.triangle_count(),
    }))
}

fn compute_preview_size(
    orig_w: u32,
    orig_h: u32,
    req_w: Option<u32>,
    req_h: Option<u32>,
) -> Result<(u32, u32), ToolFailure> {
    let check = |v: u32, label: &str| {
        if (1..=4096).contains(&v) {
            Ok(v)
        } else {
            Err(ToolFailure::msg(format!("{label} must be in 1..=4096")))
        }
    };
    match (req_w, req_h) {
        (Some(w), Some(h)) => Ok((check(w, "width")?, check(h, "height")?)),
        (Some(w), None) => {
            let w = check(w, "width")?;
            let h =
                (((orig_h as f64) * (w as f64) / (orig_w as f64)).round() as u32).clamp(1, 4096);
            Ok((w, h))
        }
        (None, Some(h)) => {
            let h = check(h, "height")?;
            let w =
                (((orig_w as f64) * (h as f64) / (orig_h as f64)).round() as u32).clamp(1, 4096);
            Ok((w, h))
        }
        (None, None) => {
            let max_side = orig_w.max(orig_h);
            if max_side <= 480 {
                Ok((orig_w, orig_h))
            } else {
                let s = 480.0 / (max_side as f64);
                Ok((
                    ((orig_w as f64) * s).round().max(1.0) as u32,
                    ((orig_h as f64) * s).round().max(1.0) as u32,
                ))
            }
        }
    }
}
