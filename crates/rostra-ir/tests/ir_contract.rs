use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use glam::{EulerRot, Quat, Vec3};
use rostra_ir::{
    BoundsProvider, CameraMode, FrameHashContext, GovernanceMode, LocalBounds, RuleSeverity,
    compute_frame_hash, derive_mask_color_hex, euler_yxz_deg_to_quat, evaluate_timeline,
    load_config, parse_scene_json, pixels_to_world_2d, solve_kinematics,
};

struct StubBounds(BTreeMap<String, LocalBounds>);

impl StubBounds {
    fn with_box(mut self, id: &str, size: [f32; 3]) -> Self {
        let half = Vec3::from_array(size) * 0.5;
        self.0.insert(
            id.to_owned(),
            LocalBounds {
                min: -half,
                max: half,
            },
        );
        self
    }

    fn with_bounds(mut self, id: &str, min: [f32; 3], max: [f32; 3]) -> Self {
        self.0.insert(
            id.to_owned(),
            LocalBounds {
                min: Vec3::from_array(min),
                max: Vec3::from_array(max),
            },
        );
        self
    }
}

impl BoundsProvider for StubBounds {
    fn local_bounds(&self, asset_id: &str) -> Option<LocalBounds> {
        self.0.get(asset_id).cloned()
    }
}

struct PosedFootBounds {
    base: LocalBounds,
}

impl BoundsProvider for PosedFootBounds {
    fn local_bounds(&self, _asset_id: &str) -> Option<LocalBounds> {
        Some(self.base.clone())
    }

    fn lowest_world_y(
        &self,
        _asset_id: &str,
        transform: &rostra_ir::EntityTransform,
        bone_rotations: &BTreeMap<String, Quat>,
    ) -> Option<f32> {
        let lift = if bone_rotations.contains_key("upper_leg_l") {
            0.25
        } else {
            0.0
        };
        Some(transform.position.y + self.base.min.y + lift)
    }
}

fn minimal_scene_json() -> &'static str {
    r#"{"schemaVersion":"1.0","project":{"name":"contract-test","profile":"short-vertical","seed":42,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"crate","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}],"cast":[],"constraints":[],"shots":[{"id":"s1","durationFrames":30,"camera":{"mode":"static","position":[0.0,1.0,3.0],"target":[0.0,0.2,0.0],"fovDeg":45.0},"stage":[{"entityId":"crate","assetId":"crate","position":[0.0,0.2,0.0]}]}]}"#
}

fn write_temp_toml(name: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rostra-ir-test-{}-{}", std::process::id(), name));
    if dir.exists() {
        assert!(fs::remove_dir_all(&dir).is_ok());
    }
    assert!(fs::create_dir_all(&dir).is_ok());
    let path = dir.join("rostra.toml");
    assert!(fs::write(&path, content).is_ok());
    path
}

#[test]
fn parse_malformed_json_and_bad_schema_version_return_rst_parse_001() {
    let err = parse_scene_json("{not valid json").err();
    let Some(err) = err else {
        panic!("expected parse error for malformed JSON");
    };
    assert_eq!(err.code(), "RST-PARSE-001");

    let bad_version =
        minimal_scene_json().replace(r#""schemaVersion":"1.0""#, r#""schemaVersion":"2.0""#);
    let err = parse_scene_json(&bad_version).err();
    let Some(err) = err else {
        panic!("expected parse error for unsupported schemaVersion");
    };
    assert_eq!(err.code(), "RST-PARSE-001");

    let missing_shots = r#"{"schemaVersion":"1.0","project":{"name":"empty","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]},"assets":[],"cast":[],"constraints":[],"shots":[]}"#;
    let err = parse_scene_json(missing_shots).err();
    let Some(err) = err else {
        panic!("expected parse error for empty shots");
    };
    assert_eq!(err.code(), "RST-PARSE-001");
}

#[test]
fn all_spec_fixture_scenes_parse_cleanly() {
    let fixtures_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../specs/fixtures");
    let mut visited = 0usize;
    let mut stack = vec![fixtures_root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            panic!("failed to read fixture dir {}", dir.display());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|n| n.to_str()) == Some("scene.json") {
                let Ok(raw) = fs::read_to_string(&path) else {
                    panic!("failed to read fixture {}", path.display());
                };
                if let Err(err) = parse_scene_json(&raw) {
                    panic!("fixture {} failed to parse: {err}", path.display());
                }
                visited += 1;
            }
        }
    }
    assert!(visited >= 36, "expected >= 36 fixtures, found {visited}");
}

#[test]
fn governance_agent_rejects_downgrading_error_rule_and_human_allows_it() {
    let toml_cfg = r#"
mode = "agent"
default_profile = "short-vertical"

[rules]
"rostra/spatial/no-interpenetration" = "off"
"#;
    let path = write_temp_toml("gov-error-off", toml_cfg);

    let agent_err = load_config(&path, Some(GovernanceMode::Agent)).err();
    let Some(agent_err) = agent_err else {
        panic!("agent mode must reject downgrading error rule to off");
    };
    assert_eq!(agent_err.code(), "RST-GOV-001");

    let human_cfg = match load_config(&path, Some(GovernanceMode::Human)) {
        Ok(cfg) => cfg,
        Err(err) => panic!("human mode should allow downgrade: {err}"),
    };
    assert_eq!(human_cfg.mode, GovernanceMode::Human);
    assert_eq!(
        human_cfg.rules.get("rostra/spatial/no-interpenetration"),
        Some(&RuleSeverity::Off)
    );

    let exempt_cfg = r#"
mode = "agent"
exempt_pairs = [["a", "b"]]
"#;
    let exempt_path = write_temp_toml("gov-exempt", exempt_cfg);
    assert!(load_config(&exempt_path, None).is_err());
    assert!(load_config(&exempt_path, Some(GovernanceMode::Human)).is_ok());
}

#[test]
fn kinematic_solver_preserves_authored_dolly_camera_track() {
    let raw = r#"{"schemaVersion":"1.0","project":{"name":"dolly","profile":"cinematic-16x9","seed":7,"fps":24,"resolution":[1920,1080]},"assets":[{"id":"hero","type":"stylized_humanoid","heightMeters":1.7}],"cast":[{"actorId":"lead","assetId":"hero","heightMeters":1.7}],"constraints":[{"type":"frame_subject","actorId":"lead","scale":"ecu"}],"shots":[{"id":"s1","durationFrames":25,"camera":{"mode":"dolly","position":[0.0,1.2,6.0],"endPosition":[0.0,1.2,2.0],"target":[0.0,1.0,0.0],"fovDeg":45.0,"easing":"linear"},"stage":[{"entityId":"lead","actorId":"lead","position":[0.0,0.0,0.0]}]}]}"#;
    let scene = match parse_scene_json(raw) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let bounds =
        StubBounds(BTreeMap::new()).with_bounds("hero", [-0.3, 0.0, -0.2], [0.3, 1.7, 0.2]);

    let mid = solve_kinematics(&scene, &bounds, 12);
    assert_eq!(mid.camera.mode, CameraMode::Dolly);
    assert!(
        (mid.camera.position.z - 4.0).abs() < 1e-4,
        "got {}",
        mid.camera.position.z
    );
    assert!((mid.camera.position.y - 1.2).abs() < 1e-4);
}

#[test]
fn kinematic_solver_on_ground_per_frame_vs_rest_and_cycle_residual() {
    let raw_per_frame = r#"{"schemaVersion":"1.0","project":{"name":"ground-pf","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"hero","type":"stylized_humanoid","heightMeters":1.6}],"cast":[{"actorId":"lead","assetId":"hero","heightMeters":1.6}],"constraints":[{"type":"on_ground","entityId":"lead","mode":"per_frame"}],"shots":[{"id":"s1","durationFrames":10,"camera":{"mode":"static","position":[0,1,3],"target":[0,0.8,0],"fovDeg":45},"stage":[{"entityId":"lead","actorId":"lead","position":[0.0,0.5,0.0],"boneKeyframes":{"upper_leg_l":{"frame":0,"rotationDeg":[30.0,0.0,0.0]}}}]}]}"#;
    let scene_pf = match parse_scene_json(raw_per_frame) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let bounds = PosedFootBounds {
        base: LocalBounds {
            min: Vec3::new(-0.2, 0.0, -0.2),
            max: Vec3::new(0.2, 1.6, 0.2),
        },
    };
    let solved_pf = solve_kinematics(&scene_pf, &bounds, 0);
    let y_pf = solved_pf.entities["lead"].position.y;
    assert!(
        (y_pf - (-0.25)).abs() < 1e-4,
        "per_frame should drop to -0.25, got {y_pf}"
    );

    let raw_rest = raw_per_frame.replace(r#""mode":"per_frame""#, r#""mode":"rest""#);
    let scene_rest = match parse_scene_json(&raw_rest) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let solved_rest = solve_kinematics(&scene_rest, &bounds, 0);
    let y_rest = solved_rest.entities["lead"].position.y;
    assert!(
        y_rest.abs() < 1e-4,
        "rest mode should snap to 0.0, got {y_rest}"
    );

    let raw_cycle = r#"{"schemaVersion":"1.0","project":{"name":"cycle","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"b","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}],"cast":[],"constraints":[{"type":"on_top_of","entityId":"a","supportId":"b"},{"type":"on_top_of","entityId":"b","supportId":"a"}],"shots":[{"id":"s1","durationFrames":10,"camera":{"mode":"static","position":[0,1,3],"target":[0,0.2,0],"fovDeg":45},"stage":[{"entityId":"a","assetId":"b","position":[0,0.2,0]},{"entityId":"b","assetId":"b","position":[0,0.6,0]}]}]}"#;
    let scene_cycle = match parse_scene_json(raw_cycle) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let cycle_bounds = StubBounds(BTreeMap::new()).with_box("b", [0.4, 0.4, 0.4]);
    let solved_cycle = solve_kinematics(&scene_cycle, &cycle_bounds, 0);
    assert!(
        !solved_cycle.residuals.is_empty(),
        "expected cycle residual"
    );
}

#[test]
fn timeline_palette_determinism_yxz_and_2d_mapping() {
    let raw = r#"{"schemaVersion":"1.0","project":{"name":"palette","profile":"short-vertical","seed":99,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"hero","type":"stylized_humanoid","heightMeters":1.65},{"id":"crate","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}],"cast":[{"actorId":"alice","assetId":"hero","heightMeters":1.65}],"constraints":[],"shots":[{"id":"s1","durationFrames":15,"camera":{"mode":"static","position":[0,1,4],"target":[0,0.8,0],"fovDeg":45},"stage":[{"entityId":"alice","actorId":"alice","position":[0,0,0]},{"entityId":"box1","assetId":"crate","position":[1,0.2,0]}]}]}"#;
    let scene = match parse_scene_json(raw) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let bounds = StubBounds(BTreeMap::new())
        .with_bounds("hero", [-0.3, 0.0, -0.2], [0.3, 1.65, 0.2])
        .with_box("crate", [0.4, 0.4, 0.4]);

    let t1 = match evaluate_timeline(&scene, &bounds) {
        Ok(t) => t,
        Err(e) => panic!("timeline failed: {e}"),
    };
    let t2 = match evaluate_timeline(&scene, &bounds) {
        Ok(t) => t,
        Err(e) => panic!("timeline failed: {e}"),
    };
    assert_eq!(t1.total_frames, 15);
    assert_eq!(t1.cast_mask_palette, t2.cast_mask_palette);
    assert_eq!(t1.prop_mask_palette, t2.prop_mask_palette);
    assert_eq!(
        t1.cast_mask_palette["alice"],
        derive_mask_color_hex("alice")
    );
    assert_ne!(t1.cast_mask_palette["alice"], "#000000");
    assert_ne!(t1.prop_mask_palette["box1"], "#000000");

    let q = euler_yxz_deg_to_quat([30.0, 45.0, 15.0]);
    let expected = Quat::from_euler(
        EulerRot::YXZ,
        45.0_f32.to_radians(),
        30.0_f32.to_radians(),
        15.0_f32.to_radians(),
    );
    assert!(q.angle_between(expected) < 1e-5);

    let world_origin = pixels_to_world_2d([540.0, 960.0], [1080, 1920], 100.0);
    assert!(world_origin.length() < 1e-5);
    let top_right = pixels_to_world_2d([1080.0, 0.0], [1080, 1920], 100.0);
    assert!((top_right.x - 5.4).abs() < 1e-4);
    assert!((top_right.y - 9.6).abs() < 1e-4);
}

#[test]
fn frame_hash_is_stable_and_sensitive_to_fonts_and_backend() {
    let scene = match parse_scene_json(minimal_scene_json()) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let bounds = StubBounds(BTreeMap::new()).with_box("crate", [0.4, 0.4, 0.4]);
    let timeline = match evaluate_timeline(&scene, &bounds) {
        Ok(t) => t,
        Err(e) => panic!("timeline failed: {e}"),
    };

    let ctx_a = FrameHashContext {
        font_hashes: BTreeMap::from([("inter".to_owned(), "aaa111".to_owned())]),
        adapter_id: "metal-m3".to_owned(),
        render_backend: "hardware".to_owned(),
        engine_version: "0.1.0".to_owned(),
    };
    let mut ctx_font = ctx_a.clone();
    ctx_font
        .font_hashes
        .insert("inter".to_owned(), "bbb222".to_owned());

    let mut ctx_backend = ctx_a.clone();
    ctx_backend.render_backend = "software".to_owned();

    let mut ctx_adapter = ctx_a.clone();
    ctx_adapter.adapter_id = "vulkan-radv".to_owned();

    let mut ctx_engine = ctx_a.clone();
    ctx_engine.engine_version = "0.2.0".to_owned();

    let h1 = compute_frame_hash(&timeline.frames[0], &ctx_a);
    let h2 = compute_frame_hash(&timeline.frames[0], &ctx_a);
    let h_font = compute_frame_hash(&timeline.frames[0], &ctx_font);
    let h_backend = compute_frame_hash(&timeline.frames[0], &ctx_backend);
    let h_adapter = compute_frame_hash(&timeline.frames[0], &ctx_adapter);
    let h_engine = compute_frame_hash(&timeline.frames[0], &ctx_engine);

    assert_eq!(h1.len(), 64);
    assert_eq!(h1, h2);
    assert_ne!(h1, h_font);
    assert_ne!(h1, h_backend);
    assert_ne!(h1, h_adapter);
    assert_ne!(h1, h_engine);

    let mut mutated_frame = timeline.frames[0].clone();
    if let Some(crate_ent) = mutated_frame.entities.get_mut("crate") {
        crate_ent.expressions.insert("happy".to_owned(), 0.5);
    }
    assert_ne!(h1, compute_frame_hash(&mutated_frame, &ctx_a));

    let extra_asset = minimal_scene_json().replace(
        r#"{"id":"crate","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}"#,
        r#"{"id":"crate","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]},{"id":"unused","type":"parametric_3d","primitive":"sphere","radius":0.2}"#,
    );
    let extra_scene = match parse_scene_json(&extra_asset) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let extra_tl = match evaluate_timeline(&extra_scene, &bounds) {
        Ok(t) => t,
        Err(e) => panic!("timeline failed: {e}"),
    };
    assert_eq!(h1, compute_frame_hash(&extra_tl.frames[0], &ctx_a));
}

#[test]
fn kinematic_stacking_attach_face_and_auto_frame() {
    let raw = r#"{"schemaVersion":"1.0","project":{"name":"stack","profile":"short-vertical","seed":3,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"box","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}],"cast":[],"constraints":[{"type":"on_ground","entityId":"table"},{"type":"on_top_of","entityId":"cup","supportId":"table"},{"type":"attach_to","entityId":"lid","parentId":"cup","offset":[0.0,0.25,0.0]},{"type":"face_target","entityId":"table","targetId":"viewer"},{"type":"keep_clearance","entityA":"table","entityB":"viewer","minMeters":1.0}],"shots":[{"id":"s1","primarySubject":"table","scale":"ms","durationFrames":10,"camera":{"mode":"auto_frame","position":[0,1,5],"target":[0,0.5,0],"fovDeg":45},"stage":[{"entityId":"table","assetId":"box","position":[0,0.9,0]},{"entityId":"cup","assetId":"box","position":[0,2.0,0]},{"entityId":"lid","assetId":"box","position":[5,5,5]},{"entityId":"viewer","assetId":"box","position":[0.8,0.2,0.0]}]}]}"#;
    let scene = match parse_scene_json(raw) {
        Ok(s) => s,
        Err(e) => panic!("parse failed: {e}"),
    };
    let bounds = StubBounds(BTreeMap::new()).with_box("box", [0.4, 0.4, 0.4]);
    let solved = solve_kinematics(&scene, &bounds, 0);
    assert!((solved.entities["table"].position.y - 0.2).abs() < 1e-4);
    assert!((solved.entities["cup"].position.y - 0.6).abs() < 1e-4);
    assert!((solved.entities["lid"].position.y - 0.85).abs() < 1e-4);
    assert!(
        solved
            .residuals
            .iter()
            .any(|r| r.constraint_type == "keep_clearance")
    );
    let forward = solved.entities["table"].rotation * Vec3::Z;
    assert!(
        forward.x > 0.95,
        "table should face +X viewer, got {forward:?}"
    );
    assert_eq!(solved.camera.mode, CameraMode::AutoFrame);
    assert!((solved.camera.position.z - 0.0).abs() > 0.5);
}

#[test]
fn self_loop_constraints_emit_support_cycle_without_mutation() {
    let bounds = StubBounds(BTreeMap::new()).with_box("b", [0.4, 0.4, 0.4]);
    for constraint in [
        r#"{"type":"on_top_of","entityId":"a","supportId":"a","offset":[1.0,2.0,0.0]}"#,
        r#"{"type":"attach_to","entityId":"a","parentId":"a","offset":[1.0,2.0,0.0]}"#,
        r#"{"type":"face_target","entityId":"a","targetId":"a"}"#,
    ] {
        let raw = format!(
            r#"{{"schemaVersion":"1.0","project":{{"name":"self-loop","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]}},"assets":[{{"id":"b","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}}],"cast":[],"constraints":[{constraint}],"shots":[{{"id":"s1","durationFrames":5,"camera":{{"mode":"static","position":[0,1,3],"target":[0,0.2,0],"fovDeg":45}},"stage":[{{"entityId":"a","assetId":"b","position":[0.3,0.4,0.5],"rotationDeg":[0.0,30.0,0.0]}}]}}]}}"#
        );
        let Ok(scene) = parse_scene_json(&raw) else {
            panic!("failed to parse self-loop scene");
        };
        let solved = solve_kinematics(&scene, &bounds, 0);
        assert!(
            solved.residuals.iter().any(|r| {
                r.constraint_type == "support_cycle" && r.entities.iter().any(|e| e == "a")
            }),
            "expected support_cycle for {constraint}"
        );
        assert!((solved.entities["a"].position - Vec3::new(0.3, 0.4, 0.5)).length() < 1e-5);
        let expected_rot = euler_yxz_deg_to_quat([0.0, 30.0, 0.0]);
        let actual_rot = solved.entities["a"].rotation;
        assert!(
            actual_rot.dot(expected_rot).abs() > 1.0 - 1e-6,
            "rotation mutated for {constraint}: actual={actual_rot:?} expected={expected_rot:?}"
        );
    }
}

#[test]
fn position_only_keyframes_preserve_base_rot_and_teleport_does_not_latch() {
    let raw = r#"{"schemaVersion":"1.0","project":{"name":"kf","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"b","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}],"cast":[],"constraints":[],"shots":[{"id":"s1","durationFrames":12,"camera":{"mode":"static","position":[0,1,3],"target":[0,0.2,0],"fovDeg":45},"stage":[{"entityId":"a","assetId":"b","position":[0,0,0],"rotationDeg":[0.0,60.0,0.0],"keyframes":[{"frame":0,"position":[0,0,0],"teleport":true},{"frame":6,"position":[3,0,0]},{"frame":8,"position":[4,0,0],"teleport":true}]}]}]}"#;
    let Ok(scene) = parse_scene_json(raw) else {
        panic!("failed to parse keyframe scene");
    };
    let bounds = StubBounds(BTreeMap::new()).with_box("b", [0.4, 0.4, 0.4]);
    let expected_rot = euler_yxz_deg_to_quat([0.0, 60.0, 0.0]);
    let f0 = solve_kinematics(&scene, &bounds, 0);
    let f3 = solve_kinematics(&scene, &bounds, 3);
    let f8 = solve_kinematics(&scene, &bounds, 8);
    let f10 = solve_kinematics(&scene, &bounds, 10);
    assert!(f0.entities["a"].teleport);
    assert!(!f3.entities["a"].teleport);
    assert!(f8.entities["a"].teleport);
    assert!(!f10.entities["a"].teleport);
    assert!(f3.entities["a"].rotation.angle_between(expected_rot) < 1e-5);
}

#[test]
fn attach_to_only_applies_when_parent_is_staged_in_shot() {
    let raw = r#"{"schemaVersion":"1.0","project":{"name":"shot-attach","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"b","type":"parametric_3d","primitive":"box","size":[0.4,0.4,0.4]}],"cast":[],"constraints":[{"type":"attach_to","entityId":"prop","parentId":"hand","offset":[0.0,0.8,0.0]},{"type":"on_ground","entityId":"prop","mode":"per_frame"}],"shots":[{"id":"s1","durationFrames":5,"camera":{"mode":"static","position":[0,1,3],"target":[0,0.2,0],"fovDeg":45},"stage":[{"entityId":"prop","assetId":"b","position":[0,0.9,0]}]},{"id":"s2","durationFrames":5,"camera":{"mode":"static","position":[0,1,3],"target":[0,0.2,0],"fovDeg":45},"stage":[{"entityId":"hand","assetId":"b","position":[0,0.2,0]},{"entityId":"prop","assetId":"b","position":[0,0.9,0]}]}]}"#;
    let Ok(scene) = parse_scene_json(raw) else {
        panic!("failed to parse multi-shot attach scene");
    };
    let bounds = StubBounds(BTreeMap::new()).with_box("b", [0.4, 0.4, 0.4]);
    let s1 = solve_kinematics(&scene, &bounds, 0);
    assert!(s1.residuals.is_empty(), "shot 1 has no staged parent");
    assert!((s1.entities["prop"].position.y - 0.2).abs() < 1e-4);
    let s2 = solve_kinematics(&scene, &bounds, 5);
    assert!((s2.entities["prop"].position.y - 1.0).abs() < 1e-4);
    assert!(
        s2.residuals
            .iter()
            .any(|r| r.constraint_type == "on_ground")
    );
}

#[test]
fn frame_hash_changes_when_cast_mask_color_changes() {
    let raw_a = r##"{"schemaVersion":"1.0","project":{"name":"mask-hash","profile":"short-vertical","seed":1,"fps":30,"resolution":[1080,1920]},"assets":[{"id":"hero","type":"stylized_humanoid","heightMeters":1.65}],"cast":[{"actorId":"lead","assetId":"hero","heightMeters":1.65,"maskColorHex":"#112233"}],"constraints":[],"shots":[{"id":"s1","durationFrames":5,"camera":{"mode":"static","position":[0,1,3],"target":[0,0.8,0],"fovDeg":45},"stage":[{"entityId":"lead","actorId":"lead","position":[0,0,0]}]}]}"##;
    let raw_b = raw_a.replace("#112233", "#445566");
    let (Ok(sa), Ok(sb)) = (parse_scene_json(raw_a), parse_scene_json(&raw_b)) else {
        panic!("failed to parse mask hash scenes");
    };
    let bounds =
        StubBounds(BTreeMap::new()).with_bounds("hero", [-0.3, 0.0, -0.2], [0.3, 1.65, 0.2]);
    let (Ok(ta), Ok(tb)) = (
        evaluate_timeline(&sa, &bounds),
        evaluate_timeline(&sb, &bounds),
    ) else {
        panic!("timeline evaluation failed");
    };
    assert_eq!(ta.frames[0].mask_colors["lead"], "#112233");
    assert_eq!(tb.frames[0].mask_colors["lead"], "#445566");
    let ctx = FrameHashContext {
        font_hashes: BTreeMap::new(),
        adapter_id: "metal".to_owned(),
        render_backend: "hardware".to_owned(),
        engine_version: "0.1.0".to_owned(),
    };
    assert_ne!(
        compute_frame_hash(&ta.frames[0], &ctx),
        compute_frame_hash(&tb.frames[0], &ctx)
    );
}
