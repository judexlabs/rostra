//! Implementations of the 8 workspace-sandboxed MCP tools (Spec §8.3).

use std::fs;
use std::path::Path;

use rostra_gate::{GateInput, check_scene, fix_scene, lookup_rule, rule_catalog};
use rostra_ir::{ProfileId, default_rule_severity, parse_scene_json};
use rostra_render::{InspectViewMode, resolve_ffmpeg_binary};
use serde_json::{Map, Value, json};

use crate::assets::sample_rendered_metrics;
use crate::commands::fix::strip_null_fields;
use crate::commands::inspect::inspect_workspace;
use crate::error::CliError;
use crate::sandbox::WorkspaceSandbox;

use super::tools_media::{tool_export_model, tool_render_preview, tool_render_video};
pub use super::workspace::ToolFailure;
use super::workspace::{
    load_mcp_workspace, opt_bool, opt_str, opt_u32, parse_frames_array, parse_profile_arg,
    reject_unknown, req_str,
};

/// Dispatch one MCP `tools/call` invocation under the bound [`WorkspaceSandbox`].
pub fn dispatch_tool(
    sandbox: &WorkspaceSandbox,
    name: &str,
    args: &Map<String, Value>,
) -> Result<Value, ToolFailure> {
    match name {
        "rostra_check" => tool_check(sandbox, args),
        "rostra_fix" => tool_fix(sandbox, args),
        "rostra_inspect" => tool_inspect(sandbox, args),
        "rostra_render_preview" => tool_render_preview(sandbox, args),
        "rostra_render_video" => tool_render_video(sandbox, args),
        "rostra_export_model" => tool_export_model(sandbox, args),
        "rostra_explain_rule" => tool_explain_rule(args),
        "rostra_list_rules" => tool_list_rules(args),
        _ => Err(ToolFailure::msg(format!("unknown tool `{name}`"))),
    }
}

fn tool_check(sandbox: &WorkspaceSandbox, args: &Map<String, Value>) -> Result<Value, ToolFailure> {
    reject_unknown(
        args,
        &[
            "path",
            "scene",
            "profile",
            "configPath",
            "mode",
            "staticOnly",
            "sampleStep",
            "strictGpu",
            "strictEnv",
        ],
    )?;
    let loaded = load_mcp_workspace(sandbox, args, true)?;
    let static_only = opt_bool(args, "staticOnly", false)?;
    let strict_gpu = opt_bool(args, "strictGpu", false)?;
    let strict_env = opt_bool(args, "strictEnv", false)?;
    let sample_step = opt_u32(args, "sampleStep", 1)?;
    if sample_step == 0 {
        return Err(ToolFailure::msg("sampleStep must be >= 1"));
    }
    if strict_env && loaded.ws.scene.project.audio_track.is_some() {
        let _ = resolve_ffmpeg_binary(loaded.ws.config_ffmpeg_path().as_deref(), true)
            .map_err(CliError::from)?;
    }
    let rendered = if static_only {
        None
    } else {
        Some(sample_rendered_metrics(
            &loaded.ws,
            sample_step,
            strict_gpu,
            strict_env,
        )?)
    };
    let mut input = GateInput::new(&loaded.ws.scene, &loaded.ws.config, &loaded.ws.timeline);
    input.assets = Some(&loaded.ws.bank);
    input.base_dir = Some(&loaded.ws.base_dir);
    input.rendered_frames = rendered.as_deref();
    let report = check_scene(&input);
    let mut val = serde_json::to_value(&report).map_err(CliError::from)?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "exitCode".to_owned(),
            json!(if report.error_count > 0 { 1 } else { 0 }),
        );
        obj.insert("passed".to_owned(), json!(report.error_count == 0));
    }
    Ok(val)
}

fn tool_fix(sandbox: &WorkspaceSandbox, args: &Map<String, Value>) -> Result<Value, ToolFailure> {
    reject_unknown(
        args,
        &[
            "path",
            "scene",
            "profile",
            "configPath",
            "mode",
            "write",
            "staticOnly",
            "strictGpu",
            "strictEnv",
        ],
    )?;
    let write = opt_bool(args, "write", false)?;
    let loaded = load_mcp_workspace(sandbox, args, true)?;
    if write && loaded.scene_file.is_none() {
        return Err(ToolFailure::msg(
            "write: true requires 'path'; cannot overwrite inline scene",
        ));
    }
    let static_only = opt_bool(args, "staticOnly", false)?;
    let strict_gpu = opt_bool(args, "strictGpu", false)?;
    let strict_env = opt_bool(args, "strictEnv", false)?;
    let rendered = if static_only {
        None
    } else {
        Some(sample_rendered_metrics(
            &loaded.ws, 1, strict_gpu, strict_env,
        )?)
    };
    let mut input = GateInput::new(&loaded.ws.scene, &loaded.ws.config, &loaded.ws.timeline);
    input.assets = Some(&loaded.ws.bank);
    input.base_dir = Some(&loaded.ws.base_dir);
    input.rendered_frames = rendered.as_deref();
    let result = fix_scene(&loaded.ws.scene, &input);

    let mut fixed_val = serde_json::to_value(&result.fixed_scene).map_err(CliError::from)?;
    strip_null_fields(&mut fixed_val);
    let mut written = false;
    if write
        && !result.applied_fixes.is_empty()
        && let Some(path) = loaded.scene_file.as_deref()
    {
        let out_path = sandbox.resolve_write(path).map_err(CliError::from)?;
        let serialized = serde_json::to_string_pretty(&fixed_val).map_err(CliError::from)? + "\n";
        let _validated = parse_scene_json(&serialized).map_err(CliError::from)?;
        fs::write(&out_path, serialized)
            .map_err(|e| CliError::io(out_path.display().to_string(), e))?;
        written = true;
    }
    Ok(json!({
        "written": written,
        "dryRun": !write,
        "appliedFixes": result.applied_fixes,
        "fixedScene": fixed_val,
        "afterReport": result.after_report,
    }))
}

fn tool_inspect(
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
            "frames",
            "views",
            "outDir",
            "strictGpu",
        ],
    )?;
    let loaded = load_mcp_workspace(sandbox, args, false)?;
    let frames = parse_frames_array(args)?;
    let view_mode = match opt_str(args, "views")? {
        None | Some("4view") => InspectViewMode::FourView,
        Some("camera") => InspectViewMode::Camera,
        Some(other) => {
            return Err(ToolFailure::msg(format!(
                "invalid views '{other}'; expected 4view or camera"
            )));
        }
    };
    let out_dir = match opt_str(args, "outDir")? {
        Some(raw) => sandbox
            .resolve_write(Path::new(raw))
            .map_err(CliError::from)?,
        None => sandbox
            .resolve_write(&loaded.ws.base_dir.join(".rostra/inspect"))
            .map_err(CliError::from)?,
    };
    let strict_gpu = opt_bool(args, "strictGpu", false)?;
    let report = inspect_workspace(&loaded.ws, &frames, view_mode, &out_dir, strict_gpu)?;
    Ok(serde_json::to_value(report).map_err(CliError::from)?)
}

fn tool_explain_rule(args: &Map<String, Value>) -> Result<Value, ToolFailure> {
    reject_unknown(args, &["ruleId"])?;
    let rule_id = req_str(args, "ruleId")?;
    let entry = lookup_rule(rule_id)
        .ok_or_else(|| ToolFailure::msg(format!("unknown rule id '{rule_id}'")))?;
    Ok(serde_json::to_value(entry).map_err(CliError::from)?)
}

fn tool_list_rules(args: &Map<String, Value>) -> Result<Value, ToolFailure> {
    reject_unknown(args, &["profile", "category", "layer"])?;
    let profile = parse_profile_arg(args)?;
    let category = opt_str(args, "category")?;
    if let Some(cat) = category
        && !["geom", "spatial", "frame", "continuity"].contains(&cat)
    {
        return Err(ToolFailure::msg(format!("invalid category '{cat}'")));
    }
    let layer = opt_str(args, "layer")?;
    if let Some(lay) = layer
        && !["static", "sim", "camera", "rendered", "timeline"].contains(&lay)
    {
        return Err(ToolFailure::msg(format!("invalid layer '{lay}'")));
    }
    let rules: Vec<Value> = rule_catalog()
        .rules
        .iter()
        .filter(|r| category.is_none_or(|c| r.category == c))
        .filter(|r| layer.is_none_or(|l| r.layer == l))
        .map(|r| {
            let sev = profile
                .and_then(|p| default_rule_severity(&r.id, p))
                .map(|s| match s {
                    rostra_ir::RuleSeverity::Error => "error",
                    rostra_ir::RuleSeverity::Warn => "warn",
                    rostra_ir::RuleSeverity::Off => "off",
                })
                .unwrap_or(r.severity.as_str());
            json!({
                "id": r.id,
                "category": r.category,
                "layer": r.layer,
                "severity": sev,
                "autofixable": r.autofixable,
                "profiles": r.profiles,
                "summary": r.summary,
            })
        })
        .collect();
    Ok(json!({ "count": rules.len(), "profile": profile.map(ProfileId::as_str), "rules": rules }))
}
