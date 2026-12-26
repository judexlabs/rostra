//! Helpers for benchmark temp cleanup, L3 edit mutation, Control Pack parity, and ablation JSONL.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use image::codecs::png::PngDecoder;
use image::{ColorType, ImageDecoder};
use rostra_ir::{ActionPrimitive, AssetSpec, EvaluatedTimeline, SceneIr};
use rostra_render::{ControlPackManifest, RenderSummary};
use serde::{Deserialize, Serialize};

use crate::error::CliError;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Required Control Pack channels verified for zero-drift L4 parity.
pub(crate) const REQUIRED_CP_CHANNELS: [&str; 5] = ["depth", "normal", "mask", "pose", "camera"];

/// Guard creating a unique temporary directory removed automatically on drop.
pub(crate) struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    pub(crate) fn new(prefix: &str) -> Result<Self, CliError> {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{seq}", std::process::id()));
        if dir.exists() {
            let _ignored = fs::remove_dir_all(&dir);
        }
        fs::create_dir_all(&dir).map_err(|e| CliError::io(dir.display().to_string(), e))?;
        Ok(Self { path: dir })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ignored = fs::remove_dir_all(&self.path);
    }
}

/// Declarative single-target edit applied between baseline and incremental L3 renders.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum BenchEditSpec {
    #[serde(rename_all = "camelCase")]
    Palette {
        target_asset_id: String,
        color: String,
    },
    #[serde(rename_all = "camelCase")]
    Gesture {
        target_shot_id: String,
        target_entity_id: String,
        primitive: ActionPrimitive,
    },
    #[serde(rename_all = "camelCase")]
    Camera {
        target_shot_id: String,
        position: [f32; 3],
        target: [f32; 3],
    },
}

/// Apply one localized L3 benchmark edit to a cloned [`SceneIr`].
pub(crate) fn apply_bench_edit(scene: &mut SceneIr, edit: &BenchEditSpec) -> Result<(), CliError> {
    match edit {
        BenchEditSpec::Palette {
            target_asset_id,
            color,
        } => {
            let asset = scene
                .assets
                .iter_mut()
                .find(|a| a.id() == target_asset_id)
                .ok_or_else(|| {
                    CliError::input(format!(
                        "L3 palette edit target asset '{target_asset_id}' not found"
                    ))
                })?;
            let AssetSpec::Parametric3d(spec) = asset else {
                return Err(CliError::input(format!(
                    "L3 palette edit target '{target_asset_id}' is not parametric_3d"
                )));
            };
            let mat = spec.material.get_or_insert(rostra_ir::MaterialSpec {
                color: None,
                metallic: None,
                roughness: None,
                emissive: None,
            });
            if mat.color.as_deref() == Some(color.as_str()) {
                return Err(CliError::input(format!(
                    "L3 palette edit for asset '{target_asset_id}' is a no-op (already '{color}')"
                )));
            }
            mat.color = Some(color.clone());
            Ok(())
        }
        BenchEditSpec::Gesture {
            target_shot_id,
            target_entity_id,
            primitive,
        } => {
            let shot = scene
                .shots
                .iter_mut()
                .find(|s| s.id == *target_shot_id)
                .ok_or_else(|| {
                    CliError::input(format!(
                        "L3 gesture edit target shot '{target_shot_id}' not found"
                    ))
                })?;
            let entry = shot
                .stage
                .iter_mut()
                .find(|e| e.entity_id == *target_entity_id)
                .ok_or_else(|| {
                    CliError::input(format!(
                        "L3 gesture edit target entity '{target_entity_id}' not found"
                    ))
                })?;
            let clip = entry.actions.first_mut().ok_or_else(|| {
                CliError::input(format!(
                    "L3 gesture edit target entity '{target_entity_id}' has no action clip"
                ))
            })?;
            if clip.primitive == *primitive {
                return Err(CliError::input(format!(
                    "L3 gesture edit for '{target_shot_id}/{target_entity_id}' is a no-op (already {primitive:?})"
                )));
            }
            clip.primitive = *primitive;
            Ok(())
        }
        BenchEditSpec::Camera {
            target_shot_id,
            position,
            target,
        } => {
            let shot = scene
                .shots
                .iter_mut()
                .find(|s| s.id == *target_shot_id)
                .ok_or_else(|| {
                    CliError::input(format!(
                        "L3 camera edit target shot '{target_shot_id}' not found"
                    ))
                })?;
            if shot.camera.position == *position && shot.camera.target == *target {
                return Err(CliError::input(format!(
                    "L3 camera edit for shot '{target_shot_id}' is a no-op"
                )));
            }
            shot.camera.position = *position;
            shot.camera.target = *target;
            Ok(())
        }
    }
}

/// Verify Control Pack manifest hashes, dimensions, PNG color types, and JSONL frame parity.
pub(crate) fn verify_control_pack_parity(
    cp_dir: &Path,
    timeline: &EvaluatedTimeline,
    summary: &RenderSummary,
) -> Result<(), String> {
    let manifest_path = cp_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("missing Control Pack manifest: {e}"))?;
    let manifest: ControlPackManifest =
        serde_json::from_str(&raw).map_err(|e| format!("invalid manifest JSON: {e}"))?;

    if manifest.total_frames != timeline.total_frames {
        return Err(format!(
            "manifest totalFrames {} != timeline {}",
            manifest.total_frames, timeline.total_frames
        ));
    }
    if manifest.resolution != timeline.resolution {
        return Err(format!(
            "manifest resolution {:?} != timeline {:?}",
            manifest.resolution, timeline.resolution
        ));
    }
    if manifest.fps != timeline.fps {
        return Err(format!(
            "manifest fps {} != timeline {}",
            manifest.fps, timeline.fps
        ));
    }

    let channels: BTreeSet<&str> = manifest.channels.iter().map(String::as_str).collect();
    for required in REQUIRED_CP_CHANNELS {
        if !channels.contains(required) {
            return Err(format!("missing required channel '{required}' in manifest"));
        }
    }

    let [w, h] = timeline.resolution;
    for idx in 0..timeline.total_frames {
        let key = idx.to_string();
        let expected_hash = summary
            .frame_hashes
            .get(&idx)
            .ok_or_else(|| format!("render summary missing hash for frame {idx}"))?;
        let manifest_hash = manifest
            .frame_hashes
            .get(&key)
            .ok_or_else(|| format!("manifest missing hash for frame {idx}"))?;
        if manifest_hash != expected_hash {
            return Err(format!(
                "frame {idx} hash mismatch: manifest={manifest_hash} != summary={expected_hash}"
            ));
        }

        let name = format!("{:06}.png", idx.saturating_add(1));
        verify_png(&cp_dir.join("beauty").join(&name), w, h, ColorType::Rgba8)?;
        verify_png(&cp_dir.join("depth").join(&name), w, h, ColorType::L16)?;
        verify_png(&cp_dir.join("normal").join(&name), w, h, ColorType::Rgb8)?;
        verify_png(&cp_dir.join("mask").join(&name), w, h, ColorType::Rgb8)?;
        verify_png(&cp_dir.join("pose_img").join(&name), w, h, ColorType::Rgb8)?;
    }

    verify_jsonl_frames(&cp_dir.join("camera.jsonl"), timeline.total_frames)?;
    verify_jsonl_frames(&cp_dir.join("pose.jsonl"), timeline.total_frames)?;
    Ok(())
}

fn verify_png(path: &Path, width: u32, height: u32, color: ColorType) -> Result<(), String> {
    let file = File::open(path).map_err(|e| format!("missing PNG '{}': {e}", path.display()))?;
    let decoder = PngDecoder::new(BufReader::new(file))
        .map_err(|e| format!("corrupt PNG '{}': {e}", path.display()))?;
    if decoder.dimensions() != (width, height) {
        return Err(format!(
            "PNG '{}' dimensions {:?} != ({width}, {height})",
            path.display(),
            decoder.dimensions()
        ));
    }
    if decoder.color_type() != color {
        return Err(format!(
            "PNG '{}' color type {:?} != {:?}",
            path.display(),
            decoder.color_type(),
            color
        ));
    }
    Ok(())
}

fn verify_jsonl_frames(path: &Path, expected_count: u32) -> Result<(), String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("missing JSONL '{}': {e}", path.display()))?;
    let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() != expected_count as usize {
        return Err(format!(
            "JSONL '{}' line count {} != expected {expected_count}",
            path.display(),
            lines.len()
        ));
    }
    for (idx, line) in lines.iter().enumerate() {
        let val: serde_json::Value = serde_json::from_str(line)
            .map_err(|e| format!("JSONL '{}' line {idx} invalid JSON: {e}", path.display()))?;
        let frame_field = val
            .get("frame")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| {
                format!(
                    "JSONL '{}' line {idx} missing numeric frame",
                    path.display()
                )
            })?;
        if frame_field != idx as u64 {
            return Err(format!(
                "JSONL '{}' line {idx} frame={frame_field} != expected {idx}",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Single recorded BYO-Agent run row inside an ablation JSONL trace.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TraceRecord {
    task_id: String,
    #[allow(dead_code)]
    level: String,
    mode: String,
    watertight_rate: f64,
    interpenetration_rate: f64,
    identity_lock_pass: bool,
    retry_count: u64,
    input_tokens: u64,
    output_tokens: u64,
}

/// Aggregate ablation statistics for one gate mode (`gate_off` or `gate_on`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AblationSummary {
    pub tasks: usize,
    pub watertight_rate: f64,
    pub interpenetration_rate: f64,
    pub identity_lock_rate: f64,
    pub total_retries: u64,
    pub total_tokens: u64,
    pub avg_tokens_per_task: f64,
}

/// Offline comparison between gate-disabled and gate-enabled BYO-Agent traces.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AblationDelta {
    pub gate_off: AblationSummary,
    pub gate_on: AblationSummary,
    pub watertight_delta: f64,
    pub interpenetration_delta: f64,
    pub identity_lock_delta: f64,
    pub retry_delta: i64,
    pub token_delta: i64,
    pub token_reduction_ratio: f64,
}

/// Parse and validate a BYO-Agent ablation JSONL trace file against expected suite task IDs.
pub(crate) fn score_ablation_trace(
    trace_path: &Path,
    expected_task_ids: &BTreeSet<String>,
) -> Result<AblationDelta, CliError> {
    let raw = fs::read_to_string(trace_path)
        .map_err(|e| CliError::io(trace_path.display().to_string(), e))?;

    let mut gate_off: BTreeMap<String, TraceRecord> = BTreeMap::new();
    let mut gate_on: BTreeMap<String, TraceRecord> = BTreeMap::new();

    for (line_idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rec: TraceRecord = serde_json::from_str(trimmed).map_err(|e| {
            CliError::input(format!(
                "malformed ablation trace line {} in '{}': {e}",
                line_idx + 1,
                trace_path.display()
            ))
        })?;
        validate_trace_record(&rec, line_idx + 1)?;
        let bucket = match rec.mode.as_str() {
            "gate_off" => &mut gate_off,
            "gate_on" => &mut gate_on,
            other => {
                return Err(CliError::input(format!(
                    "ablation trace line {} has unknown mode '{other}' (expected gate_off or gate_on)",
                    line_idx + 1
                )));
            }
        };
        if bucket.insert(rec.task_id.clone(), rec).is_some() {
            return Err(CliError::input(format!(
                "duplicate ablation trace entry on line {}",
                line_idx + 1
            )));
        }
    }

    if gate_off.is_empty() || gate_on.is_empty() {
        return Err(CliError::input(
            "ablation trace must contain both gate_off and gate_on records",
        ));
    }
    let off_ids: BTreeSet<String> = gate_off.keys().cloned().collect();
    let on_ids: BTreeSet<String> = gate_on.keys().cloned().collect();
    if off_ids != on_ids {
        return Err(CliError::input(
            "ablation trace gate_off and gate_on task sets do not match",
        ));
    }
    if !expected_task_ids.is_empty() && off_ids != *expected_task_ids {
        return Err(CliError::input(
            "ablation trace task IDs do not match benchmark suite tasks",
        ));
    }

    let off_summary = summarize_records(gate_off.values());
    let on_summary = summarize_records(gate_on.values());
    let token_delta = on_summary.total_tokens as i64 - off_summary.total_tokens as i64;
    let token_reduction_ratio = if off_summary.total_tokens > 0 {
        (off_summary.total_tokens as f64 - on_summary.total_tokens as f64)
            / off_summary.total_tokens as f64
    } else {
        0.0
    };

    Ok(AblationDelta {
        watertight_delta: on_summary.watertight_rate - off_summary.watertight_rate,
        interpenetration_delta: on_summary.interpenetration_rate
            - off_summary.interpenetration_rate,
        identity_lock_delta: on_summary.identity_lock_rate - off_summary.identity_lock_rate,
        retry_delta: on_summary.total_retries as i64 - off_summary.total_retries as i64,
        token_delta,
        token_reduction_ratio,
        gate_off: off_summary,
        gate_on: on_summary,
    })
}

fn validate_trace_record(rec: &TraceRecord, line_no: usize) -> Result<(), CliError> {
    if rec.task_id.trim().is_empty() {
        return Err(CliError::input(format!(
            "ablation trace line {line_no} has empty taskId"
        )));
    }
    if !rec.watertight_rate.is_finite() || !(0.0..=1.0).contains(&rec.watertight_rate) {
        return Err(CliError::input(format!(
            "ablation trace line {line_no} watertightRate must be in [0, 1]"
        )));
    }
    if !rec.interpenetration_rate.is_finite() || !(0.0..=1.0).contains(&rec.interpenetration_rate) {
        return Err(CliError::input(format!(
            "ablation trace line {line_no} interpenetrationRate must be in [0, 1]"
        )));
    }
    Ok(())
}

fn summarize_records<'a>(records: impl Iterator<Item = &'a TraceRecord>) -> AblationSummary {
    let mut tasks = 0usize;
    let mut watertight_sum = 0.0f64;
    let mut interpen_sum = 0.0f64;
    let mut identity_passes = 0usize;
    let mut total_retries = 0u64;
    let mut total_tokens = 0u64;

    for rec in records {
        tasks += 1;
        watertight_sum += rec.watertight_rate;
        interpen_sum += rec.interpenetration_rate;
        if rec.identity_lock_pass {
            identity_passes += 1;
        }
        total_retries = total_retries.saturating_add(rec.retry_count);
        total_tokens = total_tokens
            .saturating_add(rec.input_tokens)
            .saturating_add(rec.output_tokens);
    }

    let denom = tasks.max(1) as f64;
    AblationSummary {
        tasks,
        watertight_rate: watertight_sum / denom,
        interpenetration_rate: interpen_sum / denom,
        identity_lock_rate: identity_passes as f64 / denom,
        total_retries,
        total_tokens,
        avg_tokens_per_task: total_tokens as f64 / denom,
    }
}
