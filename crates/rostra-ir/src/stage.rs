use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_one() -> f32 {
    1.0
}

fn default_unit_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

fn default_fov_deg() -> f32 {
    45.0
}

fn default_up() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}

fn default_min_visibility() -> f32 {
    0.75
}

/// Identity-locked character anchor in the top-level `cast` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CastMember {
    pub actor_id: String,
    pub asset_id: String,
    pub height_meters: f32,
    #[serde(default)]
    pub mask_color_hex: Option<String>,
    #[serde(default)]
    pub allowed_costumes: Vec<String>,
}

/// Ground contact evaluation mode for `on_ground`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundMode {
    #[default]
    PerFrame,
    Rest,
}

/// Framing shot scale bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShotScale {
    Ecu,
    Cu,
    Mcu,
    Ms,
    Ws,
}

impl ShotScale {
    /// Target vertical framing height ratio range `[min, max]`.
    pub fn target_vertical_ratio(self) -> (f32, f32) {
        match self {
            Self::Ecu => (0.85, 1.15),
            Self::Cu => (0.55, 0.85),
            Self::Mcu => (0.38, 0.58),
            Self::Ms => (0.25, 0.42),
            Self::Ws => (0.08, 0.28),
        }
    }
}

/// Declarative spatial, attachment, framing, and assertion constraints.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConstraintSpec {
    #[serde(rename_all = "camelCase")]
    OnGround {
        entity_id: String,
        #[serde(default)]
        mode: GroundMode,
        #[serde(default)]
        airborne: bool,
    },
    #[serde(rename_all = "camelCase")]
    OnTopOf {
        entity_id: String,
        support_id: String,
        #[serde(default)]
        offset: [f32; 3],
    },
    #[serde(rename_all = "camelCase")]
    AttachTo {
        entity_id: String,
        parent_id: String,
        #[serde(default)]
        bone: Option<String>,
        #[serde(default)]
        semantic_face: Option<String>,
        #[serde(default)]
        offset: [f32; 3],
        #[serde(default)]
        rotation_deg: [f32; 3],
    },
    #[serde(rename_all = "camelCase")]
    FaceTarget {
        entity_id: String,
        target_id: String,
    },
    #[serde(rename_all = "camelCase")]
    FrameSubject {
        actor_id: String,
        scale: ShotScale,
        #[serde(default)]
        rule_of_thirds: Option<[f32; 2]>,
        #[serde(default)]
        padding: Option<f32>,
    },
    #[serde(rename_all = "camelCase")]
    KeepClearance {
        entity_a: String,
        entity_b: String,
        min_meters: f32,
    },
    #[serde(rename_all = "camelCase")]
    AvoidOcclusion {
        subject_id: String,
        #[serde(default = "default_min_visibility")]
        min_visibility: f32,
    },
}

/// Camera rig mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraMode {
    #[default]
    Static,
    Dolly,
    Pan,
    Orbit,
    Arc,
    AutoFrame,
    Orthographic,
}

/// Interpolation easing curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    Step,
}

impl Easing {
    pub fn apply(self, t: f32) -> f32 {
        let u = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::EaseIn => u * u,
            Self::EaseOut => 1.0 - (1.0 - u) * (1.0 - u),
            Self::EaseInOut => {
                if u < 0.5 {
                    2.0 * u * u
                } else {
                    1.0 - (-2.0 * u + 2.0).powi(2) * 0.5
                }
            }
            Self::Step => f32::from(u >= 1.0),
        }
    }
}

/// Explicit authored camera keyframe.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraKeyframe {
    pub frame: u32,
    #[serde(default)]
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub target: Option<[f32; 3]>,
    #[serde(default)]
    pub fov_deg: Option<f32>,
    #[serde(default)]
    pub easing: Option<Easing>,
}

/// Shot camera configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraSpec {
    #[serde(default)]
    pub mode: CameraMode,
    #[serde(default)]
    pub position: [f32; 3],
    #[serde(default)]
    pub target: [f32; 3],
    #[serde(default = "default_up")]
    pub up: [f32; 3],
    #[serde(default = "default_fov_deg")]
    pub fov_deg: f32,
    #[serde(default)]
    pub depth_range: Option<[f32; 2]>,
    #[serde(default)]
    pub easing: Easing,
    #[serde(default)]
    pub end_position: Option<[f32; 3]>,
    #[serde(default)]
    pub end_target: Option<[f32; 3]>,
    #[serde(default)]
    pub orbit_center: Option<[f32; 3]>,
    #[serde(default)]
    pub orbit_radius: Option<f32>,
    #[serde(default)]
    pub start_angle_deg: Option<f32>,
    #[serde(default)]
    pub end_angle_deg: Option<f32>,
    #[serde(default)]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub scale: Option<ShotScale>,
    #[serde(default)]
    pub rule_of_thirds: Option<[f32; 2]>,
    #[serde(default)]
    pub ortho_height: Option<f32>,
    #[serde(default)]
    pub keyframes: Vec<CameraKeyframe>,
}

/// Entity semantic role for clearance and occlusion checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityRole {
    Hero,
    #[default]
    Prop,
    Floor,
    Backdrop,
    Background,
}

/// Intentional contact relaxation tag for spatial gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContactIntent {
    Rest,
    Sit,
    Hold,
}

/// Transform keyframe inside a shot stage entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransformKeyframe {
    pub frame: u32,
    #[serde(default)]
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub rotation_deg: Option<[f32; 3]>,
    #[serde(default)]
    pub rotation_quat: Option<[f32; 4]>,
    #[serde(default)]
    pub scale: Option<[f32; 3]>,
    #[serde(default)]
    pub easing: Option<Easing>,
    #[serde(default)]
    pub teleport: bool,
}

/// Bone keyframe in degree-based `YXZ` order or explicit quaternion.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoneKeyframe {
    pub frame: u32,
    #[serde(default)]
    pub rotation_deg: Option<[f32; 3]>,
    #[serde(default)]
    pub rotation_quat: Option<[f32; 4]>,
    #[serde(default)]
    pub easing: Option<Easing>,
}

/// Allows either a single bone keyframe object or a keyframe array in JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BoneTrack {
    Single(BoneKeyframe),
    Track(Vec<BoneKeyframe>),
}

impl BoneTrack {
    pub fn as_slice(&self) -> &[BoneKeyframe] {
        match self {
            Self::Single(k) => std::slice::from_ref(k),
            Self::Track(v) => v.as_slice(),
        }
    }
}

/// Built-in 10 procedural humanoid action primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionPrimitive {
    IdleBreath,
    WalkCycle,
    Wave,
    PointAt,
    Nod,
    ShakeHead,
    Sit,
    TurnTo,
    HoldProp,
    PresentGesture,
}

/// Blendable procedural action clip attached to a staged entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionClip {
    pub primitive: ActionPrimitive,
    #[serde(default)]
    pub start_frame: u32,
    pub end_frame: u32,
    #[serde(default = "default_one")]
    pub weight: f32,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default = "default_one")]
    pub speed: f32,
}

/// Lip-sync phoneme cue within a shot's local frame range.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisemeCue {
    pub phoneme: String,
    pub start_frame: u32,
    pub end_frame: u32,
    #[serde(default = "default_one")]
    pub weight: f32,
}

/// Discrete 2D puppet layer variant switch keyframe.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantKeyframe {
    pub frame: u32,
    pub slot: String,
    pub value: String,
}

/// Subtitle or caption cue tied to a shot.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCue {
    pub text: String,
    pub start_frame: u32,
    pub end_frame: u32,
    #[serde(default)]
    pub asset_id: Option<String>,
}

/// Single entity placed inside a shot's `stage`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageEntry {
    pub entity_id: String,
    #[serde(default)]
    pub actor_id: Option<String>,
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub height_meters: Option<f32>,
    #[serde(default)]
    pub mask_color_hex: Option<String>,
    #[serde(default)]
    pub costume_id: Option<String>,
    #[serde(default)]
    pub role: Option<EntityRole>,
    #[serde(default)]
    pub contact_intent: Option<ContactIntent>,
    #[serde(default)]
    pub position: [f32; 3],
    #[serde(default)]
    pub rotation_deg: Option<[f32; 3]>,
    #[serde(default)]
    pub rotation_quat: Option<[f32; 4]>,
    #[serde(default = "default_unit_scale")]
    pub scale: [f32; 3],
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub teleport: bool,
    #[serde(default)]
    pub keyframes: Vec<TransformKeyframe>,
    #[serde(default)]
    pub actions: Vec<ActionClip>,
    #[serde(default)]
    pub bone_keyframes: BTreeMap<String, BoneTrack>,
    #[serde(default)]
    pub expressions: BTreeMap<String, f32>,
    #[serde(default)]
    pub visemes: Vec<VisemeCue>,
    #[serde(default)]
    pub variants: BTreeMap<String, String>,
    #[serde(default)]
    pub variant_keyframes: Vec<VariantKeyframe>,
}

/// Single contiguous shot in the project timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotSpec {
    pub id: String,
    #[serde(default)]
    pub duration_frames: Option<u32>,
    #[serde(default)]
    pub audio_cue_start_ms: Option<u64>,
    #[serde(default)]
    pub audio_cue_end_ms: Option<u64>,
    #[serde(default)]
    pub scale: Option<ShotScale>,
    #[serde(default)]
    pub primary_subject: Option<String>,
    #[serde(default)]
    pub allow_axis_cross: bool,
    pub camera: CameraSpec,
    #[serde(default)]
    pub stage: Vec<StageEntry>,
    #[serde(default)]
    pub exempt_pairs: Vec<[String; 2]>,
    #[serde(default)]
    pub captions: Vec<CaptionCue>,
}
