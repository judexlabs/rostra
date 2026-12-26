use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rostra_gate::{
    ContrastSample, DiagnosticSeverity, GateInput, RenderedFrameMetrics, check_scene, rule_catalog,
    wcag_contrast_ratio,
};
use rostra_geom::{
    ResolvedAssetBank, build_parametric_3d, build_stylized_humanoid, load_puppet_2d,
};
use rostra_ir::{
    AssetSpec, EvaluatedTimeline, GovernanceMode, RostraConfig, SceneIr, evaluate_timeline,
    parse_scene_json,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| panic!("expected crate two levels below workspace root"))
}

fn build_asset_bank(scene: &SceneIr, base_dir: &Path) -> ResolvedAssetBank {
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
                if let Ok(puppet) = load_puppet_2d(spec, base_dir) {
                    bank.puppets.insert(spec.id.clone(), puppet);
                }
            }
            AssetSpec::GltfVrm(_) | AssetSpec::Vector2d(_) | AssetSpec::Typography(_) => {}
        }
    }
    bank
}

fn load_fixture(rel_path: &str) -> (SceneIr, ResolvedAssetBank, EvaluatedTimeline, RostraConfig) {
    let path = repo_root().join(rel_path);
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read fixture '{}': {e}", path.display()));
    let scene = parse_scene_json(&raw)
        .unwrap_or_else(|e| panic!("failed to parse fixture '{}': {e}", path.display()));
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let bank = build_asset_bank(&scene, base_dir);
    let timeline = evaluate_timeline(&scene, &bank)
        .unwrap_or_else(|e| panic!("failed to evaluate timeline '{}': {e}", path.display()));
    let config = RostraConfig {
        default_profile: scene.project.profile,
        mode: GovernanceMode::Agent,
        ..RostraConfig::default()
    };
    (scene, bank, timeline, config)
}

fn declarative_contrast_metrics(
    scene: &SceneIr,
    timeline: &EvaluatedTimeline,
) -> Vec<RenderedFrameMetrics> {
    let mut samples = Vec::new();
    for asset in &scene.assets {
        if let AssetSpec::Typography(typo) = asset
            && let (Some(fg), Some(bg)) = (typo.color.as_deref(), typo.backing_color.as_deref())
            && let Some(ratio) = wcag_contrast_ratio(fg, bg)
        {
            samples.push(ContrastSample {
                label: typo.id.clone(),
                foreground_hex: Some(fg.to_owned()),
                background_hex: Some(bg.to_owned()),
                contrast_ratio: ratio,
                min_required: 4.5,
                entities: vec![typo.id.clone()],
            });
        }
    }
    let first = &timeline.frames[0];
    vec![RenderedFrameMetrics {
        frame: first.frame,
        shot_id: first.shot_id.clone(),
        mask_visibility: BTreeMap::new(),
        mask_occluders: BTreeMap::new(),
        contrast_samples: samples,
    }]
}

#[test]
fn all_18_rule_fixtures_conform_pass_and_fail() {
    let catalog = rule_catalog();
    assert_eq!(catalog.rule_count, 18);
    assert_eq!(catalog.rules.len(), 18);

    for entry in &catalog.rules {
        for pass_path in &entry.fixtures.pass {
            let (scene, bank, timeline, config) = load_fixture(pass_path);
            let metrics = (entry.id == "rostra/frame/readability-contrast")
                .then(|| declarative_contrast_metrics(&scene, &timeline));
            let mut input = GateInput::new(&scene, &config, &timeline);
            input.assets = Some(&bank);
            input.rendered_frames = metrics.as_deref();
            let report = check_scene(&input);
            let matching: Vec<_> = report
                .diagnostics
                .iter()
                .filter(|d| d.rule_id == entry.id)
                .collect();
            assert!(
                matching.is_empty(),
                "PASS fixture '{pass_path}' emitted diagnostics for '{}': {matching:#?}",
                entry.id
            );
        }

        for fail_path in &entry.fixtures.fail {
            let (scene, bank, timeline, config) = load_fixture(fail_path);
            let metrics = (entry.id == "rostra/frame/readability-contrast")
                .then(|| declarative_contrast_metrics(&scene, &timeline));
            let mut input = GateInput::new(&scene, &config, &timeline);
            input.assets = Some(&bank);
            input.rendered_frames = metrics.as_deref();
            let report = check_scene(&input);
            let matching: Vec<_> = report
                .diagnostics
                .iter()
                .filter(|d| d.rule_id == entry.id)
                .collect();
            assert!(
                !matching.is_empty(),
                "FAIL fixture '{fail_path}' emitted 0 diagnostics for '{}'; full report: {report:#?}",
                entry.id
            );
            for d in matching {
                assert!(!d.why.is_empty(), "empty why on {}", entry.id);
                assert!(!d.fix.is_empty(), "empty fix on {}", entry.id);
                assert!(!d.do_not.is_empty(), "empty doNot on {}", entry.id);
            }
        }
    }
}

fn rf3_scene_with_sit_compression(compression_m: f32) -> (SceneIr, ResolvedAssetBank) {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "rf3-sit", "profile": "short-vertical", "seed": 7, "fps": 30, "resolution": [1080, 1920] },
        "assets": [
            { "id": "floor_slab", "type": "parametric_3d", "primitive": "box", "size": [10.0, 0.2, 10.0] },
            { "id": "hero", "type": "stylized_humanoid", "heightMeters": 1.65 },
            { "id": "mug", "type": "parametric_3d", "primitive": "cylinder", "radius": 0.045, "height": 0.1 },
            { "id": "stool", "type": "parametric_3d", "primitive": "box", "size": [0.45, 0.48, 0.45] }
        ],
        "cast": [
            { "actorId": "walker", "assetId": "hero", "heightMeters": 1.65, "maskColorHex": "#e11d48" },
            { "actorId": "sitter", "assetId": "hero", "heightMeters": 1.65, "maskColorHex": "#2563eb" }
        ],
        "constraints": [
            { "type": "on_ground", "entityId": "walker", "mode": "per_frame" },
            { "type": "attach_to", "entityId": "mug", "parentId": "walker", "bone": "hand_r", "offset": [0, 0, 0] }
        ],
        "shots": [{
            "id": "s1",
            "durationFrames": 12,
            "camera": { "mode": "static", "position": [0, 1.4, 5.0], "target": [0, 0.9, 0], "fovDeg": 45 },
            "stage": [
                { "entityId": "floor", "assetId": "floor_slab", "role": "floor", "position": [0.0, -0.1, 0.0] },
                {
                    "entityId": "walker", "actorId": "walker", "position": [-0.9, 0, 0],
                    "actions": [
                        { "primitive": "walk_cycle", "startFrame": 0, "endFrame": 12 },
                        { "primitive": "hold_prop", "startFrame": 0, "endFrame": 12 }
                    ]
                },
                { "entityId": "mug", "assetId": "mug", "position": [-0.9, 0.9, 0] },
                { "entityId": "stool", "assetId": "stool", "position": [0.9, 0.24, 0] },
                {
                    "entityId": "sitter", "actorId": "sitter", "contactIntent": "sit",
                    "position": [0.9, 0.0, 0],
                    "actions": [{ "primitive": "sit", "startFrame": 0, "endFrame": 12 }]
                }
            ]
        }]
    }"##;
    let mut scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse rf3: {e}"));
    let bank = build_asset_bank(&scene, Path::new("."));
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("eval probe: {e}"));
    let ch = bank
        .characters
        .get("hero")
        .unwrap_or_else(|| panic!("missing hero"));
    let pose = rostra_geom::sample_action_clips(
        tl.frames[0]
            .active_actions
            .get("sitter")
            .map(Vec::as_slice)
            .unwrap_or(&[]),
        0,
        30,
        tl.frames[0].noise_seed,
    );
    let mats = ch.skeleton.world_transforms(&pose);
    let hips_idx = ch
        .skeleton
        .bone_index("hips")
        .unwrap_or_else(|| panic!("missing hips"));
    let hips_y = mats[hips_idx].w_axis.y;
    let hips_r = ch
        .bone_colliders
        .iter()
        .find(|c| c.bone_name == "hips")
        .map(|c| c.capsule.radius)
        .unwrap_or(0.12);
    let stool_top_y = (hips_y - hips_r) + compression_m;
    if let Some(entry) = scene.shots[0]
        .stage
        .iter_mut()
        .find(|s| s.entity_id == "stool")
    {
        entry.position[1] = stool_top_y - 0.24;
    }
    (scene, bank)
}

#[test]
fn review_focus_3_intentional_contacts_pass_and_penetration_bounds_hold() {
    let config = RostraConfig::default();

    // Intentional walk_cycle + hold_prop (attach_to) + sit (12mm cushion contact <= 15mm margin).
    let (pass_scene, pass_bank) = rf3_scene_with_sit_compression(0.012);
    let pass_tl =
        evaluate_timeline(&pass_scene, &pass_bank).unwrap_or_else(|e| panic!("eval rf3 pass: {e}"));
    let mut pass_in = GateInput::new(&pass_scene, &config, &pass_tl);
    pass_in.assets = Some(&pass_bank);
    let pass_report = check_scene(&pass_in);
    let interpen: Vec<_> = pass_report
        .diagnostics
        .iter()
        .filter(|d| d.rule_id == "rostra/spatial/no-interpenetration")
        .collect();
    assert!(
        interpen.is_empty(),
        "intentional contacts must emit 0 no-interpenetration errors, got: {interpen:#?}"
    );
    let grounded: Vec<_> = pass_report
        .diagnostics
        .iter()
        .filter(|d| d.rule_id == "rostra/spatial/grounded-contact")
        .collect();
    assert!(
        grounded.is_empty(),
        "intentional contacts must emit 0 grounded-contact errors, got: {grounded:#?}"
    );

    // Pushing sit compression to 18mm (> 15mm sit margin) must fail.
    let (sit_fail_scene, sit_fail_bank) = rf3_scene_with_sit_compression(0.018);
    let sit_fail_tl = evaluate_timeline(&sit_fail_scene, &sit_fail_bank)
        .unwrap_or_else(|e| panic!("eval sit 18mm: {e}"));
    let mut sit_fail_in = GateInput::new(&sit_fail_scene, &config, &sit_fail_tl);
    sit_fail_in.assets = Some(&sit_fail_bank);
    let sit_fail_report = check_scene(&sit_fail_in);
    assert!(
        sit_fail_report.diagnostics.iter().any(|d| {
            d.rule_id == "rostra/spatial/no-interpenetration"
                && d.entities.contains(&"sitter".to_owned())
                && d.entities.contains(&"stool".to_owned())
        }),
        "expected 18mm sit compression to fail >15mm tolerance: {sit_fail_report:#?}"
    );

    // Two non-exempt actors intersecting by exactly 8mm (0.008m).
    let fail_json = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "rf3-8mm", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{ "id": "cube", "type": "parametric_3d", "primitive": "box", "size": [0.5, 0.5, 0.5] }],
        "cast": [],
        "constraints": [],
        "shots": [{
            "id": "s1",
            "durationFrames": 10,
            "camera": { "mode": "static", "position": [0, 1.0, 4.0], "target": [0, 0.25, 0], "fovDeg": 45 },
            "stage": [
                { "entityId": "actor_a", "assetId": "cube", "position": [-0.246, 0.25, 0] },
                { "entityId": "actor_b", "assetId": "cube", "position": [0.246, 0.25, 0] }
            ]
        }]
    }"#;
    let fail_scene = parse_scene_json(fail_json).unwrap_or_else(|e| panic!("parse 8mm fail: {e}"));
    let fail_bank = build_asset_bank(&fail_scene, Path::new("."));
    let fail_tl =
        evaluate_timeline(&fail_scene, &fail_bank).unwrap_or_else(|e| panic!("eval 8mm: {e}"));
    let mut fail_in = GateInput::new(&fail_scene, &config, &fail_tl);
    fail_in.assets = Some(&fail_bank);
    let fail_report = check_scene(&fail_in);
    let diag = fail_report
        .diagnostics
        .iter()
        .find(|d| d.rule_id == "rostra/spatial/no-interpenetration")
        .unwrap_or_else(|| {
            panic!("expected no-interpenetration for 8mm overlap: {fail_report:#?}")
        });
    assert_eq!(diag.severity, DiagnosticSeverity::Error);
    assert_eq!(diag.frame_range, Some([0, 9]));
    let depth = diag
        .evidence
        .get("depthMeters")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    assert!(
        (depth - 0.008).abs() < 0.0015,
        "expected penetration depth ~0.008m, got {depth} ({:?})",
        diag.evidence
    );
    assert!(
        diag.evidence
            .get("normal")
            .and_then(|v| v.as_array())
            .is_some_and(|a| a.len() == 3),
        "expected 3D penetration normal in evidence: {:?}",
        diag.evidence
    );
}
