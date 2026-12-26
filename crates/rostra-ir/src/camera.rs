use std::collections::BTreeMap;

use glam::{Quat, Vec3};

use crate::constraints::{BoundsProvider, DEFAULT_DEPTH_RANGE, EntityTransform, SolvedCamera};
use crate::scene::{SceneIr, euler_yxz_deg_to_quat};
use crate::stage::{
    BoneKeyframe, CameraMode, CameraSpec, ConstraintSpec, Easing, ShotScale, ShotSpec, StageEntry,
    TransformKeyframe,
};

pub(crate) fn rotation_from_inputs(deg: Option<[f32; 3]>, quat: Option<[f32; 4]>) -> Quat {
    if let Some(q) = quat {
        let raw = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
        if raw.length_squared() > 1e-8 {
            return raw.normalize();
        }
    }
    deg.map_or(Quat::IDENTITY, euler_yxz_deg_to_quat)
}

pub(crate) fn interpolate_transform(
    entry: &StageEntry,
    local_frame: u32,
) -> (Vec3, Quat, Vec3, bool) {
    let base_pos = Vec3::from_array(entry.position);
    let base_rot = rotation_from_inputs(entry.rotation_deg, entry.rotation_quat);
    let base_scale = Vec3::from_array(entry.scale);
    if entry.keyframes.is_empty() {
        return (base_pos, base_rot, base_scale, entry.teleport);
    }

    let mut kfs: Vec<&TransformKeyframe> = entry.keyframes.iter().collect();
    kfs.sort_by_key(|k| k.frame);

    let prev = kfs.iter().rev().find(|k| k.frame <= local_frame).copied();
    let next = kfs.iter().find(|k| k.frame > local_frame).copied();
    match (prev, next) {
        (Some(a), Some(b)) if b.frame > a.frame => {
            let raw_t = (local_frame - a.frame) as f32 / (b.frame - a.frame) as f32;
            let t = b.easing.or(a.easing).unwrap_or(Easing::Linear).apply(raw_t);
            let p0 = a.position.map_or(base_pos, Vec3::from_array);
            let p1 = b.position.map_or(p0, Vec3::from_array);
            let r0 = if a.rotation_deg.is_some() || a.rotation_quat.is_some() {
                rotation_from_inputs(a.rotation_deg, a.rotation_quat)
            } else {
                base_rot
            };
            let r1 = if b.rotation_deg.is_some() || b.rotation_quat.is_some() {
                rotation_from_inputs(b.rotation_deg, b.rotation_quat)
            } else {
                r0
            };
            let s0 = a.scale.map_or(base_scale, Vec3::from_array);
            let s1 = b.scale.map_or(s0, Vec3::from_array);
            let teleport = entry.teleport || (a.teleport && local_frame == a.frame);
            (p0.lerp(p1, t), r0.slerp(r1, t), s0.lerp(s1, t), teleport)
        }
        (Some(a), _) => (
            a.position.map_or(base_pos, Vec3::from_array),
            if a.rotation_deg.is_some() || a.rotation_quat.is_some() {
                rotation_from_inputs(a.rotation_deg, a.rotation_quat)
            } else {
                base_rot
            },
            a.scale.map_or(base_scale, Vec3::from_array),
            entry.teleport || (a.teleport && local_frame == a.frame),
        ),
        (None, Some(b)) => (
            b.position.map_or(base_pos, Vec3::from_array),
            if b.rotation_deg.is_some() || b.rotation_quat.is_some() {
                rotation_from_inputs(b.rotation_deg, b.rotation_quat)
            } else {
                base_rot
            },
            b.scale.map_or(base_scale, Vec3::from_array),
            entry.teleport,
        ),
        (None, None) => (base_pos, base_rot, base_scale, entry.teleport),
    }
}

pub(crate) fn interpolate_bone_keyframes(kfs: &[BoneKeyframe], local_frame: u32) -> Option<Quat> {
    if kfs.is_empty() {
        return None;
    }
    let prev = kfs.iter().rev().find(|k| k.frame <= local_frame);
    let next = kfs.iter().find(|k| k.frame > local_frame);
    match (prev, next) {
        (Some(a), Some(b)) if b.frame > a.frame => {
            let raw_t = (local_frame - a.frame) as f32 / (b.frame - a.frame) as f32;
            let t = b.easing.or(a.easing).unwrap_or(Easing::Linear).apply(raw_t);
            let r0 = rotation_from_inputs(a.rotation_deg, a.rotation_quat);
            let r1 = rotation_from_inputs(b.rotation_deg, b.rotation_quat);
            Some(r0.slerp(r1, t))
        }
        (Some(a), _) => Some(rotation_from_inputs(a.rotation_deg, a.rotation_quat)),
        (None, Some(b)) => Some(rotation_from_inputs(b.rotation_deg, b.rotation_quat)),
        (None, None) => None,
    }
}

pub(crate) fn solve_camera(
    scene: &SceneIr,
    shot: &ShotSpec,
    bounds: &dyn BoundsProvider,
    entities: &BTreeMap<String, EntityTransform>,
    local_frame: u32,
    duration: u32,
) -> SolvedCamera {
    let cam = &shot.camera;
    let depth_range = cam.depth_range.unwrap_or(DEFAULT_DEPTH_RANGE);
    let up = Vec3::from_array(cam.up).normalize_or_zero();
    let up = if up.length_squared() > 0.5 {
        up
    } else {
        Vec3::Y
    };
    let ortho_height = cam.ortho_height.or_else(|| {
        (cam.mode == CameraMode::Orthographic)
            .then(|| scene.project.resolution[1] as f32 / scene.project.pixels_per_unit)
    });

    if cam.mode == CameraMode::AutoFrame {
        let (pos, target) = solve_auto_frame(scene, shot, bounds, entities);
        return SolvedCamera {
            mode: cam.mode,
            position: pos,
            target,
            up,
            fov_deg: cam.fov_deg,
            ortho_height,
            depth_range,
        };
    }

    let t_norm = if duration > 1 {
        local_frame as f32 / (duration - 1) as f32
    } else {
        0.0
    };
    let eased = cam.easing.apply(t_norm);
    let base_pos = Vec3::from_array(cam.position);
    let base_target = Vec3::from_array(cam.target);

    if !cam.keyframes.is_empty() {
        let (pos, target, fov) =
            interpolate_camera_keyframes(cam, local_frame, base_pos, base_target);
        return SolvedCamera {
            mode: cam.mode,
            position: pos,
            target,
            up,
            fov_deg: fov,
            ortho_height,
            depth_range,
        };
    }

    let (position, target) = match cam.mode {
        CameraMode::Dolly | CameraMode::Pan => {
            let end_pos = cam.end_position.map_or(base_pos, Vec3::from_array);
            let end_target = cam.end_target.map_or(base_target, Vec3::from_array);
            (
                base_pos.lerp(end_pos, eased),
                base_target.lerp(end_target, eased),
            )
        }
        CameraMode::Orbit | CameraMode::Arc => {
            let center = cam.orbit_center.map_or(base_target, Vec3::from_array);
            let offset = base_pos - center;
            let default_radius = Vec3::new(offset.x, 0.0, offset.z).length().max(0.1);
            let radius = cam.orbit_radius.unwrap_or(default_radius);
            let start_ang = cam
                .start_angle_deg
                .map_or_else(|| offset.x.atan2(offset.z), f32::to_radians);
            let end_ang = cam
                .end_angle_deg
                .map_or(start_ang + std::f32::consts::FRAC_PI_2, f32::to_radians);
            let angle = start_ang + (end_ang - start_ang) * eased;
            let pos = Vec3::new(
                center.x + radius * angle.sin(),
                base_pos.y,
                center.z + radius * angle.cos(),
            );
            (pos, center)
        }
        CameraMode::Static | CameraMode::Orthographic | CameraMode::AutoFrame => {
            (base_pos, base_target)
        }
    };

    SolvedCamera {
        mode: cam.mode,
        position,
        target,
        up,
        fov_deg: cam.fov_deg,
        ortho_height,
        depth_range,
    }
}

fn interpolate_camera_keyframes(
    cam: &CameraSpec,
    local_frame: u32,
    base_pos: Vec3,
    base_target: Vec3,
) -> (Vec3, Vec3, f32) {
    let mut kfs = cam.keyframes.clone();
    kfs.sort_by_key(|k| k.frame);
    let prev = kfs.iter().rev().find(|k| k.frame <= local_frame);
    let next = kfs.iter().find(|k| k.frame > local_frame);
    match (prev, next) {
        (Some(a), Some(b)) if b.frame > a.frame => {
            let raw_t = (local_frame - a.frame) as f32 / (b.frame - a.frame) as f32;
            let t = b.easing.or(a.easing).unwrap_or(cam.easing).apply(raw_t);
            let p0 = a.position.map_or(base_pos, Vec3::from_array);
            let p1 = b.position.map_or(p0, Vec3::from_array);
            let t0 = a.target.map_or(base_target, Vec3::from_array);
            let t1 = b.target.map_or(t0, Vec3::from_array);
            let f0 = a.fov_deg.unwrap_or(cam.fov_deg);
            let f1 = b.fov_deg.unwrap_or(f0);
            (p0.lerp(p1, t), t0.lerp(t1, t), f0 + (f1 - f0) * t)
        }
        (Some(a), _) => (
            a.position.map_or(base_pos, Vec3::from_array),
            a.target.map_or(base_target, Vec3::from_array),
            a.fov_deg.unwrap_or(cam.fov_deg),
        ),
        (None, Some(b)) => (
            b.position.map_or(base_pos, Vec3::from_array),
            b.target.map_or(base_target, Vec3::from_array),
            b.fov_deg.unwrap_or(cam.fov_deg),
        ),
        (None, None) => (base_pos, base_target, cam.fov_deg),
    }
}

fn solve_auto_frame(
    scene: &SceneIr,
    shot: &ShotSpec,
    bounds: &dyn BoundsProvider,
    entities: &BTreeMap<String, EntityTransform>,
) -> (Vec3, Vec3) {
    let cam = &shot.camera;
    let constraint_frame = scene.constraints.iter().find_map(|c| match c {
        ConstraintSpec::FrameSubject {
            actor_id,
            scale,
            rule_of_thirds,
            ..
        } => Some((actor_id.as_str(), *scale, *rule_of_thirds)),
        _ => None,
    });
    let subject_id = cam
        .subject_id
        .as_deref()
        .or(shot.primary_subject.as_deref())
        .or_else(|| constraint_frame.map(|(id, _, _)| id));
    let scale = cam
        .scale
        .or(shot.scale)
        .or_else(|| constraint_frame.map(|(_, s, _)| s))
        .unwrap_or(ShotScale::Ms);
    let thirds = cam
        .rule_of_thirds
        .or_else(|| constraint_frame.and_then(|(_, _, r)| r))
        .unwrap_or([0.5, 0.5]);

    let Some(subject) = subject_id.and_then(|id| {
        entities.get(id).or_else(|| {
            entities
                .values()
                .find(|e| e.actor_id.as_deref() == Some(id))
        })
    }) else {
        return (Vec3::from_array(cam.position), Vec3::from_array(cam.target));
    };

    let (w_min, w_max) = bounds
        .local_bounds(&subject.asset_id)
        .map(|b| b.world_aabb(subject))
        .unwrap_or((
            subject.position - Vec3::splat(0.5),
            subject.position + Vec3::splat(0.5),
        ));
    let center = (w_min + w_max) * 0.5;
    let height = (w_max.y - w_min.y).max(0.2);
    let (r_min, r_max) = scale.target_vertical_ratio();
    let target_ratio = (r_min + r_max) * 0.5;
    let half_fov = (cam.fov_deg.clamp(5.0, 120.0) * 0.5).to_radians();
    let distance = (height / target_ratio) / (2.0 * half_fov.tan());
    let dir = (Vec3::from_array(cam.position) - Vec3::from_array(cam.target)).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(dir).normalize_or(Vec3::X);
    let offset_x = (0.5 - thirds[0]) * height * 0.5;
    let offset_y = (thirds[1] - 0.5) * height * 0.35;
    let target = center + right * offset_x + Vec3::Y * offset_y;
    (target + dir * distance, target)
}
