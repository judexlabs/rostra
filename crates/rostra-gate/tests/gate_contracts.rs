use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rostra_gate::{
    AudioProbeResult, GateInput, RENDERED_METRICS_UNAVAILABLE, RenderedFrameMetrics, ReportFormat,
    check_scene, fix_scene, format_report, probe_audio_duration_ms,
};
use rostra_geom::{ResolvedAssetBank, build_parametric_3d, build_stylized_humanoid};
use rostra_ir::{
    AssetSpec, Parametric3dAsset, PrimitiveKind, ProfileId, RostraConfig, RuleSeverity, SceneIr,
    evaluate_timeline, parse_scene_json,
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
            _ => {}
        }
    }
    bank
}

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rostra-gate-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir: {e}"));
    dir
}

#[test]
fn fix_scene_is_idempotent_and_touches_only_four_autofixable_rules() {
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "fix-test", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [
            { "id": "inv", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4], "outwardWinding": false },
            { "id": "open", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4], "closed": false, "missingFaces": ["top"] },
            { "id": "hero", "type": "stylized_humanoid", "heightMeters": 1.65 }
        ],
        "cast": [{ "actorId": "lead", "assetId": "hero", "heightMeters": 1.65, "maskColorHex": "#16a34a" }],
        "constraints": [{ "type": "on_ground", "entityId": "inv", "mode": "per_frame" }],
        "shots": [{
            "id": "s1",
            "durationFrames": 30,
            "camera": { "mode": "static", "position": [0, 1.2, 4.0], "target": [0, 0.9, 0], "fovDeg": 45 },
            "stage": [
                { "entityId": "inv", "assetId": "inv", "position": [-0.8, 0.6, 0] },
                { "entityId": "open", "assetId": "open", "position": [0.8, 0.2, 0] },
                {
                    "entityId": "lead", "actorId": "lead", "position": [0, 0, 0],
                    "boneKeyframes": { "lower_arm_r": { "frame": 0, "rotationDeg": [0, 0, -140] } },
                    "visemes": [
                        { "phoneme": "aa", "startFrame": 5, "endFrame": 20 },
                        { "phoneme": "oh", "startFrame": 12, "endFrame": 45 }
                    ]
                }
            ]
        }]
    }"##;
    let scene = parse_scene_json(raw).unwrap_or_else(|e| panic!("parse fix scene: {e}"));
    let bank = build_bank(&scene);
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("eval fix scene: {e}"));
    let config = RostraConfig::default();
    let mut input = GateInput::new(&scene, &config, &tl);
    input.assets = Some(&bank);

    let first = fix_scene(&scene, &input);
    assert_eq!(first.applied_fixes.len(), 4);
    for rule in [
        "rostra/geom/valid-normals",
        "rostra/spatial/grounded-contact",
        "rostra/spatial/pose-joint-limits",
        "rostra/continuity/audio-lip-sync-bounds",
    ] {
        assert!(
            !first
                .after_report
                .diagnostics
                .iter()
                .any(|d| d.rule_id == rule),
            "expected '{rule}' resolved after fix_scene, got: {:#?}",
            first.after_report.diagnostics
        );
    }
    assert!(
        first
            .after_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/geom/watertight-manifold")
    );

    let bank2 = build_bank(&first.fixed_scene);
    let tl2 = evaluate_timeline(&first.fixed_scene, &bank2)
        .unwrap_or_else(|e| panic!("eval second pass: {e}"));
    let mut input2 = GateInput::new(&first.fixed_scene, &config, &tl2);
    input2.assets = Some(&bank2);
    let second = fix_scene(&first.fixed_scene, &input2);
    assert!(second.applied_fixes.is_empty());
    assert_eq!(
        serde_json::to_string(&first.fixed_scene).unwrap_or_default(),
        serde_json::to_string(&second.fixed_scene).unwrap_or_default()
    );

    let fixed_inv = first
        .fixed_scene
        .assets
        .iter()
        .find_map(|a| match a {
            AssetSpec::Parametric3d(p) if p.id == "inv" => Some(p),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing inv asset"));
    assert!(
        build_parametric_3d(&Parametric3dAsset {
            primitive: Some(PrimitiveKind::Box),
            ..fixed_inv.clone()
        })
        .is_ok()
    );
}

#[test]
fn audio_probe_handles_wav_with_metadata_chunks_and_mp3_unavailable() {
    let dir = temp_dir("audio");
    // 1.0 second mono 16-bit PCM WAV with an extra LIST chunk before `data`.
    let byte_rate: u32 = 8000 * 2;
    let data_size: u32 = byte_rate;
    let list_payload = b"INFOINAM";
    let riff_size: u32 = 4 + (8 + 16) + (8 + list_payload.len() as u32) + (8 + data_size);
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"LIST");
    wav.extend_from_slice(&(list_payload.len() as u32).to_le_bytes());
    wav.extend_from_slice(list_payload);
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.resize(wav.len() + data_size as usize, 0);

    let wav_path = dir.join("tone.wav");
    fs::write(&wav_path, &wav).unwrap_or_else(|e| panic!("write wav: {e}"));
    assert_eq!(
        probe_audio_duration_ms(&wav_path, None),
        AudioProbeResult::DurationMs {
            duration_ms: 1000,
            method: "riff-wav".to_owned(),
        }
    );

    let mp3_path = dir.join("voice.mp3");
    fs::write(&mp3_path, b"ID3dummy").unwrap_or_else(|e| panic!("write mp3: {e}"));
    assert_eq!(
        probe_audio_duration_ms(&mp3_path, None),
        AudioProbeResult::Unavailable {
            reason: "AUDIO_PROBE_UNAVAILABLE".to_owned(),
        }
    );
    if let Err(err) = fs::remove_dir_all(&dir) {
        eprintln!("cleanup warning for '{}': {err}", dir.display());
    }
}

#[test]
fn profiles_mask_visibility_2d_overlap_and_teleport_flag() {
    // Control-pack disables readability-contrast and reports missing control channels.
    let cp_raw = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "cp-test", "profile": "control-pack", "seed": 1, "fps": 30, "resolution": [1280, 720] },
        "assets": [{ "id": "box", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }],
        "outputs": { "controlPack": { "enabled": true, "channels": ["depth", "normal"] } },
        "shots": [{
            "id": "s1", "durationFrames": 4,
            "camera": { "mode": "static", "position": [0, 0.5, 3.0], "target": [0, 0.2, 0], "fovDeg": 45 },
            "stage": [{ "entityId": "box", "assetId": "box", "role": "hero", "position": [0, 0.2, 0] }]
        }]
    }"#;
    let cp_scene = parse_scene_json(cp_raw).unwrap_or_else(|e| panic!("parse cp: {e}"));
    let cp_bank = build_bank(&cp_scene);
    let cp_tl = evaluate_timeline(&cp_scene, &cp_bank).unwrap_or_else(|e| panic!("eval cp: {e}"));
    let cp_cfg = RostraConfig {
        default_profile: ProfileId::ControlPack,
        ..RostraConfig::default()
    };
    let mut cp_in = GateInput::new(&cp_scene, &cp_cfg, &cp_tl);
    cp_in.assets = Some(&cp_bank);
    let cp_report = check_scene(&cp_in);
    assert!(
        !cp_report
            .skipped_checks
            .iter()
            .any(|s| s.rule_id == "rostra/frame/readability-contrast")
    );
    assert!(
        cp_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/frame/subject-in-safe-area")
    );

    // Rendered instance_mask visibility overrides raycast cleanly.
    let vis_raw = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "vis-mask", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{ "id": "box", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }],
        "constraints": [{ "type": "avoid_occlusion", "subjectId": "hero", "minVisibility": 0.75 }],
        "shots": [{
            "id": "s1", "durationFrames": 1,
            "camera": { "mode": "static", "position": [0, 0.5, 3.0], "target": [0, 0.2, 0], "fovDeg": 45 },
            "stage": [{ "entityId": "hero", "assetId": "box", "role": "hero", "position": [0, 0.2, 0] }]
        }]
    }"#;
    let vis_scene = parse_scene_json(vis_raw).unwrap_or_else(|e| panic!("parse vis: {e}"));
    let vis_bank = build_bank(&vis_scene);
    let vis_tl =
        evaluate_timeline(&vis_scene, &vis_bank).unwrap_or_else(|e| panic!("eval vis: {e}"));
    let vis_cfg = RostraConfig::default();
    let mut mask_vis = BTreeMap::new();
    mask_vis.insert("hero".to_owned(), 0.40_f32);
    let mut mask_occ = BTreeMap::new();
    mask_occ.insert("hero".to_owned(), vec!["fg_panel".to_owned()]);
    let metrics = vec![RenderedFrameMetrics {
        frame: 0,
        shot_id: "s1".to_owned(),
        mask_visibility: mask_vis,
        mask_occluders: mask_occ,
        contrast_samples: Vec::new(),
    }];
    let mut vis_in = GateInput::new(&vis_scene, &vis_cfg, &vis_tl);
    vis_in.assets = Some(&vis_bank);
    vis_in.rendered_frames = Some(&metrics);
    let vis_report = check_scene(&vis_in);
    assert!(vis_report.diagnostics.iter().any(|d| {
        d.rule_id == "rostra/frame/subject-visibility"
            && d.evidence["method"] == "instance-mask"
            && d.entities.contains(&"fg_panel".to_owned())
    }));

    // 2D vector card overlap detected via parry2d when sharing Z plane.
    let v2_raw = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "v2-overlap", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{ "id": "card", "type": "vector_2d", "widthPx": 100.0, "heightPx": 100.0 }],
        "shots": [{
            "id": "s1", "durationFrames": 2,
            "camera": { "mode": "orthographic", "position": [0, 0, 5], "target": [0, 0, 0] },
            "stage": [
                { "entityId": "c1", "assetId": "card", "position": [-0.3, 0, 0] },
                { "entityId": "c2", "assetId": "card", "position": [0.3, 0, 0] }
            ]
        }]
    }"#;
    let v2_scene = parse_scene_json(v2_raw).unwrap_or_else(|e| panic!("parse v2: {e}"));
    let v2_bank = build_bank(&v2_scene);
    let v2_tl = evaluate_timeline(&v2_scene, &v2_bank).unwrap_or_else(|e| panic!("eval v2: {e}"));
    let mut v2_in = GateInput::new(&v2_scene, &vis_cfg, &v2_tl);
    v2_in.assets = Some(&v2_bank);
    let v2_report = check_scene(&v2_in);
    assert!(
        v2_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/spatial/no-interpenetration")
    );

    assert_eq!(
        rostra_gate::effective_severity(
            "rostra/continuity/axis-180-rule",
            ProfileId::ProductShowcase,
            &vis_cfg
        ),
        Some(RuleSeverity::Off)
    );

    // Explicit teleport: true exempts single-frame snap from teleport-velocity.
    let tp_raw = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "tp-exempt", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [1080, 1920] },
        "assets": [{ "id": "ball", "type": "parametric_3d", "primitive": "sphere", "radius": 0.2 }],
        "shots": [{
            "id": "s1", "durationFrames": 15,
            "camera": { "mode": "static", "position": [0, 1, 5], "target": [0, 0.5, 0], "fovDeg": 45 },
            "stage": [{
                "entityId": "ball", "assetId": "ball",
                "keyframes": [
                    { "frame": 5, "position": [0, 0.2, 0] },
                    { "frame": 6, "position": [12.0, 0.2, 0], "teleport": true }
                ]
            }]
        }]
    }"#;
    let tp_scene = parse_scene_json(tp_raw).unwrap_or_else(|e| panic!("parse tp: {e}"));
    let tp_bank = build_bank(&tp_scene);
    let tp_tl = evaluate_timeline(&tp_scene, &tp_bank).unwrap_or_else(|e| panic!("eval tp: {e}"));
    let mut tp_in = GateInput::new(&tp_scene, &vis_cfg, &tp_tl);
    tp_in.assets = Some(&tp_bank);
    let tp_report = check_scene(&tp_in);
    assert!(
        !tp_report
            .diagnostics
            .iter()
            .any(|d| d.rule_id == "rostra/continuity/teleport-velocity")
    );
}

#[test]
fn formatters_emit_valid_compact_json_and_sarif_2_1_0() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs/fixtures/spatial/no-interpenetration/fail/scene.json");
    let raw = fs::read_to_string(&fixture).unwrap_or_else(|e| panic!("read fixture: {e}"));
    let scene = parse_scene_json(&raw).unwrap_or_else(|e| panic!("parse fixture: {e}"));
    let bank = build_bank(&scene);
    let tl = evaluate_timeline(&scene, &bank).unwrap_or_else(|e| panic!("eval fixture: {e}"));
    let cfg = RostraConfig::default();
    let mut input = GateInput::new(&scene, &cfg, &tl);
    input.assets = Some(&bank);
    let report = check_scene(&input);

    assert!(report.skipped_checks.iter().any(|s| {
        s.rule_id == "rostra/frame/readability-contrast" && s.reason == RENDERED_METRICS_UNAVAILABLE
    }));

    let compact = format_report(&report, ReportFormat::Compact)
        .unwrap_or_else(|e| panic!("compact format: {e}"));
    assert!(compact.contains("rostra/spatial/no-interpenetration"));

    let json_text =
        format_report(&report, ReportFormat::Json).unwrap_or_else(|e| panic!("json format: {e}"));
    let parsed_json: serde_json::Value =
        serde_json::from_str(&json_text).unwrap_or_else(|e| panic!("parse json: {e}"));
    assert_eq!(parsed_json["errorCount"], report.error_count);

    let sarif_text =
        format_report(&report, ReportFormat::Sarif).unwrap_or_else(|e| panic!("sarif format: {e}"));
    let sarif: serde_json::Value =
        serde_json::from_str(&sarif_text).unwrap_or_else(|e| panic!("parse sarif: {e}"));
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(
        sarif["$schema"],
        "https://json.schemastore.org/sarif-2.1.0.json"
    );
    let runs = sarif["runs"]
        .as_array()
        .unwrap_or_else(|| panic!("runs array"));
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0]["tool"]["driver"]["name"], "rostra-gate");
    assert_eq!(
        runs[0]["tool"]["driver"]["rules"].as_array().map(Vec::len),
        Some(18)
    );
    assert!(runs[0]["results"].as_array().is_some_and(|r| {
        r.iter().any(|item| {
            item["ruleId"] == "rostra/spatial/no-interpenetration" && item["level"] == "error"
        })
    }));
}
