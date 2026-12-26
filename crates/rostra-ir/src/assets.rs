use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

fn default_humanoid_height() -> f32 {
    1.65
}

/// Supported primitive shapes for `parametric_3d` assets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveKind {
    Box,
    Cylinder,
    Sphere,
    Capsule,
    #[serde(rename = "extrude_2d")]
    Extrude2d,
    #[serde(rename = "revolve_2d")]
    Revolve2d,
}

/// Boolean CSG operation kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CsgOp {
    Union,
    Diff,
    Intersect,
}

/// Pre-boolean bevel/chamfer specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BevelSpec {
    pub radius: f32,
    #[serde(default)]
    pub segments: Option<u32>,
    #[serde(default)]
    pub selector: Option<String>,
}

/// Minimal material parameters for toon or minimal-PBR shading.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialSpec {
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub metallic: Option<f32>,
    #[serde(default)]
    pub roughness: Option<f32>,
    #[serde(default)]
    pub emissive: Option<String>,
}

/// Recursive node inside a `parametric_3d` CSG build tree.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametricNode {
    #[serde(default)]
    pub primitive: Option<PrimitiveKind>,
    #[serde(default)]
    pub size: Option<[f32; 3]>,
    #[serde(default)]
    pub radius: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub segments: Option<u32>,
    #[serde(default)]
    pub profile_2d: Option<Vec<[f32; 2]>>,
    #[serde(default)]
    pub extrude_depth: Option<f32>,
    #[serde(default)]
    pub offset: Option<[f32; 3]>,
    #[serde(default)]
    pub rotation_deg: Option<[f32; 3]>,
    #[serde(default)]
    pub bevel: Option<BevelSpec>,
    #[serde(default)]
    pub chamfer: Option<f32>,
    #[serde(default)]
    pub op: Option<CsgOp>,
    #[serde(default)]
    pub children: Vec<ParametricNode>,
    #[serde(default)]
    pub semantic_selector: Option<String>,
    #[serde(default)]
    pub material: Option<MaterialSpec>,
    #[serde(default)]
    pub closed: Option<bool>,
    #[serde(default)]
    pub missing_faces: Vec<String>,
    #[serde(default)]
    pub outward_winding: Option<bool>,
}

/// Declarative watertight 3D parametric asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parametric3dAsset {
    pub id: String,
    #[serde(default)]
    pub primitive: Option<PrimitiveKind>,
    #[serde(default)]
    pub size: Option<[f32; 3]>,
    #[serde(default)]
    pub radius: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub segments: Option<u32>,
    #[serde(default)]
    pub profile_2d: Option<Vec<[f32; 2]>>,
    #[serde(default)]
    pub extrude_depth: Option<f32>,
    #[serde(default)]
    pub bevel: Option<BevelSpec>,
    #[serde(default)]
    pub chamfer: Option<f32>,
    #[serde(default)]
    pub op: Option<CsgOp>,
    #[serde(default)]
    pub children: Vec<ParametricNode>,
    #[serde(default)]
    pub material: Option<MaterialSpec>,
    #[serde(default)]
    pub closed: Option<bool>,
    #[serde(default)]
    pub missing_faces: Vec<String>,
    #[serde(default)]
    pub outward_winding: Option<bool>,
    #[serde(default)]
    pub content_hash: Option<String>,
}

/// Color palette override for `stylized_humanoid`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanoidPalette {
    #[serde(default)]
    pub skin: Option<String>,
    #[serde(default)]
    pub hair: Option<String>,
    #[serde(default)]
    pub primary: Option<String>,
    #[serde(default)]
    pub secondary: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
}

/// Built-in zero-dependency stylized humanoid character asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StylizedHumanoidAsset {
    pub id: String,
    #[serde(default = "default_humanoid_height")]
    pub height_meters: f32,
    #[serde(default)]
    pub head_ratio: Option<f32>,
    #[serde(default)]
    pub body_type: Option<String>,
    #[serde(default)]
    pub hair_preset: Option<String>,
    #[serde(default)]
    pub outfit_preset: Option<String>,
    #[serde(default)]
    pub palette: Option<HumanoidPalette>,
    #[serde(default)]
    pub accessories: Vec<String>,
    #[serde(default)]
    pub face_style: Option<String>,
    #[serde(default)]
    pub content_hash: Option<String>,
}

/// External `glTF 2.0` / `VRM 1.0` rigged character or prop asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GltfVrmAsset {
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default)]
    pub height_meters: Option<f32>,
    #[serde(default)]
    pub is_vrm: bool,
}

/// Articulated 2D puppet joint bound to SVG `data-part` / `data-layer` / `id`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puppet2dJoint {
    pub name: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub pivot: [f32; 2],
    #[serde(default)]
    pub min_angle_deg: Option<f32>,
    #[serde(default)]
    pub max_angle_deg: Option<f32>,
}

/// Layered 2D vector puppet asset (supports optional 2.5D card mode).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Puppet2dAsset {
    pub id: String,
    #[serde(default)]
    pub svg_path: Option<String>,
    #[serde(default)]
    pub inline_svg: Option<String>,
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default)]
    pub width_px: Option<f32>,
    #[serde(default)]
    pub height_px: Option<f32>,
    #[serde(default)]
    pub joints: Vec<Puppet2dJoint>,
    #[serde(default)]
    pub variants: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub card_mode: bool,
}

/// Standalone 2D vector graphic or annotation asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vector2dAsset {
    pub id: String,
    #[serde(default)]
    pub svg_path: Option<String>,
    #[serde(default)]
    pub inline_svg: Option<String>,
    #[serde(default)]
    pub content_hash: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub width_px: Option<f32>,
    #[serde(default)]
    pub height_px: Option<f32>,
    #[serde(default)]
    pub card_mode: bool,
}

/// Dynamic 2D/2.5D typography and subtitle asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypographyAsset {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_path: Option<String>,
    #[serde(default)]
    pub font_size_px: Option<f32>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub backing_color: Option<String>,
    #[serde(default)]
    pub card_mode: bool,
    #[serde(default)]
    pub content_hash: Option<String>,
}

/// Unified tagged union of all supported Scene IR assets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssetSpec {
    #[serde(rename = "parametric_3d")]
    Parametric3d(Parametric3dAsset),
    StylizedHumanoid(StylizedHumanoidAsset),
    GltfVrm(GltfVrmAsset),
    #[serde(rename = "puppet_2d")]
    Puppet2d(Puppet2dAsset),
    #[serde(rename = "vector_2d")]
    Vector2d(Vector2dAsset),
    Typography(TypographyAsset),
}

impl AssetSpec {
    pub fn id(&self) -> &str {
        match self {
            Self::Parametric3d(a) => &a.id,
            Self::StylizedHumanoid(a) => &a.id,
            Self::GltfVrm(a) => &a.id,
            Self::Puppet2d(a) => &a.id,
            Self::Vector2d(a) => &a.id,
            Self::Typography(a) => &a.id,
        }
    }

    pub fn content_hash(&self) -> Option<&str> {
        match self {
            Self::Parametric3d(a) => a.content_hash.as_deref(),
            Self::StylizedHumanoid(a) => a.content_hash.as_deref(),
            Self::GltfVrm(a) => a.content_hash.as_deref(),
            Self::Puppet2d(a) => a.content_hash.as_deref(),
            Self::Vector2d(a) => a.content_hash.as_deref(),
            Self::Typography(a) => a.content_hash.as_deref(),
        }
    }
}
