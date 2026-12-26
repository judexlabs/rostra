//! Parametric 3D CSG builder wrapping `manifold-rust` behind an internal `CsgKernel` trait.

use manifold_rust::linalg::{Mat3x4, Vec3 as MVec3};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error as ManifoldError, MeshGL64};
use rostra_ir::{CsgOp, Parametric3dAsset, ParametricNode, PrimitiveKind, euler_yxz_deg_to_quat};

use crate::manifold::validate_watertight_manifold;
use crate::mesh::{
    BuiltParametricAsset, GeomError, TriMesh, build_shaded_trimesh, unit_face_normal_f64,
};
use crate::primitives::{
    EffectiveBevel, RawSolid, build_box_raw, build_capsule_raw, build_cylinder_raw,
    build_sphere_raw,
};
use crate::profile::{build_extrude_raw, build_revolve_raw};

trait CsgKernel {
    type Solid: Clone;

    fn build_primitive(
        &self,
        node: &ParametricNode,
        op_node_id: &str,
    ) -> Result<Self::Solid, GeomError>;

    fn boolean(
        &self,
        op: CsgOp,
        lhs: &Self::Solid,
        rhs: &Self::Solid,
        op_node_id: &str,
    ) -> Result<Self::Solid, GeomError>;

    fn transform(
        &self,
        solid: &Self::Solid,
        offset: [f32; 3],
        rotation_deg: [f32; 3],
    ) -> Self::Solid;

    fn to_trimesh(&self, solid: &Self::Solid) -> Result<TriMesh, GeomError>;
}

struct ManifoldKernel;

impl ManifoldKernel {
    fn import_raw(raw: &RawSolid, op_node_id: &str) -> Result<Manifold, GeomError> {
        let mut vert_properties = Vec::with_capacity(raw.positions.len() * 3);
        for p in &raw.positions {
            vert_properties.extend_from_slice(p);
        }
        let mut tri_verts = Vec::with_capacity(raw.triangles.len() * 3);
        for t in &raw.triangles {
            tri_verts.extend_from_slice(&[u64::from(t[0]), u64::from(t[1]), u64::from(t[2])]);
        }
        let mesh_gl = MeshGL64 {
            num_prop: 3,
            vert_properties,
            tri_verts,
            ..Default::default()
        };
        let solid = Manifold::from_mesh_gl64(&mesh_gl);
        if solid.status() != ManifoldError::NoError || solid.is_empty() {
            return Err(GeomError::CsgFailed {
                op_node_id: op_node_id.to_owned(),
                reason: format!("manifold import failed: {:?}", solid.status()),
            });
        }
        Ok(solid)
    }
}

fn effective_bevel(node: &ParametricNode) -> Option<EffectiveBevel> {
    if let Some(b) = &node.bevel {
        return Some(EffectiveBevel {
            radius: f64::from(b.radius),
            segments: b.segments.unwrap_or(3) as usize,
        });
    }
    node.chamfer.map(|c| EffectiveBevel {
        radius: f64::from(c),
        segments: 1,
    })
}

fn mat3x4_from_trs(offset: [f32; 3], rotation_deg: [f32; 3]) -> Mat3x4 {
    let m = glam::Mat3::from_quat(euler_yxz_deg_to_quat(rotation_deg));
    let cx = m.x_axis;
    let cy = m.y_axis;
    let cz = m.z_axis;
    Mat3x4 {
        x: MVec3::new(f64::from(cx.x), f64::from(cx.y), f64::from(cx.z)),
        y: MVec3::new(f64::from(cy.x), f64::from(cy.y), f64::from(cy.z)),
        z: MVec3::new(f64::from(cz.x), f64::from(cz.y), f64::from(cz.z)),
        w: MVec3::new(
            f64::from(offset[0]),
            f64::from(offset[1]),
            f64::from(offset[2]),
        ),
    }
}

impl CsgKernel for ManifoldKernel {
    type Solid = Manifold;

    fn build_primitive(
        &self,
        node: &ParametricNode,
        op_node_id: &str,
    ) -> Result<Self::Solid, GeomError> {
        let kind = node.primitive.ok_or_else(|| GeomError::InvalidPrimitive {
            op_node_id: op_node_id.to_owned(),
            reason: "node specifies neither primitive nor children".to_owned(),
        })?;
        let bevel = effective_bevel(node);
        let segs = node.segments.unwrap_or(24) as usize;
        let raw = match kind {
            PrimitiveKind::Box => build_box_raw(
                node.size.unwrap_or([1.0, 1.0, 1.0]),
                bevel.as_ref(),
                op_node_id,
            )?,
            PrimitiveKind::Cylinder => {
                let radius = node
                    .radius
                    .unwrap_or_else(|| node.size.map_or(0.5, |s| 0.5 * s[0].min(s[2])));
                let height = node
                    .height
                    .unwrap_or_else(|| node.size.map_or(1.0, |s| s[1]));
                build_cylinder_raw(
                    f64::from(radius),
                    f64::from(height),
                    segs,
                    bevel.as_ref(),
                    op_node_id,
                )?
            }
            PrimitiveKind::Sphere => {
                let radius = node
                    .radius
                    .unwrap_or_else(|| node.size.map_or(0.5, |s| 0.5 * s[0]));
                build_sphere_raw(f64::from(radius), segs, op_node_id)?
            }
            PrimitiveKind::Capsule => {
                let radius = node.radius.unwrap_or(0.25);
                let height = node.height.unwrap_or(radius * 4.0);
                build_capsule_raw(f64::from(radius), f64::from(height), segs, op_node_id)?
            }
            PrimitiveKind::Extrude2d => {
                let profile =
                    node.profile_2d
                        .as_deref()
                        .ok_or_else(|| GeomError::InvalidPrimitive {
                            op_node_id: op_node_id.to_owned(),
                            reason: "extrude_2d requires profile_2d".to_owned(),
                        })?;
                let depth = node.extrude_depth.or(node.height).unwrap_or(1.0);
                build_extrude_raw(profile, f64::from(depth), bevel.as_ref(), op_node_id)?
            }
            PrimitiveKind::Revolve2d => {
                let profile =
                    node.profile_2d
                        .as_deref()
                        .ok_or_else(|| GeomError::InvalidPrimitive {
                            op_node_id: op_node_id.to_owned(),
                            reason: "revolve_2d requires profile_2d".to_owned(),
                        })?;
                build_revolve_raw(profile, segs, op_node_id)?
            }
        };
        Self::import_raw(&raw, op_node_id)
    }

    fn boolean(
        &self,
        op: CsgOp,
        lhs: &Self::Solid,
        rhs: &Self::Solid,
        op_node_id: &str,
    ) -> Result<Self::Solid, GeomError> {
        let out = match op {
            CsgOp::Union => lhs.union(rhs),
            CsgOp::Diff => lhs.difference(rhs),
            CsgOp::Intersect => lhs.intersection(rhs),
        };
        if out.status() != ManifoldError::NoError || out.is_empty() {
            return Err(GeomError::CsgFailed {
                op_node_id: op_node_id.to_owned(),
                reason: format!("boolean {op:?} produced status {:?}", out.status()),
            });
        }
        Ok(out)
    }

    fn transform(
        &self,
        solid: &Self::Solid,
        offset: [f32; 3],
        rotation_deg: [f32; 3],
    ) -> Self::Solid {
        if offset == [0.0, 0.0, 0.0] && rotation_deg == [0.0, 0.0, 0.0] {
            return solid.clone();
        }
        solid.transform(&mat3x4_from_trs(offset, rotation_deg))
    }

    fn to_trimesh(&self, solid: &Self::Solid) -> Result<TriMesh, GeomError> {
        let gl = solid.get_mesh_gl64(-1);
        let stride = gl.num_prop as usize;
        if stride < 3 || gl.tri_verts.is_empty() {
            return Err(GeomError::EmptyMesh);
        }
        let v_count = gl.vert_properties.len() / stride;
        let mut raw_pos = Vec::with_capacity(v_count);
        for v in 0..v_count {
            let base = v * stride;
            raw_pos.push([
                gl.vert_properties[base],
                gl.vert_properties[base + 1],
                gl.vert_properties[base + 2],
            ]);
        }
        let mut raw_tris = Vec::with_capacity(gl.tri_verts.len() / 3);
        for chunk in gl.tri_verts.as_chunks::<3>().0 {
            raw_tris.push([chunk[0] as u32, chunk[1] as u32, chunk[2] as u32]);
        }
        build_shaded_trimesh(&raw_pos, &raw_tris)
    }
}

fn root_node_from_asset(spec: &Parametric3dAsset) -> ParametricNode {
    ParametricNode {
        primitive: spec.primitive,
        size: spec.size,
        radius: spec.radius,
        height: spec.height,
        segments: spec.segments,
        profile_2d: spec.profile_2d.clone(),
        extrude_depth: spec.extrude_depth,
        offset: None,
        rotation_deg: None,
        bevel: spec.bevel.clone(),
        chamfer: spec.chamfer,
        op: spec.op,
        children: spec.children.clone(),
        semantic_selector: None,
        material: spec.material.clone(),
        closed: spec.closed,
        missing_faces: spec.missing_faces.clone(),
        outward_winding: spec.outward_winding,
    }
}

fn is_known_face_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "top"
            | "+y"
            | "bottom"
            | "-y"
            | "front"
            | "+z"
            | "back"
            | "-z"
            | "right"
            | "+x"
            | "left"
            | "-x"
    )
}

fn face_matches_name(normal: [f64; 3], name: &str) -> bool {
    match name.to_ascii_lowercase().as_str() {
        "top" | "+y" => normal[1] > 0.7,
        "bottom" | "-y" => normal[1] < -0.7,
        "front" | "+z" => normal[2] > 0.7,
        "back" | "-z" => normal[2] < -0.7,
        "right" | "+x" => normal[0] > 0.7,
        "left" | "-x" => normal[0] < -0.7,
        _ => false,
    }
}

fn apply_declared_faults(
    mesh: &mut TriMesh,
    node: &ParametricNode,
    op_node_id: &str,
) -> Result<(), GeomError> {
    for name in &node.missing_faces {
        if !is_known_face_name(name) {
            return Err(GeomError::InvalidPrimitive {
                op_node_id: op_node_id.to_owned(),
                reason: format!("unrecognized missing_faces entry '{name}'"),
            });
        }
    }
    let mut missing = node.missing_faces.clone();
    if node.closed == Some(false) && missing.is_empty() {
        missing.push("top".to_owned());
    }
    if !missing.is_empty() {
        let mut kept = Vec::with_capacity(mesh.indices.len());
        for chunk in mesh.indices.as_chunks::<3>().0 {
            let p0 = mesh.positions[chunk[0] as usize];
            let p1 = mesh.positions[chunk[1] as usize];
            let p2 = mesh.positions[chunk[2] as usize];
            let n = unit_face_normal_f64(
                [f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])],
                [f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])],
                [f64::from(p2[0]), f64::from(p2[1]), f64::from(p2[2])],
            )
            .map_or([0.0, 0.0, 0.0], |(fnorm, _)| fnorm);
            if !missing.iter().any(|name| face_matches_name(n, name)) {
                kept.extend_from_slice(chunk);
            }
        }
        mesh.indices = kept;
    }
    if node.outward_winding == Some(false) {
        for chunk in mesh.indices.as_chunks_mut::<3>().0 {
            chunk.swap(1, 2);
        }
        for n in &mut mesh.normals {
            *n = [-n[0], -n[1], -n[2]];
        }
    }
    Ok(())
}

fn check_node_faults<K: CsgKernel>(
    kernel: &K,
    solid: &K::Solid,
    node: &ParametricNode,
    op_node_id: &str,
) -> Result<TriMesh, GeomError> {
    let mut mesh = kernel.to_trimesh(solid)?;
    apply_declared_faults(&mut mesh, node, op_node_id)?;
    let mut report = validate_watertight_manifold(&mesh);
    if node.closed == Some(false) && report.is_watertight {
        report.is_watertight = false;
    }
    if !report.is_watertight {
        return Err(GeomError::NonManifold {
            op_node_id: op_node_id.to_owned(),
            report,
        });
    }
    Ok(mesh)
}

fn eval_node<K: CsgKernel>(
    kernel: &K,
    node: &ParametricNode,
    op_node_id: &str,
) -> Result<K::Solid, GeomError> {
    let mut committed: Option<K::Solid> = None;

    if node.primitive.is_some() {
        let base = kernel.build_primitive(node, op_node_id)?;
        let _ = check_node_faults(kernel, &base, node, op_node_id)?;
        committed = Some(base);
    }

    for (idx, child) in node.children.iter().enumerate() {
        let child_id = format!("{op_node_id}/child[{idx}]");
        let child_solid = eval_node(kernel, child, &child_id)?;
        committed = match committed {
            None => Some(child_solid),
            Some(prev) => {
                let op = node
                    .op
                    .or(if child.children.is_empty() {
                        child.op
                    } else {
                        None
                    })
                    .unwrap_or(CsgOp::Union);
                let candidate = kernel.boolean(op, &prev, &child_solid, &child_id)?;
                let cand_mesh = kernel.to_trimesh(&candidate)?;
                let report = validate_watertight_manifold(&cand_mesh);
                if !report.is_watertight {
                    // Roll back candidate solid and report offending operation node.
                    let _ = prev;
                    return Err(GeomError::NonManifold {
                        op_node_id: child_id,
                        report,
                    });
                }
                Some(candidate)
            }
        };
    }

    let solid = committed.ok_or_else(|| GeomError::InvalidPrimitive {
        op_node_id: op_node_id.to_owned(),
        reason: "node specifies neither primitive nor children".to_owned(),
    })?;
    let transformed = kernel.transform(
        &solid,
        node.offset.unwrap_or([0.0, 0.0, 0.0]),
        node.rotation_deg.unwrap_or([0.0, 0.0, 0.0]),
    );
    let _ = check_node_faults(kernel, &transformed, node, op_node_id)?;
    Ok(transformed)
}

/// Build a `parametric_3d` asset tree with transactional watertight rollback on violations.
pub fn build_parametric_3d(spec: &Parametric3dAsset) -> Result<BuiltParametricAsset, GeomError> {
    let kernel = ManifoldKernel;
    let root = root_node_from_asset(spec);
    let solid = eval_node(&kernel, &root, &spec.id)?;
    let mesh = kernel.to_trimesh(&solid)?;
    let report = validate_watertight_manifold(&mesh);
    if !report.is_watertight {
        return Err(GeomError::NonManifold {
            op_node_id: spec.id.clone(),
            report,
        });
    }
    Ok(BuiltParametricAsset {
        id: spec.id.clone(),
        mesh,
        report,
        material: spec.material.clone(),
    })
}
