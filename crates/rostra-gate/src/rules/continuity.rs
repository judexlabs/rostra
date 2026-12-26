//! Cross-shot identity, 180-degree axis, jump-cut, and velocity rules (`rostra/continuity/*`).

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use rostra_ir::{CameraMode, EntityRole, EvaluatedFrame};
use serde_json::json;

use crate::diagnostic::{Diagnostic, SkippedCheck, build_diagnostic};
use crate::rules::continuity_audio::check_audio_lip_sync_bounds;
use crate::rules::{
    GateInput, RangeAccumulator, project_to_screen, resolve_entity_in_frame, round_f64, rule_sev,
    shot_spec, world_aabb,
};

const RULE_IDENTITY: &str = "rostra/continuity/actor-identity-lock";
const RULE_AXIS_180: &str = "rostra/continuity/axis-180-rule";
const RULE_JUMP_CUT: &str = "rostra/continuity/jump-cut-guard";
const RULE_TELEPORT: &str = "rostra/continuity/teleport-velocity";

const JUMP_CUT_ANGLE_DEG: f32 = 20.0;
const JUMP_CUT_SCALE_RATIO: f32 = 0.15;
const MAX_LINEAR_VELOCITY_MPS: f32 = 15.0;
const MAX_ANGULAR_VELOCITY_DPS: f32 = 720.0;

pub(crate) fn evaluate(
    input: &GateInput<'_>,
    diagnostics: &mut Vec<Diagnostic>,
    skipped: &mut Vec<SkippedCheck>,
) {
    check_actor_identity_lock(input, diagnostics);
    check_axis_180_rule(input, diagnostics);
    check_jump_cut_guard(input, diagnostics);
    check_teleport_velocity(input, diagnostics);
    check_audio_lip_sync_bounds(input, diagnostics, skipped);
}

fn check_actor_identity_lock(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_IDENTITY, input) else {
        return;
    };
    let cast_map: BTreeMap<&str, _> = input
        .scene
        .cast
        .iter()
        .map(|m| (m.actor_id.as_str(), m))
        .collect();
    let mut seen_uncast: BTreeMap<String, (String, Option<f32>, Option<String>)> = BTreeMap::new();

    for shot in &input.scene.shots {
        for entry in &shot.stage {
            let Some(actor_id) = entry.actor_id.as_deref() else {
                continue;
            };
            if let Some(member) = cast_map.get(actor_id) {
                let mut reasons = Vec::new();
                let costume_allowed = entry
                    .costume_id
                    .as_deref()
                    .is_some_and(|cid| member.allowed_costumes.iter().any(|a| a == cid))
                    || entry
                        .asset_id
                        .as_deref()
                        .is_some_and(|aid| member.allowed_costumes.iter().any(|a| a == aid));

                if let Some(aid) = entry.asset_id.as_deref()
                    && aid != member.asset_id
                    && !costume_allowed
                {
                    reasons.push(format!(
                        "assetId '{aid}' != cast '{}' without allowedCostumes",
                        member.asset_id
                    ));
                }
                if let Some(aid) = entry.asset_id.as_deref()
                    && !costume_allowed
                    && let (Some(h_cast), Some(h_entry)) = (
                        input.timeline.asset_hashes.get(&member.asset_id),
                        input.timeline.asset_hashes.get(aid),
                    )
                    && h_cast != h_entry
                {
                    reasons.push("asset content hash drift".to_owned());
                }
                if let Some(h) = entry.height_meters
                    && (h - member.height_meters).abs() > 1e-3
                {
                    reasons.push(format!(
                        "heightMeters {h:.3} != cast {:.3}",
                        member.height_meters
                    ));
                }
                let expected_color = member.mask_color_hex.as_deref().or_else(|| {
                    input
                        .timeline
                        .cast_mask_palette
                        .get(actor_id)
                        .map(String::as_str)
                });
                if let (Some(got), Some(exp)) = (entry.mask_color_hex.as_deref(), expected_color)
                    && !got.eq_ignore_ascii_case(exp)
                {
                    reasons.push(format!("maskColorHex '{got}' != cast '{exp}'"));
                }

                if !reasons.is_empty() {
                    out.push(build_diagnostic(
                        RULE_IDENTITY,
                        severity,
                        Some(shot.id.clone()),
                        None,
                        vec![actor_id.to_owned()],
                        format!(
                            "actor '{actor_id}' broke identity lock in shot '{}': {}",
                            shot.id,
                            reasons.join("; ")
                        ),
                        json!({
                            "actorId": actor_id,
                            "reasons": reasons,
                            "expectedAssetId": member.asset_id,
                            "expectedHeightMeters": member.height_meters,
                            "expectedMaskColorHex": expected_color,
                        }),
                    ));
                }
            } else {
                let eff_asset = entry.asset_id.clone().unwrap_or_default();
                match seen_uncast.get(actor_id) {
                    Some((prev_asset, prev_h, prev_c)) => {
                        let drifted = (!eff_asset.is_empty()
                            && !prev_asset.is_empty()
                            && eff_asset != *prev_asset)
                            || (entry.height_meters.is_some()
                                && prev_h.is_some()
                                && entry
                                    .height_meters
                                    .zip(*prev_h)
                                    .is_some_and(|(a, b)| (a - b).abs() > 1e-3))
                            || (entry.mask_color_hex.is_some()
                                && prev_c.is_some()
                                && entry
                                    .mask_color_hex
                                    .as_deref()
                                    .zip(prev_c.as_deref())
                                    .is_some_and(|(a, b)| !a.eq_ignore_ascii_case(b)));
                        if drifted {
                            out.push(build_diagnostic(
                                RULE_IDENTITY,
                                severity,
                                Some(shot.id.clone()),
                                None,
                                vec![actor_id.to_owned()],
                                format!(
                                    "actor '{actor_id}' identity drifted across shots without a cast anchor"
                                ),
                                json!({ "actorId": actor_id, "previousAssetId": prev_asset, "assetId": eff_asset }),
                            ));
                        }
                    }
                    None => {
                        seen_uncast.insert(
                            actor_id.to_owned(),
                            (eff_asset, entry.height_meters, entry.mask_color_hex.clone()),
                        );
                    }
                }
            }
        }
    }
}

fn check_axis_180_rule(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_AXIS_180, input) else {
        return;
    };
    for pair in input.timeline.shots.windows(2) {
        let (prev, curr) = (&pair[0], &pair[1]);
        if curr.allow_axis_cross {
            continue;
        }
        if shot_spec(input.scene, &prev.shot_id)
            .is_some_and(|s| matches!(s.camera.mode, CameraMode::Orbit | CameraMode::Arc))
        {
            continue;
        }
        let Some(prev_f) = input
            .timeline
            .frames
            .get(prev.end_frame.saturating_sub(1) as usize)
        else {
            continue;
        };
        let Some(curr_f) = input.timeline.frames.get(curr.start_frame as usize) else {
            continue;
        };
        let prev_actors: BTreeSet<&str> = prev_f
            .entities
            .values()
            .filter_map(|e| e.actor_id.as_deref())
            .collect();
        let curr_actors: BTreeSet<&str> = curr_f
            .entities
            .values()
            .filter_map(|e| e.actor_id.as_deref())
            .collect();
        let shared: Vec<&str> = prev_actors.intersection(&curr_actors).copied().collect();
        if shared.len() < 2 {
            continue;
        }
        let (a_id, b_id) = (shared[0], shared[1]);
        let (Some(pa), Some(pb), Some(ca), Some(cb)) = (
            resolve_entity_in_frame(prev_f, a_id),
            resolve_entity_in_frame(prev_f, b_id),
            resolve_entity_in_frame(curr_f, a_id),
            resolve_entity_in_frame(curr_f, b_id),
        ) else {
            continue;
        };
        let cross = |a: Vec3, b: Vec3, cam: Vec3| -> f32 {
            (b.x - a.x) * (cam.z - a.z) - (b.z - a.z) * (cam.x - a.x)
        };
        let ab_len = ((pb.position.x - pa.position.x).powi(2)
            + (pb.position.z - pa.position.z).powi(2))
        .sqrt();
        if ab_len < 1e-3 {
            continue;
        }
        let s1 = cross(pa.position, pb.position, prev_f.camera.position);
        let s2 = cross(ca.position, cb.position, curr_f.camera.position);
        if s1.abs() > 1e-3 && s2.abs() > 1e-3 && s1 * s2 < 0.0 {
            out.push(build_diagnostic(
                RULE_AXIS_180,
                severity,
                Some(curr.shot_id.clone()),
                Some([curr.start_frame, curr.start_frame]),
                vec![a_id.to_owned(), b_id.to_owned()],
                format!(
                    "cut from '{}' to '{}' crosses the 180-degree axis between '{a_id}' and '{b_id}'",
                    prev.shot_id, curr.shot_id
                ),
                json!({
                    "prevShotId": prev.shot_id,
                    "currShotId": curr.shot_id,
                    "prevSideSign": round_f64(s1, 4),
                    "currSideSign": round_f64(s2, 4),
                }),
            ));
        }
    }
}

fn subject_screen_ratio(
    input: &GateInput<'_>,
    frame: &EvaluatedFrame,
    subject_id: &str,
    aspect: f32,
) -> Option<(Vec3, f32)> {
    let entity = resolve_entity_in_frame(frame, subject_id)?;
    let (w_min, w_max) = world_aabb(input, entity)?;
    let center = (w_min + w_max) * 0.5;
    let top = project_to_screen(
        &frame.camera,
        aspect,
        Vec3::new(center.x, w_max.y, center.z),
    );
    let bot = project_to_screen(
        &frame.camera,
        aspect,
        Vec3::new(center.x, w_min.y, center.z),
    );
    let ratio = match (top, bot) {
        (Some(t), Some(b)) => (b[1] - t[1]).abs(),
        _ => {
            let dist = frame.camera.position.distance(center).max(0.05);
            let h = (w_max.y - w_min.y).max(0.05);
            h / (2.0 * dist * (frame.camera.fov_deg.to_radians() * 0.5).tan().max(0.05))
        }
    };
    Some((center, ratio))
}

fn infer_primary_subject(frame: &EvaluatedFrame, explicit: Option<&str>) -> Option<String> {
    if let Some(id) = explicit {
        return Some(id.to_owned());
    }
    let heroes: Vec<&str> = frame
        .entities
        .values()
        .filter(|e| e.visible && e.role == EntityRole::Hero)
        .map(|e| e.entity_id.as_str())
        .collect();
    (heroes.len() == 1).then(|| heroes[0].to_owned())
}

fn check_jump_cut_guard(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_JUMP_CUT, input) else {
        return;
    };
    let aspect =
        (input.timeline.resolution[0].max(1) as f32) / (input.timeline.resolution[1].max(1) as f32);

    for pair in input.timeline.shots.windows(2) {
        let (prev, curr) = (&pair[0], &pair[1]);
        let Some(prev_f) = input
            .timeline
            .frames
            .get(prev.end_frame.saturating_sub(1) as usize)
        else {
            continue;
        };
        let Some(curr_f) = input.timeline.frames.get(curr.start_frame as usize) else {
            continue;
        };
        let Some(s1) = infer_primary_subject(prev_f, prev.primary_subject.as_deref()) else {
            continue;
        };
        let Some(s2) = infer_primary_subject(curr_f, curr.primary_subject.as_deref()) else {
            continue;
        };
        if s1 != s2 {
            continue;
        }
        let (Some((c1, r1)), Some((c2, r2))) = (
            subject_screen_ratio(input, prev_f, &s1, aspect),
            subject_screen_ratio(input, curr_f, &s2, aspect),
        ) else {
            continue;
        };
        let v1 = (prev_f.camera.position - c1).normalize_or_zero();
        let v2 = (curr_f.camera.position - c2).normalize_or_zero();
        if v1.length_squared() < 1e-4 || v2.length_squared() < 1e-4 {
            continue;
        }
        let angle_deg = v1.dot(v2).clamp(-1.0, 1.0).acos().to_degrees();
        let scale_delta = (r2 - r1).abs() / r1.max(1e-4);
        if angle_deg < JUMP_CUT_ANGLE_DEG && scale_delta < JUMP_CUT_SCALE_RATIO {
            out.push(build_diagnostic(
                RULE_JUMP_CUT,
                severity,
                Some(curr.shot_id.clone()),
                Some([curr.start_frame, curr.start_frame]),
                vec![s1],
                format!(
                    "cut from '{}' to '{}' risks a jump cut (angle delta {angle_deg:.1} deg < {JUMP_CUT_ANGLE_DEG:.0}, scale delta {:.1}% < {:.0}%)",
                    prev.shot_id,
                    curr.shot_id,
                    scale_delta * 100.0,
                    JUMP_CUT_SCALE_RATIO * 100.0
                ),
                json!({
                    "prevShotId": prev.shot_id,
                    "currShotId": curr.shot_id,
                    "angleDeltaDeg": round_f64(angle_deg, 2),
                    "scaleDeltaRatio": round_f64(scale_delta, 4),
                    "minAngleDeg": JUMP_CUT_ANGLE_DEG,
                    "minScaleRatio": JUMP_CUT_SCALE_RATIO,
                }),
            ));
        }
    }
}

fn check_teleport_velocity(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_TELEPORT, input) else {
        return;
    };
    let fps = input.timeline.fps.max(1) as f32;
    let mut acc = RangeAccumulator::default();

    for pair in input.timeline.frames.windows(2) {
        let (prev_f, curr_f) = (&pair[0], &pair[1]);
        if prev_f.shot_id != curr_f.shot_id {
            continue;
        }
        for (eid, curr_e) in &curr_f.entities {
            if curr_e.teleport {
                continue;
            }
            let Some(prev_e) = prev_f.entities.get(eid) else {
                continue;
            };
            let disp = curr_e.position.distance(prev_e.position);
            let vel_mps = disp * fps;
            let ang_deg = curr_e.rotation.angle_between(prev_e.rotation).to_degrees();
            let ang_dps = ang_deg * fps;
            if vel_mps > MAX_LINEAR_VELOCITY_MPS || ang_dps > MAX_ANGULAR_VELOCITY_DPS {
                let score =
                    (vel_mps / MAX_LINEAR_VELOCITY_MPS).max(ang_dps / MAX_ANGULAR_VELOCITY_DPS);
                acc.record(
                    RULE_TELEPORT,
                    severity,
                    &curr_f.shot_id,
                    curr_f.frame,
                    vec![eid.clone()],
                    score,
                    format!(
                        "entity '{eid}' snaps between frames {}->{} ({vel_mps:.1} m/s, {ang_dps:.1} deg/s)",
                        prev_f.frame, curr_f.frame
                    ),
                    json!({
                        "linearDisplacementMeters": round_f64(disp, 4),
                        "linearVelocityMps": round_f64(vel_mps, 2),
                        "maxLinearVelocityMps": MAX_LINEAR_VELOCITY_MPS,
                        "angularDeltaDeg": round_f64(ang_deg, 2),
                        "angularVelocityDps": round_f64(ang_dps, 2),
                        "maxAngularVelocityDps": MAX_ANGULAR_VELOCITY_DPS,
                    }),
                );
            }
        }
    }
    acc.flush(out);
}
