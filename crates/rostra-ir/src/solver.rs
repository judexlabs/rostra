use std::collections::{BTreeMap, BTreeSet, VecDeque};

use glam::{Quat, Vec3};

use crate::constraints::{
    BoundsProvider, CONSTRAINT_TOLERANCE_METERS, ConstraintResidual, EntityTransform,
};
use crate::scene::euler_yxz_deg_to_quat;
use crate::stage::{ActionClip, ConstraintSpec, GroundMode};

pub(crate) fn topo_order(
    entities: &BTreeMap<String, EntityTransform>,
    constraints: &[ConstraintSpec],
    residuals: &mut Vec<ConstraintResidual>,
) -> Vec<String> {
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut rev: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in entities.keys() {
        deps.entry(id.clone()).or_default();
        rev.entry(id.clone()).or_default();
    }
    for c in constraints {
        let edge = match c {
            ConstraintSpec::AttachTo {
                entity_id,
                parent_id,
                ..
            } => Some((entity_id.as_str(), parent_id.as_str())),
            ConstraintSpec::OnTopOf {
                entity_id,
                support_id,
                ..
            } => Some((entity_id.as_str(), support_id.as_str())),
            ConstraintSpec::FaceTarget {
                entity_id,
                target_id,
            } => Some((entity_id.as_str(), target_id.as_str())),
            _ => None,
        };
        if let Some((child, parent)) = edge
            && entities.contains_key(child)
            && entities.contains_key(parent)
        {
            deps.entry(child.to_owned())
                .or_default()
                .insert(parent.to_owned());
            rev.entry(parent.to_owned())
                .or_default()
                .insert(child.to_owned());
        }
    }

    let mut queue: VecDeque<String> = deps
        .iter()
        .filter(|(_, d)| d.is_empty())
        .map(|(id, _)| id.clone())
        .collect();
    let mut order = Vec::with_capacity(entities.len());
    while let Some(node) = queue.pop_front() {
        order.push(node.clone());
        if let Some(children) = rev.get(&node) {
            let mut sorted_children: Vec<_> = children.iter().cloned().collect();
            sorted_children.sort();
            for child in sorted_children {
                if let Some(child_deps) = deps.get_mut(&child) {
                    child_deps.remove(&node);
                    if child_deps.is_empty() {
                        queue.push_back(child);
                    }
                }
            }
        }
    }
    if order.len() < entities.len() {
        let cycle_ids: Vec<String> = entities
            .keys()
            .filter(|id| !order.contains(id))
            .cloned()
            .collect();
        residuals.push(ConstraintResidual {
            constraint_type: "support_cycle".to_owned(),
            entities: cycle_ids.clone(),
            residual_meters: 1.0,
            message: format!(
                "constraint dependency cycle involving {}",
                cycle_ids.join(", ")
            ),
        });
    }
    order
}

fn combined_bone_rotations(
    entity: &EntityTransform,
    active_actions: &BTreeMap<String, Vec<ActionClip>>,
    bounds: &dyn BoundsProvider,
    local_frame: u32,
    fps: u32,
    seed: u64,
) -> BTreeMap<String, Quat> {
    let mut combined = match active_actions.get(&entity.entity_id) {
        Some(clips) if !clips.is_empty() => {
            bounds.sample_action_bones(&entity.asset_id, clips, local_frame, fps, seed)
        }
        _ => BTreeMap::new(),
    };
    for (bone, &authored) in &entity.bone_rotations {
        let mut q = authored.normalize();
        if q.w < 0.0 {
            q = -q;
        }
        let entry = combined.entry(bone.clone()).or_insert(Quat::IDENTITY);
        *entry = (entry.normalize() * q).normalize();
    }
    combined
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_entity_constraints(
    entity_id: &str,
    constraints: &[ConstraintSpec],
    attached_ids: &BTreeSet<String>,
    active_actions: &BTreeMap<String, Vec<ActionClip>>,
    local_frame: u32,
    fps: u32,
    seed: u64,
    bounds: &dyn BoundsProvider,
    entities: &mut BTreeMap<String, EntityTransform>,
    residuals: &mut Vec<ConstraintResidual>,
) {
    let empty_bones = BTreeMap::new();
    for c in constraints {
        match c {
            ConstraintSpec::AttachTo {
                entity_id: cid,
                parent_id,
                bone,
                offset,
                rotation_deg,
                ..
            } if cid == entity_id && parent_id != entity_id => {
                if let Some(mut parent) = entities.get(parent_id).cloned() {
                    let parent_mat = bone
                        .as_deref()
                        .and_then(|b| {
                            parent.bone_rotations = combined_bone_rotations(
                                &parent,
                                active_actions,
                                bounds,
                                local_frame,
                                fps,
                                seed,
                            );
                            bounds.bone_world_transform(parent_id, b, &parent)
                        })
                        .unwrap_or_else(|| parent.matrix());
                    let (_, parent_rot, parent_pos) = parent_mat.to_scale_rotation_translation();
                    let local_rot = euler_yxz_deg_to_quat(*rotation_deg);
                    if let Some(ent) = entities.get_mut(entity_id) {
                        ent.position = parent_pos + parent_rot * Vec3::from_array(*offset);
                        ent.rotation = (parent_rot * local_rot).normalize();
                    }
                }
            }
            ConstraintSpec::OnTopOf {
                entity_id: cid,
                support_id,
                offset,
            } if cid == entity_id && support_id != entity_id => {
                if attached_ids.contains(entity_id) {
                    residuals.push(ConstraintResidual {
                        constraint_type: "on_top_of".to_owned(),
                        entities: vec![entity_id.to_owned(), support_id.clone()],
                        residual_meters: 1.0,
                        message: format!(
                            "entity '{entity_id}' declares both attach_to and on_top_of"
                        ),
                    });
                    continue;
                }
                let Some(support) = entities.get(support_id).cloned() else {
                    continue;
                };
                let support_top = bounds
                    .support_y(support_id, &support.matrix())
                    .or_else(|| bounds.highest_world_y(&support.asset_id, &support));
                if let (Some(top_y), Some(ent)) = (support_top, entities.get_mut(entity_id)) {
                    ent.position.x += offset[0];
                    ent.position.z += offset[2];
                    let posed_bones = combined_bone_rotations(
                        ent,
                        active_actions,
                        bounds,
                        local_frame,
                        fps,
                        seed,
                    );
                    if let Some(low_y) = bounds.lowest_world_y(&ent.asset_id, ent, &posed_bones) {
                        ent.position.y += (top_y + offset[1]) - low_y;
                    }
                }
            }
            ConstraintSpec::OnGround {
                entity_id: cid,
                mode,
                airborne,
            } if cid == entity_id && !*airborne => {
                let Some(ent) = entities.get_mut(entity_id) else {
                    continue;
                };
                let posed_bones;
                let bones = match mode {
                    GroundMode::PerFrame => {
                        posed_bones = combined_bone_rotations(
                            ent,
                            active_actions,
                            bounds,
                            local_frame,
                            fps,
                            seed,
                        );
                        &posed_bones
                    }
                    GroundMode::Rest => &empty_bones,
                };
                if let Some(low_y) = bounds.lowest_world_y(&ent.asset_id, ent, bones) {
                    if attached_ids.contains(entity_id) {
                        if low_y.abs() > CONSTRAINT_TOLERANCE_METERS {
                            residuals.push(ConstraintResidual {
                                constraint_type: "on_ground".to_owned(),
                                entities: vec![entity_id.to_owned()],
                                residual_meters: low_y.abs(),
                                message: format!(
                                    "attached entity '{entity_id}' conflicts with on_ground by {:.4}m",
                                    low_y.abs()
                                ),
                            });
                        }
                    } else {
                        ent.position.y -= low_y;
                    }
                }
            }
            ConstraintSpec::FaceTarget {
                entity_id: cid,
                target_id,
            } if cid == entity_id && target_id != entity_id => {
                let target_pos = entities.get(target_id).map(|t| t.position);
                if let (Some(tpos), Some(ent)) = (target_pos, entities.get_mut(entity_id)) {
                    let delta = Vec3::new(tpos.x - ent.position.x, 0.0, tpos.z - ent.position.z);
                    if delta.length_squared() > 1e-8 {
                        ent.rotation = Quat::from_rotation_y(delta.x.atan2(delta.z));
                    }
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn check_clearance_assertions(
    constraints: &[ConstraintSpec],
    bounds: &dyn BoundsProvider,
    entities: &BTreeMap<String, EntityTransform>,
    residuals: &mut Vec<ConstraintResidual>,
) {
    for c in constraints {
        let ConstraintSpec::KeepClearance {
            entity_a,
            entity_b,
            min_meters,
        } = c
        else {
            continue;
        };
        let (Some(a), Some(b)) = (entities.get(entity_a), entities.get(entity_b)) else {
            continue;
        };
        let gap = aabb_separation_distance(bounds, a, b);
        if gap < *min_meters - CONSTRAINT_TOLERANCE_METERS {
            residuals.push(ConstraintResidual {
                constraint_type: "keep_clearance".to_owned(),
                entities: vec![entity_a.clone(), entity_b.clone()],
                residual_meters: *min_meters - gap,
                message: format!(
                    "clearance between '{entity_a}' and '{entity_b}' is {gap:.4}m (< {min_meters:.4}m)"
                ),
            });
        }
    }
}

fn aabb_separation_distance(
    bounds: &dyn BoundsProvider,
    a: &EntityTransform,
    b: &EntityTransform,
) -> f32 {
    if let (Some(ba), Some(bb)) = (
        bounds.local_bounds(&a.asset_id),
        bounds.local_bounds(&b.asset_id),
    ) {
        let (a_min, a_max) = ba.world_aabb(a);
        let (b_min, b_max) = bb.world_aabb(b);
        let dx = (a_min.x - b_max.x).max(b_min.x - a_max.x).max(0.0);
        let dy = (a_min.y - b_max.y).max(b_min.y - a_max.y).max(0.0);
        let dz = (a_min.z - b_max.z).max(b_min.z - a_max.z).max(0.0);
        Vec3::new(dx, dy, dz).length()
    } else {
        a.position.distance(b.position)
    }
}
