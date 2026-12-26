//! Deterministic rule runners grouped by category plus shared geometry and aggregation helpers.

pub(crate) mod continuity;
mod continuity_audio;
pub(crate) mod frame;
mod frame_visibility;
pub(crate) mod geom;
mod geom_rig;
pub(crate) mod spatial;
mod spatial_proxy;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use glam::{Mat4, Quat, Vec3};
use rostra_geom::{ResolvedAssetBank, blend_poses, sample_action_clips};
use rostra_ir::{
    AssetSpec, BoundsProvider, ConstraintSpec, EntityRole, EntityTransform, EvaluatedFrame,
    EvaluatedTimeline, LocalBounds, RostraConfig, SceneIr, ShotSpec, SolvedCamera, StageEntry,
    euler_yxz_deg_to_quat,
};
use serde_json::Value;

use crate::diagnostic::{Diagnostic, DiagnosticSeverity, RenderedFrameMetrics, build_diagnostic};
use crate::profile::effective_severity;

/// Input bundle for [`crate::check_scene`] and [`crate::fix_scene`].
#[derive(Debug, Clone)]
pub struct GateInput<'a> {
    pub scene: &'a SceneIr,
    pub config: &'a RostraConfig,
    pub timeline: &'a EvaluatedTimeline,
    pub assets: Option<&'a ResolvedAssetBank>,
    pub base_dir: Option<&'a Path>,
    pub rendered_frames: Option<&'a [RenderedFrameMetrics]>,
}

impl<'a> GateInput<'a> {
    /// Construct a GPU-free gate input with optional bank, asset root, and rendered metrics.
    pub fn new(
        scene: &'a SceneIr,
        config: &'a RostraConfig,
        timeline: &'a EvaluatedTimeline,
    ) -> Self {
        Self {
            scene,
            config,
            timeline,
            assets: None,
            base_dir: None,
            rendered_frames: None,
        }
    }
}

/// Anatomical `YXZ` Euler degree bounds `[min, max]` per axis for the 19 humanoid bones.
pub(crate) const JOINT_LIMITS_DEG: [(&str, [[f32; 2]; 3]); 19] = [
    ("hips", [[-45.0, 45.0], [-60.0, 60.0], [-30.0, 30.0]]),
    ("spine", [[-45.0, 55.0], [-45.0, 45.0], [-35.0, 35.0]]),
    ("chest", [[-40.0, 45.0], [-45.0, 45.0], [-30.0, 30.0]]),
    ("neck", [[-45.0, 45.0], [-55.0, 55.0], [-35.0, 35.0]]),
    ("head", [[-55.0, 55.0], [-80.0, 80.0], [-45.0, 45.0]]),
    ("shoulder_l", [[-30.0, 30.0], [-35.0, 35.0], [-35.0, 45.0]]),
    ("shoulder_r", [[-30.0, 30.0], [-35.0, 35.0], [-45.0, 35.0]]),
    (
        "upper_arm_l",
        [[-160.0, 90.0], [-110.0, 110.0], [-35.0, 140.0]],
    ),
    (
        "upper_arm_r",
        [[-160.0, 90.0], [-110.0, 110.0], [-140.0, 35.0]],
    ),
    (
        "lower_arm_l",
        [[-135.0, 15.0], [-45.0, 145.0], [-95.0, 95.0]],
    ),
    (
        "lower_arm_r",
        [[-135.0, 15.0], [-145.0, 45.0], [-95.0, 95.0]],
    ),
    ("hand_l", [[-75.0, 75.0], [-45.0, 45.0], [-50.0, 50.0]]),
    ("hand_r", [[-75.0, 75.0], [-45.0, 45.0], [-50.0, 50.0]]),
    (
        "upper_leg_l",
        [[-130.0, 55.0], [-45.0, 45.0], [-35.0, 55.0]],
    ),
    (
        "upper_leg_r",
        [[-130.0, 55.0], [-45.0, 45.0], [-55.0, 35.0]],
    ),
    ("lower_leg_l", [[-5.0, 145.0], [-20.0, 20.0], [-15.0, 15.0]]),
    ("lower_leg_r", [[-5.0, 145.0], [-20.0, 20.0], [-15.0, 15.0]]),
    ("foot_l", [[-45.0, 55.0], [-30.0, 30.0], [-25.0, 25.0]]),
    ("foot_r", [[-45.0, 55.0], [-30.0, 30.0], [-25.0, 25.0]]),
];

pub(crate) fn joint_limits_for_bone(bone: &str) -> Option<[[f32; 2]; 3]> {
    JOINT_LIMITS_DEG
        .iter()
        .find(|(name, _)| *name == bone)
        .map(|(_, lim)| *lim)
}

pub(crate) fn rule_sev(rule_id: &str, input: &GateInput<'_>) -> Option<DiagnosticSeverity> {
    let sev = effective_severity(rule_id, input.scene.project.profile, input.config)?;
    DiagnosticSeverity::from_rule_severity(sev)
}

pub(crate) fn asset_spec<'a>(scene: &'a SceneIr, asset_id: &str) -> Option<&'a AssetSpec> {
    scene.assets.iter().find(|a| a.id() == asset_id)
}

pub(crate) fn shot_spec<'a>(scene: &'a SceneIr, shot_id: &str) -> Option<&'a ShotSpec> {
    scene.shots.iter().find(|s| s.id == shot_id)
}

pub(crate) fn is_2d_asset(scene: &SceneIr, asset_id: &str) -> bool {
    matches!(
        asset_spec(scene, asset_id),
        Some(AssetSpec::Puppet2d(_) | AssetSpec::Vector2d(_) | AssetSpec::Typography(_))
    )
}

pub(crate) fn is_excluded_background(role: EntityRole) -> bool {
    matches!(role, EntityRole::Backdrop | EntityRole::Background)
}

pub(crate) fn fallback_local_bounds(
    scene: &SceneIr,
    asset_id: &str,
    ppu: f32,
) -> Option<LocalBounds> {
    let safe_ppu = if ppu > 0.0 { ppu } else { 100.0 };
    match asset_spec(scene, asset_id)? {
        AssetSpec::Parametric3d(p) => {
            let half = match p.primitive {
                Some(rostra_ir::PrimitiveKind::Sphere) => Vec3::splat(p.radius.unwrap_or(0.5)),
                Some(rostra_ir::PrimitiveKind::Cylinder) => {
                    let r = p.radius.unwrap_or(0.5);
                    let h = p.height.unwrap_or(1.0);
                    Vec3::new(r, h * 0.5, r)
                }
                Some(rostra_ir::PrimitiveKind::Capsule) => {
                    let r = p.radius.unwrap_or(0.25);
                    let h = p.height.unwrap_or(r * 4.0);
                    Vec3::new(r, h * 0.5, r)
                }
                _ => Vec3::from_array(p.size.unwrap_or([1.0, 1.0, 1.0])) * 0.5,
            };
            Some(LocalBounds {
                min: -half,
                max: half,
            })
        }
        AssetSpec::StylizedHumanoid(h) => {
            let height = h.height_meters.max(0.05);
            let r = height * 0.16;
            Some(LocalBounds {
                min: Vec3::new(-r, 0.0, -r),
                max: Vec3::new(r, height, r),
            })
        }
        AssetSpec::GltfVrm(g) => {
            let height = g.height_meters.unwrap_or(1.65).max(0.05);
            let r = height * 0.16;
            Some(LocalBounds {
                min: Vec3::new(-r, 0.0, -r),
                max: Vec3::new(r, height, r),
            })
        }
        AssetSpec::Puppet2d(p) => {
            let hw = p.width_px.unwrap_or(200.0) * 0.5 / safe_ppu;
            let hh = p.height_px.unwrap_or(300.0) * 0.5 / safe_ppu;
            Some(LocalBounds {
                min: Vec3::new(-hw, -hh, -0.005),
                max: Vec3::new(hw, hh, 0.005),
            })
        }
        AssetSpec::Vector2d(v) => {
            let hw = v.width_px.unwrap_or(200.0) * 0.5 / safe_ppu;
            let hh = v.height_px.unwrap_or(200.0) * 0.5 / safe_ppu;
            Some(LocalBounds {
                min: Vec3::new(-hw, -hh, -0.005),
                max: Vec3::new(hw, hh, 0.005),
            })
        }
        AssetSpec::Typography(t) => {
            let font_sz = t.font_size_px.unwrap_or(48.0).max(8.0);
            let w_px = (t.text.chars().count().max(1) as f32) * font_sz * 0.58;
            let h_px = font_sz * 1.4;
            Some(LocalBounds {
                min: Vec3::new(-w_px * 0.5 / safe_ppu, -h_px * 0.5 / safe_ppu, -0.005),
                max: Vec3::new(w_px * 0.5 / safe_ppu, h_px * 0.5 / safe_ppu, 0.005),
            })
        }
    }
}

pub(crate) fn local_bounds(input: &GateInput<'_>, asset_id: &str) -> Option<LocalBounds> {
    input
        .assets
        .and_then(|bank| bank.local_bounds(asset_id))
        .or_else(|| {
            fallback_local_bounds(input.scene, asset_id, input.scene.project.pixels_per_unit)
        })
}

pub(crate) fn world_aabb(input: &GateInput<'_>, entity: &EntityTransform) -> Option<(Vec3, Vec3)> {
    local_bounds(input, &entity.asset_id).map(|b| b.world_aabb(entity))
}

pub(crate) fn resolve_entity_in_frame<'a>(
    frame: &'a EvaluatedFrame,
    id: &str,
) -> Option<&'a EntityTransform> {
    frame.entities.get(id).or_else(|| {
        frame
            .entities
            .values()
            .find(|e| e.actor_id.as_deref() == Some(id))
    })
}

pub(crate) fn canonical_pair(a: &str, b: &str) -> [String; 2] {
    if a <= b {
        [a.to_owned(), b.to_owned()]
    } else {
        [b.to_owned(), a.to_owned()]
    }
}

pub(crate) fn collect_exempt_pairs(
    scene: &SceneIr,
    config: &RostraConfig,
    shot_id: &str,
) -> BTreeSet<[String; 2]> {
    let mut set = BTreeSet::new();
    for pair in &scene.exempt_pairs {
        set.insert(canonical_pair(&pair[0], &pair[1]));
    }
    for pair in &config.exempt_pairs {
        set.insert(canonical_pair(&pair[0], &pair[1]));
    }
    if let Some(shot) = shot_spec(scene, shot_id) {
        for pair in &shot.exempt_pairs {
            set.insert(canonical_pair(&pair[0], &pair[1]));
        }
    }
    for c in &scene.constraints {
        if let ConstraintSpec::AttachTo {
            entity_id,
            parent_id,
            ..
        } = c
        {
            set.insert(canonical_pair(entity_id, parent_id));
        }
    }
    set
}

pub(crate) fn is_exempt_pair(
    exempt: &BTreeSet<[String; 2]>,
    a: &EntityTransform,
    b: &EntityTransform,
) -> bool {
    if a.entity_id == b.entity_id {
        return true;
    }
    if let (Some(aa), Some(ab)) = (a.actor_id.as_deref(), b.actor_id.as_deref())
        && aa == ab
    {
        return true;
    }
    exempt.contains(&canonical_pair(&a.entity_id, &b.entity_id))
}

pub(crate) fn resolve_posed_bone_mats(
    input: &GateInput<'_>,
    frame: &EvaluatedFrame,
    entity: &EntityTransform,
) -> Option<Vec<Mat4>> {
    let ch = input.assets?.characters.get(&entity.asset_id)?;
    let clip_pose = frame
        .active_actions
        .get(&entity.entity_id)
        .map(|clips| sample_action_clips(clips, frame.local_frame, frame.fps, frame.noise_seed))
        .unwrap_or_default();
    let combined = blend_poses(&clip_pose, &entity.bone_rotations, 1.0);
    Some(ch.skeleton.world_transforms(&combined))
}

/// Project a world-space point into `[screen_x, screen_y, ndc_z]` (`[0, 1]` top-left origin).
pub(crate) fn project_to_screen(
    camera: &SolvedCamera,
    aspect: f32,
    world_pt: Vec3,
) -> Option<[f32; 3]> {
    let vp = camera.proj_matrix(aspect) * camera.view_matrix();
    let clip = vp * world_pt.extend(1.0);
    if clip.w <= 1e-5 || !clip.w.is_finite() {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    Some([(ndc.x + 1.0) * 0.5, (1.0 - ndc.y) * 0.5, ndc.z])
}

pub(crate) fn entry_rotation(entry: &StageEntry) -> Quat {
    if let Some(q) = entry.rotation_quat {
        let raw = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
        if raw.length_squared() > 1e-8 {
            return raw.normalize();
        }
    }
    entry
        .rotation_deg
        .map_or(Quat::IDENTITY, euler_yxz_deg_to_quat)
}

pub(crate) fn round_f64(v: f32, decimals: u32) -> f64 {
    let scale = 10_f64.powi(decimals as i32);
    (f64::from(v) * scale).round() / scale
}

/// Aggregates consecutive or repeated per-frame rule violations into crisp ranged diagnostics.
#[derive(Default)]
pub(crate) struct RangeAccumulator {
    entries: BTreeMap<(String, String, Vec<String>), AccEntry>,
}

struct AccEntry {
    rule_id: String,
    severity: DiagnosticSeverity,
    shot_id: String,
    start_frame: u32,
    end_frame: u32,
    entities: Vec<String>,
    worst_score: f32,
    summary: String,
    evidence: Value,
}

impl RangeAccumulator {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &mut self,
        rule_id: &str,
        severity: DiagnosticSeverity,
        shot_id: &str,
        frame: u32,
        entities: Vec<String>,
        score: f32,
        summary: String,
        evidence: Value,
    ) {
        let key = (rule_id.to_owned(), shot_id.to_owned(), entities.clone());
        match self.entries.get_mut(&key) {
            Some(entry) => {
                entry.start_frame = entry.start_frame.min(frame);
                entry.end_frame = entry.end_frame.max(frame);
                if score > entry.worst_score {
                    entry.worst_score = score;
                    entry.summary = summary;
                    entry.evidence = evidence;
                }
            }
            None => {
                self.entries.insert(
                    key,
                    AccEntry {
                        rule_id: rule_id.to_owned(),
                        severity,
                        shot_id: shot_id.to_owned(),
                        start_frame: frame,
                        end_frame: frame,
                        entities,
                        worst_score: score,
                        summary,
                        evidence,
                    },
                );
            }
        }
    }

    pub(crate) fn flush(self, out: &mut Vec<Diagnostic>) {
        for entry in self.entries.into_values() {
            out.push(build_diagnostic(
                &entry.rule_id,
                entry.severity,
                Some(entry.shot_id),
                Some([entry.start_frame, entry.end_frame]),
                entry.entities,
                entry.summary,
                entry.evidence,
            ));
        }
    }
}
