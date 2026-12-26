use glam::Mat4;
use rostra_geom::{
    ResolvedAssetBank, build_parametric_3d, build_stylized_humanoid, sample_action_clips,
};
use rostra_ir::{AssetSpec, BoundsProvider, evaluate_timeline, parse_scene_json, solve_kinematics};

fn build_bank(scene: &rostra_ir::SceneIr) -> ResolvedAssetBank {
    let mut bank = ResolvedAssetBank::default();
    for asset in &scene.assets {
        match asset {
            AssetSpec::Parametric3d(spec) => {
                if let Ok(b) = build_parametric_3d(spec) {
                    bank.parametric.insert(spec.id.clone(), b);
                }
            }
            AssetSpec::StylizedHumanoid(spec) => {
                if let Ok(c) = build_stylized_humanoid(spec) {
                    bank.characters.insert(spec.id.clone(), c);
                }
            }
            _ => {}
        }
    }
    bank
}

#[test]
fn hold_prop_attaches_to_posed_hand_r_and_walk_cycle_stays_grounded_on_floor() {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "bp-int", "profile": "short-vertical", "seed": 7, "fps": 30, "resolution": [1080, 1920] },
        "assets": [
            { "id": "hero", "type": "stylized_humanoid", "heightMeters": 1.65 },
            { "id": "mug", "type": "parametric_3d", "primitive": "cylinder", "radius": 0.045, "height": 0.1 },
            { "id": "floor", "type": "parametric_3d", "primitive": "box", "size": [6.0, 0.2, 6.0] }
        ],
        "cast": [
            { "actorId": "walker", "assetId": "hero", "heightMeters": 1.65, "maskColorHex": "#e11d48" }
        ],
        "constraints": [
            { "type": "on_ground", "entityId": "walker", "mode": "per_frame" },
            { "type": "attach_to", "entityId": "mug", "parentId": "walker", "bone": "hand_r", "offset": [0, 0, 0] }
        ],
        "shots": [{
            "id": "s1",
            "durationFrames": 16,
            "camera": { "mode": "static", "position": [0, 1.4, 5.0], "target": [0, 0.9, 0], "fovDeg": 45 },
            "stage": [
                { "entityId": "floor", "assetId": "floor", "role": "floor", "position": [0, -0.1, 0] },
                {
                    "entityId": "walker", "actorId": "walker", "position": [0, 0.4, 0],
                    "actions": [
                        { "primitive": "walk_cycle", "startFrame": 0, "endFrame": 16 },
                        { "primitive": "hold_prop", "startFrame": 0, "endFrame": 16 }
                    ]
                },
                { "entityId": "mug", "assetId": "mug", "position": [0, 0, 0] }
            ]
        }]
    }"##;
    let scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse: {e}"));
    let bank = build_bank(&scene);
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("timeline: {e}"));
    let ch = bank
        .characters
        .get("hero")
        .unwrap_or_else(|| panic!("missing hero"));
    let hand_idx = ch
        .skeleton
        .bone_index("hand_r")
        .unwrap_or_else(|| panic!("missing hand_r"));
    let rest_hand = ch.skeleton.world_bind_positions()[hand_idx];

    for frame in &tl.frames {
        let walker = &frame.entities["walker"];
        let mug = &frame.entities["mug"];
        let clips = frame
            .active_actions
            .get("walker")
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let posed = sample_action_clips(clips, frame.local_frame, frame.fps, frame.noise_seed);
        let bone_mats = ch.skeleton.world_transforms(&posed);
        let expected_hand = (walker.matrix() * bone_mats[hand_idx]).w_axis.truncate();
        let rest_world = (walker.matrix() * Mat4::from_translation(rest_hand.into()))
            .w_axis
            .truncate();

        assert!(
            (mug.position - expected_hand).length() < 1e-4,
            "frame {}: mug {:?} did not attach to posed hand_r {:?}",
            frame.frame,
            mug.position,
            expected_hand
        );
        assert!(
            (expected_hand - rest_world).length() > 0.05,
            "frame {}: hold_prop should move hand_r away from rest pose",
            frame.frame
        );

        let low_y = bank
            .lowest_world_y("hero", walker, &posed)
            .unwrap_or(f32::NEG_INFINITY);
        assert!(
            low_y >= -0.005,
            "frame {}: walker lowest_world_y ({low_y:.5}) sank below floor top 0.0",
            frame.frame
        );
    }

    let solved0 = solve_kinematics(&scene, &bank, 0);
    assert!(solved0.entities["walker"].position.y.is_finite());
}

#[test]
fn stylized_humanoid_rest_bone_capsules_stay_above_sole_plane() {
    let spec = rostra_ir::StylizedHumanoidAsset {
        id: "hero".to_owned(),
        height_meters: 1.65,
        head_ratio: Some(0.26),
        body_type: Some("standard".to_owned()),
        hair_preset: Some("short".to_owned()),
        outfit_preset: Some("casual".to_owned()),
        palette: None,
        accessories: Vec::new(),
        face_style: Some("minimal".to_owned()),
        content_hash: None,
    };
    let ch = build_stylized_humanoid(&spec).unwrap_or_else(|e| panic!("humanoid: {e}"));
    for bc in &ch.bone_colliders {
        let bottom = bc.capsule.segment.a.y.min(bc.capsule.segment.b.y) - bc.capsule.radius;
        assert!(
            bottom >= -1e-5,
            "bone '{}' capsule bottom {bottom:.5} protrudes below sole y=0.0 (radius={:.5}, a.y={:.5}, b.y={:.5})",
            bc.bone_name,
            bc.capsule.radius,
            bc.capsule.segment.a.y,
            bc.capsule.segment.b.y
        );
    }
}
