use std::collections::{BTreeMap, BTreeSet};

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::assets::AssetSpec;
use crate::constraints::{
    BoundsProvider, ConstraintResidual, DEFAULT_DEPTH_RANGE, EntityTransform, SolvedCamera,
    solve_shot_frame,
};
use crate::error::IrError;
use crate::scene::{LookConfig, SceneIr, derive_mask_color_hex};
use crate::stage::{ActionClip, CaptionCue, ShotScale, ShotSpec};

/// Resolved shot span in integer frames on the global timeline.
#[derive(Debug, Clone)]
pub struct ResolvedShot {
    pub shot_id: String,
    pub start_frame: u32,
    pub end_frame: u32,
    pub duration_frames: u32,
    pub depth_range: [f32; 2],
    pub allow_axis_cross: bool,
    pub scale: Option<ShotScale>,
    pub primary_subject: Option<String>,
}

/// Fully evaluated single integer frame ready for gating, rendering, and hashing.
#[derive(Debug, Clone)]
pub struct EvaluatedFrame {
    pub frame: u32,
    pub shot_id: String,
    pub local_frame: u32,
    pub fps: u32,
    pub resolution: [u32; 2],
    pub pixels_per_unit: f32,
    pub look: LookConfig,
    pub asset_hashes: BTreeMap<String, String>,
    pub mask_colors: BTreeMap<String, String>,
    pub entities: BTreeMap<String, EntityTransform>,
    pub camera: SolvedCamera,
    pub active_visemes: BTreeMap<String, Vec<(String, f32)>>,
    pub active_captions: Vec<CaptionCue>,
    pub active_actions: BTreeMap<String, Vec<ActionClip>>,
    pub noise_seed: u64,
    pub residuals: Vec<ConstraintResidual>,
}

/// Fully evaluated integer-frame timeline with locked deterministic mask palettes.
#[derive(Debug, Clone)]
pub struct EvaluatedTimeline {
    pub total_frames: u32,
    pub fps: u32,
    pub resolution: [u32; 2],
    pub shots: Vec<ResolvedShot>,
    pub frames: Vec<EvaluatedFrame>,
    pub cast_mask_palette: BTreeMap<String, String>,
    pub prop_mask_palette: BTreeMap<String, String>,
    pub asset_hashes: BTreeMap<String, String>,
}

/// Compute integer duration frames for a shot from `durationFrames` or audio cue timestamps.
pub fn resolve_shot_duration_frames(shot: &ShotSpec, fps: u32) -> Result<u32, IrError> {
    if fps == 0 {
        return Err(IrError::timeline("project fps must be > 0"));
    }
    if let Some(frames) = shot.duration_frames {
        if frames == 0 {
            return Err(IrError::timeline(format!(
                "shot '{}' durationFrames must be > 0",
                shot.id
            )));
        }
        return Ok(frames);
    }
    if let (Some(start), Some(end)) = (shot.audio_cue_start_ms, shot.audio_cue_end_ms) {
        if end <= start {
            return Err(IrError::timeline(format!(
                "shot '{}' audioCueEndMs must exceed audioCueStartMs",
                shot.id
            )));
        }
        let duration_ms = end - start;
        let computed = ((duration_ms as f64) * (fps as f64) / 1000.0).round() as u32;
        return Ok(computed.max(1));
    }
    Err(IrError::timeline(format!(
        "shot '{}' has neither durationFrames nor audio cue bounds",
        shot.id
    )))
}

/// Evaluate the entire Scene IR timeline deterministically on integer frames.
pub fn evaluate_timeline(
    scene: &SceneIr,
    bounds: &dyn BoundsProvider,
) -> Result<EvaluatedTimeline, IrError> {
    if scene.shots.is_empty() {
        return Err(IrError::timeline("scene must contain at least one shot"));
    }
    let asset_hashes = compute_asset_hashes(&scene.assets);
    let (cast_mask_palette, prop_mask_palette) = build_mask_palettes(scene);
    let mut rng = ChaCha8Rng::seed_from_u64(scene.project.seed);

    let mut shots = Vec::with_capacity(scene.shots.len());
    let mut frames = Vec::new();
    let mut cursor = 0u32;

    for shot in &scene.shots {
        let duration_frames = resolve_shot_duration_frames(shot, scene.project.fps)?;
        let start_frame = cursor;
        let end_frame = cursor.saturating_add(duration_frames);
        shots.push(ResolvedShot {
            shot_id: shot.id.clone(),
            start_frame,
            end_frame,
            duration_frames,
            depth_range: shot.camera.depth_range.unwrap_or(DEFAULT_DEPTH_RANGE),
            allow_axis_cross: shot.allow_axis_cross,
            scale: shot.scale,
            primary_subject: shot.primary_subject.clone(),
        });

        for local_frame in 0..duration_frames {
            let global_frame = start_frame + local_frame;
            let noise_seed = rng.next_u64();
            let solved = solve_shot_frame(
                scene,
                shot,
                bounds,
                global_frame,
                local_frame,
                scene.project.fps,
                noise_seed,
            );
            let active_visemes = collect_active_visemes(shot, local_frame);
            let active_actions = collect_active_actions(shot, local_frame);
            let active_captions: Vec<CaptionCue> = shot
                .captions
                .iter()
                .filter(|c| local_frame >= c.start_frame && local_frame < c.end_frame)
                .cloned()
                .collect();

            let mask_colors =
                resolve_frame_mask_colors(&solved.entities, &cast_mask_palette, &prop_mask_palette);
            frames.push(EvaluatedFrame {
                frame: global_frame,
                shot_id: solved.shot_id,
                local_frame: solved.local_frame,
                fps: scene.project.fps,
                resolution: scene.project.resolution,
                pixels_per_unit: scene.project.pixels_per_unit,
                look: scene.look.clone(),
                asset_hashes: asset_hashes.clone(),
                mask_colors,
                entities: solved.entities,
                camera: solved.camera,
                active_visemes,
                active_captions,
                active_actions,
                noise_seed,
                residuals: solved.residuals,
            });
        }
        cursor = end_frame;
    }

    Ok(EvaluatedTimeline {
        total_frames: cursor,
        fps: scene.project.fps,
        resolution: scene.project.resolution,
        shots,
        frames,
        cast_mask_palette,
        prop_mask_palette,
        asset_hashes,
    })
}

fn compute_asset_hashes(assets: &[AssetSpec]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for asset in assets {
        let mut hasher = blake3::Hasher::new();
        if let Some(pinned) = asset.content_hash() {
            hasher.update(pinned.as_bytes());
            hasher.update(b":");
        }
        if let Ok(canonical) = serde_json::to_vec(asset) {
            hasher.update(&canonical);
        }
        map.insert(
            asset.id().to_owned(),
            hasher.finalize().to_hex().to_string(),
        );
    }
    map
}

fn build_mask_palettes(scene: &SceneIr) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut cast_palette = BTreeMap::new();
    let mut prop_palette = BTreeMap::new();
    let mut used = BTreeSet::new();
    used.insert("#000000".to_owned());

    for member in &scene.cast {
        let color = match member
            .mask_color_hex
            .as_deref()
            .filter(|c| !c.eq_ignore_ascii_case("#000000"))
        {
            Some(c) => {
                let lower = c.to_ascii_lowercase();
                used.insert(lower.clone());
                lower
            }
            None => derive_unique_color(&member.actor_id, &mut used),
        };
        cast_palette.insert(member.actor_id.clone(), color);
    }

    for shot in &scene.shots {
        for entry in &shot.stage {
            if let Some(actor_id) = &entry.actor_id
                && cast_palette.contains_key(actor_id)
            {
                continue;
            }
            if !prop_palette.contains_key(&entry.entity_id) {
                let color = derive_unique_color(&entry.entity_id, &mut used);
                prop_palette.insert(entry.entity_id.clone(), color);
            }
        }
    }

    (cast_palette, prop_palette)
}

fn resolve_frame_mask_colors(
    entities: &BTreeMap<String, EntityTransform>,
    cast_palette: &BTreeMap<String, String>,
    prop_palette: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut colors = BTreeMap::new();
    for (entity_id, entity) in entities {
        let color = entity
            .actor_id
            .as_ref()
            .and_then(|aid| cast_palette.get(aid))
            .or_else(|| prop_palette.get(entity_id));
        if let Some(hex) = color {
            colors.insert(entity_id.clone(), hex.clone());
        }
    }
    colors
}

fn derive_unique_color(id: &str, used: &mut BTreeSet<String>) -> String {
    let mut candidate = derive_mask_color_hex(id);
    let mut salt = 0u32;
    while used.contains(&candidate) {
        salt = salt.saturating_add(1);
        candidate = derive_mask_color_hex(&format!("{id}#{salt}"));
    }
    used.insert(candidate.clone());
    candidate
}

fn collect_active_visemes(
    shot: &ShotSpec,
    local_frame: u32,
) -> BTreeMap<String, Vec<(String, f32)>> {
    let mut map = BTreeMap::new();
    for entry in &shot.stage {
        let active: Vec<(String, f32)> = entry
            .visemes
            .iter()
            .filter(|v| local_frame >= v.start_frame && local_frame < v.end_frame)
            .map(|v| (v.phoneme.clone(), v.weight))
            .collect();
        if !active.is_empty() {
            map.insert(entry.entity_id.clone(), active);
        }
    }
    map
}

pub(crate) fn collect_active_actions(
    shot: &ShotSpec,
    local_frame: u32,
) -> BTreeMap<String, Vec<ActionClip>> {
    let mut map = BTreeMap::new();
    for entry in &shot.stage {
        let active: Vec<ActionClip> = entry
            .actions
            .iter()
            .filter(|a| local_frame >= a.start_frame && local_frame < a.end_frame)
            .cloned()
            .collect();
        if !active.is_empty() {
            map.insert(entry.entity_id.clone(), active);
        }
    }
    map
}
