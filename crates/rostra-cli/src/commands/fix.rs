//! `rostra fix` conservative auto-fixer (dry-run by default; requires `--write` to save).

use std::fs;

use rostra_gate::{GateInput, ReportFormat, fix_scene, format_report};
use serde_json::json;

use crate::assets::{LoadedWorkspace, sample_rendered_metrics};
use crate::cli::FixArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: FixArgs) -> Result<CliExit, CliError> {
    let ws = LoadedWorkspace::load(
        &args.scene,
        args.config.as_deref(),
        args.profile.map(Into::into),
        args.mode.map(Into::into),
    )?;
    let rendered = if args.static_only {
        None
    } else {
        Some(sample_rendered_metrics(
            &ws,
            1,
            args.strict_gpu,
            args.strict_env,
        )?)
    };

    let mut input = GateInput::new(&ws.scene, &ws.config, &ws.timeline);
    input.assets = Some(&ws.bank);
    input.base_dir = Some(&ws.base_dir);
    input.rendered_frames = rendered.as_deref();

    let result = fix_scene(&ws.scene, &input);
    let should_write = args.write && !args.dry_run;
    if should_write && !result.applied_fixes.is_empty() {
        let out_path = ws.sandbox.resolve_write(&ws.scene_path)?;
        let mut value = serde_json::to_value(&result.fixed_scene)?;
        strip_null_fields(&mut value);
        let serialized = serde_json::to_string_pretty(&value)? + "\n";
        let _validated = rostra_ir::parse_scene_json(&serialized)?;
        fs::write(&out_path, serialized)
            .map_err(|e| CliError::io(out_path.display().to_string(), e))?;
    }

    let fmt: ReportFormat = args.format.into();
    match fmt {
        ReportFormat::Json => {
            let payload = json!({
                "written": should_write && !result.applied_fixes.is_empty(),
                "dryRun": !should_write,
                "appliedFixes": result.applied_fixes,
                "report": result.after_report,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        ReportFormat::Compact => {
            let mode_tag = if should_write { "write" } else { "dry-run" };
            println!(
                "rostra fix ({mode_tag}): {} deterministic fix(es)",
                result.applied_fixes.len()
            );
            for fix in &result.applied_fixes {
                println!(
                    "  [FIX] {} ({}): {}",
                    fix.rule_id,
                    fix.entities.join(","),
                    fix.description
                );
            }
            print!("{}", format_report(&result.after_report, fmt)?);
        }
        ReportFormat::Sarif => {
            print!("{}", format_report(&result.after_report, fmt)?);
        }
    }

    if result.after_report.error_count > 0 {
        Ok(CliExit::GateFail)
    } else {
        Ok(CliExit::Pass)
    }
}

pub(crate) fn strip_null_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            for v in map.values_mut() {
                strip_null_fields(v);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                strip_null_fields(item);
            }
        }
        _ => {}
    }
}
