//! Subject occlusion visibility (`parry3d` raycast + `instance_mask`) and WCAG readability checks.

use std::collections::BTreeSet;

use glam::Vec3;
use rostra_ir::{ConstraintSpec, EntityRole, EntityTransform, EvaluatedFrame};
use serde_json::json;

use crate::diagnostic::{Diagnostic, RenderedFrameMetrics, SkippedCheck};
use crate::rules::spatial_proxy::{EntityShape3d, build_entity_shapes_3d, cast_ray_against_shapes};
use crate::rules::{
    GateInput, RangeAccumulator, resolve_entity_in_frame, round_f64, rule_sev, world_aabb,
};

const RULE_VISIBILITY: &str = "rostra/frame/subject-visibility";
const RULE_CONTRAST: &str = "rostra/frame/readability-contrast";

/// Explicit skipped-check reason emitted when `rendered_frames` is not supplied.
pub const RENDERED_METRICS_UNAVAILABLE: &str = "RENDERED_METRICS_UNAVAILABLE";

fn sample_subject_points(w_min: Vec3, w_max: Vec3, cam_pos: Vec3) -> Vec<Vec3> {
    let center = (w_min + w_max) * 0.5;
    let size = (w_max - w_min).max(Vec3::splat(0.02));
    let to_cam = (cam_pos - center).normalize_or(Vec3::Z);
    let horiz = Vec3::new(to_cam.z, 0.0, -to_cam.x).normalize_or(Vec3::X);
    let half_w = (horiz.x.abs() * size.x + horiz.z.abs() * size.z) * 0.38;
    let mut pts = Vec::with_capacity(15);
    for iy in 0..5 {
        let vy = w_min.y + size.y * (0.12 + 0.76 * (iy as f32 / 4.0));
        for ix in [-1.0_f32, 0.0, 1.0] {
            pts.push(Vec3::new(center.x, vy, center.z) + horiz * (ix * half_w));
        }
    }
    pts
}

fn raycast_visibility(
    cam_pos: Vec3,
    subject: &EntityTransform,
    w_min: Vec3,
    w_max: Vec3,
    occluders_shapes: &[(&str, Vec<EntityShape3d>)],
) -> (f32, Vec<String>) {
    let sample_pts = sample_subject_points(w_min, w_max, cam_pos);
    let mut visible_hits = 0usize;
    let mut occluder_ids = BTreeSet::new();
    for pt in &sample_pts {
        let delta = *pt - cam_pos;
        let dist = delta.length();
        if dist <= 1e-4 {
            visible_hits += 1;
            continue;
        }
        let dir = delta / dist;
        let max_toi = (dist - 0.02).max(1e-4);
        let mut blocked = false;
        for (oid, shapes) in occluders_shapes {
            if *oid == subject.entity_id {
                continue;
            }
            if cast_ray_against_shapes(cam_pos, dir, max_toi, shapes).is_some() {
                blocked = true;
                occluder_ids.insert((*oid).to_owned());
            }
        }
        if !blocked {
            visible_hits += 1;
        }
    }
    let ratio = visible_hits as f32 / sample_pts.len().max(1) as f32;
    (ratio, occluder_ids.into_iter().collect())
}

fn attached_children_of(input: &GateInput<'_>, parent_id: &str) -> BTreeSet<String> {
    input
        .scene
        .constraints
        .iter()
        .filter_map(|c| match c {
            ConstraintSpec::AttachTo {
                entity_id,
                parent_id: pid,
                ..
            } if pid == parent_id => Some(entity_id.clone()),
            _ => None,
        })
        .collect()
}

fn find_rendered_metrics<'a>(
    input: &'a GateInput<'_>,
    frame: &EvaluatedFrame,
) -> Option<&'a RenderedFrameMetrics> {
    input
        .rendered_frames?
        .iter()
        .find(|m| m.frame == frame.frame && m.shot_id == frame.shot_id)
}

pub(super) fn check_subject_visibility(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_VISIBILITY, input) else {
        return;
    };
    let avoid_rules: Vec<(&str, f32)> = input
        .scene
        .constraints
        .iter()
        .filter_map(|c| match c {
            ConstraintSpec::AvoidOcclusion {
                subject_id,
                min_visibility,
            } => Some((subject_id.as_str(), *min_visibility)),
            _ => None,
        })
        .collect();
    if avoid_rules.is_empty() {
        return;
    }

    let mut acc = RangeAccumulator::default();
    for frame in &input.timeline.frames {
        let mut shape_cache: Option<Vec<(&str, Vec<EntityShape3d>)>> = None;
        for &(subject_id, min_vis) in &avoid_rules {
            let Some(subject) = resolve_entity_in_frame(frame, subject_id) else {
                continue;
            };
            if !subject.visible {
                continue;
            }
            let rendered_opt = find_rendered_metrics(input, frame).and_then(|m| {
                m.mask_visibility
                    .get(subject_id)
                    .or_else(|| m.mask_visibility.get(&subject.entity_id))
                    .copied()
                    .map(|ratio| {
                        let occ = m
                            .mask_occluders
                            .get(subject_id)
                            .or_else(|| m.mask_occluders.get(&subject.entity_id))
                            .cloned()
                            .unwrap_or_default();
                        (ratio, occ, "instance-mask")
                    })
            });

            let (ratio, occluders, method) = match rendered_opt {
                Some(res) => res,
                None => {
                    let Some((w_min, w_max)) = world_aabb(input, subject) else {
                        continue;
                    };
                    let attached = attached_children_of(input, &subject.entity_id);
                    let cache = shape_cache.get_or_insert_with(|| {
                        frame
                            .entities
                            .values()
                            .filter(|e| {
                                e.visible
                                    && !matches!(
                                        e.role,
                                        EntityRole::Floor
                                            | EntityRole::Backdrop
                                            | EntityRole::Background
                                    )
                            })
                            .map(|e| {
                                (
                                    e.entity_id.as_str(),
                                    build_entity_shapes_3d(input, frame, e),
                                )
                            })
                            .collect()
                    });
                    let filtered: Vec<(&str, Vec<EntityShape3d>)> = cache
                        .iter()
                        .filter(|(oid, _)| *oid != subject.entity_id && !attached.contains(*oid))
                        .map(|(oid, shapes)| {
                            (
                                *oid,
                                shapes
                                    .iter()
                                    .map(|s| EntityShape3d {
                                        pose: s.pose,
                                        shape: s.shape.clone(),
                                    })
                                    .collect(),
                            )
                        })
                        .collect();
                    let (r, occ) =
                        raycast_visibility(frame.camera.position, subject, w_min, w_max, &filtered);
                    (r, occ, "parry3d-raycast")
                }
            };

            if ratio < min_vis {
                let mut entities = vec![subject.entity_id.clone()];
                entities.extend(occluders.iter().cloned());
                acc.record(
                    RULE_VISIBILITY,
                    severity,
                    &frame.shot_id,
                    frame.frame,
                    entities,
                    min_vis - ratio,
                    format!(
                        "subject '{}' visible ratio {:.1}% is below required {:.1}% (occluders: {})",
                        subject.entity_id,
                        ratio * 100.0,
                        min_vis * 100.0,
                        if occluders.is_empty() {
                            "unknown".to_owned()
                        } else {
                            occluders.join(", ")
                        }
                    ),
                    json!({
                        "visibleRatio": round_f64(ratio, 4),
                        "minVisibility": round_f64(min_vis, 4),
                        "occluders": occluders,
                        "method": method,
                    }),
                );
            }
        }
    }
    acc.flush(out);
}

pub(super) fn check_readability_contrast(
    input: &GateInput<'_>,
    out: &mut Vec<Diagnostic>,
    skipped: &mut Vec<SkippedCheck>,
) {
    let Some(severity) = rule_sev(RULE_CONTRAST, input) else {
        return;
    };
    let Some(rendered_frames) = input.rendered_frames else {
        skipped.push(SkippedCheck {
            rule_id: RULE_CONTRAST.to_owned(),
            reason: RENDERED_METRICS_UNAVAILABLE.to_owned(),
            detail: "no rendered frame metrics supplied; skipping WCAG contrast verification"
                .to_owned(),
        });
        return;
    };

    let mut acc = RangeAccumulator::default();
    for rf in rendered_frames {
        for sample in &rf.contrast_samples {
            let min_req = if sample.min_required > 0.0 {
                sample.min_required
            } else {
                4.5
            };
            if sample.contrast_ratio < min_req {
                let entities = if sample.entities.is_empty() {
                    vec![sample.label.clone()]
                } else {
                    sample.entities.clone()
                };
                acc.record(
                    RULE_CONTRAST,
                    severity,
                    &rf.shot_id,
                    rf.frame,
                    entities,
                    min_req - sample.contrast_ratio,
                    format!(
                        "contrast sample '{}' is {:.2}:1 (minimum {:.2}:1)",
                        sample.label, sample.contrast_ratio, min_req
                    ),
                    json!({
                        "label": sample.label,
                        "contrastRatio": round_f64(sample.contrast_ratio, 3),
                        "minRequired": round_f64(min_req, 3),
                        "foregroundHex": sample.foreground_hex,
                        "backgroundHex": sample.background_hex,
                    }),
                );
            }
        }
    }
    acc.flush(out);
}

/// Compute WCAG 2.2 relative luminance contrast ratio between two `#rrggbb` hex colors.
pub fn wcag_contrast_ratio(fg_hex: &str, bg_hex: &str) -> Option<f32> {
    let l1 = relative_luminance(fg_hex)?;
    let l2 = relative_luminance(bg_hex)?;
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Some((hi + 0.05) / (lo + 0.05))
}

fn relative_luminance(hex: &str) -> Option<f32> {
    let raw = hex.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
    let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
    let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
    let lin = |c: u8| -> f32 {
        let s = f32::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b))
}
