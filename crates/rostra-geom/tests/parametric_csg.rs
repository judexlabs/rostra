use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rostra_geom::{
    GeomError, SelectorTolerance, SemanticSelector, TriMesh, build_parametric_3d, export_glb,
    export_obj, export_stl_binary, fix_winding_outward, select_semantic_faces,
    validate_watertight_manifold,
};
use rostra_ir::{BevelSpec, CsgOp, Parametric3dAsset, ParametricNode, PrimitiveKind};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_out_path(name: &str, ext: &str) -> PathBuf {
    let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "rostra-geom-test-{}-{seq}-{name}.{ext}",
        std::process::id()
    ))
}

fn remove_if_exists(path: &std::path::Path) {
    if let Err(err) = fs::remove_file(path) {
        assert_eq!(
            err.kind(),
            std::io::ErrorKind::NotFound,
            "cleanup failed: {err}"
        );
    }
}

fn empty_node() -> ParametricNode {
    ParametricNode::default()
}

fn base_asset(id: &str) -> Parametric3dAsset {
    Parametric3dAsset {
        id: id.to_owned(),
        primitive: None,
        size: None,
        radius: None,
        height: None,
        segments: None,
        profile_2d: None,
        extrude_depth: None,
        bevel: None,
        chamfer: None,
        op: None,
        children: Vec::new(),
        material: None,
        closed: None,
        missing_faces: Vec::new(),
        outward_winding: None,
        content_hash: None,
    }
}

fn beveled_box_minus_cylinder() -> Parametric3dAsset {
    let mut asset = base_asset("mounting_block");
    asset.primitive = Some(PrimitiveKind::Box);
    asset.size = Some([1.0, 0.4, 0.8]);
    asset.bevel = Some(BevelSpec {
        radius: 0.04,
        segments: Some(3),
        selector: None,
    });
    asset.op = Some(CsgOp::Diff);
    asset.children = vec![ParametricNode {
        primitive: Some(PrimitiveKind::Cylinder),
        radius: Some(0.15),
        height: Some(0.8),
        segments: Some(24),
        ..empty_node()
    }];
    asset
}

fn box_mesh_raw(half: f32) -> TriMesh {
    let p = [
        [-half, -half, -half],
        [half, -half, -half],
        [half, half, -half],
        [-half, half, -half],
        [-half, -half, half],
        [half, -half, half],
        [half, half, half],
        [-half, half, half],
    ];
    let faces = [
        ([0, 3, 2, 1], [0.0, 0.0, -1.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
        ([0, 4, 7, 3], [-1.0, 0.0, 0.0]),
        ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
        ([3, 7, 6, 2], [0.0, 1.0, 0.0]),
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
    ];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for (quad, n) in faces {
        let base = u32::try_from(positions.len()).unwrap_or(0);
        for (i, vi) in quad.into_iter().enumerate() {
            positions.push(p[vi]);
            normals.push(n);
            let uv = match i {
                0 => [0.0, 0.0],
                1 => [1.0, 0.0],
                2 => [1.0, 1.0],
                _ => [0.0, 1.0],
            };
            uvs.push(uv);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    TriMesh {
        positions,
        normals,
        uvs,
        indices,
        joints: Vec::new(),
        weights: Vec::new(),
        morph_targets: Vec::new(),
    }
}

#[test]
fn beveled_box_diff_cylinder_is_watertight_and_exports_valid_formats() {
    let spec = beveled_box_minus_cylinder();
    let built = build_parametric_3d(&spec);
    assert!(built.is_ok(), "expected watertight build, got: {built:?}");
    let Ok(built) = built else { return };

    assert!(built.report.is_watertight);
    assert_eq!(built.report.non_manifold_edges, 0);
    assert_eq!(built.report.degenerate_faces, 0);
    assert_eq!(built.report.inverted_normal_ratio, 0.0);

    let recheck = validate_watertight_manifold(&built.mesh);
    assert!(recheck.is_watertight, "recheck failed: {recheck:?}");

    let tol = SelectorTolerance::default();
    let top_tris = select_semantic_faces(&built.mesh, SemanticSelector::TopFace, tol);
    let bottom_tris = select_semantic_faces(&built.mesh, SemanticSelector::BottomFace, tol);
    let rim_tris = select_semantic_faces(&built.mesh, SemanticSelector::OuterRim, tol);
    assert!(
        !top_tris.is_empty(),
        "expected non-empty top face selection"
    );
    assert!(
        !bottom_tris.is_empty(),
        "expected non-empty bottom face selection"
    );
    assert!(
        !rim_tris.is_empty(),
        "expected non-empty outer rim selection"
    );
    for tri in &top_tris {
        let base = (*tri as usize) * 3;
        let p0 = built.mesh.positions[built.mesh.indices[base] as usize];
        let p1 = built.mesh.positions[built.mesh.indices[base + 1] as usize];
        let p2 = built.mesh.positions[built.mesh.indices[base + 2] as usize];
        let cy = (p0[1] + p1[1] + p2[1]) / 3.0;
        assert!(
            cy > 0.15,
            "top face triangle centroid y={cy} should be near +0.2"
        );
    }

    let glb_path = temp_out_path("block", "glb");
    let stl_path = temp_out_path("block", "stl");
    let obj_path = temp_out_path("block", "obj");

    assert!(export_glb(&built.mesh, &glb_path).is_ok());
    assert!(export_stl_binary(&built.mesh, &stl_path).is_ok());
    assert!(export_obj(&built.mesh, &obj_path).is_ok());

    let glb_bytes = fs::read(&glb_path).unwrap_or_default();
    assert!(glb_bytes.len() > 28, "glb too short");
    let magic = u32::from_le_bytes([glb_bytes[0], glb_bytes[1], glb_bytes[2], glb_bytes[3]]);
    let version = u32::from_le_bytes([glb_bytes[4], glb_bytes[5], glb_bytes[6], glb_bytes[7]]);
    let total_len = u32::from_le_bytes([glb_bytes[8], glb_bytes[9], glb_bytes[10], glb_bytes[11]]);
    assert_eq!(magic, 0x4654_6C67);
    assert_eq!(version, 2);
    assert_eq!(total_len as usize, glb_bytes.len());
    let json_len =
        u32::from_le_bytes([glb_bytes[12], glb_bytes[13], glb_bytes[14], glb_bytes[15]]) as usize;
    let json_type =
        u32::from_le_bytes([glb_bytes[16], glb_bytes[17], glb_bytes[18], glb_bytes[19]]);
    assert_eq!(json_type, 0x4E4F_534A);
    let parsed: Result<serde_json::Value, _> =
        serde_json::from_slice(&glb_bytes[20..20 + json_len]);
    assert!(parsed.is_ok(), "embedded glTF JSON must be valid JSON");

    let stl_bytes = fs::read(&stl_path).unwrap_or_default();
    let tri_count = built.mesh.indices.len() / 3;
    assert_eq!(stl_bytes.len(), 84 + 50 * tri_count);
    let stl_tri_count =
        u32::from_le_bytes([stl_bytes[80], stl_bytes[81], stl_bytes[82], stl_bytes[83]]);
    assert_eq!(stl_tri_count as usize, tri_count);

    let obj_text = fs::read_to_string(&obj_path).unwrap_or_default();
    assert!(obj_text.lines().any(|l| l.starts_with("v ")));
    assert!(obj_text.lines().any(|l| l.starts_with("f ")));

    remove_if_exists(&glb_path);
    remove_if_exists(&stl_path);
    remove_if_exists(&obj_path);
}

#[test]
fn all_primitives_and_chamfer_are_watertight() {
    let mut cyl = base_asset("chamfer_cyl");
    cyl.primitive = Some(PrimitiveKind::Cylinder);
    cyl.radius = Some(0.3);
    cyl.height = Some(0.8);
    cyl.chamfer = Some(0.03);
    cyl.segments = Some(20);
    assert!(build_parametric_3d(&cyl).is_ok());

    let mut sph = base_asset("sphere");
    sph.primitive = Some(PrimitiveKind::Sphere);
    sph.radius = Some(0.4);
    sph.segments = Some(20);
    assert!(build_parametric_3d(&sph).is_ok());

    let mut cap = base_asset("capsule");
    cap.primitive = Some(PrimitiveKind::Capsule);
    cap.radius = Some(0.2);
    cap.height = Some(0.9);
    cap.segments = Some(20);
    assert!(build_parametric_3d(&cap).is_ok());

    let mut ext = base_asset("extrude");
    ext.primitive = Some(PrimitiveKind::Extrude2d);
    ext.profile_2d = Some(vec![[-0.3, -0.2], [0.3, -0.2], [0.3, 0.2], [-0.3, 0.2]]);
    ext.extrude_depth = Some(0.25);
    ext.bevel = Some(BevelSpec {
        radius: 0.02,
        segments: Some(2),
        selector: None,
    });
    assert!(build_parametric_3d(&ext).is_ok());

    let mut rev = base_asset("revolve");
    rev.primitive = Some(PrimitiveKind::Revolve2d);
    rev.profile_2d = Some(vec![
        [0.0, -0.3],
        [0.25, -0.3],
        [0.18, 0.0],
        [0.28, 0.3],
        [0.0, 0.3],
    ]);
    rev.segments = Some(24);
    assert!(build_parametric_3d(&rev).is_ok());

    let mut union_asset = base_asset("union_pair");
    union_asset.op = Some(CsgOp::Union);
    union_asset.children = vec![
        ParametricNode {
            primitive: Some(PrimitiveKind::Box),
            size: Some([0.5, 0.5, 0.5]),
            ..empty_node()
        },
        ParametricNode {
            primitive: Some(PrimitiveKind::Sphere),
            radius: Some(0.32),
            offset: Some([0.2, 0.0, 0.0]),
            segments: Some(16),
            ..empty_node()
        },
    ];
    assert!(build_parametric_3d(&union_asset).is_ok());

    let mut intersect_asset = base_asset("intersect_pair");
    intersect_asset.op = Some(CsgOp::Intersect);
    intersect_asset.children = vec![
        ParametricNode {
            primitive: Some(PrimitiveKind::Box),
            size: Some([0.5, 0.5, 0.5]),
            ..empty_node()
        },
        ParametricNode {
            primitive: Some(PrimitiveKind::Sphere),
            radius: Some(0.34),
            segments: Some(16),
            ..empty_node()
        },
    ];
    assert!(build_parametric_3d(&intersect_asset).is_ok());
}

#[test]
fn non_manifold_child_rolls_back_with_exact_op_node_id() {
    let mut asset = base_asset("housing");
    asset.primitive = Some(PrimitiveKind::Box);
    asset.size = Some([1.0, 1.0, 1.0]);
    asset.op = Some(CsgOp::Union);
    asset.children = vec![ParametricNode {
        primitive: Some(PrimitiveKind::Box),
        size: Some([0.4, 0.4, 0.4]),
        closed: Some(false),
        missing_faces: vec!["top".to_owned()],
        ..empty_node()
    }];

    let err = build_parametric_3d(&asset);
    assert!(
        matches!(
            err,
            Err(GeomError::NonManifold { ref op_node_id, ref report })
            if op_node_id == "housing/child[0]" && !report.is_watertight && report.non_manifold_edges > 0
        ),
        "expected NonManifold rollback at housing/child[0], got: {err:?}"
    );
}

#[test]
fn inverted_winding_detected_and_repaired_outward() {
    let mut mesh = box_mesh_raw(0.5);
    for tri in mesh.indices.as_chunks_mut::<3>().0 {
        tri.swap(1, 2);
    }
    for n in &mut mesh.normals {
        *n = [-n[0], -n[1], -n[2]];
    }

    let report = validate_watertight_manifold(&mesh);
    assert!(!report.is_watertight);
    assert!(report.inverted_normal_ratio > 0.99);

    fix_winding_outward(&mut mesh);
    let repaired = validate_watertight_manifold(&mesh);
    assert!(repaired.is_watertight, "repair failed: {repaired:?}");
    assert_eq!(repaired.inverted_normal_ratio, 0.0);
}

#[test]
fn exporters_refuse_non_manifold_mesh_without_creating_output_file() {
    let mut open = box_mesh_raw(0.5);
    // Drop top face (last 2 triangles are bottom; top is index 24..30).
    open.indices.drain(24..30);
    let report = validate_watertight_manifold(&open);
    assert!(!report.is_watertight);
    assert_eq!(report.non_manifold_edges, 4);

    let stl_path = temp_out_path("refused-open", "stl");
    let glb_path = temp_out_path("refused-open", "glb");
    let obj_path = temp_out_path("refused-open", "obj");
    remove_if_exists(&stl_path);
    remove_if_exists(&glb_path);
    remove_if_exists(&obj_path);

    let stl_err = export_stl_binary(&open, &stl_path);
    assert!(matches!(stl_err, Err(GeomError::NonManifold { .. })));
    assert!(!stl_path.exists(), "stl file must not be created on error");

    let glb_err = export_glb(&open, &glb_path);
    assert!(matches!(glb_err, Err(GeomError::NonManifold { .. })));
    assert!(!glb_path.exists(), "glb file must not be created on error");

    let obj_err = export_obj(&open, &obj_path);
    assert!(matches!(obj_err, Err(GeomError::NonManifold { .. })));
    assert!(!obj_path.exists(), "obj file must not be created on error");
}

#[test]
fn degenerate_and_self_intersecting_inputs_rejected() {
    let mut bad_mesh = box_mesh_raw(0.5);
    let base = u32::try_from(bad_mesh.positions.len()).unwrap_or(0);
    bad_mesh.positions.push([0.0, 0.0, 0.0]);
    bad_mesh.positions.push([0.0, 0.0, 0.0]);
    bad_mesh.positions.push([0.1, 0.0, 0.0]);
    bad_mesh.normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 3]);
    bad_mesh.uvs.extend_from_slice(&[[0.0, 0.0]; 3]);
    bad_mesh
        .indices
        .extend_from_slice(&[base, base + 1, base + 2]);
    let report = validate_watertight_manifold(&bad_mesh);
    assert!(!report.is_watertight);
    assert!(report.degenerate_faces >= 1);

    let mut bowtie = base_asset("bowtie");
    bowtie.primitive = Some(PrimitiveKind::Extrude2d);
    bowtie.profile_2d = Some(vec![[-1.0, -1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, 1.0]]);
    bowtie.extrude_depth = Some(0.5);
    let res = build_parametric_3d(&bowtie);
    assert!(matches!(res, Err(GeomError::InvalidPrimitive { .. })));
}

#[test]
fn box_chamfer_rotated_diff_outer_rim_and_concave_bevel() {
    let mut chamfered = base_asset("chamfer_box");
    chamfered.primitive = Some(PrimitiveKind::Box);
    chamfered.size = Some([1.0, 0.5, 0.8]);
    chamfered.chamfer = Some(0.05);
    let built_box = build_parametric_3d(&chamfered);
    assert!(built_box.is_ok(), "chamfer box failed: {built_box:?}");
    let Ok(built_box) = built_box else { return };
    assert_eq!(built_box.mesh.triangle_count(), 44);

    // OuterRim on box minus vertical cylinder excludes inner hole wall triangles.
    let spec = beveled_box_minus_cylinder();
    let built_hole = build_parametric_3d(&spec);
    assert!(built_hole.is_ok(), "beveled hole failed: {built_hole:?}");
    let Ok(built_hole) = built_hole else { return };
    let rim = select_semantic_faces(
        &built_hole.mesh,
        SemanticSelector::OuterRim,
        SelectorTolerance::default(),
    );
    assert!(!rim.is_empty());
    for tri in rim {
        let b = (tri as usize) * 3;
        let p0 = built_hole.mesh.positions[built_hole.mesh.indices[b] as usize];
        let p1 = built_hole.mesh.positions[built_hole.mesh.indices[b + 1] as usize];
        let p2 = built_hole.mesh.positions[built_hole.mesh.indices[b + 2] as usize];
        let r = ((p0[0] + p1[0] + p2[0]) / 3.0).hypot((p0[2] + p1[2] + p2[2]) / 3.0);
        assert!(
            r > 0.3,
            "inner hole wall (r={r}) must not be selected as outer_rim"
        );
    }

    // Rotated/offset boolean diff stays watertight.
    let mut drilled = base_asset("side_drilled");
    drilled.primitive = Some(PrimitiveKind::Box);
    drilled.size = Some([1.0, 0.6, 0.6]);
    drilled.op = Some(CsgOp::Diff);
    drilled.children = vec![ParametricNode {
        primitive: Some(PrimitiveKind::Cylinder),
        radius: Some(0.12),
        height: Some(1.0),
        segments: Some(20),
        offset: Some([0.2, 0.0, 0.0]),
        rotation_deg: Some([90.0, 0.0, 0.0]),
        ..empty_node()
    }];
    assert!(build_parametric_3d(&drilled).is_ok());

    // Concave L-shape extrusion accepts small bevel and rejects collapsing bevel.
    let l_profile = vec![
        [0.0, 0.0],
        [0.8, 0.0],
        [0.8, 0.3],
        [0.3, 0.3],
        [0.3, 0.8],
        [0.0, 0.8],
    ];
    let mut concave_ok = base_asset("l_bracket");
    concave_ok.primitive = Some(PrimitiveKind::Extrude2d);
    concave_ok.profile_2d = Some(l_profile.clone());
    concave_ok.extrude_depth = Some(0.2);
    concave_ok.chamfer = Some(0.02);
    assert!(build_parametric_3d(&concave_ok).is_ok());

    let mut concave_bad = base_asset("l_bracket_bad");
    concave_bad.primitive = Some(PrimitiveKind::Extrude2d);
    concave_bad.profile_2d = Some(l_profile);
    concave_bad.extrude_depth = Some(0.6);
    concave_bad.chamfer = Some(0.25);
    assert!(matches!(
        build_parametric_3d(&concave_bad),
        Err(GeomError::InvalidPrimitive { .. })
    ));

    // outward_winding: false fails transactional guard with inverted_normal_ratio > 0.99.
    let mut inv = base_asset("inverted_box");
    inv.primitive = Some(PrimitiveKind::Box);
    inv.size = Some([0.5, 0.5, 0.5]);
    inv.outward_winding = Some(false);
    let err = build_parametric_3d(&inv);
    assert!(matches!(
        err,
        Err(GeomError::NonManifold { ref op_node_id, ref report })
        if op_node_id == "inverted_box" && report.inverted_normal_ratio > 0.99
    ));

    assert_eq!(
        SemanticSelector::parse("top_face").ok(),
        Some(SemanticSelector::TopFace)
    );
    assert_eq!(
        SemanticSelector::parse("bottom_face").ok(),
        Some(SemanticSelector::BottomFace)
    );
    assert_eq!(
        SemanticSelector::parse("outer_rim").ok(),
        Some(SemanticSelector::OuterRim)
    );
    assert!(matches!(
        SemanticSelector::parse("unknown_face"),
        Err(GeomError::InvalidSelector { .. })
    ));
}
