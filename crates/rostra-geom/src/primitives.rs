//! Watertight 3D primitive builders (box, chamfer/bevel box, cylinder, sphere, capsule).

use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use crate::mesh::GeomError;

/// Indexed welded `f64` solid ready for `manifold_rust::types::MeshGL64` import.
pub(crate) struct RawSolid {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Effective pre-boolean bevel parameters extracted from a node.
pub(crate) struct EffectiveBevel {
    pub radius: f64,
    pub segments: usize,
}

pub(crate) fn check_positive(val: f64, label: &str, op_node_id: &str) -> Result<f64, GeomError> {
    if !val.is_finite() || val <= 0.0 {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: format!("{label} must be finite and > 0, got {val}"),
        });
    }
    Ok(val)
}

pub(crate) fn push_quad(tris: &mut Vec<[u32; 3]>, a: u32, b: u32, c: u32, d: u32) {
    tris.push([a, b, c]);
    tris.push([a, c, d]);
}

/// Build a centered box `[sx, sy, sz]` with optional pre-boolean chamfer (`s=1`) or bevel (`s>=2`).
pub(crate) fn build_box_raw(
    size: [f32; 3],
    bevel: Option<&EffectiveBevel>,
    op_node_id: &str,
) -> Result<RawSolid, GeomError> {
    let sx = check_positive(f64::from(size[0]), "size.x", op_node_id)?;
    let sy = check_positive(f64::from(size[1]), "size.y", op_node_id)?;
    let sz = check_positive(f64::from(size[2]), "size.z", op_node_id)?;
    let (hx, hy, hz) = (0.5 * sx, 0.5 * sy, 0.5 * sz);

    let Some(bev) = bevel else {
        let positions = vec![
            [-hx, -hy, -hz],
            [hx, -hy, -hz],
            [hx, hy, -hz],
            [-hx, hy, -hz],
            [-hx, -hy, hz],
            [hx, -hy, hz],
            [hx, hy, hz],
            [-hx, hy, hz],
        ];
        let triangles = vec![
            [0, 3, 2],
            [0, 2, 1], // -Z
            [4, 5, 6],
            [4, 6, 7], // +Z
            [0, 4, 7],
            [0, 7, 3], // -X
            [1, 2, 6],
            [1, 6, 5], // +X
            [3, 7, 6],
            [3, 6, 2], // +Y
            [0, 1, 5],
            [0, 5, 4], // -Y
        ];
        return Ok(RawSolid {
            positions,
            triangles,
        });
    };

    let min_half = hx.min(hy).min(hz);
    let r = check_positive(bev.radius, "bevel.radius", op_node_id)?;
    if r >= min_half - 1e-4 {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: format!("bevel radius {r} must be smaller than half min extent {min_half}"),
        });
    }
    let segs = bev.segments.max(1);
    if segs == 1 {
        Ok(build_chamfer_box_raw(hx, hy, hz, r))
    } else {
        Ok(build_rounded_box_raw(hx, hy, hz, r, segs))
    }
}

fn axis_stations(half: f64, r: f64, segments: usize) -> Vec<f64> {
    let inner = half - r;
    let mut vals = Vec::with_capacity(2 * segments + 2);
    for k in 0..=segments {
        let theta = ((segments - k) as f64) * FRAC_PI_4 / (segments as f64);
        vals.push(-inner - r * theta.tan());
    }
    for k in 0..=segments {
        let theta = (k as f64) * FRAC_PI_4 / (segments as f64);
        vals.push(inner + r * theta.tan());
    }
    vals
}

fn project_to_rounded_box(p: [f64; 3], inner: [f64; 3], r: f64) -> [f64; 3] {
    let q = [
        p[0].clamp(-inner[0], inner[0]),
        p[1].clamp(-inner[1], inner[1]),
        p[2].clamp(-inner[2], inner[2]),
    ];
    let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len <= 1e-12 {
        p
    } else {
        [
            q[0] + d[0] * (r / len),
            q[1] + d[1] * (r / len),
            q[2] + d[2] * (r / len),
        ]
    }
}

/// Build a closed rounded box (`segments >= 2`) by projecting a 6-face shared station grid.
fn build_rounded_box_raw(hx: f64, hy: f64, hz: f64, r: f64, segments: usize) -> RawSolid {
    let inner = [hx - r, hy - r, hz - r];
    let xs = axis_stations(hx, r, segments);
    let ys = axis_stations(hy, r, segments);
    let zs = axis_stations(hz, r, segments);
    let n = xs.len();

    let mut positions: Vec<[f64; 3]> = Vec::new();
    let mut index_map = HashMap::<(usize, usize, usize), u32>::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();

    let mut intern = |ix: usize, iy: usize, iz: usize| -> u32 {
        if let Some(&id) = index_map.get(&(ix, iy, iz)) {
            return id;
        }
        let id = positions.len() as u32;
        positions.push(project_to_rounded_box([xs[ix], ys[iy], zs[iz]], inner, r));
        index_map.insert((ix, iy, iz), id);
        id
    };

    for a in 0..(n - 1) {
        for b in 0..(n - 1) {
            push_quad(
                &mut triangles,
                intern(a, b, n - 1),
                intern(a + 1, b, n - 1),
                intern(a + 1, b + 1, n - 1),
                intern(a, b + 1, n - 1),
            );
            push_quad(
                &mut triangles,
                intern(a, b, 0),
                intern(a, b + 1, 0),
                intern(a + 1, b + 1, 0),
                intern(a + 1, b, 0),
            );
            push_quad(
                &mut triangles,
                intern(n - 1, b, a),
                intern(n - 1, b + 1, a),
                intern(n - 1, b + 1, a + 1),
                intern(n - 1, b, a + 1),
            );
            push_quad(
                &mut triangles,
                intern(0, b, a),
                intern(0, b, a + 1),
                intern(0, b + 1, a + 1),
                intern(0, b + 1, a),
            );
            push_quad(
                &mut triangles,
                intern(a, n - 1, b),
                intern(a, n - 1, b + 1),
                intern(a + 1, n - 1, b + 1),
                intern(a + 1, n - 1, b),
            );
            push_quad(
                &mut triangles,
                intern(a, 0, b),
                intern(a + 1, 0, b),
                intern(a + 1, 0, b + 1),
                intern(a, 0, b + 1),
            );
        }
    }
    RawSolid {
        positions,
        triangles,
    }
}

/// Exact 24-vertex, 44-triangle chamfered box (6 inset faces, 12 edge chamfers, 8 corner tris).
fn build_chamfer_box_raw(hx: f64, hy: f64, hz: f64, c: f64) -> RawSolid {
    let (ix, iy, iz) = (hx - c, hy - c, hz - c);
    let positions = vec![
        // +Z (0..4)
        [-ix, -iy, hz],
        [ix, -iy, hz],
        [ix, iy, hz],
        [-ix, iy, hz],
        // -Z (4..8)
        [ix, -iy, -hz],
        [-ix, -iy, -hz],
        [-ix, iy, -hz],
        [ix, iy, -hz],
        // +X (8..12)
        [hx, -iy, iz],
        [hx, -iy, -iz],
        [hx, iy, -iz],
        [hx, iy, iz],
        // -X (12..16)
        [-hx, -iy, -iz],
        [-hx, -iy, iz],
        [-hx, iy, iz],
        [-hx, iy, -iz],
        // +Y (16..20)
        [-ix, hy, iz],
        [ix, hy, iz],
        [ix, hy, -iz],
        [-ix, hy, -iz],
        // -Y (20..24)
        [-ix, -hy, -iz],
        [ix, -hy, -iz],
        [ix, -hy, iz],
        [-ix, -hy, iz],
    ];
    let mut triangles = Vec::with_capacity(44);
    for f in 0_u32..6 {
        let b = f * 4;
        push_quad(&mut triangles, b, b + 1, b + 2, b + 3);
    }
    let edges = [
        (1, 8, 11, 2),
        (9, 4, 7, 10),
        (5, 12, 15, 6),
        (13, 0, 3, 14),
        (3, 2, 17, 16),
        (11, 10, 18, 17),
        (7, 6, 19, 18),
        (15, 14, 16, 19),
        (23, 22, 1, 0),
        (22, 21, 9, 8),
        (21, 20, 5, 4),
        (20, 23, 13, 12),
    ];
    for (a, b, ci, d) in edges {
        push_quad(&mut triangles, a, b, ci, d);
    }
    triangles.extend_from_slice(&[
        [2, 11, 17],
        [10, 7, 18],
        [6, 15, 19],
        [14, 3, 16],
        [1, 22, 8],
        [9, 21, 4],
        [5, 20, 12],
        [13, 23, 0],
    ]);
    RawSolid {
        positions,
        triangles,
    }
}

/// Lathe a `(radius, y)` profile around the `+Y` axis; handles pole vertices (`r == 0`) cleanly.
pub(crate) fn revolve_profile_y(
    profile: &[[f64; 2]],
    closed_loop: bool,
    segments: usize,
) -> RawSolid {
    let segs = segments.max(6);
    let mut positions: Vec<[f64; 3]> = Vec::new();
    let mut ring_ids: Vec<Vec<u32>> = Vec::with_capacity(profile.len());

    for &[r, y] in profile {
        if r.abs() <= 1e-9 {
            let id = positions.len() as u32;
            positions.push([0.0, y, 0.0]);
            ring_ids.push(vec![id]);
        } else {
            let mut ring = Vec::with_capacity(segs);
            for s in 0..segs {
                let theta = (s as f64) * TAU / (segs as f64);
                let id = positions.len() as u32;
                positions.push([r * theta.cos(), y, r * theta.sin()]);
                ring.push(id);
            }
            ring_ids.push(ring);
        }
    }

    let mut triangles = Vec::new();
    let step_count = if closed_loop {
        profile.len()
    } else {
        profile.len().saturating_sub(1)
    };
    for i in 0..step_count {
        let j = (i + 1) % profile.len();
        let r0 = &ring_ids[i];
        let r1 = &ring_ids[j];
        match (r0.len(), r1.len()) {
            (1, 1) => {}
            (1, _) => {
                for s in 0..segs {
                    triangles.push([r0[0], r1[s], r1[(s + 1) % segs]]);
                }
            }
            (_, 1) => {
                for s in 0..segs {
                    triangles.push([r0[s], r1[0], r0[(s + 1) % segs]]);
                }
            }
            _ => {
                for s in 0..segs {
                    let s_next = (s + 1) % segs;
                    push_quad(&mut triangles, r0[s], r1[s], r1[s_next], r0[s_next]);
                }
            }
        }
    }
    RawSolid {
        positions,
        triangles,
    }
}

pub(crate) fn build_cylinder_raw(
    radius: f64,
    height: f64,
    segments: usize,
    bevel: Option<&EffectiveBevel>,
    op_node_id: &str,
) -> Result<RawSolid, GeomError> {
    let r = check_positive(radius, "radius", op_node_id)?;
    let h = check_positive(height, "height", op_node_id)?;
    let hy = 0.5 * h;
    let mut profile = vec![[0.0, -hy]];
    if let Some(bev) = bevel {
        let b = check_positive(bev.radius, "bevel.radius", op_node_id)?;
        if b >= r - 1e-4 || b >= hy - 1e-4 {
            return Err(GeomError::InvalidPrimitive {
                op_node_id: op_node_id.to_owned(),
                reason: format!("cylinder bevel {b} exceeds radius {r} or half height {hy}"),
            });
        }
        let bs = bev.segments.max(1);
        for k in 0..=bs {
            let a = (k as f64) * FRAC_PI_2 / (bs as f64);
            profile.push([(r - b) + b * a.sin(), (-hy + b) - b * a.cos()]);
        }
        for k in 0..=bs {
            let a = (k as f64) * FRAC_PI_2 / (bs as f64);
            profile.push([(r - b) + b * a.cos(), (hy - b) + b * a.sin()]);
        }
    } else {
        profile.push([r, -hy]);
        profile.push([r, hy]);
    }
    profile.push([0.0, hy]);
    Ok(revolve_profile_y(&profile, false, segments))
}

pub(crate) fn build_sphere_raw(
    radius: f64,
    segments: usize,
    op_node_id: &str,
) -> Result<RawSolid, GeomError> {
    let r = check_positive(radius, "radius", op_node_id)?;
    let segs = segments.max(8);
    let stacks = (segs / 2).max(6);
    let mut profile = Vec::with_capacity(stacks + 1);
    for j in 0..=stacks {
        let phi = -FRAC_PI_2 + (j as f64) * PI / (stacks as f64);
        let rad = if j == 0 || j == stacks {
            0.0
        } else {
            r * phi.cos()
        };
        profile.push([rad, r * phi.sin()]);
    }
    Ok(revolve_profile_y(&profile, false, segs))
}

pub(crate) fn build_capsule_raw(
    radius: f64,
    height: f64,
    segments: usize,
    op_node_id: &str,
) -> Result<RawSolid, GeomError> {
    let r = check_positive(radius, "radius", op_node_id)?;
    let h = check_positive(height, "height", op_node_id)?;
    if h < 2.0 * r - 1e-4 {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: format!("capsule height {h} must be >= 2 * radius ({})", 2.0 * r),
        });
    }
    let segs = segments.max(8);
    let half_cyl = (0.5 * h - r).max(0.0);
    let cap_steps = (segs / 4).max(4);
    let mut profile = Vec::with_capacity(2 * cap_steps + 2);
    for j in 0..=cap_steps {
        let phi = -FRAC_PI_2 + (j as f64) * FRAC_PI_2 / (cap_steps as f64);
        let rad = if j == 0 { 0.0 } else { r * phi.cos() };
        profile.push([rad, -half_cyl + r * phi.sin()]);
    }
    for j in 0..=cap_steps {
        if j == 0 && half_cyl <= 1e-6 {
            continue;
        }
        let phi = (j as f64) * FRAC_PI_2 / (cap_steps as f64);
        let rad = if j == cap_steps { 0.0 } else { r * phi.cos() };
        profile.push([rad, half_cyl + r * phi.sin()]);
    }
    Ok(revolve_profile_y(&profile, false, segs))
}
