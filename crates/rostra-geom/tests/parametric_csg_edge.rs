use rostra_geom::{
    GeomError, SelectorTolerance, SemanticSelector, build_parametric_3d, select_semantic_faces,
};
use rostra_ir::{CsgOp, Parametric3dAsset, ParametricNode, PrimitiveKind};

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

#[test]
fn outer_rim_normal_angle_tolerance_narrows_selection() {
    let mut chamfered = base_asset("chamfer_box");
    chamfered.primitive = Some(PrimitiveKind::Box);
    chamfered.size = Some([1.0, 0.5, 0.8]);
    chamfered.chamfer = Some(0.05);
    let built = build_parametric_3d(&chamfered);
    assert!(built.is_ok(), "chamfer box failed: {built:?}");
    let Ok(built) = built else { return };

    let tight = SelectorTolerance {
        normal_angle_deg: 20.0,
        band_fraction: 0.25,
    };
    let wide = SelectorTolerance {
        normal_angle_deg: 55.0,
        band_fraction: 0.25,
    };
    let tight_rim = select_semantic_faces(&built.mesh, SemanticSelector::OuterRim, tight);
    let wide_rim = select_semantic_faces(&built.mesh, SemanticSelector::OuterRim, wide);
    let max_abs_ny = |tris: &[u32]| -> f32 {
        tris.iter()
            .map(|&t| {
                let b = (t as usize) * 3;
                let p0 =
                    glam::Vec3::from_array(built.mesh.positions[built.mesh.indices[b] as usize]);
                let p1 = glam::Vec3::from_array(
                    built.mesh.positions[built.mesh.indices[b + 1] as usize],
                );
                let p2 = glam::Vec3::from_array(
                    built.mesh.positions[built.mesh.indices[b + 2] as usize],
                );
                (p1 - p0).cross(p2 - p0).normalize_or_zero().y.abs()
            })
            .fold(0.0_f32, f32::max)
    };

    assert!(!tight_rim.is_empty());
    assert!(
        max_abs_ny(&tight_rim) <= 20.0_f32.to_radians().sin() + 1e-4,
        "tight tolerance (20 deg) must exclude 45-degree chamfer faces, max |n.y|={}",
        max_abs_ny(&tight_rim)
    );
    assert!(
        wide_rim.len() > tight_rim.len(),
        "wide tolerance (55 deg) must include chamfer faces: wide={} tight={}",
        wide_rim.len(),
        tight_rim.len()
    );
    assert!(
        max_abs_ny(&wide_rim) > 0.5,
        "wide tolerance (55 deg) should capture tilted bevel faces, max |n.y|={}",
        max_abs_ny(&wide_rim)
    );
}

#[test]
fn closed_false_with_unknown_missing_faces_fails_closed() {
    let mut asset = base_asset("open_unknown");
    asset.primitive = Some(PrimitiveKind::Box);
    asset.size = Some([1.0, 1.0, 1.0]);
    asset.closed = Some(false);
    asset.missing_faces = vec!["side_panel".to_owned()];
    let err = build_parametric_3d(&asset);
    assert!(
        matches!(
            err,
            Err(GeomError::InvalidPrimitive { ref op_node_id, ref reason })
            if op_node_id == "open_unknown" && reason.contains("side_panel")
        ),
        "expected InvalidPrimitive for unknown missing_faces entry, got: {err:?}"
    );

    let mut parent = base_asset("parent_shell");
    parent.primitive = Some(PrimitiveKind::Box);
    parent.size = Some([1.0, 1.0, 1.0]);
    parent.op = Some(CsgOp::Union);
    parent.children = vec![ParametricNode {
        primitive: Some(PrimitiveKind::Box),
        size: Some([0.4, 0.4, 0.4]),
        closed: Some(false),
        missing_faces: vec!["side_panel".to_owned()],
        ..ParametricNode::default()
    }];
    let child_err = build_parametric_3d(&parent);
    assert!(
        matches!(
            child_err,
            Err(GeomError::InvalidPrimitive { ref op_node_id, ref reason })
            if op_node_id == "parent_shell/child[0]" && reason.contains("side_panel")
        ),
        "expected InvalidPrimitive at parent_shell/child[0], got: {child_err:?}"
    );
}
