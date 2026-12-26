//! Shared triangle mesh representation, error types, and normal/UV helpers.

use std::collections::HashMap;

use glam::{Quat, Vec3};
use rostra_ir::{MaterialSpec, euler_yxz_deg_to_quat};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::manifold::ManifoldReport;

/// Quantization scale used to weld coincident vertex positions for topology checks (~0.01 mm).
pub(crate) const VERTEX_WELD_QUANT: f64 = 1e5;

/// Cosine of the default crease angle (`38 deg`) separating flat edges from smooth surfaces.
const CREASE_COS_THRESHOLD: f64 = 0.788_010_753_6;

/// Canonical quantized 3D position key for deterministic edge and vertex welding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct QuantizedPos(pub i64, pub i64, pub i64);

/// Quantize a finite 3D position into integer lattice coordinates.
pub(crate) fn quantize_pos(p: [f64; 3]) -> Option<QuantizedPos> {
    if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
        return None;
    }
    let sx = p[0] * VERTEX_WELD_QUANT;
    let sy = p[1] * VERTEX_WELD_QUANT;
    let sz = p[2] * VERTEX_WELD_QUANT;
    let limit = 9.0e15_f64;
    if sx.abs() > limit || sy.abs() > limit || sz.abs() > limit {
        return None;
    }
    Some(QuantizedPos(
        sx.round() as i64,
        sy.round() as i64,
        sz.round() as i64,
    ))
}

/// Per-expression vertex delta table (BlendShape / Morph Target).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MorphTargetDelta {
    pub name: String,
    pub position_deltas: Vec<[f32; 3]>,
    pub normal_deltas: Vec<[f32; 3]>,
}

/// Unified indexed triangle mesh shared by parametric solids, rigs, and rendering.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub morph_targets: Vec<MorphTargetDelta>,
}

impl TriMesh {
    /// Number of triangles in the mesh.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Axis-aligned bounding box `(min, max)`, or `None` if empty.
    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let first = *self.positions.first()?;
        let mut min = first;
        let mut max = first;
        for p in &self.positions[1..] {
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
        Some((min, max))
    }

    /// Build a rigid (unskinned) triangle mesh with empty skinning and morph buffers.
    pub fn rigid(
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        uvs: Vec<[f32; 2]>,
        indices: Vec<u32>,
    ) -> Self {
        Self {
            positions,
            normals,
            uvs,
            indices,
            joints: Vec::new(),
            weights: Vec::new(),
            morph_targets: Vec::new(),
        }
    }

    /// Apply a translation and `YXZ` Euler rotation (degrees) in place.
    pub fn transform(&mut self, offset: [f32; 3], rotation_deg: [f32; 3]) {
        let q: Quat = euler_yxz_deg_to_quat(rotation_deg);
        let t = Vec3::from_array(offset);
        for p in &mut self.positions {
            let transformed = q * Vec3::from_array(*p) + t;
            *p = transformed.to_array();
        }
        for n in &mut self.normals {
            let rotated = (q * Vec3::from_array(*n)).normalize_or_zero();
            *n = rotated.to_array();
        }
    }
}

/// Output produced by [`crate::build_parametric_3d`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltParametricAsset {
    pub id: String,
    pub mesh: TriMesh,
    pub report: ManifoldReport,
    pub material: Option<MaterialSpec>,
}

/// Errors returned by parametric geometry construction, checks, selectors, and exporters.
#[derive(Debug, Error)]
pub enum GeomError {
    #[error("non-manifold mesh at node '{op_node_id}': {report:?}")]
    NonManifold {
        op_node_id: String,
        report: ManifoldReport,
    },
    #[error("invalid primitive at node '{op_node_id}': {reason}")]
    InvalidPrimitive { op_node_id: String, reason: String },
    #[error("csg operation failed at node '{op_node_id}': {reason}")]
    CsgFailed { op_node_id: String, reason: String },
    #[error("invalid semantic selector '{selector}'")]
    InvalidSelector { selector: String },
    #[error("invalid asset '{id}': {reason}")]
    InvalidAsset { id: String, reason: String },
    #[error("failed to load glTF/VRM from '{path}': {message}")]
    GltfLoad { path: String, message: String },
    #[error("{code}: {message}")]
    EnvFont { code: &'static str, message: String },
    #[error("{code}: {message}")]
    Security { code: &'static str, message: String },
    #[error("empty mesh cannot be exported")]
    EmptyMesh,
    #[error("mesh index out of bounds at triangle {triangle}: index {index} >= {vertex_count}")]
    IndexOutOfBounds {
        triangle: usize,
        index: u32,
        vertex_count: usize,
    },
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("io error at '{path}': {message}")]
    Io { path: String, message: String },
}

/// Cross product of two `f64` 3-vectors.
pub(crate) fn cross_f64(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Dot product of two `f64` 3-vectors.
pub(crate) fn dot_f64(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Difference `a - b` for `f64` 3-vectors.
pub(crate) fn sub_f64(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Compute unnormalized face normal `(b - a) × (c - a)` and double triangle area.
pub(crate) fn face_area_vector_f64(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    cross_f64(sub_f64(b, a), sub_f64(c, a))
}

/// Compute unit face normal and area in `f64`, returning `None` for zero-area or non-finite faces.
pub(crate) fn unit_face_normal_f64(
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> Option<([f64; 3], f64)> {
    let av = face_area_vector_f64(a, b, c);
    let len = dot_f64(av, av).sqrt();
    if !len.is_finite() || len <= 0.0 {
        return None;
    }
    Some(([av[0] / len, av[1] / len, av[2] / len], 0.5 * len))
}

/// Project a vertex position into `[0, 1]`-scale box/triplanar UV coordinates from its normal.
pub(crate) fn triplanar_uv(pos: [f32; 3], normal: [f32; 3]) -> [f32; 2] {
    let ax = normal[0].abs();
    let ay = normal[1].abs();
    let az = normal[2].abs();
    if ay >= ax && ay >= az {
        [pos[0], pos[2]]
    } else if ax >= az {
        [pos[2], pos[1]]
    } else {
        [pos[0], pos[1]]
    }
}

/// Build an unshared-corner `TriMesh` with crease-angle-aware outward normals and triplanar UVs.
pub(crate) fn build_shaded_trimesh(
    raw_positions: &[[f64; 3]],
    raw_triangles: &[[u32; 3]],
) -> Result<TriMesh, GeomError> {
    let mut face_normals = Vec::with_capacity(raw_triangles.len());
    let mut face_weights = Vec::with_capacity(raw_triangles.len());
    let mut incident: HashMap<QuantizedPos, Vec<usize>> = HashMap::new();

    for (tri_idx, tri) in raw_triangles.iter().enumerate() {
        let p0 = *raw_positions
            .get(tri[0] as usize)
            .ok_or(GeomError::IndexOutOfBounds {
                triangle: tri_idx,
                index: tri[0],
                vertex_count: raw_positions.len(),
            })?;
        let p1 = *raw_positions
            .get(tri[1] as usize)
            .ok_or(GeomError::IndexOutOfBounds {
                triangle: tri_idx,
                index: tri[1],
                vertex_count: raw_positions.len(),
            })?;
        let p2 = *raw_positions
            .get(tri[2] as usize)
            .ok_or(GeomError::IndexOutOfBounds {
                triangle: tri_idx,
                index: tri[2],
                vertex_count: raw_positions.len(),
            })?;
        let (fnorm, area) = unit_face_normal_f64(p0, p1, p2).unwrap_or(([0.0, 1.0, 0.0], 0.0));
        face_normals.push(fnorm);
        face_weights.push(area);
        for &vi in tri {
            if let Some(key) = quantize_pos(raw_positions[vi as usize]) {
                incident.entry(key).or_default().push(tri_idx);
            }
        }
    }

    let vert_count = raw_triangles.len() * 3;
    let mut positions = Vec::with_capacity(vert_count);
    let mut normals = Vec::with_capacity(vert_count);
    let mut uvs = Vec::with_capacity(vert_count);
    let mut indices = Vec::with_capacity(vert_count);

    for (tri_idx, tri) in raw_triangles.iter().enumerate() {
        let n_self = face_normals[tri_idx];
        for &vi in tri {
            let p64 = raw_positions[vi as usize];
            let mut acc = [0.0_f64; 3];
            if let Some(key) = quantize_pos(p64)
                && let Some(neighbors) = incident.get(&key)
            {
                for &nb in neighbors {
                    let n_nb = face_normals[nb];
                    if dot_f64(n_self, n_nb) >= CREASE_COS_THRESHOLD {
                        let w = face_weights[nb];
                        acc[0] += n_nb[0] * w;
                        acc[1] += n_nb[1] * w;
                        acc[2] += n_nb[2] * w;
                    }
                }
            }
            let len = dot_f64(acc, acc).sqrt();
            let n_out = if len.is_finite() && len > 1e-12 {
                [
                    (acc[0] / len) as f32,
                    (acc[1] / len) as f32,
                    (acc[2] / len) as f32,
                ]
            } else {
                [n_self[0] as f32, n_self[1] as f32, n_self[2] as f32]
            };
            let p32 = [p64[0] as f32, p64[1] as f32, p64[2] as f32];
            let idx = u32::try_from(positions.len()).map_err(|_| GeomError::CsgFailed {
                op_node_id: "mesh".to_owned(),
                reason: "vertex count exceeded u32::MAX".to_owned(),
            })?;
            positions.push(p32);
            normals.push(n_out);
            uvs.push(triplanar_uv(p32, n_out));
            indices.push(idx);
        }
    }

    Ok(TriMesh::rigid(positions, normals, uvs, indices))
}
