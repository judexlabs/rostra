//! Normal normalization and closed-manifold outward re-winding helper for `rostra-gate`.

use rostra_geom::{TriMesh, fix_winding_outward, validate_watertight_manifold};

/// Deterministically re-wind a closed two-manifold mesh outward, or normalize normals on open
/// meshes without altering triangle winding. Returns `true` if the mesh was modified.
pub fn fix_mesh_normals(mesh: &mut TriMesh) -> bool {
    if mesh.positions.is_empty() || mesh.indices.len() < 3 {
        return false;
    }
    let before = validate_watertight_manifold(mesh);
    let closed_two_manifold = before.non_manifold_edges == 0 && before.degenerate_faces == 0;
    if closed_two_manifold && before.inverted_normal_ratio > 0.0 {
        fix_winding_outward(mesh);
        return true;
    }

    let normals_missing = mesh.normals.len() != mesh.positions.len();
    let normals_invalid = normals_missing
        || mesh.normals.iter().any(|n| {
            !n[0].is_finite() || !n[1].is_finite() || !n[2].is_finite() || {
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                (len - 1.0).abs() > 1e-3
            }
        });
    if !normals_invalid {
        return false;
    }

    let fallback = compute_face_normals_without_rewinding(mesh);
    if normals_missing {
        mesh.normals = fallback;
    } else {
        for (idx, n) in mesh.normals.iter_mut().enumerate() {
            let finite = n[0].is_finite() && n[1].is_finite() && n[2].is_finite();
            let len = if finite {
                (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt()
            } else {
                0.0
            };
            if len > 1e-6 {
                *n = [n[0] / len, n[1] / len, n[2] / len];
            } else {
                *n = fallback[idx];
            }
        }
    }
    true
}

fn compute_face_normals_without_rewinding(mesh: &TriMesh) -> Vec<[f32; 3]> {
    let mut acc = vec![[0.0_f64; 3]; mesh.positions.len()];
    for chunk in mesh.indices.as_chunks::<3>().0 {
        let [i0, i1, i2] = [chunk[0] as usize, chunk[1] as usize, chunk[2] as usize];
        let (Some(&p0), Some(&p1), Some(&p2)) = (
            mesh.positions.get(i0),
            mesh.positions.get(i1),
            mesh.positions.get(i2),
        ) else {
            continue;
        };
        let e1 = [
            f64::from(p1[0] - p0[0]),
            f64::from(p1[1] - p0[1]),
            f64::from(p1[2] - p0[2]),
        ];
        let e2 = [
            f64::from(p2[0] - p0[0]),
            f64::from(p2[1] - p0[1]),
            f64::from(p2[2] - p0[2]),
        ];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        for vi in [i0, i1, i2] {
            acc[vi][0] += cross[0];
            acc[vi][1] += cross[1];
            acc[vi][2] += cross[2];
        }
    }
    acc.into_iter()
        .map(|v| {
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if len.is_finite() && len > 1e-12 {
                [
                    (v[0] / len) as f32,
                    (v[1] / len) as f32,
                    (v[2] / len) as f32,
                ]
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect()
}
