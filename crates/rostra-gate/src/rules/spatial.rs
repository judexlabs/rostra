//! Spatial, contact, clearance, joint-limit, and constraint-residual rules (`rostra/spatial/*`).

use std::collections::BTreeSet;

use parry3d::math::Pose as Pose3;
use parry3d::query;
use parry3d::shape::Ball;
use rostra_geom::blend_poses;
use rostra_ir::{
    BoundsProvider, CONSTRAINT_TOLERANCE_METERS, ConstraintSpec, ContactIntent, Easing, EntityRole,
    EntityTransform, EvaluatedFrame, GroundMode, ShotSpec, StageEntry, euler_yxz_deg_to_quat,
};
use serde_json::json;

use crate::diagnostic::{Diagnostic, build_diagnostic};
use crate::rules::spatial_proxy::{
    EntityShape3d, build_entity_shapes_3d, pair_penetration_2d, pair_penetration_3d, to_pvec3,
};
use crate::rules::{
    GateInput, RangeAccumulator, canonical_pair, collect_exempt_pairs, is_2d_asset,
    is_excluded_background, is_exempt_pair, local_bounds, round_f64, rule_sev, shot_spec,
};

pub(crate) use crate::rules::spatial_proxy::{bone_keyframe_deg, clamp_deg_for_bone};

const RULE_INTERPEN: &str = "rostra/spatial/no-interpenetration";
const RULE_GROUNDED: &str = "rostra/spatial/grounded-contact";
const RULE_CAM_CLEARANCE: &str = "rostra/spatial/camera-clearance";
const RULE_JOINT_LIMITS: &str = "rostra/spatial/pose-joint-limits";
const RULE_RESIDUAL: &str = "rostra/spatial/constraint-residual";

const DEFAULT_PENETRATION_TOL_M: f32 = CONSTRAINT_TOLERANCE_METERS;
const SIT_PENETRATION_TOL_M: f32 = 0.015;
const CAMERA_CLEARANCE_RADIUS_M: f32 = 0.08;

pub(crate) fn evaluate(input: &GateInput<'_>, diagnostics: &mut Vec<Diagnostic>) {
    check_no_interpenetration(input, diagnostics);
    check_grounded_contact(input, diagnostics);
    check_camera_clearance(input, diagnostics);
    check_pose_joint_limits(input, diagnostics);
    check_constraint_residual(input, diagnostics);
}

fn pair_tolerance_m(a: &EntityTransform, b: &EntityTransform) -> f32 {
    let a_sit_on_prop = a.contact_intent == Some(ContactIntent::Sit) && b.actor_id.is_none();
    let b_sit_on_prop = b.contact_intent == Some(ContactIntent::Sit) && a.actor_id.is_none();
    if a_sit_on_prop || b_sit_on_prop {
        SIT_PENETRATION_TOL_M
    } else {
        DEFAULT_PENETRATION_TOL_M
    }
}

fn check_no_interpenetration(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_INTERPEN, input) else {
        return;
    };
    let mut acc = RangeAccumulator::default();
    for frame in &input.timeline.frames {
        let exempt = collect_exempt_pairs(input.scene, input.config, &frame.shot_id);
        let entities: Vec<&EntityTransform> = frame
            .entities
            .values()
            .filter(|e| e.visible && !is_excluded_background(e.role))
            .collect();
        let shapes_cache: Vec<Vec<EntityShape3d>> = entities
            .iter()
            .map(|e| build_entity_shapes_3d(input, frame, e))
            .collect();

        for i in 0..entities.len() {
            for j in (i + 1)..entities.len() {
                let a = entities[i];
                let b = entities[j];
                if is_exempt_pair(&exempt, a, b) {
                    continue;
                }
                let both_2d =
                    is_2d_asset(input.scene, &a.asset_id) && is_2d_asset(input.scene, &b.asset_id);
                let hit = if both_2d {
                    pair_penetration_2d(input, a, b)
                } else {
                    pair_penetration_3d(&shapes_cache[i], &shapes_cache[j])
                };
                let Some((depth, normal, point)) = hit else {
                    continue;
                };
                let tol = pair_tolerance_m(a, b);
                if depth > tol {
                    let pair = canonical_pair(&a.entity_id, &b.entity_id);
                    acc.record(
                        RULE_INTERPEN,
                        severity,
                        &frame.shot_id,
                        frame.frame,
                        pair.to_vec(),
                        depth,
                        format!(
                            "entities '{}' and '{}' interpenetrate by {:.1}mm (tolerance {:.1}mm)",
                            pair[0],
                            pair[1],
                            depth * 1000.0,
                            tol * 1000.0
                        ),
                        json!({
                            "depthMeters": round_f64(depth, 5),
                            "depthMm": round_f64(depth * 1000.0, 2),
                            "toleranceMeters": round_f64(tol, 4),
                            "normal": [round_f64(normal[0], 4), round_f64(normal[1], 4), round_f64(normal[2], 4)],
                            "contactPoint": [round_f64(point[0], 4), round_f64(point[1], 4), round_f64(point[2], 4)],
                        }),
                    );
                }
            }
        }
    }
    acc.flush(out);
}

pub(crate) fn interpolate_authored_pos(entry: &StageEntry, local_frame: u32) -> [f32; 3] {
    if entry.keyframes.is_empty() {
        return entry.position;
    }
    let mut kfs: Vec<_> = entry.keyframes.iter().collect();
    kfs.sort_by_key(|k| k.frame);
    let prev = kfs.iter().rev().find(|k| k.frame <= local_frame).copied();
    let next = kfs.iter().find(|k| k.frame > local_frame).copied();
    match (prev, next) {
        (Some(a), Some(b)) if b.frame > a.frame => {
            let raw_t = (local_frame - a.frame) as f32 / (b.frame - a.frame) as f32;
            let t = b.easing.or(a.easing).unwrap_or(Easing::Linear).apply(raw_t);
            let p0 = a.position.unwrap_or(entry.position);
            let p1 = b.position.unwrap_or(p0);
            [
                p0[0] + (p1[0] - p0[0]) * t,
                p0[1] + (p1[1] - p0[1]) * t,
                p0[2] + (p1[2] - p0[2]) * t,
            ]
        }
        (Some(a), _) => a.position.unwrap_or(entry.position),
        (None, Some(b)) => b.position.unwrap_or(entry.position),
        (None, None) => entry.position,
    }
}

pub(crate) fn compute_authored_ground_gap(
    input: &GateInput<'_>,
    shot: &ShotSpec,
    frame: &EvaluatedFrame,
    entity_id: &str,
    mode: GroundMode,
    support_y: f32,
) -> Option<f32> {
    let entry = shot.stage.iter().find(|e| e.entity_id == entity_id)?;
    let solved = frame.entities.get(entity_id)?;
    let mut authored = solved.clone();
    authored.position.y = interpolate_authored_pos(entry, frame.local_frame)[1];
    let empty_bones = std::collections::BTreeMap::new();
    let lowest = |entity: &EntityTransform, bones| {
        input
            .assets
            .and_then(|bank| bank.lowest_world_y(&entity.asset_id, entity, bones))
            .or_else(|| local_bounds(input, &entity.asset_id).map(|b| b.world_aabb(entity).0.y))
    };
    if mode == GroundMode::PerFrame
        && let Some(clips) = frame
            .active_actions
            .get(entity_id)
            .filter(|c| !c.is_empty())
    {
        let rest_gap = lowest(&authored, &empty_bones)? - support_y;
        let cp =
            rostra_geom::sample_action_clips(clips, frame.local_frame, frame.fps, frame.noise_seed);
        let posed_bones = blend_poses(&cp, &authored.bone_rotations, 1.0);
        let solved_gap = lowest(solved, &posed_bones)? - support_y;
        return if rest_gap.abs() > CONSTRAINT_TOLERANCE_METERS {
            Some(rest_gap)
        } else if solved_gap.abs() > CONSTRAINT_TOLERANCE_METERS {
            Some(solved_gap)
        } else {
            Some(rest_gap)
        };
    }
    let bones = match mode {
        GroundMode::PerFrame => &authored.bone_rotations,
        GroundMode::Rest => &empty_bones,
    };
    Some(lowest(&authored, bones)? - support_y)
}

fn attached_entity_ids(input: &GateInput<'_>) -> BTreeSet<String> {
    input
        .scene
        .constraints
        .iter()
        .filter_map(|c| match c {
            ConstraintSpec::AttachTo { entity_id, .. } => Some(entity_id.clone()),
            _ => None,
        })
        .collect()
}

fn check_grounded_contact(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_GROUNDED, input) else {
        return;
    };
    let attached = attached_entity_ids(input);
    let mut acc = RangeAccumulator::default();

    for frame in &input.timeline.frames {
        let Some(shot) = shot_spec(input.scene, &frame.shot_id) else {
            continue;
        };
        for c in &input.scene.constraints {
            match c {
                ConstraintSpec::OnGround {
                    entity_id,
                    mode,
                    airborne,
                } if !*airborne && !attached.contains(entity_id) => {
                    let Some(gap) =
                        compute_authored_ground_gap(input, shot, frame, entity_id, *mode, 0.0)
                    else {
                        continue;
                    };
                    if gap.abs() > CONSTRAINT_TOLERANCE_METERS {
                        let kind = if gap > 0.0 { "floating" } else { "sinking" };
                        acc.record(
                            RULE_GROUNDED,
                            severity,
                            &frame.shot_id,
                            frame.frame,
                            vec![entity_id.clone()],
                            gap.abs(),
                            format!(
                                "entity '{entity_id}' is {kind} by {:.1}mm relative to ground plane",
                                gap.abs() * 1000.0
                            ),
                            json!({
                                "gapMeters": round_f64(gap, 5),
                                "gapMm": round_f64(gap * 1000.0, 2),
                                "supportTopY": 0.0,
                                "direction": kind,
                            }),
                        );
                    }
                }
                ConstraintSpec::OnTopOf {
                    entity_id,
                    support_id,
                    offset,
                } if !attached.contains(entity_id) => {
                    let Some(support) = frame.entities.get(support_id) else {
                        continue;
                    };
                    let Some(support_top) = input
                        .assets
                        .and_then(|b| b.highest_world_y(&support.asset_id, support))
                        .or_else(|| {
                            local_bounds(input, &support.asset_id)
                                .map(|b| b.world_aabb(support).1.y)
                        })
                    else {
                        continue;
                    };
                    let target_y = support_top + offset[1];
                    let Some(gap) = compute_authored_ground_gap(
                        input,
                        shot,
                        frame,
                        entity_id,
                        GroundMode::PerFrame,
                        target_y,
                    ) else {
                        continue;
                    };
                    if gap.abs() > CONSTRAINT_TOLERANCE_METERS {
                        let kind = if gap > 0.0 { "floating" } else { "sinking" };
                        acc.record(
                            RULE_GROUNDED,
                            severity,
                            &frame.shot_id,
                            frame.frame,
                            vec![entity_id.clone(), support_id.clone()],
                            gap.abs(),
                            format!(
                                "entity '{entity_id}' is {kind} by {:.1}mm relative to support '{support_id}'",
                                gap.abs() * 1000.0
                            ),
                            json!({
                                "gapMeters": round_f64(gap, 5),
                                "gapMm": round_f64(gap * 1000.0, 2),
                                "supportTopY": round_f64(target_y, 5),
                                "direction": kind,
                            }),
                        );
                    }
                }
                _ => {}
            }
        }
    }
    acc.flush(out);
}

fn check_camera_clearance(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_CAM_CLEARANCE, input) else {
        return;
    };
    let cam_sphere = Ball::new(CAMERA_CLEARANCE_RADIUS_M);
    let mut acc = RangeAccumulator::default();

    for frame in &input.timeline.frames {
        let cam_pose = Pose3::from_translation(to_pvec3(frame.camera.position));
        for entity in frame.entities.values() {
            if !entity.visible
                || matches!(
                    entity.role,
                    EntityRole::Floor | EntityRole::Backdrop | EntityRole::Background
                )
            {
                continue;
            }
            let shapes = build_entity_shapes_3d(input, frame, entity);
            for s in &shapes {
                if let Ok(Some(c)) =
                    query::contact(&cam_pose, &cam_sphere, &s.pose, s.shape.as_ref(), 0.0)
                    && c.dist < 0.0
                {
                    let penetration = -c.dist;
                    acc.record(
                        RULE_CAM_CLEARANCE,
                        severity,
                        &frame.shot_id,
                        frame.frame,
                        vec![entity.entity_id.clone()],
                        penetration,
                        format!(
                            "camera clearance sphere ({:.0}mm) intersects '{}' by {:.1}mm",
                            CAMERA_CLEARANCE_RADIUS_M * 1000.0,
                            entity.entity_id,
                            penetration * 1000.0
                        ),
                        json!({
                            "cameraClearanceMeters": CAMERA_CLEARANCE_RADIUS_M,
                            "penetrationMeters": round_f64(penetration, 5),
                            "cameraPosition": [
                                round_f64(frame.camera.position.x, 4),
                                round_f64(frame.camera.position.y, 4),
                                round_f64(frame.camera.position.z, 4),
                            ],
                        }),
                    );
                    break;
                }
            }
        }
    }
    acc.flush(out);
}

fn check_pose_joint_limits(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_JOINT_LIMITS, input) else {
        return;
    };
    for shot in &input.scene.shots {
        for entry in &shot.stage {
            let asset_id = entry
                .asset_id
                .as_deref()
                .or_else(|| {
                    entry.actor_id.as_deref().and_then(|aid| {
                        input
                            .scene
                            .cast
                            .iter()
                            .find(|c| c.actor_id == aid)
                            .map(|c| c.asset_id.as_str())
                    })
                })
                .unwrap_or(&entry.entity_id);
            for (bone, track) in &entry.bone_keyframes {
                for kf in track.as_slice() {
                    let Some(deg) = bone_keyframe_deg(kf) else {
                        continue;
                    };
                    let (clamped_opt, lim_opt) = clamp_deg_for_bone(input, asset_id, bone, deg);
                    if let (Some(clamped), Some(lim)) = (clamped_opt, lim_opt) {
                        let _ = euler_yxz_deg_to_quat(clamped);
                        out.push(build_diagnostic(
                            RULE_JOINT_LIMITS,
                            severity,
                            Some(shot.id.clone()),
                            Some([kf.frame, kf.frame]),
                            vec![entry.entity_id.clone()],
                            format!(
                                "bone '{bone}' on '{}' exceeds joint limits ({deg:?} -> clamped {clamped:?})",
                                entry.entity_id
                            ),
                            json!({
                                "bone": bone,
                                "authoredDeg": [round_f64(deg[0], 2), round_f64(deg[1], 2), round_f64(deg[2], 2)],
                                "clampedDeg": [round_f64(clamped[0], 2), round_f64(clamped[1], 2), round_f64(clamped[2], 2)],
                                "limitsDeg": lim,
                            }),
                        ));
                    }
                }
            }
        }
    }
}

fn check_constraint_residual(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_RESIDUAL, input) else {
        return;
    };
    let mut acc = RangeAccumulator::default();
    for frame in &input.timeline.frames {
        for r in &frame.residuals {
            if r.residual_meters > CONSTRAINT_TOLERANCE_METERS {
                acc.record(
                    RULE_RESIDUAL,
                    severity,
                    &frame.shot_id,
                    frame.frame,
                    r.entities.clone(),
                    r.residual_meters,
                    format!(
                        "{} (residual {:.1}mm > {:.1}mm)",
                        r.message,
                        r.residual_meters * 1000.0,
                        CONSTRAINT_TOLERANCE_METERS * 1000.0
                    ),
                    json!({
                        "constraintType": r.constraint_type,
                        "residualMeters": round_f64(r.residual_meters, 5),
                        "residualMm": round_f64(r.residual_meters * 1000.0, 2),
                        "toleranceMeters": CONSTRAINT_TOLERANCE_METERS,
                    }),
                );
            }
        }
    }
    acc.flush(out);
}
