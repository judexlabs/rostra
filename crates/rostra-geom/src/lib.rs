//! Parametric 3D modeling, watertight manifold checks, characters, VRM/glTF loader, 2D SVG puppets, fonts, and exporters.

pub mod actions;
pub mod csg;
pub mod export;
mod export_scene;
pub mod fonts;
mod glb_builder;
pub mod humanoid;
mod humanoid_morphs;
mod humanoid_parts;
pub mod manifold;
pub mod mesh;
mod primitives;
mod profile;
pub mod puppet_2d;
mod puppet_2d_svg;
pub mod selectors;
mod vrm_decode;
pub mod vrm_gltf;
mod vrm_uri;

pub use actions::{blend_poses, sample_action_clips, sample_action_primitive};
pub use csg::build_parametric_3d;
pub use export::{export_glb, export_obj, export_stl_binary};
pub use export_scene::{ResolvedAssetBank, export_scene_glb};
pub use fonts::{
    EMBEDDED_LATIN_FONT_BYTES, EMBEDDED_LATIN_FONT_FAMILY, ENV_FONT_ERROR_CODE, FontRegistry,
    ResolvedFontReport, safe_font_files_in_dir,
};
pub use humanoid::{
    Bone, BoneColliderProxy, BonePoseMap, HUMANOID_BONES, HUMANOID_EXPRESSIONS, RiggedCharacter,
    Skeleton, TextureData, build_stylized_humanoid,
};
pub use manifold::{ManifoldReport, fix_winding_outward, validate_watertight_manifold};
pub use mesh::{BuiltParametricAsset, GeomError, MorphTargetDelta, TriMesh};
pub use puppet_2d::{
    Collider2dProxy, FillRule2d, Joint2d, LineCap2d, LineJoin2d, PathSegment2d, Puppet2dScene,
    PuppetFill, PuppetPart, PuppetPath, PuppetStroke, load_puppet_2d,
};
pub use selectors::{SelectorTolerance, SemanticSelector, select_semantic_faces};
pub use vrm_gltf::{load_gltf_or_vrm, load_gltf_or_vrm_with_resolver};
