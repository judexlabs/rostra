//! `rostra bench` offline deterministic L1–L4 benchmark runner and BYO-Agent ablation scorer.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use rostra_gate::{Diagnostic, DiagnosticSeverity, GateInput, check_scene};
use rostra_geom::{build_parametric_3d, validate_watertight_manifold};
use rostra_ir::{AssetSpec, GovernanceMode, RostraConfig, evaluate_timeline, parse_scene_json};
use rostra_render::{GpuAssetBank, RenderContext, RenderRequest, render_sequence};
use serde::{Deserialize, Serialize};

pub use super::bench_verify::{AblationDelta, AblationSummary};
use super::bench_verify::{
    BenchEditSpec, TempDirGuard, apply_bench_edit, score_ablation_trace, verify_control_pack_parity,
};
use crate::assets::{load_asset_bank, refuse_symlink_output};
use crate::cli::BenchArgs;
use crate::error::{CliError, CliExit};
use crate::sandbox::WorkspaceSandbox;

const RULE_IDENTITY: &str = "rostra/continuity/actor-identity-lock";
const RULE_INTERPEN: &str = "rostra/spatial/no-interpenetration";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BenchSuite {
    #[allow(dead_code)]
    schema_version: String,
    name: String,
    tasks: Vec<BenchTaskSpec>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BenchTaskSpec {
    id: String,
    level: String,
    scene: String,
    #[serde(default)]
    edit: Option<BenchEditSpec>,
}

/// Evaluation metrics recorded for one L1–L4 benchmark task.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskBenchResult {
    pub id: String,
    pub level: String,
    pub total_frames: u32,
    pub gate_errors: usize,
    /// Unique colliding `(shot_id, frame)` pairs expanded from `no-interpenetration` diagnostics.
    pub interpenetration_events: usize,
    pub watertight_assets: usize,
    pub total_parametric_assets: usize,
    pub identity_lock_pass: bool,
    pub cache_hits: Option<u32>,
    pub cache_misses: Option<u32>,
    pub cache_hit_rate: Option<f64>,
    pub control_pack_parity: Option<bool>,
    pub detail: Option<String>,
}

/// Aggregate offline benchmark and optional BYO-Agent ablation comparison report.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchAblationReport {
    pub schema_version: String,
    pub suite_name: String,
    pub task_count: usize,
    pub tasks: Vec<TaskBenchResult>,
    pub watertight_rate: f64,
    pub interpenetration_rate: f64,
    pub identity_lock_rate: f64,
    pub l3_cache_hit_rate: f64,
    pub control_pack_parity: bool,
    pub ablation: Option<AblationDelta>,
}

/// Execute `rostra bench` CLI command and optionally write the JSON report to `--out`.
pub fn run(args: BenchArgs) -> Result<CliExit, CliError> {
    let report = run_benchmark_suite(&args.suite, args.ablation.as_deref())?;
    let json = serde_json::to_string_pretty(&report)?;
    if let Some(out_arg) = args.out.as_deref() {
        let cwd = std::env::current_dir().map_err(|e| CliError::io(".", e))?;
        let sandbox = WorkspaceSandbox::new(&cwd)?;
        let out_path = refuse_symlink_output(&sandbox, out_arg)?;
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| CliError::io(parent.display().to_string(), e))?;
        }
        fs::write(&out_path, format!("{json}\n"))
            .map_err(|e| CliError::io(out_path.display().to_string(), e))?;
    }
    println!("{json}");
    Ok(CliExit::Pass)
}

/// Deterministically evaluate every task in `suite_path` offline and optionally score `ablation_trace`.
pub fn run_benchmark_suite(
    suite_path: &Path,
    ablation_trace: Option<&Path>,
) -> Result<BenchAblationReport, CliError> {
    let (suite_sandbox, resolved_suite) = resolve_input_sandbox(suite_path)?;
    let suite_dir = resolved_suite
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| suite_sandbox.root().to_path_buf());
    let raw_suite = fs::read_to_string(&resolved_suite)
        .map_err(|e| CliError::io(resolved_suite.display().to_string(), e))?;
    let suite: BenchSuite = serde_json::from_str(&raw_suite)?;
    if suite.tasks.is_empty() {
        return Err(CliError::input("benchmark suite contains no tasks"));
    }

    let task_ids: BTreeSet<String> = suite.tasks.iter().map(|t| t.id.clone()).collect();
    if task_ids.len() != suite.tasks.len() {
        return Err(CliError::input(
            "benchmark suite contains duplicate task IDs",
        ));
    }

    let ablation = match ablation_trace {
        Some(trace_arg) => {
            let (_, resolved_trace) = resolve_input_sandbox(trace_arg)?;
            Some(score_ablation_trace(&resolved_trace, &task_ids)?)
        }
        None => None,
    };

    let mut render_ctx: Option<RenderContext> = None;
    let mut results = Vec::with_capacity(suite.tasks.len());
    for task in &suite.tasks {
        let task_path = suite_sandbox.resolve_read(&suite_dir.join(&task.scene))?;
        results.push(evaluate_task(
            task,
            &task_path,
            &suite_sandbox,
            &mut render_ctx,
        )?);
    }

    Ok(aggregate_report(&suite.name, results, ablation))
}

fn resolve_input_sandbox(path: &Path) -> Result<(WorkspaceSandbox, std::path::PathBuf), CliError> {
    let root = if path.is_absolute() {
        path.parent()
            .ok_or_else(|| CliError::input("path has no parent directory"))?
            .to_path_buf()
    } else {
        std::env::current_dir().map_err(|e| CliError::io(".", e))?
    };
    let sandbox = WorkspaceSandbox::new(&root)?;
    let resolved = sandbox.resolve_read(path)?;
    if !resolved.is_file() {
        return Err(CliError::input(format!(
            "missing benchmark input file '{}'",
            resolved.display()
        )));
    }
    Ok((sandbox, resolved))
}

fn evaluate_task(
    task: &BenchTaskSpec,
    scene_path: &Path,
    sandbox: &WorkspaceSandbox,
    render_ctx: &mut Option<RenderContext>,
) -> Result<TaskBenchResult, CliError> {
    let raw_scene = fs::read_to_string(scene_path)
        .map_err(|e| CliError::io(scene_path.display().to_string(), e))?;
    let scene = parse_scene_json(&raw_scene)?;
    let base_dir = scene_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| sandbox.root().to_path_buf());
    let (bank, vector_scenes) = load_asset_bank(&scene, &base_dir, sandbox)?;
    let timeline = evaluate_timeline(&scene, &bank)?;
    let cfg = RostraConfig {
        mode: GovernanceMode::Agent,
        default_profile: scene.project.profile,
        ..RostraConfig::default()
    };

    let mut gate_input = GateInput::new(&scene, &cfg, &timeline);
    gate_input.assets = Some(&bank);
    gate_input.base_dir = Some(&base_dir);
    let report = check_scene(&gate_input);

    let interpenetration_events = count_interpenetration_frames(&report.diagnostics);
    let identity_lock_pass = !report
        .diagnostics
        .iter()
        .any(|d| d.rule_id == RULE_IDENTITY && d.severity == DiagnosticSeverity::Error);

    let mut watertight_assets = 0usize;
    let mut total_parametric_assets = 0usize;
    for asset in &scene.assets {
        if let AssetSpec::Parametric3d(spec) = asset {
            total_parametric_assets += 1;
            if let Ok(built) = build_parametric_3d(spec)
                && validate_watertight_manifold(&built.mesh).is_watertight
            {
                watertight_assets += 1;
            }
        }
    }

    let mut cache_hits = None;
    let mut cache_misses = None;
    let mut cache_hit_rate = None;
    let mut control_pack_parity = None;
    let mut detail = None;

    if task.level == "l3" {
        let edit = task.edit.as_ref().ok_or_else(|| {
            CliError::input(format!("L3 task '{}' is missing edit descriptor", task.id))
        })?;
        let ctx = ensure_render_ctx(render_ctx)?;
        let temp = TempDirGuard::new("rostra-bench-l3")?;
        let cache_dir = temp.path().join("cache");
        let base_out = temp.path().join("base");
        let edit_out = temp.path().join("edit");
        let gpu_assets = GpuAssetBank::from_resolved(&bank);

        let _baseline = render_sequence(
            ctx,
            &RenderRequest {
                scene: &scene,
                timeline: &timeline,
                assets: &gpu_assets,
                vector_assets: &vector_scenes,
                base_dir: &base_dir,
                out_path: &base_out,
                control_pack_dir: None,
                cache_dir: &cache_dir,
                only_frames: None,
                no_cache: false,
                strict_env: false,
                ffmpeg_path: None,
                font_dirs: &[],
                compute_metrics: false,
            },
        )?;

        let mut edited_scene = scene.clone();
        apply_bench_edit(&mut edited_scene, edit)?;
        let (edited_bank, edited_vectors) = load_asset_bank(&edited_scene, &base_dir, sandbox)?;
        let edited_timeline = evaluate_timeline(&edited_scene, &edited_bank)?;
        let edited_gpu_assets = GpuAssetBank::from_resolved(&edited_bank);

        let edited_summary = render_sequence(
            ctx,
            &RenderRequest {
                scene: &edited_scene,
                timeline: &edited_timeline,
                assets: &edited_gpu_assets,
                vector_assets: &edited_vectors,
                base_dir: &base_dir,
                out_path: &edit_out,
                control_pack_dir: None,
                cache_dir: &cache_dir,
                only_frames: None,
                no_cache: false,
                strict_env: false,
                ffmpeg_path: None,
                font_dirs: &[],
                compute_metrics: false,
            },
        )?;
        let total = edited_summary.rendered_frames.max(1) as f64;
        cache_hits = Some(edited_summary.cache_hits);
        cache_misses = Some(edited_summary.cache_misses);
        cache_hit_rate = Some(edited_summary.cache_hits as f64 / total);
    } else if task.level == "l4" {
        let ctx = ensure_render_ctx(render_ctx)?;
        let temp = TempDirGuard::new("rostra-bench-l4")?;
        let cache_dir = temp.path().join("cache");
        let out_dir = temp.path().join("out");
        let cp_dir = temp.path().join("control-pack");
        let gpu_assets = GpuAssetBank::from_resolved(&bank);

        let summary = render_sequence(
            ctx,
            &RenderRequest {
                scene: &scene,
                timeline: &timeline,
                assets: &gpu_assets,
                vector_assets: &vector_scenes,
                base_dir: &base_dir,
                out_path: &out_dir,
                control_pack_dir: Some(&cp_dir),
                cache_dir: &cache_dir,
                only_frames: None,
                no_cache: false,
                strict_env: false,
                ffmpeg_path: None,
                font_dirs: &[],
                compute_metrics: false,
            },
        )?;
        match verify_control_pack_parity(&cp_dir, &timeline, &summary) {
            Ok(()) => control_pack_parity = Some(true),
            Err(reason) => {
                control_pack_parity = Some(false);
                detail = Some(reason);
            }
        }
    }

    Ok(TaskBenchResult {
        id: task.id.clone(),
        level: task.level.clone(),
        total_frames: timeline.total_frames,
        gate_errors: report.error_count,
        interpenetration_events,
        watertight_assets,
        total_parametric_assets,
        identity_lock_pass,
        cache_hits,
        cache_misses,
        cache_hit_rate,
        control_pack_parity,
        detail,
    })
}

fn ensure_render_ctx(slot: &mut Option<RenderContext>) -> Result<&mut RenderContext, CliError> {
    if slot.is_none() {
        *slot = Some(RenderContext::new_headless(false)?);
    }
    slot.as_mut()
        .ok_or_else(|| CliError::input("failed to initialize headless render context"))
}

fn aggregate_report(
    suite_name: &str,
    tasks: Vec<TaskBenchResult>,
    ablation: Option<AblationDelta>,
) -> BenchAblationReport {
    let mut l1_watertight = 0usize;
    let mut l1_total = 0usize;
    let mut l2_identity_pass = 0usize;
    let mut l2_total = 0usize;
    let mut l3_hits = 0u64;
    let mut l3_frames = 0u64;
    let mut l4_seen = false;
    let mut l4_all_ok = true;
    let mut total_interpen = 0usize;
    let mut total_frames = 0u64;

    for t in &tasks {
        total_interpen += t.interpenetration_events;
        total_frames += u64::from(t.total_frames);
        match t.level.as_str() {
            "l1" => {
                l1_watertight += t.watertight_assets;
                l1_total += t.total_parametric_assets;
            }
            "l2" => {
                l2_total += 1;
                if t.identity_lock_pass {
                    l2_identity_pass += 1;
                }
            }
            "l3" => {
                if let (Some(h), Some(m)) = (t.cache_hits, t.cache_misses) {
                    l3_hits += u64::from(h);
                    l3_frames += u64::from(h.saturating_add(m));
                }
            }
            "l4" => {
                l4_seen = true;
                if t.control_pack_parity != Some(true) {
                    l4_all_ok = false;
                }
            }
            _ => {}
        }
    }

    let watertight_rate = if l1_total > 0 {
        l1_watertight as f64 / l1_total as f64
    } else {
        0.0
    };
    let identity_lock_rate = if l2_total > 0 {
        l2_identity_pass as f64 / l2_total as f64
    } else {
        0.0
    };
    let l3_cache_hit_rate = if l3_frames > 0 {
        l3_hits as f64 / l3_frames as f64
    } else {
        0.0
    };
    let interpenetration_rate = if total_frames > 0 {
        total_interpen as f64 / total_frames as f64
    } else {
        0.0
    };

    BenchAblationReport {
        schema_version: "1.0".to_owned(),
        suite_name: suite_name.to_owned(),
        task_count: tasks.len(),
        tasks,
        watertight_rate,
        interpenetration_rate,
        identity_lock_rate,
        l3_cache_hit_rate,
        control_pack_parity: l4_seen && l4_all_ok,
        ablation,
    }
}

/// Expand merged `no-interpenetration` diagnostics into unique `(shot_id, frame)` frame counts.
fn count_interpenetration_frames(diagnostics: &[Diagnostic]) -> usize {
    let mut frames: BTreeSet<(String, u32)> = BTreeSet::new();
    let mut unranged = 0usize;
    for d in diagnostics {
        if d.rule_id != RULE_INTERPEN || d.severity != DiagnosticSeverity::Error {
            continue;
        }
        let shot_key = d.shot_id.clone().unwrap_or_default();
        match d.frame_range {
            Some([start, end]) => {
                let (lo, hi) = (start.min(end), start.max(end));
                for f in lo..=hi {
                    frames.insert((shot_key.clone(), f));
                }
            }
            None => unranged += 1,
        }
    }
    frames.len() + unranged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(shot_id: &str, frame_range: Option<[u32; 2]>, entities: &[&str]) -> Diagnostic {
        Diagnostic {
            rule_id: RULE_INTERPEN.to_owned(),
            category: "spatial".to_owned(),
            layer: "sim".to_owned(),
            severity: DiagnosticSeverity::Error,
            autofixable: false,
            shot_id: Some(shot_id.to_owned()),
            frame_range,
            entities: entities.iter().map(|s| (*s).to_owned()).collect(),
            summary: "overlap".to_owned(),
            evidence: serde_json::json!({}),
            why: String::new(),
            fix: String::new(),
            do_not: String::new(),
        }
    }

    #[test]
    fn interpenetration_rate_expands_frame_ranges_per_shot() {
        // One merged diagnostic spanning 10 frames must report 10 colliding frames (rate 1.0), not 1.
        let single_span = [diag("shot_01", Some([0, 9]), &["a", "b"])];
        assert_eq!(count_interpenetration_frames(&single_span), 10);

        // Two distinct shots colliding on frame 0 must not deduplicate across shots.
        let two_shots = [
            diag("shot_a", Some([0, 0]), &["a", "b"]),
            diag("shot_b", Some([0, 0]), &["a", "b"]),
        ];
        assert_eq!(count_interpenetration_frames(&two_shots), 2);

        // Overlapping entity pairs within the same shot deduplicate on shared `(shot_id, frame)`.
        let overlapping = [
            diag("shot_01", Some([1, 3]), &["a", "b"]),
            diag("shot_01", Some([2, 4]), &["a", "c"]),
        ];
        assert_eq!(count_interpenetration_frames(&overlapping), 4);
    }
}
