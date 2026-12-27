//! Pass 4: OpenPose `BODY_18` projection, synthetic head keypoints, skeleton rendering, and camera metadata.

use std::collections::HashMap;

use glam::{Mat4, Vec3};
use rostra_geom::{Bone, HUMANOID_BONES, Skeleton};
use rostra_ir::EvaluatedFrame;
use serde::{Deserialize, Serialize};

use crate::types::GpuAssetBank;

/// Standard OpenPose `BODY_18` keypoint names in index order `0..18`.
pub const BODY_18_KEYPOINTS: [&str; 18] = [
    "nose",
    "neck",
    "r_shoulder",
    "r_elbow",
    "r_wrist",
    "l_shoulder",
    "l_elbow",
    "l_wrist",
    "r_hip",
    "r_knee",
    "r_ankle",
    "l_hip",
    "l_knee",
    "l_ankle",
    "r_eye",
    "l_eye",
    "r_ear",
    "l_ear",
];

/// Standard OpenPose `BODY_18` limb pairs `[start_idx, end_idx]`.
pub const BODY_18_LIMBS: [(usize, usize); 17] = [
    (1, 2),
    (1, 5),
    (2, 3),
    (3, 4),
    (5, 6),
    (6, 7),
    (1, 8),
    (8, 9),
    (9, 10),
    (1, 11),
    (11, 12),
    (12, 13),
    (1, 0),
    (0, 14),
    (14, 16),
    (0, 15),
    (15, 17),
];

pub use crate::pass_pose_draw::render_pose_image_rgb;

/// Projected 2D keypoint with top-left pixel origin and normalized `[0, 1]` coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keypoint2d {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub norm_x: f32,
    pub norm_y: f32,
    pub confidence: f32,
    pub synthetic: bool,
    pub visible: bool,
}

/// World-space 3D keypoint matching [`Keypoint2d`] order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keypoint3d {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub synthetic: bool,
}

/// Per-actor OpenPose `BODY_18` record emitted in `pose.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorPoseRecord {
    pub actor_id: String,
    pub entity_id: String,
    pub keypoints_2d: Vec<Keypoint2d>,
    pub keypoints_3d: Vec<Keypoint3d>,
    pub synthetic_flags: Vec<bool>,
    pub visible_flags: Vec<bool>,
}

/// Per-frame pose projection record containing all visible humanoid actors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoseFrameRecord {
    pub frame: u32,
    pub width: u32,
    pub height: u32,
    pub actors: Vec<ActorPoseRecord>,
}

/// Per-frame camera intrinsics/extrinsics emitted in `camera.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraFrameRecord {
    pub frame: u32,
    pub view_matrix: [[f32; 4]; 4],
    pub proj_matrix: [[f32; 4]; 4],
    pub fov_deg: f32,
    pub position: [f32; 3],
    pub target: [f32; 3],
}

/// Capture camera metadata for one evaluated frame.
pub fn camera_frame_record(frame: &EvaluatedFrame) -> CameraFrameRecord {
    let w = frame.resolution[0].max(1) as f32;
    let h = frame.resolution[1].max(1) as f32;
    let view = frame.camera.view_matrix();
    let proj = frame.camera.proj_matrix(w / h);
    CameraFrameRecord {
        frame: frame.frame,
        view_matrix: view.to_cols_array_2d(),
        proj_matrix: proj.to_cols_array_2d(),
        fov_deg: frame.camera.fov_deg,
        position: frame.camera.position.to_array(),
        target: frame.camera.target.to_array(),
    }
}

/// Project visible humanoid actors to OpenPose `BODY_18` using canonical 19-bone rest offsets.
pub fn project_pose_body18(frame: &EvaluatedFrame, width: u32, height: u32) -> PoseFrameRecord {
    let empty = GpuAssetBank::new();
    project_pose_body18_with_assets(frame, &empty, width, height)
}

/// Project visible humanoid actors to OpenPose `BODY_18`, preferring loaded asset skeletons.
pub fn project_pose_body18_with_assets(
    frame: &EvaluatedFrame,
    assets: &GpuAssetBank,
    width: u32,
    height: u32,
) -> PoseFrameRecord {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let aspect = w / h;
    let view_proj = frame.camera.proj_matrix(aspect) * frame.camera.view_matrix();
    let default_skel = canonical_humanoid_skeleton(1.65);
    let mut actors = Vec::new();

    for entity in frame.entities.values() {
        if !entity.visible {
            continue;
        }
        if assets.puppets.contains_key(&entity.asset_id) {
            continue;
        }
        let asset_skel = assets
            .meshes
            .get(&entity.asset_id)
            .and_then(|m| m.skeleton.as_ref());
        let is_humanoid =
            asset_skel.is_some() || entity.actor_id.is_some() || !entity.bone_rotations.is_empty();
        if !is_humanoid {
            continue;
        }
        let skel = asset_skel.unwrap_or(&default_skel);
        let world_bones = skel.world_transforms(&entity.bone_rotations);
        let entity_mat = entity.matrix();
        let bone_local = |name: &str| -> Mat4 {
            skel.bone_index(name)
                .and_then(|idx| world_bones.get(idx))
                .copied()
                .unwrap_or(Mat4::IDENTITY)
        };
        let bone_world = |name: &str| -> Mat4 { entity_mat * bone_local(name) };

        let head_mat = bone_world("head");
        let neck_pos = bone_world("neck").transform_point3(Vec3::ZERO);
        let neck_local = bone_local("neck").transform_point3(Vec3::ZERO);
        let hips_local = bone_local("hips").transform_point3(Vec3::ZERO);
        // Compute head offset scale from unscaled skeleton coordinates so `head_mat`
        // applies `entity.scale` exactly once (linearly, not quadratically).
        let head_scale = ((neck_local - hips_local).length() / 0.29).clamp(0.4, 2.5);

        // Canonical local offsets from `head` joint (+Y up, +Z front, +X left, -X right).
        let syn_nose =
            head_mat.transform_point3(Vec3::new(0.0, 0.05 * head_scale, 0.075 * head_scale));
        let syn_r_eye = head_mat.transform_point3(Vec3::new(
            -0.025 * head_scale,
            0.075 * head_scale,
            0.062 * head_scale,
        ));
        let syn_l_eye = head_mat.transform_point3(Vec3::new(
            0.025 * head_scale,
            0.075 * head_scale,
            0.062 * head_scale,
        ));
        let syn_r_ear = head_mat.transform_point3(Vec3::new(
            -0.058 * head_scale,
            0.065 * head_scale,
            0.005 * head_scale,
        ));
        let syn_l_ear = head_mat.transform_point3(Vec3::new(
            0.058 * head_scale,
            0.065 * head_scale,
            0.005 * head_scale,
        ));

        let pts: [(Vec3, bool); 18] = [
            (syn_nose, true),
            (neck_pos, false),
            (
                bone_world("upper_arm_r").transform_point3(Vec3::ZERO),
                false,
            ),
            (
                bone_world("lower_arm_r").transform_point3(Vec3::ZERO),
                false,
            ),
            (bone_world("hand_r").transform_point3(Vec3::ZERO), false),
            (
                bone_world("upper_arm_l").transform_point3(Vec3::ZERO),
                false,
            ),
            (
                bone_world("lower_arm_l").transform_point3(Vec3::ZERO),
                false,
            ),
            (bone_world("hand_l").transform_point3(Vec3::ZERO), false),
            (
                bone_world("upper_leg_r").transform_point3(Vec3::ZERO),
                false,
            ),
            (
                bone_world("lower_leg_r").transform_point3(Vec3::ZERO),
                false,
            ),
            (bone_world("foot_r").transform_point3(Vec3::ZERO), false),
            (
                bone_world("upper_leg_l").transform_point3(Vec3::ZERO),
                false,
            ),
            (
                bone_world("lower_leg_l").transform_point3(Vec3::ZERO),
                false,
            ),
            (bone_world("foot_l").transform_point3(Vec3::ZERO), false),
            (syn_r_eye, true),
            (syn_l_eye, true),
            (syn_r_ear, true),
            (syn_l_ear, true),
        ];

        let mut keypoints_2d = Vec::with_capacity(18);
        let mut keypoints_3d = Vec::with_capacity(18);
        let mut synthetic_flags = Vec::with_capacity(18);
        let mut visible_flags = Vec::with_capacity(18);

        for (idx, (world, synthetic)) in pts.into_iter().enumerate() {
            let name = BODY_18_KEYPOINTS[idx].to_owned();
            let (norm_x, norm_y, visible) = project_point(view_proj, world);
            keypoints_2d.push(Keypoint2d {
                name: name.clone(),
                x: norm_x * w,
                y: norm_y * h,
                norm_x,
                norm_y,
                confidence: if visible { 1.0 } else { 0.0 },
                synthetic,
                visible,
            });
            keypoints_3d.push(Keypoint3d {
                name,
                x: world.x,
                y: world.y,
                z: world.z,
                synthetic,
            });
            synthetic_flags.push(synthetic);
            visible_flags.push(visible);
        }

        actors.push(ActorPoseRecord {
            actor_id: entity
                .actor_id
                .clone()
                .unwrap_or_else(|| entity.entity_id.clone()),
            entity_id: entity.entity_id.clone(),
            keypoints_2d,
            keypoints_3d,
            synthetic_flags,
            visible_flags,
        });
    }

    PoseFrameRecord {
        frame: frame.frame,
        width: width.max(1),
        height: height.max(1),
        actors,
    }
}

fn project_point(view_proj: Mat4, world: Vec3) -> (f32, f32, bool) {
    let clip = view_proj * world.extend(1.0);
    if !clip.w.is_finite() || clip.w <= 1e-4 {
        return (-1.0, -1.0, false);
    }
    let ndc = clip.truncate() / clip.w;
    let norm_x = ndc.x * 0.5 + 0.5;
    let norm_y = 0.5 - ndc.y * 0.5;
    let visible = (0.0..=1.0).contains(&norm_x)
        && (0.0..=1.0).contains(&norm_y)
        && (0.0..=1.0).contains(&ndc.z);
    (norm_x, norm_y, visible)
}

fn canonical_humanoid_skeleton(height_m: f32) -> Skeleton {
    let defs: [(usize, Option<usize>, [f32; 3]); 19] = [
        (0, None, [0.0, 0.48, 0.0]),
        (1, Some(0), [0.0, 0.09, 0.0]),
        (2, Some(1), [0.0, 0.11, 0.0]),
        (3, Some(2), [0.0, 0.09, 0.0]),
        (4, Some(3), [0.0, 0.10, 0.0]),
        (5, Some(2), [0.08, 0.06, 0.0]),
        (6, Some(5), [0.07, -0.02, 0.0]),
        (7, Some(6), [0.13, -0.05, 0.0]),
        (8, Some(7), [0.12, -0.03, 0.0]),
        (9, Some(2), [-0.08, 0.06, 0.0]),
        (10, Some(9), [-0.07, -0.02, 0.0]),
        (11, Some(10), [-0.13, -0.05, 0.0]),
        (12, Some(11), [-0.12, -0.03, 0.0]),
        (13, Some(0), [0.075, -0.03, 0.0]),
        (14, Some(13), [0.0, -0.21, 0.0]),
        (15, Some(14), [0.0, -0.20, 0.03]),
        (16, Some(0), [-0.075, -0.03, 0.0]),
        (17, Some(16), [0.0, -0.21, 0.0]),
        (18, Some(17), [0.0, -0.20, 0.03]),
    ];
    let mut bones = Vec::with_capacity(19);
    let mut name_to_index = HashMap::with_capacity(19);
    for (idx, parent, t) in defs {
        let name = HUMANOID_BONES[idx].to_owned();
        name_to_index.insert(name.clone(), idx);
        bones.push(Bone {
            name,
            parent,
            local_translation: [t[0] * height_m, t[1] * height_m, t[2] * height_m],
            inverse_bind_matrix: Mat4::IDENTITY.to_cols_array_2d(),
        });
    }
    let mut skel = Skeleton {
        bones,
        name_to_index,
    };
    skel.recompute_inverse_bind_matrices();
    skel
}
