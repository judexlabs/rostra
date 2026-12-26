//! Heuristic normal and height-band semantic face selectors for v0.1 parametric meshes.

use serde::{Deserialize, Serialize};

use crate::mesh::{GeomError, TriMesh, unit_face_normal_f64};

/// Named semantic face region on an object in `+Y`-up local coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticSelector {
    TopFace,
    BottomFace,
    OuterRim,
}

impl SemanticSelector {
    /// Parse a canonical selector string (`"top_face"`, `"bottom_face"`, `"outer_rim"`).
    pub fn parse(raw: &str) -> Result<Self, GeomError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "top_face" => Ok(Self::TopFace),
            "bottom_face" => Ok(Self::BottomFace),
            "outer_rim" => Ok(Self::OuterRim),
            _ => Err(GeomError::InvalidSelector {
                selector: raw.to_owned(),
            }),
        }
    }
}

/// Angle and bounding-box band tolerance for [`select_semantic_faces`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectorTolerance {
    /// Maximum angle (degrees) between face normal and target axis (`+Y` / `-Y`).
    pub normal_angle_deg: f32,
    /// Fraction of bounding-box height or outer centroid radius kept inside the selector band.
    pub band_fraction: f32,
}

impl Default for SelectorTolerance {
    fn default() -> Self {
        Self {
            normal_angle_deg: 25.0,
            band_fraction: 0.12,
        }
    }
}

struct TriInfo {
    tri_idx: u32,
    centroid: [f64; 3],
    normal: [f64; 3],
    radial_dist: f64,
    radial_dot: f64,
    horiz_len: f64,
}

/// Select 0-based triangle indices matching `selector` within `tol`.
pub fn select_semantic_faces(
    mesh: &TriMesh,
    selector: SemanticSelector,
    tol: SelectorTolerance,
) -> Vec<u32> {
    let Some((bmin, bmax)) = mesh.bounds() else {
        return Vec::new();
    };
    let min_y = f64::from(bmin[1]);
    let max_y = f64::from(bmax[1]);
    let height = (max_y - min_y).max(1e-4);
    let mid_x = 0.5 * (f64::from(bmin[0]) + f64::from(bmax[0]));
    let mid_z = 0.5 * (f64::from(bmin[2]) + f64::from(bmax[2]));
    let tol_rad = f64::from(tol.normal_angle_deg.clamp(0.0, 90.0)).to_radians();
    let cos_tol = tol_rad.cos();
    let sin_tol = tol_rad.sin();
    let band_h = height * f64::from(tol.band_fraction.clamp(0.0, 1.0));

    let mut infos = Vec::with_capacity(mesh.triangle_count());
    let mut max_outward_r = 0.0_f64;

    for (ti, chunk) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let (Some(&p0), Some(&p1), Some(&p2)) = (
            mesh.positions.get(chunk[0] as usize),
            mesh.positions.get(chunk[1] as usize),
            mesh.positions.get(chunk[2] as usize),
        ) else {
            continue;
        };
        let a = [f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])];
        let b = [f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])];
        let c = [f64::from(p2[0]), f64::from(p2[1]), f64::from(p2[2])];
        let Some((normal, _)) = unit_face_normal_f64(a, b, c) else {
            continue;
        };
        let centroid = [
            (a[0] + b[0] + c[0]) / 3.0,
            (a[1] + b[1] + c[1]) / 3.0,
            (a[2] + b[2] + c[2]) / 3.0,
        ];
        let rx = centroid[0] - mid_x;
        let rz = centroid[2] - mid_z;
        let radial_dist = rx.hypot(rz);
        let horiz_len = normal[0].hypot(normal[2]);
        let radial_dot = if radial_dist > 1e-9 && horiz_len > 1e-9 {
            (rx * normal[0] + rz * normal[2]) / (radial_dist * horiz_len)
        } else {
            0.0
        };
        if normal[1].abs() <= sin_tol && horiz_len >= 0.3 && radial_dot > 0.25 {
            max_outward_r = max_outward_r.max(radial_dist);
        }
        if let Ok(tri_idx) = u32::try_from(ti) {
            infos.push(TriInfo {
                tri_idx,
                centroid,
                normal,
                radial_dist,
                radial_dot,
                horiz_len,
            });
        }
    }

    let rim_floor = max_outward_r * (1.0 - f64::from(tol.band_fraction.clamp(0.0, 1.0)));
    infos
        .into_iter()
        .filter(|info| match selector {
            SemanticSelector::TopFace => {
                info.normal[1] >= cos_tol && info.centroid[1] >= max_y - band_h
            }
            SemanticSelector::BottomFace => {
                info.normal[1] <= -cos_tol && info.centroid[1] <= min_y + band_h
            }
            SemanticSelector::OuterRim => {
                info.normal[1].abs() <= sin_tol
                    && info.horiz_len >= 0.3
                    && info.radial_dot > 0.25
                    && info.radial_dist >= rim_floor
            }
        })
        .map(|info| info.tri_idx)
        .collect()
}
