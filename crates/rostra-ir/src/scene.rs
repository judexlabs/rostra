use glam::{EulerRot, Quat, Vec2};
use serde::{Deserialize, Serialize};

use crate::assets::AssetSpec;
use crate::stage::{CastMember, ConstraintSpec, ShotSpec};

/// Supported Scene IR schema version for Phase 1.
pub const SCHEMA_VERSION: &str = "1.0";

/// Default mapping from logical 2D pixels to world-space meters (`1080x1920` -> `10.8m x 19.2m`).
pub const DEFAULT_PIXELS_PER_UNIT: f32 = 100.0;

/// Standard 19 humanoid bones exposed by `stylized_humanoid` and mapped VRM 1.0 rigs.
pub const STANDARD_HUMANOID_BONES: [&str; 19] = [
    "hips",
    "spine",
    "chest",
    "neck",
    "head",
    "shoulder_l",
    "upper_arm_l",
    "lower_arm_l",
    "hand_l",
    "shoulder_r",
    "upper_arm_r",
    "lower_arm_r",
    "hand_r",
    "upper_leg_l",
    "lower_leg_l",
    "foot_l",
    "upper_leg_r",
    "lower_leg_r",
    "foot_r",
];

/// Standard 12 expression and lip-sync viseme morph slots.
pub const STANDARD_EXPRESSIONS: [&str; 12] = [
    "neutral",
    "happy",
    "angry",
    "sad",
    "surprised",
    "blink",
    "aa",
    "ih",
    "ou",
    "ee",
    "oh",
    "sil",
];

/// Top-level declarative Scene IR (`rostra.scene.json`, Schema v1).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneIr {
    pub schema_version: String,
    pub project: ProjectSpec,
    #[serde(default)]
    pub look: LookConfig,
    #[serde(default)]
    pub assets: Vec<AssetSpec>,
    #[serde(default)]
    pub cast: Vec<CastMember>,
    #[serde(default)]
    pub constraints: Vec<ConstraintSpec>,
    pub shots: Vec<ShotSpec>,
    #[serde(default)]
    pub outputs: OutputsSpec,
    #[serde(default)]
    pub exempt_pairs: Vec<[String; 2]>,
}

/// Built-in delivery and gate profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileId {
    #[default]
    ShortVertical,
    #[serde(rename = "cinematic-16x9")]
    Cinematic16x9,
    ProductShowcase,
    ControlPack,
}

/// Fractional safe-area insets from each frame edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafeMargins {
    pub top: f32,
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
}

impl ProfileId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShortVertical => "short-vertical",
            Self::Cinematic16x9 => "cinematic-16x9",
            Self::ProductShowcase => "product-showcase",
            Self::ControlPack => "control-pack",
        }
    }

    pub fn default_resolution(self) -> [u32; 2] {
        match self {
            Self::ShortVertical => [1080, 1920],
            Self::Cinematic16x9 | Self::ProductShowcase | Self::ControlPack => [1920, 1080],
        }
    }

    pub fn default_fps(self) -> u32 {
        match self {
            Self::Cinematic16x9 => 24,
            Self::ShortVertical | Self::ProductShowcase | Self::ControlPack => 30,
        }
    }

    pub fn safe_margins(self) -> SafeMargins {
        match self {
            Self::ShortVertical => SafeMargins {
                top: 0.08,
                left: 0.05,
                right: 0.12,
                bottom: 0.20,
            },
            Self::Cinematic16x9 | Self::ProductShowcase => SafeMargins {
                top: 0.05,
                left: 0.05,
                right: 0.05,
                bottom: 0.05,
            },
            Self::ControlPack => SafeMargins {
                top: 0.0,
                left: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
        }
    }
}

fn default_fps() -> u32 {
    30
}

fn default_resolution() -> [u32; 2] {
    [1080, 1920]
}

fn default_pixels_per_unit() -> f32 {
    DEFAULT_PIXELS_PER_UNIT
}

fn default_true() -> bool {
    true
}

fn default_outline_width() -> f32 {
    2.0
}

fn default_outline_color() -> String {
    "#18181b".to_owned()
}

fn default_beauty_format() -> String {
    "mp4".to_owned()
}

fn default_beauty_path() -> String {
    "out/final.mp4".to_owned()
}

fn default_control_pack_dir() -> String {
    "out/control-pack".to_owned()
}

fn default_control_channels() -> Vec<String> {
    vec![
        "depth".to_owned(),
        "normal".to_owned(),
        "mask".to_owned(),
        "pose".to_owned(),
        "camera".to_owned(),
    ]
}

/// Project-wide metadata, timing, and resolution settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSpec {
    pub name: String,
    #[serde(default)]
    pub profile: ProfileId,
    #[serde(default)]
    pub seed: u64,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_resolution")]
    pub resolution: [u32; 2],
    #[serde(default = "default_pixels_per_unit")]
    pub pixels_per_unit: f32,
    #[serde(default)]
    pub audio_track: Option<String>,
    #[serde(default)]
    pub font_dirs: Vec<String>,
}

/// Rendering style preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LookPreset {
    #[default]
    ToonClean,
    ToonEditorial,
    MinimalPbr,
}

/// Tone-mapping operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToneMapping {
    #[default]
    Agx,
    Linear,
    Reinhard,
}

/// Procedural lighting rig preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LightingPreset {
    #[default]
    StudioThreePoint,
    SoftDaylight,
    RimDramatic,
    Flat,
}

/// Screen-space Sobel outline parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_outline_width")]
    pub width_px: f32,
    #[serde(default = "default_outline_color")]
    pub color: String,
}

impl Default for OutlineConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            width_px: default_outline_width(),
            color: default_outline_color(),
        }
    }
}

/// Scene-level aesthetic and lighting configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookConfig {
    #[serde(default)]
    pub preset: LookPreset,
    #[serde(default)]
    pub tone_mapping: ToneMapping,
    #[serde(default)]
    pub outline: OutlineConfig,
    #[serde(default)]
    pub lighting: LightingPreset,
    #[serde(default)]
    pub background_color: Option<String>,
}

/// Output beauty video configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeautyOutput {
    #[serde(default = "default_beauty_format")]
    pub format: String,
    #[serde(default = "default_beauty_path")]
    pub path: String,
}

impl Default for BeautyOutput {
    fn default() -> Self {
        Self {
            format: default_beauty_format(),
            path: default_beauty_path(),
        }
    }
}

/// Output Control Pack multi-channel configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPackOutput {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_control_pack_dir")]
    pub dir: String,
    #[serde(default = "default_control_channels")]
    pub channels: Vec<String>,
}

impl Default for ControlPackOutput {
    fn default() -> Self {
        Self {
            enabled: false,
            dir: default_control_pack_dir(),
            channels: default_control_channels(),
        }
    }
}

/// Top-level output deliverables configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputsSpec {
    #[serde(default)]
    pub beauty: BeautyOutput,
    #[serde(default)]
    pub control_pack: ControlPackOutput,
}

/// Convert degree-based Euler angles `[x_deg, y_deg, z_deg]` in `YXZ` order to a unit quaternion.
pub fn euler_yxz_deg_to_quat(deg: [f32; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        deg[1].to_radians(),
        deg[0].to_radians(),
        deg[2].to_radians(),
    )
}

/// Map canvas pixel coordinates (top-left origin) to centered 2D world coordinates (`+Y` up).
pub fn pixels_to_world_2d(px: [f32; 2], resolution: [u32; 2], pixels_per_unit: f32) -> Vec2 {
    let ppu = if pixels_per_unit > 0.0 {
        pixels_per_unit
    } else {
        DEFAULT_PIXELS_PER_UNIT
    };
    let w = resolution[0] as f32;
    let h = resolution[1] as f32;
    Vec2::new((px[0] - w * 0.5) / ppu, (h * 0.5 - px[1]) / ppu)
}

/// Derive a deterministic, non-black RGB hex mask color from a logical ID using `BLAKE3`.
pub fn derive_mask_color_hex(id: &str) -> String {
    let digest = blake3::hash(id.as_bytes());
    let bytes = digest.as_bytes();
    let r = 32u8.saturating_add(bytes[0] % 208);
    let g = 32u8.saturating_add(bytes[1] % 208);
    let b = 32u8.saturating_add(bytes[2] % 208);
    format!("#{r:02x}{g:02x}{b:02x}")
}
