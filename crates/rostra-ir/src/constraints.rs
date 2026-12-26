use std::collections::{BTreeMap, BTreeSet};

use glam::{Mat4, Quat, Vec3};

use crate::camera::{interpolate_bone_keyframes, interpolate_transform, solve_camera};
use crate::scene::SceneIr;
use crate::solver::{apply_entity_constraints, check_clearance_assertions, topo_order};
use crate::stage::{
    ActionClip, CameraMode, ConstraintSpec, ContactIntent, EntityRole, ShotSpec, StageEntry,
};
use crate::timeline::{collect_active_actions, resolve_shot_duration_frames};

/// Spatial constraint tolerance (`5mm`), aligned with `rostra-gate`.
pub const CONSTRAINT_TOLERANCE_METERS: f32 = 0.005;

/// Default depth normalization range `[near, far]` in meters when omitted on a shot camera.
pub const DEFAULT_DEPTH_RANGE: [f32; 2] = [0.1, 50.0];

/// Axis-aligned local-space bounding box for an asset.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalBounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl LocalBounds {
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

    /// Transform all 8 local corners into world space and return `(min, max)` world AABB.
    pub fn world_aabb(&self, transform: &EntityTransform) -> (Vec3, Vec3) {
        let mat = transform.matrix();
        let mut w_min = Vec3::splat(f32::INFINITY);
        let mut w_max = Vec3::splat(f32::NEG_INFINITY);
        for ix in [self.min.x, self.max.x] {
            for iy in [self.min.y, self.max.y] {
                for iz in [self.min.z, self.max.z] {
                    let p = mat.transform_point3(Vec3::new(ix, iy, iz));
                    w_min = w_min.min(p);
                    w_max = w_max.max(p);
                }
            }
        }
        (w_min, w_max)
    }
}

/// Geometry bounds query interface implemented by `rostra-geom` (keeps workspace DAG acyclic).
pub trait BoundsProvider {
    /// Return local-space AABB for the given `asset_id`.
    fn local_bounds(&self, asset_id: &str) -> Option<LocalBounds>;

    /// Optional refined world-space top supporting surface Y for an entity.
    fn support_y(&self, _entity_id: &str, _world_transform: &Mat4) -> Option<f32> {
        None
    }

    /// Optional world-space transform of a named bone socket on a posed entity.
    fn bone_world_transform(
        &self,
        _entity_id: &str,
        _bone: &str,
        _pose: &EntityTransform,
    ) -> Option<Mat4> {
        None
    }

    /// Optional posed bone rotations sampled from active action clips at `local_frame`.
    fn sample_action_bones(
        &self,
        _asset_id: &str,
        _actions: &[ActionClip],
        _local_frame: u32,
        _fps: u32,
        _seed: u64,
    ) -> BTreeMap<String, Quat> {
        BTreeMap::new()
    }

    /// Lowest world-space Y coordinate of an entity under the given bone pose.
    fn lowest_world_y(
        &self,
        asset_id: &str,
        transform: &EntityTransform,
        _bone_rotations: &BTreeMap<String, Quat>,
    ) -> Option<f32> {
        self.local_bounds(asset_id)
            .map(|b| b.world_aabb(transform).0.y)
    }

    /// Highest world-space Y coordinate of an entity under its world transform.
    fn highest_world_y(&self, asset_id: &str, transform: &EntityTransform) -> Option<f32> {
        self.local_bounds(asset_id)
            .map(|b| b.world_aabb(transform).1.y)
    }
}

/// Solved world-space transform and pose state for a single entity at one frame.
#[derive(Debug, Clone)]
pub struct EntityTransform {
    pub entity_id: String,
    pub asset_id: String,
    pub actor_id: Option<String>,
    pub role: EntityRole,
    pub contact_intent: Option<ContactIntent>,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    pub visible: bool,
    pub teleport: bool,
    pub bone_rotations: BTreeMap<String, Quat>,
    pub expressions: BTreeMap<String, f32>,
    pub variants: BTreeMap<String, String>,
}

impl EntityTransform {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
}

/// Evaluated camera state for a single frame.
#[derive(Debug, Clone)]
pub struct SolvedCamera {
    pub mode: CameraMode,
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_deg: f32,
    pub ortho_height: Option<f32>,
    pub depth_range: [f32; 2],
}

impl SolvedCamera {
    /// Right-handed Y-up view matrix compatible with WebGPU / `wgpu`.
    pub fn view_matrix(&self) -> Mat4 {
        glam::camera::rh::view::look_at_mat4(self.position, self.target, self.up)
    }

    /// Right-handed WebGPU (`Z` in `[0, 1]`) projection matrix.
    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        let near = self.depth_range[0].max(1e-3);
        let far = self.depth_range[1].max(near + 0.1);
        let safe_aspect = aspect.max(1e-3);
        if self.mode == CameraMode::Orthographic {
            let half_h = self.ortho_height.unwrap_or(10.8).max(1e-3) * 0.5;
            let half_w = half_h * safe_aspect;
            glam::camera::rh::proj::directx::orthographic(
                -half_w, half_w, -half_h, half_h, near, far,
            )
        } else {
            glam::camera::rh::proj::directx::perspective(
                self.fov_deg.to_radians(),
                safe_aspect,
                near,
                far,
            )
        }
    }
}

/// Constraint violation or cycle residual recorded by the single-pass solver.
#[derive(Debug, Clone)]
pub struct ConstraintResidual {
    pub constraint_type: String,
    pub entities: Vec<String>,
    pub residual_meters: f32,
    pub message: String,
}

/// Output of single-pass kinematic constraint solving for one integer frame.
#[derive(Debug, Clone)]
pub struct SolvedFrame {
    pub frame: u32,
    pub shot_id: String,
    pub local_frame: u32,
    pub entities: BTreeMap<String, EntityTransform>,
    pub camera: SolvedCamera,
    pub residuals: Vec<ConstraintResidual>,
}

/// Resolve authored transforms, directional kinematic constraints, and camera for one frame.
pub fn solve_kinematics(scene: &SceneIr, bounds: &dyn BoundsProvider, frame: u32) -> SolvedFrame {
    let (shot, local_frame) = select_shot_at_frame(scene, frame);
    solve_shot_frame(
        scene,
        shot,
        bounds,
        frame,
        local_frame,
        scene.project.fps,
        scene.project.seed,
    )
}

pub(crate) fn solve_shot_frame(
    scene: &SceneIr,
    shot: &ShotSpec,
    bounds: &dyn BoundsProvider,
    frame: u32,
    local_frame: u32,
    fps: u32,
    seed: u64,
) -> SolvedFrame {
    let duration = resolve_shot_duration_frames(shot, fps).unwrap_or(1);
    let active_actions = collect_active_actions(shot, local_frame);
    let mut entities = BTreeMap::new();
    for entry in &shot.stage {
        let mut entity = evaluate_stage_entry(scene, entry, local_frame);
        for cue in &entry.visemes {
            if local_frame >= cue.start_frame && local_frame < cue.end_frame {
                entity.expressions.insert(cue.phoneme.clone(), cue.weight);
            }
        }
        entities.insert(entry.entity_id.clone(), entity);
    }

    let mut residuals = Vec::new();
    let order = topo_order(&entities, &scene.constraints, &mut residuals);
    let attached_ids: BTreeSet<String> = scene
        .constraints
        .iter()
        .filter_map(|c| match c {
            ConstraintSpec::AttachTo {
                entity_id,
                parent_id,
                ..
            } if parent_id != entity_id && entities.contains_key(parent_id) => {
                Some(entity_id.clone())
            }
            _ => None,
        })
        .collect();

    for entity_id in order {
        apply_entity_constraints(
            &entity_id,
            &scene.constraints,
            &attached_ids,
            &active_actions,
            local_frame,
            fps,
            seed,
            bounds,
            &mut entities,
            &mut residuals,
        );
    }
    check_clearance_assertions(&scene.constraints, bounds, &entities, &mut residuals);
    let camera = solve_camera(scene, shot, bounds, &entities, local_frame, duration);

    SolvedFrame {
        frame,
        shot_id: shot.id.clone(),
        local_frame,
        entities,
        camera,
        residuals,
    }
}

fn select_shot_at_frame(scene: &SceneIr, frame: u32) -> (&ShotSpec, u32) {
    let mut cursor = 0u32;
    for shot in &scene.shots {
        let dur = resolve_shot_duration_frames(shot, scene.project.fps).unwrap_or(1);
        if frame < cursor.saturating_add(dur) {
            return (shot, frame - cursor);
        }
        cursor = cursor.saturating_add(dur);
    }
    let last = &scene.shots[scene.shots.len() - 1];
    let dur = resolve_shot_duration_frames(last, scene.project.fps).unwrap_or(1);
    (last, dur.saturating_sub(1))
}

fn evaluate_stage_entry(scene: &SceneIr, entry: &StageEntry, local_frame: u32) -> EntityTransform {
    let asset_id = entry
        .asset_id
        .clone()
        .or_else(|| {
            entry
                .actor_id
                .as_ref()
                .and_then(|aid| scene.cast.iter().find(|c| &c.actor_id == aid))
                .map(|c| c.asset_id.clone())
        })
        .unwrap_or_else(|| entry.entity_id.clone());

    let (position, rotation, scale, teleport) = interpolate_transform(entry, local_frame);
    let mut bone_rotations = BTreeMap::new();
    for (bone, track) in &entry.bone_keyframes {
        let mut sorted = track.as_slice().to_vec();
        sorted.sort_by_key(|k| k.frame);
        if let Some(q) = interpolate_bone_keyframes(&sorted, local_frame) {
            bone_rotations.insert(bone.clone(), q);
        }
    }

    let mut variants = entry.variants.clone();
    let mut vk = entry.variant_keyframes.clone();
    vk.sort_by_key(|k| k.frame);
    for k in vk {
        if k.frame <= local_frame {
            variants.insert(k.slot, k.value);
        }
    }

    EntityTransform {
        entity_id: entry.entity_id.clone(),
        asset_id,
        actor_id: entry.actor_id.clone(),
        role: entry.role.unwrap_or(if entry.actor_id.is_some() {
            EntityRole::Hero
        } else {
            EntityRole::Prop
        }),
        contact_intent: entry.contact_intent,
        position,
        rotation,
        scale,
        visible: entry.visible,
        teleport,
        bone_rotations,
        expressions: entry.expressions.clone(),
        variants,
    }
}
