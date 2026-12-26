use std::collections::BTreeMap;
use std::path::Path;

use rostra_gate::{GateInput, check_scene, fix_mesh_normals, fix_scene};
use rostra_geom::{
    ResolvedAssetBank, TriMesh, build_parametric_3d, build_stylized_humanoid, load_puppet_2d,
    validate_watertight_manifold,
};
use rostra_ir::{
    AssetSpec, BoneKeyframe, BoneTrack, Parametric3dAsset, PrimitiveKind, RostraConfig, SceneIr,
    VariantKeyframe, evaluate_timeline, parse_scene_json,
};

fn build_bank(scene: &SceneIr) -> ResolvedAssetBank {
    let mut bank = ResolvedAssetBank::default();
    for asset in &scene.assets {
        match asset {
            AssetSpec::Parametric3d(spec) => {
                if let Ok(built) = build_parametric_3d(spec) {
                    bank.parametric.insert(spec.id.clone(), built);
                }
            }
            AssetSpec::StylizedHumanoid(spec) => {
                if let Ok(rig) = build_stylized_humanoid(spec) {
                    bank.characters.insert(spec.id.clone(), rig);
                }
            }
            AssetSpec::Puppet2d(spec) => {
                if let Ok(puppet) = load_puppet_2d(spec, Path::new(".")) {
                    bank.puppets.insert(spec.id.clone(), puppet);
                }
            }
            _ => {}
        }
    }
    bank
}

fn check_with_bank(scene: &SceneIr) -> rostra_gate::GateReport {
    let bank = build_bank(scene);
    let tl = evaluate_timeline(scene, &bank).unwrap_or_else(|e| panic!("eval: {e}"));
    let cfg = RostraConfig {
        default_profile: scene.project.profile,
        ..RostraConfig::default()
    };
    let mut input = GateInput::new(scene, &cfg, &tl);
    input.assets = Some(&bank);
    check_scene(&input)
}

#[test]
fn puppet_2d_variant_binding_validates_per_slot_and_rejects_slot_keys() {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "puppet-slots", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{
            "id": "p1",
            "type": "puppet_2d",
            "widthPx": 200,
            "heightPx": 300,
            "inlineSvg": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 200 300'><g data-part='hat'/><g data-layer='mouth_neutral'/><g data-layer='mouth_happy'/><g data-layer='open'/><g data-layer='fist'/></svg>",
            "variants": {
                "mouth": ["mouth_neutral", "mouth_happy"],
                "hand": ["open", "fist"]
            }
        }],
        "shots": [{
            "id": "s1",
            "durationFrames": 12,
            "camera": { "mode": "orthographic", "position": [0, 0, 5], "target": [0, 0, 0] },
            "stage": [{
                "entityId": "actor",
                "assetId": "p1",
                "variants": { "mouth": "mouth_happy", "accessory": "hat" }
            }]
        }]
    }"##;
    let base = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse base: {e}"));
    assert!(
        !check_with_bank(&base)
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/geom/valid-rig-binding"),
        "valid per-slot value and unconstrained SVG part should pass"
    );

    // Cross-slot value: "mouth": "fist" must fail.
    let mut cross_slot = base.clone();
    cross_slot.shots[0].stage[0]
        .variants
        .insert("mouth".to_owned(), "fist".to_owned());
    assert!(
        check_with_bank(&cross_slot)
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/geom/valid-rig-binding"),
        "cross-slot value 'mouth: fist' must trigger valid-rig-binding"
    );

    // Slot key used as value: "mouth": "mouth" must fail.
    let mut slot_as_val = base.clone();
    slot_as_val.shots[0].stage[0]
        .variants
        .insert("mouth".to_owned(), "mouth".to_owned());
    assert!(
        check_with_bank(&slot_as_val)
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/geom/valid-rig-binding"),
        "slot key as value 'mouth: mouth' must trigger valid-rig-binding"
    );

    // Cross-slot value inside variant_keyframes must also fail.
    let mut kf_bad = base;
    kf_bad.shots[0].stage[0]
        .variant_keyframes
        .push(VariantKeyframe {
            frame: 5,
            slot: "mouth".to_owned(),
            value: "fist".to_owned(),
        });
    assert!(
        check_with_bank(&kf_bad)
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/geom/valid-rig-binding"),
        "cross-slot variant_keyframe 'mouth: fist' must trigger valid-rig-binding"
    );
}

#[test]
fn fix_grounded_contact_repairs_frame_10_y_keyframe_and_preserves_rotation() {
    let raw = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "kf-ground", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{ "id": "crate", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }],
        "constraints": [{ "type": "on_ground", "entityId": "crate", "mode": "per_frame" }],
        "shots": [{
            "id": "s1",
            "durationFrames": 15,
            "camera": { "mode": "static", "position": [0, 0.8, 3.0], "target": [0, 0.2, 0], "fovDeg": 45 },
            "stage": [{
                "entityId": "crate",
                "assetId": "crate",
                "position": [0, 0.2, 0],
                "keyframes": [
                    { "frame": 0, "position": [0, 0.2, 0] },
                    { "frame": 10, "position": [0, 0.55, 0] }
                ]
            }]
        }]
    }"#;
    let scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse kf ground: {e}"));
    let before = check_with_bank(&scene);
    assert!(
        before
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/grounded-contact"),
        "frame 10 floating keyframe must fail grounded-contact"
    );

    let bank = build_bank(&scene);
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("eval: {e}"));
    let cfg = RostraConfig::default();
    let mut input = GateInput::new(&scene, &cfg, &tl);
    input.assets = Some(&bank);

    let first = fix_scene(&scene, &input);
    assert!(
        !first
            .after_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/grounded-contact"),
        "expected grounded-contact resolved across all frames: {:#?}",
        first.after_report.diagnostics
    );
    let kfs = &first.fixed_scene.shots[0].stage[0].keyframes;
    assert!((kfs[0].position.unwrap_or_default()[1] - 0.2).abs() < 1e-3);
    assert!((kfs[1].position.unwrap_or_default()[1] - 0.2).abs() < 1e-3);

    let bank2 = build_bank(&first.fixed_scene);
    let tl2 =
        evaluate_timeline(&first.fixed_scene, &bank2).unwrap_or_else(|e| panic!("eval2: {e}"));
    let mut input2 = GateInput::new(&first.fixed_scene, &cfg, &tl2);
    input2.assets = Some(&bank2);
    let second = fix_scene(&first.fixed_scene, &input2);
    assert!(second.applied_fixes.is_empty());

    // Keyframed rotation (45 deg around Z at frame 10 raises required center Y to ~0.2828m).
    let mut rot_scene = scene;
    rot_scene.shots[0].stage[0].keyframes[1].position = Some([0.0, 0.2, 0.0]);
    rot_scene.shots[0].stage[0].keyframes[1].rotation_deg = Some([0.0, 0.0, 45.0]);
    let rot_before = check_with_bank(&rot_scene);
    assert!(
        rot_before
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/grounded-contact"),
        "rotated keyframe sinking below ground must trigger grounded-contact"
    );
    let rbank = build_bank(&rot_scene);
    let rtl = evaluate_timeline(&rot_scene, &rbank).unwrap_or_else(|e| panic!("eval rot: {e}"));
    let mut rinput = GateInput::new(&rot_scene, &cfg, &rtl);
    rinput.assets = Some(&rbank);
    let rfixed = fix_scene(&rot_scene, &rinput);
    let y10 = rfixed.fixed_scene.shots[0].stage[0].keyframes[1]
        .position
        .unwrap_or_default()[1];
    let expected = 0.2_f32 * std::f32::consts::SQRT_2;
    assert!(
        (y10 - expected).abs() < 0.005,
        "expected rotated frame 10 center Y ~{expected:.4}, got {y10:.4}"
    );
}

#[test]
fn typography_safe_area_catches_wide_centered_caption_overflow_and_behind_camera() {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "wide-caption", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{
            "id": "wide",
            "type": "typography",
            "text": "WIDE CAPTION OVERFLOWING RIGHT MARGIN",
            "fontSizePx": 64,
            "color": "#ffffff",
            "backingColor": "#000000"
        }],
        "shots": [{
            "id": "s1",
            "durationFrames": 10,
            "camera": { "mode": "orthographic", "position": [0, 0, 5], "target": [0, 0, 0] },
            "stage": [{ "entityId": "cap", "assetId": "wide", "position": [0, 0, 0] }]
        }]
    }"##;
    let scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse wide caption: {e}"));
    let report = check_with_bank(&scene);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/frame/subject-in-safe-area"),
        "wide centered caption overflowing short-vertical safe area must fail: {report:#?}"
    );

    // Caption placed behind the perspective camera must report behind_camera.
    let mut behind = scene;
    behind.shots[0].camera.mode = rostra_ir::CameraMode::Static;
    behind.shots[0].camera.fov_deg = 45.0;
    behind.shots[0].stage[0].position = [0.0, 0.0, 10.0];
    let behind_report = check_with_bank(&behind);
    assert!(behind_report.diagnostics.iter().any(|d| {
        d.rule_id == "rostra/frame/subject-in-safe-area" && d.evidence["reason"] == "behind_camera"
    }));
}

#[test]
fn nan_joint_angles_are_detected_and_repaired_and_fix_mesh_normals_guards_empty_open() {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "nan-joints", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{ "id": "hero", "type": "stylized_humanoid", "heightMeters": 1.65 }],
        "cast": [{ "actorId": "lead", "assetId": "hero", "heightMeters": 1.65, "maskColorHex": "#16a34a" }],
        "shots": [{
            "id": "s1",
            "durationFrames": 10,
            "camera": { "mode": "static", "position": [0, 1.2, 4.0], "target": [0, 0.9, 0], "fovDeg": 45 },
            "stage": [{ "entityId": "lead", "actorId": "lead", "position": [0, 0, 0] }]
        }]
    }"##;
    let mut scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse nan: {e}"));
    let mut bkf = BTreeMap::new();
    bkf.insert(
        "lower_arm_r".to_owned(),
        BoneTrack::Single(BoneKeyframe {
            frame: 0,
            rotation_deg: Some([f32::NAN, 10.0, f32::INFINITY]),
            rotation_quat: None,
            easing: None,
        }),
    );
    bkf.insert(
        "head".to_owned(),
        BoneTrack::Single(BoneKeyframe {
            frame: 0,
            rotation_deg: None,
            rotation_quat: Some([f32::NAN, 0.0, 0.0, 1.0]),
            easing: None,
        }),
    );
    scene.shots[0].stage[0].bone_keyframes = bkf;

    let before = check_with_bank(&scene);
    let hits = before
        .diagnostics
        .iter()
        .filter(|d| d.rule_id == "rostra/spatial/pose-joint-limits")
        .count();
    assert_eq!(
        hits, 2,
        "both NaN degree and NaN quat keyframes must fail: {before:#?}"
    );

    let bank = build_bank(&scene);
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("eval nan: {e}"));
    let cfg = RostraConfig::default();
    let mut input = GateInput::new(&scene, &cfg, &tl);
    input.assets = Some(&bank);
    let fixed = fix_scene(&scene, &input);
    assert!(
        !fixed
            .after_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/pose-joint-limits"),
        "expected NaN joint angles repaired: {:#?}",
        fixed.after_report.diagnostics
    );
    let arm_deg = fixed.fixed_scene.shots[0].stage[0].bone_keyframes["lower_arm_r"].as_slice()[0]
        .rotation_deg
        .unwrap_or_default();
    assert_eq!(arm_deg, [0.0, 10.0, 0.0]);

    // Empty mesh: no-op returning false.
    let mut empty = TriMesh::default();
    assert!(!fix_mesh_normals(&mut empty));
    assert!(empty.positions.is_empty());

    // Open single-triangle mesh with unnormalized normal: normalizes without re-winding indices.
    let mut open = TriMesh::rigid(
        vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        vec![[0.0, 5.0, 0.0], [0.0, 5.0, 0.0], [0.0, 5.0, 0.0]],
        vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        vec![0, 1, 2],
    );
    let orig_indices = open.indices.clone();
    assert!(fix_mesh_normals(&mut open));
    assert_eq!(
        open.indices, orig_indices,
        "open mesh indices must not be re-wound"
    );
    assert!((open.normals[0][1] - 1.0).abs() < 1e-4);

    // Closed inside-out box: re-wound outward to watertight valid normals.
    let mut closed = build_parametric_3d(&Parametric3dAsset {
        id: "b".to_owned(),
        primitive: Some(PrimitiveKind::Box),
        size: Some([0.5, 0.5, 0.5]),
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
        closed: Some(true),
        missing_faces: Vec::new(),
        outward_winding: Some(true),
        content_hash: None,
    })
    .unwrap_or_else(|e| panic!("build box: {e}"))
    .mesh;
    for chunk in closed.indices.as_chunks_mut::<3>().0 {
        chunk.swap(1, 2);
    }
    for n in &mut closed.normals {
        *n = [-n[0], -n[1], -n[2]];
    }
    assert!(fix_mesh_normals(&mut closed));
    let report = validate_watertight_manifold(&closed);
    assert!(report.is_watertight);
    assert_eq!(report.inverted_normal_ratio, 0.0);
}

#[test]
fn floating_walk_cycle_per_frame_fails_grounded_contact_and_fixes_to_ground() {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "walk-float", "profile": "short-vertical", "seed": 11, "fps": 30, "resolution": [1080, 1920] },
        "assets": [
            { "id": "floor_slab", "type": "parametric_3d", "primitive": "box", "size": [10.0, 0.2, 10.0] },
            { "id": "hero", "type": "stylized_humanoid", "heightMeters": 1.65 }
        ],
        "cast": [
            { "actorId": "walker", "assetId": "hero", "heightMeters": 1.65, "maskColorHex": "#22c55e" }
        ],
        "constraints": [
            { "type": "on_ground", "entityId": "walker", "mode": "per_frame" }
        ],
        "shots": [{
            "id": "s1",
            "durationFrames": 6,
            "camera": { "mode": "static", "position": [0, 1.3, 5.0], "target": [0, 0.85, 0], "fovDeg": 42 },
            "stage": [
                { "entityId": "floor", "assetId": "floor_slab", "role": "floor", "position": [0.0, -0.1, 0.0] },
                {
                    "entityId": "walker",
                    "actorId": "walker",
                    "position": [0.0, 0.5, 0.0],
                    "actions": [{ "primitive": "walk_cycle", "startFrame": 0, "endFrame": 6 }]
                }
            ]
        }]
    }"##;
    let scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse walk float: {e}"));
    let before = check_with_bank(&scene);
    assert!(
        before
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/grounded-contact"),
        "floating walk_cycle character at y=0.5 must fail grounded-contact: {before:#?}"
    );

    let bank = build_bank(&scene);
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("eval walk float: {e}"));
    let cfg = RostraConfig::default();
    let mut input = GateInput::new(&scene, &cfg, &tl);
    input.assets = Some(&bank);

    let fixed = fix_scene(&scene, &input);
    assert!(
        !fixed.applied_fixes.is_empty(),
        "expected fix_scene to shift floating walker to ground"
    );
    let fixed_y = fixed.fixed_scene.shots[0].stage[1].position[1];
    assert!(
        fixed_y.abs() < 0.01,
        "expected repaired walker rest Y near 0.0, got {fixed_y}"
    );
    assert!(
        !fixed
            .after_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/grounded-contact"),
        "repaired walk_cycle must have 0 grounded-contact diagnostics: {:#?}",
        fixed.after_report.diagnostics
    );
    assert!(
        !fixed
            .after_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/no-interpenetration"),
        "repaired walk_cycle must have 0 no-interpenetration diagnostics: {:#?}",
        fixed.after_report.diagnostics
    );

    let bank2 = build_bank(&fixed.fixed_scene);
    let tl2 =
        evaluate_timeline(&fixed.fixed_scene, &bank2).unwrap_or_else(|e| panic!("eval2: {e}"));
    let mut input2 = GateInput::new(&fixed.fixed_scene, &cfg, &tl2);
    input2.assets = Some(&bank2);
    let second = fix_scene(&fixed.fixed_scene, &input2);
    assert!(
        second.applied_fixes.is_empty(),
        "second fix_scene pass must be idempotent: {:#?}",
        second.applied_fixes
    );
}
