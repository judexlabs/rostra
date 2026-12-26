//! `rostra render` incremental sequence renderer with `ffmpeg` pipe and Control Pack export.

use std::path::Path;

use rostra_render::{GpuAssetBank, RenderContext, RenderRequest, render_sequence};

use crate::assets::{LoadedWorkspace, parse_frame_range};
use crate::cli::RenderArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: RenderArgs) -> Result<CliExit, CliError> {
    let ws = LoadedWorkspace::load(
        &args.scene,
        args.config.as_deref(),
        None,
        args.mode.map(Into::into),
    )?;
    let out_path = match args.out.as_deref() {
        Some(p) => ws.resolve_output_path(p)?,
        None => {
            let def = Path::new(&ws.scene.outputs.beauty.path);
            let joined = if def.is_absolute() {
                def.to_path_buf()
            } else {
                ws.base_dir.join(def)
            };
            ws.sandbox.resolve_write(&joined)?
        }
    };
    let control_pack_dir = match args.control_pack.as_deref() {
        Some(p) => Some(ws.resolve_output_path(p)?),
        None if ws.scene.outputs.control_pack.enabled => {
            let def = Path::new(&ws.scene.outputs.control_pack.dir);
            let joined = if def.is_absolute() {
                def.to_path_buf()
            } else {
                ws.base_dir.join(def)
            };
            Some(ws.sandbox.resolve_write(&joined)?)
        }
        None => None,
    };
    let only_frames = match args.only_frames.as_deref() {
        Some(raw) => Some(parse_frame_range(raw)?),
        None => None,
    };
    let cache_dir = ws.cache_dir()?;
    let font_dirs = ws.collect_font_dirs()?;
    let ffmpeg_path = ws.config_ffmpeg_path();
    let gpu_assets = GpuAssetBank::from_resolved(&ws.bank);

    let mut ctx = RenderContext::new_headless(args.strict_gpu)?;
    let summary = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &ws.scene,
            timeline: &ws.timeline,
            assets: &gpu_assets,
            vector_assets: &ws.vector_scenes,
            base_dir: &ws.base_dir,
            out_path: &out_path,
            control_pack_dir: control_pack_dir.as_deref(),
            cache_dir: &cache_dir,
            only_frames,
            no_cache: args.no_cache,
            strict_env: args.strict_env,
            ffmpeg_path: ffmpeg_path.as_deref(),
            font_dirs: &font_dirs,
            compute_metrics: true,
        },
    )?;

    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(CliExit::Pass)
}
