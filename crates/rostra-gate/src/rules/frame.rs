//! Framing safe-area and shot-scale consistency rules (`rostra/frame/*`).

use std::collections::BTreeSet;

use glam::Vec3;
use rostra_ir::{AssetSpec, ConstraintSpec, EntityRole};
use serde_json::json;

use crate::diagnostic::{Diagnostic, SkippedCheck, build_diagnostic};
use crate::profile::{missing_control_channels, profile_policy};
use crate::rules::frame_visibility::{check_readability_contrast, check_subject_visibility};
use crate::rules::{
    GateInput, RangeAccumulator, asset_spec, project_to_screen, resolve_entity_in_frame, round_f64,
    rule_sev, shot_spec, world_aabb,
};

pub use crate::rules::frame_visibility::{RENDERED_METRICS_UNAVAILABLE, wcag_contrast_ratio};

const RULE_SAFE_AREA: &str = "rostra/frame/subject-in-safe-area";
const RULE_SHOT_SCALE: &str = "rostra/frame/shot-scale-consistency";

pub(crate) fn evaluate(
    input: &GateInput<'_>,
    diagnostics: &mut Vec<Diagnostic>,
    skipped: &mut Vec<SkippedCheck>,
) {
    check_subject_in_safe_area(input, diagnostics);
    check_subject_visibility(input, diagnostics);
    check_readability_contrast(input, diagnostics, skipped);
    check_shot_scale_consistency(input, diagnostics);
}

fn check_subject_in_safe_area(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_SAFE_AREA, input) else {
        return;
    };
    let policy = profile_policy(input.scene.project.profile);
    let aspect =
        (input.timeline.resolution[0].max(1) as f32) / (input.timeline.resolution[1].max(1) as f32);
    let mut acc = RangeAccumulator::default();

    for frame in &input.timeline.frames {
        let Some(shot) = shot_spec(input.scene, &frame.shot_id) else {
            continue;
        };
        let mut subject_ids: BTreeSet<String> = BTreeSet::new();
        if let Some(ps) = &shot.primary_subject {
            subject_ids.insert(ps.clone());
        }
        for c in &input.scene.constraints {
            if let ConstraintSpec::FrameSubject { actor_id, .. } = c {
                subject_ids.insert(actor_id.clone());
            }
        }
        if subject_ids.is_empty() {
            for entity in frame.entities.values() {
                if entity.visible && entity.role == EntityRole::Hero {
                    subject_ids.insert(entity.entity_id.clone());
                }
            }
        }

        let action_m = policy.action_safe_margins;
        for sid in subject_ids {
            let Some(entity) = resolve_entity_in_frame(frame, &sid) else {
                continue;
            };
            if !entity.visible {
                continue;
            }
            let Some((w_min, w_max)) = world_aabb(input, entity) else {
                continue;
            };
            let is_humanoid = matches!(
                asset_spec(input.scene, &entity.asset_id),
                Some(AssetSpec::StylizedHumanoid(_) | AssetSpec::GltfVrm(_))
            );
            let anchors = if is_humanoid {
                let cx = (w_min.x + w_max.x) * 0.5;
                let cz = (w_min.z + w_max.z) * 0.5;
                let h = w_max.y - w_min.y;
                vec![
                    Vec3::new(cx, w_min.y + h * 0.88, cz),
                    Vec3::new(cx, w_min.y + h * 0.65, cz),
                ]
            } else {
                let center = (w_min + w_max) * 0.5;
                vec![
                    center,
                    Vec3::new(w_min.x, w_max.y, center.z),
                    Vec3::new(w_max.x, w_min.y, center.z),
                ]
            };
            for pt in anchors {
                let violation = match project_to_screen(&frame.camera, aspect, pt) {
                    None => Some(("behind_camera", [-1.0_f32, -1.0_f32], 1.0_f32)),
                    Some([sx, sy, _]) => {
                        let out_l = (action_m.left - sx).max(0.0);
                        let out_r = (sx - (1.0 - action_m.right)).max(0.0);
                        let out_t = (action_m.top - sy).max(0.0);
                        let out_b = (sy - (1.0 - action_m.bottom)).max(0.0);
                        let excess = out_l.max(out_r).max(out_t).max(out_b);
                        (excess > 1e-3).then_some(("outside_safe_area", [sx, sy], excess))
                    }
                };
                if let Some((reason, [sx, sy], excess)) = violation {
                    acc.record(
                        RULE_SAFE_AREA,
                        severity,
                        &frame.shot_id,
                        frame.frame,
                        vec![entity.entity_id.clone()],
                        excess,
                        format!(
                            "subject '{}' anchor breaches {} safe area ({reason}, screen=({sx:.3}, {sy:.3}))",
                            entity.entity_id,
                            policy.id.as_str()
                        ),
                        json!({
                            "reason": reason,
                            "screenPos": [round_f64(sx, 4), round_f64(sy, 4)],
                            "excessRatio": round_f64(excess, 4),
                            "margins": {
                                "top": action_m.top,
                                "left": action_m.left,
                                "right": action_m.right,
                                "bottom": action_m.bottom,
                            },
                        }),
                    );
                }
            }
        }

        let title_m = policy.title_safe_margins;
        for entity in frame.entities.values() {
            if !entity.visible
                || !matches!(
                    asset_spec(input.scene, &entity.asset_id),
                    Some(AssetSpec::Typography(_))
                )
            {
                continue;
            }
            let pts = match world_aabb(input, entity) {
                Some((w_min, w_max)) => {
                    let mut corners = Vec::with_capacity(8);
                    for x in [w_min.x, w_max.x] {
                        for y in [w_min.y, w_max.y] {
                            for z in [w_min.z, w_max.z] {
                                corners.push(Vec3::new(x, y, z));
                            }
                        }
                    }
                    corners
                }
                None => vec![entity.position],
            };
            for pt in pts {
                let violation = match project_to_screen(&frame.camera, aspect, pt) {
                    None => Some(("behind_camera", [-1.0_f32, -1.0_f32], 1.0_f32)),
                    Some([sx, sy, _]) => {
                        let excess = (title_m.left - sx)
                            .max(sx - (1.0 - title_m.right))
                            .max(title_m.top - sy)
                            .max(sy - (1.0 - title_m.bottom));
                        (excess > 1e-3).then_some(("caption_outside_title_safe", [sx, sy], excess))
                    }
                };
                if let Some((reason, [sx, sy], excess)) = violation {
                    acc.record(
                        RULE_SAFE_AREA,
                        severity,
                        &frame.shot_id,
                        frame.frame,
                        vec![entity.entity_id.clone()],
                        excess,
                        format!(
                            "caption '{}' sits outside {} title-safe area ({reason}, screen=({sx:.3}, {sy:.3}))",
                            entity.entity_id,
                            policy.id.as_str()
                        ),
                        json!({
                            "reason": reason,
                            "screenPos": [round_f64(sx, 4), round_f64(sy, 4)],
                            "excessRatio": round_f64(excess, 4),
                        }),
                    );
                }
            }
        }
    }

    let missing_channels = missing_control_channels(input.scene);
    if !missing_channels.is_empty() {
        out.push(build_diagnostic(
            RULE_SAFE_AREA,
            severity,
            None,
            None,
            vec!["outputs.controlPack.channels".to_owned()],
            format!(
                "control-pack profile is missing required channels: {}",
                missing_channels.join(", ")
            ),
            json!({ "missingChannels": missing_channels }),
        ));
    }

    acc.flush(out);
}

fn check_shot_scale_consistency(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_SHOT_SCALE, input) else {
        return;
    };
    let aspect =
        (input.timeline.resolution[0].max(1) as f32) / (input.timeline.resolution[1].max(1) as f32);

    for resolved in &input.timeline.shots {
        let Some(declared_scale) = resolved.scale else {
            continue;
        };
        let mid_frame_idx = (resolved.start_frame + resolved.duration_frames / 2) as usize;
        let Some(frame) = input.timeline.frames.get(mid_frame_idx).or_else(|| {
            input
                .timeline
                .frames
                .iter()
                .find(|f| f.shot_id == resolved.shot_id)
        }) else {
            continue;
        };
        let subject = resolved
            .primary_subject
            .as_deref()
            .and_then(|id| resolve_entity_in_frame(frame, id))
            .or_else(|| {
                frame
                    .entities
                    .values()
                    .find(|e| e.visible && e.role == EntityRole::Hero)
            });
        let Some(entity) = subject else {
            continue;
        };
        let Some((w_min, w_max)) = world_aabb(input, entity) else {
            continue;
        };
        let center = (w_min + w_max) * 0.5;
        let top_pt = Vec3::new(center.x, w_max.y, center.z);
        let bot_pt = Vec3::new(center.x, w_min.y, center.z);
        let (Some(top_s), Some(bot_s)) = (
            project_to_screen(&frame.camera, aspect, top_pt),
            project_to_screen(&frame.camera, aspect, bot_pt),
        ) else {
            continue;
        };
        let actual_ratio = (bot_s[1] - top_s[1]).abs();
        let (min_r, max_r) = declared_scale.target_vertical_ratio();
        if actual_ratio < min_r || actual_ratio > max_r {
            out.push(build_diagnostic(
                RULE_SHOT_SCALE,
                severity,
                Some(resolved.shot_id.clone()),
                Some([resolved.start_frame, resolved.end_frame.saturating_sub(1)]),
                vec![entity.entity_id.clone()],
                format!(
                    "shot '{}' declares '{declared_scale:?}' ({min_r:.2}-{max_r:.2}) but '{}' spans {actual_ratio:.3} vertically",
                    resolved.shot_id, entity.entity_id
                ),
                json!({
                    "declaredScale": format!("{declared_scale:?}").to_ascii_lowercase(),
                    "actualRatio": round_f64(actual_ratio, 4),
                    "expectedBand": [min_r, max_r],
                }),
            ));
        }
    }
}
