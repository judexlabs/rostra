//! Conservative deterministic auto-fixer limited strictly to the 4 `autofixable: true` rules.

use std::collections::BTreeSet;

use rostra_geom::ResolvedAssetBank;
use rostra_ir::{
    AssetSpec, BoundsProvider, CONSTRAINT_TOLERANCE_METERS, ConstraintSpec, GroundMode, SceneIr,
    evaluate_timeline, resolve_shot_duration_frames,
};
use serde::{Deserialize, Serialize};

use crate::check_scene;
use crate::diagnostic::GateReport;
use crate::profile::is_rule_enabled;
use crate::rules::GateInput;
use crate::rules::spatial::{bone_keyframe_deg, clamp_deg_for_bone, compute_authored_ground_gap};

const RULE_VALID_NORMALS: &str = "rostra/geom/valid-normals";
const RULE_GROUNDED: &str = "rostra/spatial/grounded-contact";
const RULE_JOINT_LIMITS: &str = "rostra/spatial/pose-joint-limits";
const RULE_AUDIO_SYNC: &str = "rostra/continuity/audio-lip-sync-bounds";

/// Single deterministic mutation applied by [`fix_scene`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedFix {
    pub rule_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot_id: Option<String>,
    #[serde(default)]
    pub entities: Vec<String>,
    pub description: String,
}

/// Output returned by [`fix_scene`].
#[derive(Debug, Clone)]
pub struct FixResult {
    pub fixed_scene: SceneIr,
    pub applied_fixes: Vec<AppliedFix>,
    pub after_report: GateReport,
}

pub use crate::fixer_normals::fix_mesh_normals;

/// Apply conservative auto-fixes for ONLY the 4 `autofixable: true` rules and re-run checks.
pub fn fix_scene(scene: &SceneIr, input: &GateInput<'_>) -> FixResult {
    let mut fixed = scene.clone();
    let mut applied = Vec::new();
    let profile = fixed.project.profile;

    if is_rule_enabled(RULE_VALID_NORMALS, profile, input.config) {
        fix_valid_normals(&mut fixed, &mut applied);
    }
    if is_rule_enabled(RULE_GROUNDED, profile, input.config) {
        fix_grounded_contact(&mut fixed, input, &mut applied);
    }
    if is_rule_enabled(RULE_JOINT_LIMITS, profile, input.config) {
        fix_pose_joint_limits(&mut fixed, input, &mut applied);
    }
    if is_rule_enabled(RULE_AUDIO_SYNC, profile, input.config) {
        fix_audio_lip_sync_bounds(&mut fixed, &mut applied);
    }

    let empty_bank = ResolvedAssetBank::default();
    let bounds: &dyn BoundsProvider = match input.assets {
        Some(bank) => bank,
        None => &empty_bank,
    };
    let after_timeline =
        evaluate_timeline(&fixed, bounds).unwrap_or_else(|_| input.timeline.clone());
    let mut after_input = GateInput::new(&fixed, input.config, &after_timeline);
    after_input.assets = input.assets;
    after_input.base_dir = input.base_dir;
    after_input.rendered_frames = input.rendered_frames;
    let after_report = check_scene(&after_input);

    FixResult {
        fixed_scene: fixed,
        applied_fixes: applied,
        after_report,
    }
}

fn fix_valid_normals(scene: &mut SceneIr, applied: &mut Vec<AppliedFix>) {
    for asset in &mut scene.assets {
        if let AssetSpec::Parametric3d(spec) = asset
            && spec.outward_winding == Some(false)
        {
            spec.outward_winding = Some(true);
            applied.push(AppliedFix {
                rule_id: RULE_VALID_NORMALS.to_owned(),
                shot_id: None,
                entities: vec![spec.id.clone()],
                description: format!("set outwardWinding=true on parametric asset '{}'", spec.id),
            });
        }
    }
}

fn fix_grounded_contact(scene: &mut SceneIr, input: &GateInput<'_>, applied: &mut Vec<AppliedFix>) {
    let attached: BTreeSet<String> = scene
        .constraints
        .iter()
        .filter_map(|c| match c {
            ConstraintSpec::AttachTo { entity_id, .. } => Some(entity_id.clone()),
            _ => None,
        })
        .collect();

    for c in &scene.constraints {
        let (entity_id, mode, support_ref) = match c {
            ConstraintSpec::OnGround {
                entity_id,
                mode,
                airborne,
            } if !*airborne && !attached.contains(entity_id) => (entity_id, *mode, None),
            ConstraintSpec::OnTopOf {
                entity_id,
                support_id,
                offset,
            } if !attached.contains(entity_id) => (
                entity_id,
                GroundMode::PerFrame,
                Some((support_id.as_str(), offset[1])),
            ),
            _ => continue,
        };

        for shot in &mut scene.shots {
            let shot_frames: Vec<_> = input
                .timeline
                .frames
                .iter()
                .filter(|f| f.shot_id == shot.id)
                .collect();
            let Some(first_frame) = shot_frames.first().copied() else {
                continue;
            };
            let support_y_at = |frame: &rostra_ir::EvaluatedFrame| -> Option<f32> {
                match support_ref {
                    None => Some(0.0),
                    Some((sid, y_off)) => {
                        let support = frame.entities.get(sid)?;
                        let top = input
                            .assets
                            .and_then(|b| b.highest_world_y(&support.asset_id, support))
                            .or_else(|| {
                                crate::rules::local_bounds(input, &support.asset_id)
                                    .map(|b| b.world_aabb(support).1.y)
                            })?;
                        Some(top + y_off)
                    }
                }
            };
            let frame_for = |local_frame: u32| {
                shot_frames
                    .iter()
                    .copied()
                    .find(|f| f.local_frame == local_frame)
                    .unwrap_or_else(|| shot_frames[shot_frames.len() - 1])
            };

            let has_keyframes = shot
                .stage
                .iter()
                .find(|e| e.entity_id == *entity_id)
                .is_some_and(|e| !e.keyframes.is_empty());

            let mut adjusted = false;
            let mut last_gap = 0.0_f32;
            if !has_keyframes {
                let Some(sy) = support_y_at(first_frame) else {
                    continue;
                };
                let Some(gap) =
                    compute_authored_ground_gap(input, shot, first_frame, entity_id, mode, sy)
                else {
                    continue;
                };
                if gap.abs() > CONSTRAINT_TOLERANCE_METERS
                    && let Some(entry) = shot.stage.iter_mut().find(|e| e.entity_id == *entity_id)
                {
                    entry.position[1] -= gap;
                    last_gap = gap;
                    adjusted = true;
                }
            } else {
                let kf_fixes: Vec<(usize, f32, [f32; 3], bool)> = {
                    let Some(entry) = shot.stage.iter().find(|e| e.entity_id == *entity_id) else {
                        continue;
                    };
                    entry
                        .keyframes
                        .iter()
                        .enumerate()
                        .filter_map(|(idx, kf)| {
                            let f = frame_for(kf.frame);
                            let sy = support_y_at(f)?;
                            let gap =
                                compute_authored_ground_gap(input, shot, f, entity_id, mode, sy)?;
                            (gap.abs() > CONSTRAINT_TOLERANCE_METERS).then(|| {
                                let base_pos = kf.position.unwrap_or_else(|| {
                                    crate::rules::spatial::interpolate_authored_pos(entry, kf.frame)
                                });
                                (idx, gap, base_pos, kf.position.is_some())
                            })
                        })
                        .collect()
                };
                let base_fix = {
                    let has_frame0_pos = shot
                        .stage
                        .iter()
                        .find(|e| e.entity_id == *entity_id)
                        .is_some_and(|e| {
                            e.keyframes
                                .iter()
                                .any(|k| k.frame == 0 && k.position.is_some())
                        });
                    if has_frame0_pos {
                        None
                    } else {
                        support_y_at(first_frame).and_then(|sy| {
                            compute_authored_ground_gap(
                                input,
                                shot,
                                first_frame,
                                entity_id,
                                mode,
                                sy,
                            )
                            .filter(|g| g.abs() > CONSTRAINT_TOLERANCE_METERS)
                        })
                    }
                };
                if let Some(entry) = shot.stage.iter_mut().find(|e| e.entity_id == *entity_id) {
                    if let Some(gap0) = base_fix {
                        entry.position[1] -= gap0;
                        last_gap = gap0;
                        adjusted = true;
                    }
                    for (idx, gap, base_pos, had_pos) in kf_fixes {
                        if let Some(kf) = entry.keyframes.get_mut(idx) {
                            if had_pos {
                                if let Some(pos) = &mut kf.position {
                                    pos[1] -= gap;
                                }
                            } else {
                                kf.position = Some([base_pos[0], base_pos[1] - gap, base_pos[2]]);
                            }
                            last_gap = gap;
                            adjusted = true;
                        }
                    }
                }
            }
            if adjusted {
                applied.push(AppliedFix {
                    rule_id: RULE_GROUNDED.to_owned(),
                    shot_id: Some(shot.id.clone()),
                    entities: vec![entity_id.clone()],
                    description: format!(
                        "shifted '{entity_id}' along Y by {:.4}m to flush against support surface",
                        -last_gap
                    ),
                });
            }
        }
    }
}

fn fix_pose_joint_limits(
    scene: &mut SceneIr,
    input: &GateInput<'_>,
    applied: &mut Vec<AppliedFix>,
) {
    let cast_assets: std::collections::BTreeMap<String, String> = scene
        .cast
        .iter()
        .map(|c| (c.actor_id.clone(), c.asset_id.clone()))
        .collect();
    for shot in &mut scene.shots {
        for entry in &mut shot.stage {
            let asset_id = entry
                .asset_id
                .clone()
                .or_else(|| {
                    entry
                        .actor_id
                        .as_deref()
                        .and_then(|aid| cast_assets.get(aid).cloned())
                })
                .unwrap_or_else(|| entry.entity_id.clone());

            let mut clamped_bones = Vec::new();
            for (bone, track) in &mut entry.bone_keyframes {
                let kfs = match track {
                    rostra_ir::BoneTrack::Single(k) => std::slice::from_mut(k),
                    rostra_ir::BoneTrack::Track(v) => v.as_mut_slice(),
                };
                for kf in kfs {
                    let Some(deg) = bone_keyframe_deg(kf) else {
                        continue;
                    };
                    if let (Some(clamped), _) = clamp_deg_for_bone(input, &asset_id, bone, deg) {
                        kf.rotation_deg = Some(clamped);
                        kf.rotation_quat = None;
                        clamped_bones.push(bone.clone());
                    }
                }
            }
            if !clamped_bones.is_empty() {
                clamped_bones.sort();
                clamped_bones.dedup();
                applied.push(AppliedFix {
                    rule_id: RULE_JOINT_LIMITS.to_owned(),
                    shot_id: Some(shot.id.clone()),
                    entities: vec![entry.entity_id.clone()],
                    description: format!(
                        "clamped out-of-range joint angles on {} for '{}'",
                        clamped_bones.join(", "),
                        entry.entity_id
                    ),
                });
            }
        }
    }
}

fn fix_audio_lip_sync_bounds(scene: &mut SceneIr, applied: &mut Vec<AppliedFix>) {
    let fps = scene.project.fps;
    for shot in &mut scene.shots {
        let Ok(dur) = resolve_shot_duration_frames(shot, fps) else {
            continue;
        };

        for entry in &mut shot.stage {
            if entry.visemes.is_empty() {
                continue;
            }
            let before = entry.visemes.clone();
            entry
                .visemes
                .sort_by_key(|v| (v.start_frame, v.end_frame, v.phoneme.clone()));
            let mut repaired = Vec::with_capacity(entry.visemes.len());
            let mut cursor = 0u32;
            for mut cue in std::mem::take(&mut entry.visemes) {
                cue.start_frame = cue.start_frame.min(dur).max(cursor);
                cue.end_frame = cue.end_frame.min(dur);
                if cue.start_frame < cue.end_frame {
                    cursor = cue.end_frame;
                    repaired.push(cue);
                }
            }
            let changed = repaired.len() != before.len()
                || repaired.iter().zip(&before).any(|(a, b)| {
                    a.phoneme != b.phoneme
                        || a.start_frame != b.start_frame
                        || a.end_frame != b.end_frame
                });
            entry.visemes = repaired;
            if changed {
                applied.push(AppliedFix {
                    rule_id: RULE_AUDIO_SYNC.to_owned(),
                    shot_id: Some(shot.id.clone()),
                    entities: vec![entry.entity_id.clone()],
                    description: format!(
                        "clamped and de-overlapped viseme cues to [0, {dur}) on '{}'",
                        entry.entity_id
                    ),
                });
            }
        }

        if !shot.captions.is_empty() {
            let before = shot.captions.clone();
            shot.captions
                .sort_by_key(|c| (c.start_frame, c.end_frame, c.text.clone()));
            let mut repaired = Vec::with_capacity(shot.captions.len());
            let mut cursor = 0u32;
            for mut cap in std::mem::take(&mut shot.captions) {
                cap.start_frame = cap.start_frame.min(dur).max(cursor);
                cap.end_frame = cap.end_frame.min(dur);
                if cap.start_frame < cap.end_frame {
                    cursor = cap.end_frame;
                    repaired.push(cap);
                }
            }
            let changed = repaired.len() != before.len()
                || repaired.iter().zip(&before).any(|(a, b)| {
                    a.text != b.text || a.start_frame != b.start_frame || a.end_frame != b.end_frame
                });
            shot.captions = repaired;
            if changed {
                applied.push(AppliedFix {
                    rule_id: RULE_AUDIO_SYNC.to_owned(),
                    shot_id: Some(shot.id.clone()),
                    entities: vec!["captions".to_owned()],
                    description: format!(
                        "clamped and de-overlapped captions to [0, {dur}) in shot '{}'",
                        shot.id
                    ),
                });
            }
        }
    }
}
