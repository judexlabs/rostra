//! Half-edge watertight manifold validation and outward winding repair.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::mesh::{
    QuantizedPos, TriMesh, dot_f64, face_area_vector_f64, quantize_pos, unit_face_normal_f64,
};

/// Minimum triangle area (square meters) below which a face is considered degenerate.
pub const DEGENERATE_AREA_EPS: f64 = 1e-10;

/// Summary returned by [`validate_watertight_manifold`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifoldReport {
    pub is_watertight: bool,
    pub non_manifold_edges: usize,
    pub degenerate_faces: usize,
    pub inverted_normal_ratio: f32,
}

#[derive(Clone, Copy, Default)]
struct EdgeCounts {
    fwd: usize,
    rev: usize,
}

struct CanonicalTri {
    verts: [usize; 3],
    pos: [[f64; 3]; 3],
    raw_idx: [u32; 3],
    face_normal: [f64; 3],
}

fn canonicalize_vertices(mesh: &TriMesh) -> (Vec<Option<usize>>, bool) {
    let mut table: HashMap<QuantizedPos, usize> = HashMap::new();
    let mut mapping = Vec::with_capacity(mesh.positions.len());
    let mut next_id = 0_usize;
    let mut all_finite = true;
    for p in &mesh.positions {
        let p64 = [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
        if let Some(key) = quantize_pos(p64) {
            let id = *table.entry(key).or_insert_with(|| {
                let id = next_id;
                next_id += 1;
                id
            });
            mapping.push(Some(id));
        } else {
            all_finite = false;
            mapping.push(None);
        }
    }
    (mapping, all_finite)
}

fn undirected_edge(a: usize, b: usize) -> ((usize, usize), bool) {
    if a < b {
        ((a, b), true)
    } else {
        ((b, a), false)
    }
}

fn normal_disagrees(mesh: &TriMesh, raw_idx: [u32; 3], face_normal: [f64; 3]) -> bool {
    if mesh.normals.len() != mesh.positions.len() {
        return false;
    }
    let mut avg = [0.0_f64; 3];
    for vi in raw_idx {
        let n = mesh.normals[vi as usize];
        if !n[0].is_finite() || !n[1].is_finite() || !n[2].is_finite() {
            return true;
        }
        avg[0] += f64::from(n[0]);
        avg[1] += f64::from(n[1]);
        avg[2] += f64::from(n[2]);
    }
    let len = dot_f64(avg, avg).sqrt();
    if len <= 1e-12 {
        return true;
    }
    dot_f64(avg, face_normal) / len < -1e-3
}

/// Validate closed two-manifold topology, edge half-edge pairing, degenerate faces, and winding.
pub fn validate_watertight_manifold(mesh: &TriMesh) -> ManifoldReport {
    let indices_aligned = mesh.indices.len().is_multiple_of(3);
    let total_tris = mesh.indices.len() / 3;
    if total_tris == 0 || mesh.positions.is_empty() {
        return ManifoldReport {
            is_watertight: false,
            non_manifold_edges: 0,
            degenerate_faces: usize::from(!indices_aligned),
            inverted_normal_ratio: 0.0,
        };
    }

    let (canon_map, positions_finite) = canonicalize_vertices(mesh);
    let mut normals_finite = true;
    if !mesh.normals.is_empty() {
        if mesh.normals.len() != mesh.positions.len() {
            normals_finite = false;
        } else {
            for n in &mesh.normals {
                if !n[0].is_finite() || !n[1].is_finite() || !n[2].is_finite() {
                    normals_finite = false;
                    break;
                }
            }
        }
    }

    let mut indices_valid = indices_aligned;
    let mut degenerate_faces = usize::from(!indices_aligned);
    let mut tris: Vec<CanonicalTri> = Vec::with_capacity(total_tris);
    let mut edges: HashMap<(usize, usize), EdgeCounts> = HashMap::new();
    let mut edge_to_tris: HashMap<(usize, usize), Vec<usize>> = HashMap::new();

    for chunk in mesh.indices.as_chunks::<3>().0 {
        let [i0, i1, i2] = [chunk[0], chunk[1], chunk[2]];
        let (Some(&c0_opt), Some(&c1_opt), Some(&c2_opt)) = (
            canon_map.get(i0 as usize),
            canon_map.get(i1 as usize),
            canon_map.get(i2 as usize),
        ) else {
            indices_valid = false;
            degenerate_faces += 1;
            continue;
        };
        let (Some(c0), Some(c1), Some(c2)) = (c0_opt, c1_opt, c2_opt) else {
            degenerate_faces += 1;
            continue;
        };
        if c0 == c1 || c1 == c2 || c2 == c0 {
            degenerate_faces += 1;
            continue;
        }
        let p0 = mesh.positions[i0 as usize];
        let p1 = mesh.positions[i1 as usize];
        let p2 = mesh.positions[i2 as usize];
        let pos = [
            [f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])],
            [f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])],
            [f64::from(p2[0]), f64::from(p2[1]), f64::from(p2[2])],
        ];
        let Some((face_normal, area)) = unit_face_normal_f64(pos[0], pos[1], pos[2]) else {
            degenerate_faces += 1;
            continue;
        };
        if area <= DEGENERATE_AREA_EPS {
            degenerate_faces += 1;
            continue;
        }

        let t_id = tris.len();
        tris.push(CanonicalTri {
            verts: [c0, c1, c2],
            pos,
            raw_idx: [i0, i1, i2],
            face_normal,
        });
        for (u, v) in [(c0, c1), (c1, c2), (c2, c0)] {
            let (key, is_fwd) = undirected_edge(u, v);
            let entry = edges.entry(key).or_default();
            if is_fwd {
                entry.fwd += 1;
            } else {
                entry.rev += 1;
            }
            edge_to_tris.entry(key).or_default().push(t_id);
        }
    }

    let non_manifold_edges = edges
        .values()
        .filter(|e| !(e.fwd == 1 && e.rev == 1))
        .count();

    let inverted_faces = count_inverted_faces(mesh, &tris, &edges, &edge_to_tris);
    let inverted_normal_ratio = if tris.is_empty() {
        0.0
    } else {
        inverted_faces as f32 / tris.len() as f32
    };

    let is_watertight = !tris.is_empty()
        && indices_valid
        && positions_finite
        && normals_finite
        && non_manifold_edges == 0
        && degenerate_faces == 0
        && inverted_faces == 0;

    ManifoldReport {
        is_watertight,
        non_manifold_edges,
        degenerate_faces,
        inverted_normal_ratio,
    }
}

fn count_inverted_faces(
    mesh: &TriMesh,
    tris: &[CanonicalTri],
    edges: &HashMap<(usize, usize), EdgeCounts>,
    edge_to_tris: &HashMap<(usize, usize), Vec<usize>>,
) -> usize {
    let mut visited = vec![false; tris.len()];
    let mut inverted = 0_usize;
    let mut queue = VecDeque::new();

    for start in 0..tris.len() {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut comp = Vec::new();
        let mut closed_consistent = true;
        let mut signed_vol6 = 0.0_f64;

        while let Some(ti) = queue.pop_front() {
            let t = &tris[ti];
            comp.push(ti);
            signed_vol6 += dot_f64(t.pos[0], face_cross_origin(t.pos[1], t.pos[2]));
            for (u, v) in [
                (t.verts[0], t.verts[1]),
                (t.verts[1], t.verts[2]),
                (t.verts[2], t.verts[0]),
            ] {
                let (key, _) = undirected_edge(u, v);
                if let Some(ec) = edges.get(&key)
                    && !(ec.fwd == 1 && ec.rev == 1)
                {
                    closed_consistent = false;
                }
                if let Some(neighbors) = edge_to_tris.get(&key) {
                    for &nb in neighbors {
                        if !visited[nb] {
                            visited[nb] = true;
                            queue.push_back(nb);
                        }
                    }
                }
            }
        }

        let comp_inverted = closed_consistent && signed_vol6 < -1e-12;
        for ti in comp {
            let t = &tris[ti];
            if comp_inverted || normal_disagrees(mesh, t.raw_idx, t.face_normal) {
                inverted += 1;
            }
        }
    }
    inverted
}

fn face_cross_origin(b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    [
        b[1] * c[2] - b[2] * c[1],
        b[2] * c[0] - b[0] * c[2],
        b[0] * c[1] - b[1] * c[0],
    ]
}

fn edge_direction_in_tri(tri: [usize; 3], key: (usize, usize)) -> Option<bool> {
    for (u, v) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
        let (ek, is_fwd) = undirected_edge(u, v);
        if ek == key {
            return Some(is_fwd);
        }
    }
    None
}

/// Deterministically orient connected components consistently outward and recompute normals.
pub fn fix_winding_outward(mesh: &mut TriMesh) {
    let tri_count = mesh.indices.len() / 3;
    if tri_count == 0 || mesh.positions.is_empty() {
        return;
    }

    let (canon_map, _) = canonicalize_vertices(mesh);
    let mut tri_canon = Vec::with_capacity(tri_count);
    let mut edge_to_tris: HashMap<(usize, usize), Vec<usize>> = HashMap::new();

    for (ti, chunk) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let c = [
            canon_map.get(chunk[0] as usize).copied().flatten(),
            canon_map.get(chunk[1] as usize).copied().flatten(),
            canon_map.get(chunk[2] as usize).copied().flatten(),
        ];
        if let [Some(c0), Some(c1), Some(c2)] = c {
            tri_canon.push(Some([c0, c1, c2]));
            for (u, v) in [(c0, c1), (c1, c2), (c2, c0)] {
                let (key, _) = undirected_edge(u, v);
                edge_to_tris.entry(key).or_default().push(ti);
            }
        } else {
            tri_canon.push(None);
        }
    }

    let mut visited = vec![false; tri_count];
    let mut queue = VecDeque::new();

    for start in 0..tri_count {
        if visited[start] || tri_canon[start].is_none() {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut comp = Vec::new();

        while let Some(ti) = queue.pop_front() {
            comp.push(ti);
            let Some(cur_verts) = tri_canon[ti] else {
                continue;
            };
            for (u, v) in [
                (cur_verts[0], cur_verts[1]),
                (cur_verts[1], cur_verts[2]),
                (cur_verts[2], cur_verts[0]),
            ] {
                let (key, cur_fwd) = undirected_edge(u, v);
                let Some(neighbors) = edge_to_tris.get(&key) else {
                    continue;
                };
                if neighbors.len() != 2 {
                    continue;
                }
                for &nb in neighbors {
                    if nb == ti || visited[nb] {
                        continue;
                    }
                    if let Some(mut nb_verts) = tri_canon[nb] {
                        if let Some(nb_fwd) = edge_direction_in_tri(nb_verts, key)
                            && nb_fwd == cur_fwd
                        {
                            nb_verts.swap(1, 2);
                            tri_canon[nb] = Some(nb_verts);
                            mesh.indices.swap(nb * 3 + 1, nb * 3 + 2);
                        }
                        visited[nb] = true;
                        queue.push_back(nb);
                    }
                }
            }
        }

        let mut signed_vol6 = 0.0_f64;
        for &ti in &comp {
            let p0 = mesh.positions[mesh.indices[ti * 3] as usize];
            let p1 = mesh.positions[mesh.indices[ti * 3 + 1] as usize];
            let p2 = mesh.positions[mesh.indices[ti * 3 + 2] as usize];
            signed_vol6 += dot_f64(
                [f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])],
                face_cross_origin(
                    [f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])],
                    [f64::from(p2[0]), f64::from(p2[1]), f64::from(p2[2])],
                ),
            );
        }
        if signed_vol6 < 0.0 {
            for &ti in &comp {
                mesh.indices.swap(ti * 3 + 1, ti * 3 + 2);
            }
        }
    }

    recompute_vertex_normals(mesh);
}

fn recompute_vertex_normals(mesh: &mut TriMesh) {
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
        let av = face_area_vector_f64(
            [f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])],
            [f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])],
            [f64::from(p2[0]), f64::from(p2[1]), f64::from(p2[2])],
        );
        for vi in [i0, i1, i2] {
            acc[vi][0] += av[0];
            acc[vi][1] += av[1];
            acc[vi][2] += av[2];
        }
    }
    mesh.normals = acc
        .into_iter()
        .map(|v| {
            let len = dot_f64(v, v).sqrt();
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
        .collect();
}
