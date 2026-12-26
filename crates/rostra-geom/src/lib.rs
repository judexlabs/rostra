//! Parametric 3D modeling, watertight manifold checks, semantic selectors, and exporters.

pub mod csg;
pub mod export;
pub mod manifold;
pub mod mesh;
mod primitives;
mod profile;
pub mod selectors;

pub use csg::build_parametric_3d;
pub use export::{export_glb, export_obj, export_stl_binary};
pub use manifold::{ManifoldReport, fix_winding_outward, validate_watertight_manifold};
pub use mesh::{BuiltParametricAsset, GeomError, MorphTargetDelta, TriMesh};
pub use selectors::{SelectorTolerance, SemanticSelector, select_semantic_faces};
