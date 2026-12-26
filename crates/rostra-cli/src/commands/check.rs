//! `rostra check` deterministic gate runner with rendered-layer visibility and contrast sampling.

use rostra_gate::{GateInput, check_scene, format_report};

use crate::assets::{LoadedWorkspace, sample_rendered_metrics, scene_requires_ffmpeg_for_audio};
use crate::cli::CheckArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: CheckArgs) -> Result<CliExit, CliError> {
    let ws = LoadedWorkspace::load(
        &args.scene,
        args.config.as_deref(),
        args.profile.map(Into::into),
        args.mode.map(Into::into),
    )?;
    if args.sample_step == 0 {
        return Err(CliError::input("--sample-step must be >= 1"));
    }

    if args.strict_env && scene_requires_ffmpeg_for_audio(&ws.scene) {
        let _ = rostra_render::resolve_ffmpeg_binary(ws.config_ffmpeg_path().as_deref(), true)?;
    }

    let rendered = if args.static_only {
        None
    } else {
        Some(sample_rendered_metrics(
            &ws,
            args.sample_step,
            args.strict_gpu,
            args.strict_env,
        )?)
    };

    let mut input = GateInput::new(&ws.scene, &ws.config, &ws.timeline);
    input.assets = Some(&ws.bank);
    input.base_dir = Some(&ws.base_dir);
    input.rendered_frames = rendered.as_deref();

    let report = check_scene(&input);
    let formatted = format_report(&report, args.format.into())?;
    print!("{formatted}");

    let exceeds_warnings = args
        .max_warnings
        .is_some_and(|limit| report.warn_count > limit);
    if report.error_count > 0 || exceeds_warnings {
        Ok(CliExit::GateFail)
    } else {
        Ok(CliExit::Pass)
    }
}
