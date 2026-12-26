//! `rostra export-model` and `rostra export-scene` watertight 3D exporters.

use rostra_geom::{
    build_parametric_3d, export_glb, export_obj, export_scene_glb, export_stl_binary,
};
use rostra_ir::AssetSpec;

use crate::assets::LoadedWorkspace;
use crate::cli::{ExportModelArgs, ExportSceneArgs};
use crate::error::{CliError, CliExit};

pub fn run_model(args: ExportModelArgs) -> Result<CliExit, CliError> {
    let ws = LoadedWorkspace::load(
        &args.scene,
        args.config.as_deref(),
        None,
        args.mode.map(Into::into),
    )?;
    let out_path = ws.resolve_output_path(&args.out)?;

    let asset = ws
        .scene
        .assets
        .iter()
        .find(|a| a.id() == args.asset)
        .ok_or_else(|| CliError::input(format!("missing asset '{}'", args.asset)))?;

    let mesh = match asset {
        AssetSpec::Parametric3d(spec) => build_parametric_3d(spec)?.mesh,
        AssetSpec::StylizedHumanoid(_) | AssetSpec::GltfVrm(_) => ws
            .bank
            .characters
            .get(&args.asset)
            .map(|c| c.mesh.clone())
            .ok_or_else(|| CliError::input(format!("character '{}' failed to load", args.asset)))?,
        _ => {
            return Err(CliError::input(format!(
                "asset '{}' is not a 3D mesh asset",
                args.asset
            )));
        }
    };

    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "glb" => export_glb(&mesh, &out_path)?,
        "stl" => export_stl_binary(&mesh, &out_path)?,
        "obj" => export_obj(&mesh, &out_path)?,
        _ => {
            return Err(CliError::input(format!(
                "unsupported model export extension '.{ext}' (expected .glb, .stl, or .obj)"
            )));
        }
    }

    println!(
        "Exported '{}' -> {} ({} triangles)",
        args.asset,
        out_path.display(),
        mesh.triangle_count()
    );
    Ok(CliExit::Pass)
}

pub fn run_scene(args: ExportSceneArgs) -> Result<CliExit, CliError> {
    let ws = LoadedWorkspace::load(
        &args.scene,
        args.config.as_deref(),
        None,
        args.mode.map(Into::into),
    )?;
    let out_path = ws.resolve_output_path(&args.out)?;
    export_scene_glb(&ws.timeline, &ws.bank, &out_path)?;
    println!(
        "Exported scene ({} frames) -> {}",
        ws.timeline.total_frames,
        out_path.display()
    );
    Ok(CliExit::Pass)
}
