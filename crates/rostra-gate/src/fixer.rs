//! Conservative deterministic auto-fixer limited strictly to the 4 `autofixable: true` rules.

use std::collections::BTreeSet;

use rostra_geom::{ResolvedAssetBank, TriMesh, fix_winding_outward, validate_watertight_manifold};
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

/// Deterministically re-wind a closed mesh outward and normalize normals when invalid.
/// Returns `true` if the mesh was modified.
pub fn fix_mesh_normals(mesh: &mut TriMesh) -> bool {
    let before = validate_watertight_manifold(mesh);
    let mut needs_fix = before.inverted_normal_ratio > 0.0;
    if !needs_fix {
        for n in &mesh.normals {
            if !n[0].is_finite() || !n[1].is_finite() || !n[2].is_finite() {
                needs_fix = true;
                break;
            }
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if (len - 1.0).abs() > 1e-3 {
                needs_fix = true;
                break;
            }
        }
    }
    if !needs_fix {
        return false;
    }
    fix_winding_outward(mesh);
    true
}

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
            let Some(frame) = input.timeline.frames.iter().find(|f| f.shot_id == shot.id) else {
                continue;
            };
            let support_y = match support_ref {
                None => 0.0,
                Some((sid, y_off)) => {
                    let Some(support) = frame.entities.get(sid) else {
                        continue;
                    };
                    let Some(top) = input
                        .assets
                        .and_then(|b| b.highest_world_y(&support.asset_id, support))
                        .or_else(|| {
                            crate::rules::local_bounds(input, &support.asset_id)
                                .map(|b| b.world_aabb(support).1.y)
                        })
                    else {
                        continue;
                    };
                    top + y_off
                }
            };
            let Some(gap) =
                compute_authored_ground_gap(input, shot, frame, entity_id, mode, support_y)
            else {
                continue;
            };
            if gap.abs() <= CONSTRAINT_TOLERANCE_METERS {
                continue;
            }
            let Some(entry) = shot.stage.iter_mut().find(|e| e.entity_id == *entity_id) else {
                continue;
            };
            entry.position[1] -= gap;
            for kf in &mut entry.keyframes {
                if let Some(pos) = &mut kf.position {
                    pos[1] -= gap;
                }
            }
            applied.push(AppliedFix {
                rule_id: RULE_GROUNDED.to_owned(),
                shot_id: Some(shot.id.clone()),
                entities: vec![entity_id.clone()],
                description: format!(
                    "shifted '{entity_id}' along Y by {:.4}m to flush against support surface",
                    -gap
                ),
            });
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
