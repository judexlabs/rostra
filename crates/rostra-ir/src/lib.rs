//! Declarative scene IR, validation, governance config, kinematic solver, and frame hashing.

pub mod assets;
mod camera;
pub mod config;
pub mod constraints;
pub mod error;
pub mod hash;
pub mod scene;
pub mod schema;
mod solver;
pub mod stage;
pub mod timeline;

pub use assets::{
    AssetSpec, BevelSpec, CsgOp, GltfVrmAsset, HumanoidPalette, MaterialSpec, Parametric3dAsset,
    ParametricNode, PrimitiveKind, Puppet2dAsset, Puppet2dJoint, StylizedHumanoidAsset,
    TypographyAsset, Vector2dAsset,
};
pub use config::{
    DEFAULT_RULE_SEVERITIES, GovernanceMode, RostraConfig, RuleSeverity, default_rule_severity,
    load_config, parse_config_toml,
};
pub use constraints::{
    BoundsProvider, CONSTRAINT_TOLERANCE_METERS, ConstraintResidual, DEFAULT_DEPTH_RANGE,
    EntityTransform, LocalBounds, SolvedCamera, SolvedFrame, solve_kinematics,
};
pub use error::IrError;
pub use hash::{FrameHashContext, compute_frame_hash};
pub use scene::{
    BeautyOutput, ControlPackOutput, DEFAULT_PIXELS_PER_UNIT, LightingPreset, LookConfig,
    LookPreset, OutlineConfig, OutputsSpec, ProfileId, ProjectSpec, SCHEMA_VERSION,
    STANDARD_EXPRESSIONS, STANDARD_HUMANOID_BONES, SafeMargins, SceneIr, ToneMapping,
    derive_mask_color_hex, euler_yxz_deg_to_quat, pixels_to_world_2d,
};
pub use schema::{SCENE_SCHEMA_V1_JSON, parse_scene_json, validate_scene_value};
pub use stage::{
    ActionClip, ActionPrimitive, BoneKeyframe, BoneTrack, CameraKeyframe, CameraMode, CameraSpec,
    CaptionCue, CastMember, ConstraintSpec, ContactIntent, Easing, EntityRole, GroundMode,
    ShotScale, ShotSpec, StageEntry, TransformKeyframe, VariantKeyframe, VisemeCue,
};
pub use timeline::{
    EvaluatedFrame, EvaluatedTimeline, ResolvedShot, evaluate_timeline,
    resolve_shot_duration_frames,
};
