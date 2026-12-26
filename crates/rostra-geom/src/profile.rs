//! 2D profile validation, miter inset beveling, `extrude_2d`, and `revolve_2d` builders.

use std::f64::consts::FRAC_PI_2;

use manifold_rust::linalg::Vec2;
use manifold_rust::polygon::triangulate;

use crate::mesh::GeomError;
use crate::primitives::{EffectiveBevel, RawSolid, check_positive, push_quad, revolve_profile_y};

fn polygon_signed_area(pts: &[[f64; 2]]) -> f64 {
    let n = pts.len();
    let mut sum = 0.0_f64;
    for i in 0..n {
        let j = (i + 1) % n;
        sum += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    0.5 * sum
}

fn orient_2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segments_properly_intersect(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o1 = orient_2d(a, b, c);
    let o2 = orient_2d(a, b, d);
    let o3 = orient_2d(c, d, a);
    let o4 = orient_2d(c, d, b);
    (o1 * o2 < -1e-12) && (o3 * o4 < -1e-12)
}

fn has_self_intersection(pts: &[[f64; 2]]) -> bool {
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if segments_properly_intersect(a, b, pts[j], pts[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

pub(crate) fn validate_profile_2d(
    raw: &[[f32; 2]],
    op_node_id: &str,
) -> Result<Vec<[f64; 2]>, GeomError> {
    if raw.len() < 3 {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: "profile_2d must contain at least 3 vertices".to_owned(),
        });
    }
    let mut pts: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
    for p in raw {
        let q = [f64::from(p[0]), f64::from(p[1])];
        if !q[0].is_finite() || !q[1].is_finite() {
            return Err(GeomError::InvalidPrimitive {
                op_node_id: op_node_id.to_owned(),
                reason: "profile_2d contains non-finite coordinates".to_owned(),
            });
        }
        if let Some(&last) = pts.last()
            && (q[0] - last[0]).hypot(q[1] - last[1]) <= 1e-9
        {
            continue;
        }
        pts.push(q);
    }
    if pts.len() >= 2
        && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) <= 1e-9
    {
        pts.pop();
    }
    if pts.len() < 3 {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: "profile_2d collapses to fewer than 3 distinct vertices".to_owned(),
        });
    }
    if has_self_intersection(&pts) {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: "profile_2d is self-intersecting".to_owned(),
        });
    }
    if polygon_signed_area(&pts).abs() <= 1e-10 {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: "profile_2d has zero area".to_owned(),
        });
    }
    Ok(pts)
}

fn miter_inset_ccw(
    pts: &[[f64; 2]],
    inset: f64,
    op_node_id: &str,
) -> Result<Vec<[f64; 2]>, GeomError> {
    if inset <= 1e-12 {
        return Ok(pts.to_vec());
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let e1 = [curr[0] - prev[0], curr[1] - prev[1]];
        let e2 = [next[0] - curr[0], next[1] - curr[1]];
        let l1 = e1[0].hypot(e1[1]);
        let l2 = e2[0].hypot(e2[1]);
        let n1 = [-e1[1] / l1, e1[0] / l1];
        let n2 = [-e2[1] / l2, e2[0] / l2];
        let bis = [n1[0] + n2[0], n1[1] + n2[1]];
        let bl = bis[0].hypot(bis[1]);
        if bl <= 1e-6 {
            out.push([curr[0] + n1[0] * inset, curr[1] + n1[1] * inset]);
        } else {
            let bn = [bis[0] / bl, bis[1] / bl];
            let denom = (bn[0] * n1[0] + bn[1] * n1[1]).max(0.2);
            let scale = inset / denom;
            out.push([curr[0] + bn[0] * scale, curr[1] + bn[1] * scale]);
        }
    }
    if polygon_signed_area(&out) <= 1e-10 || has_self_intersection(&out) {
        return Err(GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: format!("extrude bevel inset {inset} collapsed or self-intersected profile_2d"),
        });
    }
    // Reject inverted edges where inset flipped an edge backwards along its original tangent.
    for i in 0..n {
        let j = (i + 1) % n;
        let orig = [pts[j][0] - pts[i][0], pts[j][1] - pts[i][1]];
        let shrunk = [out[j][0] - out[i][0], out[j][1] - out[i][1]];
        if orig[0] * shrunk[0] + orig[1] * shrunk[1] <= 1e-12 {
            return Err(GeomError::InvalidPrimitive {
                op_node_id: op_node_id.to_owned(),
                reason: format!("extrude bevel inset {inset} inverted edge {i} of profile_2d"),
            });
        }
    }
    Ok(out)
}

/// Build an extruded 2D CCW profile along `Z` centered at `[-depth/2, +depth/2]`.
pub(crate) fn build_extrude_raw(
    raw_profile: &[[f32; 2]],
    depth: f64,
    bevel: Option<&EffectiveBevel>,
    op_node_id: &str,
) -> Result<RawSolid, GeomError> {
    let mut pts = validate_profile_2d(raw_profile, op_node_id)?;
    let d = check_positive(depth, "extrude_depth", op_node_id)?;
    if polygon_signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let hz = 0.5 * d;
    let rings: Vec<(Vec<[f64; 2]>, f64)> = if let Some(bev) = bevel {
        let b = check_positive(bev.radius, "bevel.radius", op_node_id)?;
        if b >= hz - 1e-4 {
            return Err(GeomError::InvalidPrimitive {
                op_node_id: op_node_id.to_owned(),
                reason: format!("extrude bevel {b} must be smaller than half depth {hz}"),
            });
        }
        let bs = bev.segments.max(1);
        let mut rlist = Vec::with_capacity(2 * bs + 2);
        for k in 0..=bs {
            let a = (k as f64) * FRAC_PI_2 / (bs as f64);
            let inset = b * (1.0 - a.sin());
            let z = -hz + b * (1.0 - a.cos());
            rlist.push((miter_inset_ccw(&pts, inset, op_node_id)?, z));
        }
        for k in 0..=bs {
            let a = (k as f64) * FRAC_PI_2 / (bs as f64);
            let inset = b * (1.0 - a.cos());
            let z = (hz - b) + b * a.sin();
            rlist.push((miter_inset_ccw(&pts, inset, op_node_id)?, z));
        }
        rlist
    } else {
        vec![(pts.clone(), -hz), (pts, hz)]
    };

    let n = rings[0].0.len();
    let mut positions = Vec::with_capacity(rings.len() * n);
    for (ring, z) in &rings {
        for p in ring {
            positions.push([p[0], p[1], *z]);
        }
    }
    let mut triangles = Vec::new();
    for ri in 0..(rings.len() - 1) {
        let b0 = (ri * n) as u32;
        let b1 = ((ri + 1) * n) as u32;
        for i in 0..n {
            let j = (i + 1) % n;
            push_quad(
                &mut triangles,
                b0 + i as u32,
                b0 + j as u32,
                b1 + j as u32,
                b1 + i as u32,
            );
        }
    }
    let back_poly = vec![rings[0].0.iter().map(|p| Vec2::new(p[0], p[1])).collect()];
    for t in triangulate(&back_poly, -1.0, true) {
        triangles.push([t.x as u32, t.z as u32, t.y as u32]);
    }
    let front_base = ((rings.len() - 1) * n) as u32;
    let front_poly = vec![
        rings[rings.len() - 1]
            .0
            .iter()
            .map(|p| Vec2::new(p[0], p[1]))
            .collect(),
    ];
    for t in triangulate(&front_poly, -1.0, true) {
        triangles.push([
            front_base + t.x as u32,
            front_base + t.y as u32,
            front_base + t.z as u32,
        ]);
    }
    Ok(RawSolid {
        positions,
        triangles,
    })
}

pub(crate) fn build_revolve_raw(
    raw_profile: &[[f32; 2]],
    segments: usize,
    op_node_id: &str,
) -> Result<RawSolid, GeomError> {
    let mut pts = validate_profile_2d(raw_profile, op_node_id)?;
    for p in &mut pts {
        if p[0] < -1e-6 {
            return Err(GeomError::InvalidPrimitive {
                op_node_id: op_node_id.to_owned(),
                reason: format!("revolve_2d profile x must be >= 0, got {}", p[0]),
            });
        }
        if p[0] < 0.0 {
            p[0] = 0.0;
        }
    }
    if polygon_signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    Ok(revolve_profile_y(&pts, true, segments))
}
