//! Posed `parry3d`/`parry2d` collision proxies, raycasting, and joint-limit helpers.

use glam::{EulerRot, Mat4, Quat, Vec3};
use parry3d::math::{Pose as Pose3, Rot3, Vec3 as PVec3};
use parry3d::query::{self, Ray};
use parry3d::shape::{Ball, Capsule, Cuboid, Cylinder, SharedShape};
use rostra_ir::{AssetSpec, EntityTransform, EvaluatedFrame, PrimitiveKind};

use crate::rules::{
    GateInput, asset_spec, is_2d_asset, joint_limits_for_bone, local_bounds,
    resolve_posed_bone_mats,
};

const CARD_2D_Z_OVERLAP_M: f32 = 0.05;

pub(crate) struct EntityShape3d {
    pub(crate) pose: Pose3,
    pub(crate) shape: SharedShape,
}

pub(crate) fn to_pvec3(v: Vec3) -> PVec3 {
    PVec3::new(v.x, v.y, v.z)
}

fn to_pose3(pos: Vec3, rot: Quat) -> Pose3 {
    let n = rot.normalize();
    Pose3::from_parts(to_pvec3(pos), Rot3::from_xyzw(n.x, n.y, n.z, n.w))
}

/// Build posed `parry3d` collision proxies for a 3D entity in world space.
pub(crate) fn build_entity_shapes_3d(
    input: &GateInput<'_>,
    frame: &EvaluatedFrame,
    entity: &EntityTransform,
) -> Vec<EntityShape3d> {
    if is_2d_asset(input.scene, &entity.asset_id) {
        return Vec::new();
    }
    let scale_max = entity
        .scale
        .x
        .abs()
        .max(entity.scale.y.abs())
        .max(entity.scale.z.abs())
        .max(1e-4);

    if let (Some(ch), Some(posed_mats)) = (
        input
            .assets
            .and_then(|b| b.characters.get(&entity.asset_id)),
        resolve_posed_bone_mats(input, frame, entity),
    ) && !ch.bone_colliders.is_empty()
    {
        let ent_mat = entity.matrix();
        let mut out = Vec::with_capacity(ch.bone_colliders.len());
        for bc in &ch.bone_colliders {
            let Some(bone) = ch.skeleton.bones.get(bc.bone_index) else {
                continue;
            };
            let Some(&bone_world) = posed_mats.get(bc.bone_index) else {
                continue;
            };
            let ibm = Mat4::from_cols_array_2d(&bone.inverse_bind_matrix);
            let skin_mat = ent_mat * bone_world * ibm;
            let a_rest = bc.capsule.segment.a;
            let b_rest = bc.capsule.segment.b;
            let a = skin_mat.transform_point3(Vec3::new(a_rest.x, a_rest.y, a_rest.z));
            let b = skin_mat.transform_point3(Vec3::new(b_rest.x, b_rest.y, b_rest.z));
            if !a.is_finite() || !b.is_finite() {
                continue;
            }
            let cap = Capsule::new(
                to_pvec3(a),
                to_pvec3(b),
                (bc.capsule.radius * scale_max).max(0.002),
            );
            out.push(EntityShape3d {
                pose: Pose3::IDENTITY,
                shape: SharedShape::new(cap),
            });
        }
        return out;
    }

    if let Some(AssetSpec::Parametric3d(spec)) = asset_spec(input.scene, &entity.asset_id)
        && spec.children.is_empty()
    {
        let sx = entity.scale.x.abs().max(1e-4);
        let sy = entity.scale.y.abs().max(1e-4);
        let sz = entity.scale.z.abs().max(1e-4);
        let shape = match spec.primitive {
            Some(PrimitiveKind::Box) => {
                let s = spec.size.unwrap_or([1.0, 1.0, 1.0]);
                SharedShape::new(Cuboid::new(PVec3::new(
                    s[0] * sx * 0.5,
                    s[1] * sy * 0.5,
                    s[2] * sz * 0.5,
                )))
            }
            Some(PrimitiveKind::Sphere) => {
                SharedShape::new(Ball::new(spec.radius.unwrap_or(0.5) * scale_max))
            }
            Some(PrimitiveKind::Cylinder) => {
                let r = spec.radius.unwrap_or(0.5) * sx.max(sz);
                let hh = spec.height.unwrap_or(1.0) * sy * 0.5;
                SharedShape::new(Cylinder::new(hh.max(1e-4), r.max(1e-4)))
            }
            Some(PrimitiveKind::Capsule) => {
                let r = spec.radius.unwrap_or(0.25) * sx.max(sz);
                let hh = ((spec.height.unwrap_or(r * 4.0) * sy) - 2.0 * r).max(0.0) * 0.5;
                SharedShape::new(Capsule::new_y(hh, r.max(1e-4)))
            }
            _ => {
                let Some(lb) = local_bounds(input, &entity.asset_id) else {
                    return Vec::new();
                };
                let he = lb.size() * entity.scale.abs() * 0.5;
                let center = entity.position + entity.rotation * (lb.center() * entity.scale);
                return vec![EntityShape3d {
                    pose: to_pose3(center, entity.rotation),
                    shape: SharedShape::new(Cuboid::new(to_pvec3(he.max(Vec3::splat(1e-4))))),
                }];
            }
        };
        return vec![EntityShape3d {
            pose: to_pose3(entity.position, entity.rotation),
            shape,
        }];
    }

    let Some(lb) = local_bounds(input, &entity.asset_id) else {
        return Vec::new();
    };
    let size = (lb.size() * entity.scale.abs()).max(Vec3::splat(1e-4));
    let center = entity.position + entity.rotation * (lb.center() * entity.scale);
    if matches!(
        asset_spec(input.scene, &entity.asset_id),
        Some(AssetSpec::StylizedHumanoid(_) | AssetSpec::GltfVrm(_))
    ) {
        let r = (size.x.min(size.z) * 0.5).max(0.02);
        let hh = (size.y * 0.5 - r).max(0.0);
        return vec![EntityShape3d {
            pose: to_pose3(center, entity.rotation),
            shape: SharedShape::new(Capsule::new_y(hh, r)),
        }];
    }
    vec![EntityShape3d {
        pose: to_pose3(center, entity.rotation),
        shape: SharedShape::new(Cuboid::new(to_pvec3(size * 0.5))),
    }]
}

/// Return the nearest hit distance along a ray against `shapes`, if any.
pub(crate) fn cast_ray_against_shapes(
    origin: Vec3,
    dir: Vec3,
    max_toi: f32,
    shapes: &[EntityShape3d],
) -> Option<f32> {
    let ray = Ray::new(to_pvec3(origin), to_pvec3(dir));
    let mut best: Option<f32> = None;
    for s in shapes {
        if let Some(toi) = s.shape.cast_ray(&s.pose, &ray, max_toi, true)
            && best.is_none_or(|b| toi < b)
        {
            best = Some(toi);
        }
    }
    best
}

pub(crate) fn pair_penetration_3d(
    shapes_a: &[EntityShape3d],
    shapes_b: &[EntityShape3d],
) -> Option<(f32, [f32; 3], [f32; 3])> {
    let mut worst: Option<(f32, [f32; 3], [f32; 3])> = None;
    for a in shapes_a {
        for b in shapes_b {
            if let Ok(Some(contact)) =
                query::contact(&a.pose, a.shape.as_ref(), &b.pose, b.shape.as_ref(), 0.0)
                && contact.dist < 0.0
            {
                let depth = -contact.dist;
                if worst.is_none_or(|w| depth > w.0) {
                    worst = Some((
                        depth,
                        [contact.normal1.x, contact.normal1.y, contact.normal1.z],
                        [contact.point1.x, contact.point1.y, contact.point1.z],
                    ));
                }
            }
        }
    }
    worst
}

pub(crate) fn pair_penetration_2d(
    input: &GateInput<'_>,
    a: &EntityTransform,
    b: &EntityTransform,
) -> Option<(f32, [f32; 3], [f32; 3])> {
    if (a.position.z - b.position.z).abs() > CARD_2D_Z_OVERLAP_M {
        return None;
    }
    let lb_a = local_bounds(input, &a.asset_id)?;
    let lb_b = local_bounds(input, &b.asset_id)?;
    let sa = (lb_a.size() * a.scale.abs()) * 0.5;
    let sb = (lb_b.size() * b.scale.abs()) * 0.5;
    let ca = a.position + lb_a.center() * a.scale;
    let cb = b.position + lb_b.center() * b.scale;
    let pose_a = parry2d::math::Pose::translation(ca.x, ca.y);
    let pose_b = parry2d::math::Pose::translation(cb.x, cb.y);
    let shape_a =
        parry2d::shape::Cuboid::new(parry2d::math::Vec2::new(sa.x.max(1e-4), sa.y.max(1e-4)));
    let shape_b =
        parry2d::shape::Cuboid::new(parry2d::math::Vec2::new(sb.x.max(1e-4), sb.y.max(1e-4)));
    if let Ok(Some(c)) = parry2d::query::contact(&pose_a, &shape_a, &pose_b, &shape_b, 0.0)
        && c.dist < 0.0
    {
        return Some((
            -c.dist,
            [c.normal1.x, c.normal1.y, 0.0],
            [c.point1.x, c.point1.y, ca.z],
        ));
    }
    None
}

pub(crate) fn bone_keyframe_deg(kf: &rostra_ir::BoneKeyframe) -> Option<[f32; 3]> {
    if let Some(deg) = kf.rotation_deg {
        return Some(deg);
    }
    kf.rotation_quat.map(|q| {
        let (y, x, z) = Quat::from_xyzw(q[0], q[1], q[2], q[3])
            .normalize()
            .to_euler(EulerRot::YXZ);
        [x.to_degrees(), y.to_degrees(), z.to_degrees()]
    })
}

fn clamp_axis_finite(value: f32, lo: f32, hi: f32) -> (f32, bool) {
    if !value.is_finite() {
        return (0.0_f32.clamp(lo, hi), true);
    }
    let clamped = value.clamp(lo, hi);
    (clamped, (value - clamped).abs() > 1e-3)
}

pub(crate) fn clamp_deg_for_bone(
    input: &GateInput<'_>,
    asset_id: &str,
    bone: &str,
    deg: [f32; 3],
) -> (Option<[f32; 3]>, Option<[[f32; 2]; 3]>) {
    if let Some(lim) = joint_limits_for_bone(bone) {
        let (cx, ex) = clamp_axis_finite(deg[0], lim[0][0], lim[0][1]);
        let (cy, ey) = clamp_axis_finite(deg[1], lim[1][0], lim[1][1]);
        let (cz, ez) = clamp_axis_finite(deg[2], lim[2][0], lim[2][1]);
        return ((ex || ey || ez).then_some([cx, cy, cz]), Some(lim));
    }
    if let Some(AssetSpec::Puppet2d(p)) = asset_spec(input.scene, asset_id)
        && let Some(joint) = p.joints.iter().find(|j| j.name == bone)
    {
        let min_z = joint.min_angle_deg.unwrap_or(-180.0);
        let max_z = joint.max_angle_deg.unwrap_or(180.0);
        let lim = [[-180.0, 180.0], [-180.0, 180.0], [min_z, max_z]];
        let (cx, ex) = clamp_axis_finite(deg[0], -180.0, 180.0);
        let (cy, ey) = clamp_axis_finite(deg[1], -180.0, 180.0);
        let (cz, ez) = clamp_axis_finite(deg[2], min_z, max_z);
        return ((ex || ey || ez).then_some([cx, cy, cz]), Some(lim));
    }
    if deg.iter().any(|v| !v.is_finite()) {
        let lim = [[-180.0, 180.0]; 3];
        let (cx, _) = clamp_axis_finite(deg[0], -180.0, 180.0);
        let (cy, _) = clamp_axis_finite(deg[1], -180.0, 180.0);
        let (cz, _) = clamp_axis_finite(deg[2], -180.0, 180.0);
        return (Some([cx, cy, cz]), Some(lim));
    }
    (None, None)
}
