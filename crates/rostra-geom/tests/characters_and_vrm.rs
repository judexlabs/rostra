//! Integration tests for stylized humanoid rig, 10 action primitives, VRM/glTF loader, and scene GLB export.

#[path = "support/vrm_fixture.rs"]
mod vrm_fixture;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rostra_geom::{
    HUMANOID_BONES, HUMANOID_EXPRESSIONS, ResolvedAssetBank, blend_poses, build_parametric_3d,
    build_stylized_humanoid, export_scene_glb, load_gltf_or_vrm, sample_action_clips,
    sample_action_primitive, validate_watertight_manifold,
};
use rostra_ir::{
    ActionClip, ActionPrimitive, AssetSpec, CameraMode, CameraSpec, CastMember, Easing,
    HumanoidPalette, LookConfig, MaterialSpec, OutputsSpec, Parametric3dAsset, PrimitiveKind,
    ProfileId, ProjectSpec, SCHEMA_VERSION, SceneIr, ShotSpec, StageEntry, StylizedHumanoidAsset,
    TransformKeyframe, evaluate_timeline,
};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_path(name: &str) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("rostra_geom_task4_{pid}_{seq}_{name}"))
}

fn remove_temp(path: &Path) {
    if let Err(err) = fs::remove_file(path) {
        assert_eq!(
            err.kind(),
            std::io::ErrorKind::NotFound,
            "cleanup failed: {err}"
        );
    }
}

fn default_humanoid(height_meters: f32) -> StylizedHumanoidAsset {
    StylizedHumanoidAsset {
        id: "hero".to_owned(),
        height_meters,
        head_ratio: Some(0.26),
        body_type: Some("standard".to_owned()),
        hair_preset: Some("short".to_owned()),
        outfit_preset: Some("casual".to_owned()),
        palette: Some(HumanoidPalette {
            skin: Some("#f2c9ac".to_owned()),
            hair: Some("#2b262d".to_owned()),
            primary: Some("#335c81".to_owned()),
            secondary: Some("#e5e7eb".to_owned()),
            accent: Some("#e05a47".to_owned()),
        }),
        accessories: vec!["glasses".to_owned()],
        face_style: Some("minimal".to_owned()),
        content_hash: None,
    }
}

#[test]
fn stylized_humanoid_has_19_bones_12_morphs_normalized_weights_and_exact_height() {
    assert_eq!(HUMANOID_BONES, rostra_ir::STANDARD_HUMANOID_BONES);
    assert_eq!(HUMANOID_EXPRESSIONS, rostra_ir::STANDARD_EXPRESSIONS);

    let spec = default_humanoid(1.65);
    let ch = build_stylized_humanoid(&spec).unwrap_or_else(|e| panic!("humanoid failed: {e}"));

    assert_eq!(ch.skeleton.bones.len(), 19);
    for name in HUMANOID_BONES {
        assert!(
            ch.skeleton.name_to_index.contains_key(name),
            "missing bone '{name}'"
        );
    }

    assert_eq!(ch.expressions.len(), 12);
    assert_eq!(ch.mesh.morph_targets.len(), 12);
    let vcount = ch.mesh.positions.len();
    let mut seen_deltas = HashSet::new();
    for expr in HUMANOID_EXPRESSIONS {
        let idx = *ch
            .expressions
            .get(expr)
            .unwrap_or_else(|| panic!("missing expression '{expr}'"));
        let target = &ch.mesh.morph_targets[idx];
        assert_eq!(target.name, expr);
        assert_eq!(target.position_deltas.len(), vcount);
        assert_eq!(target.normal_deltas.len(), vcount);
        let max_disp = target
            .position_deltas
            .iter()
            .map(|d| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
            .fold(0.0_f32, f32::max);
        if expr == "neutral" {
            assert!(max_disp <= 1e-6, "neutral morph should stay at rest");
        } else {
            assert!(
                max_disp > 1e-4,
                "expression '{expr}' must have non-zero vertex delta, got {max_disp}"
            );
            let sig: Vec<i32> = target
                .position_deltas
                .iter()
                .flat_map(|d| d.iter().map(|c| (c * 10_000.0).round() as i32))
                .collect();
            assert!(
                seen_deltas.insert(sig),
                "expression '{expr}' duplicated another morph target"
            );
        }
    }

    assert_eq!(ch.mesh.joints.len(), vcount);
    assert_eq!(ch.mesh.weights.len(), vcount);
    for (vi, (j, w)) in ch.mesh.joints.iter().zip(&ch.mesh.weights).enumerate() {
        let sum: f32 = w.iter().sum();
        assert!(
            (0.99..=1.01).contains(&sum),
            "vertex {vi} weight sum out of [0.99, 1.01]: {sum}"
        );
        for &ji in j {
            assert!(usize::from(ji) < 19, "invalid joint index {ji}");
        }
    }

    let (bmin, bmax) = ch
        .mesh
        .bounds()
        .unwrap_or_else(|| panic!("humanoid mesh empty"));
    assert!(
        bmin[1].abs() < 1e-3,
        "feet must rest at y=0, got {}",
        bmin[1]
    );
    assert!(
        ((bmax[1] - bmin[1]) - 1.65).abs() < 1e-3,
        "expected height 1.65m, got {}",
        bmax[1] - bmin[1]
    );
    let report = validate_watertight_manifold(&ch.mesh);
    assert!(
        report.is_watertight,
        "humanoid segments should be watertight manifold: {report:?}"
    );
    assert_eq!(ch.bone_colliders.len(), 19);

    let mut bad = spec;
    bad.height_meters = 0.0;
    assert!(build_stylized_humanoid(&bad).is_err());
}

#[test]
fn all_10_action_primitives_are_deterministic_and_blend_additively() {
    let all_actions = [
        ActionPrimitive::IdleBreath,
        ActionPrimitive::WalkCycle,
        ActionPrimitive::Wave,
        ActionPrimitive::PointAt,
        ActionPrimitive::Nod,
        ActionPrimitive::ShakeHead,
        ActionPrimitive::Sit,
        ActionPrimitive::TurnTo,
        ActionPrimitive::HoldProp,
        ActionPrimitive::PresentGesture,
    ];
    let bone_set: HashSet<&str> = HUMANOID_BONES.into_iter().collect();

    for action in all_actions {
        let a = sample_action_primitive(&action, 12, 30, 42);
        let b = sample_action_primitive(&action, 12, 30, 42);
        assert_eq!(a, b, "action {action:?} must be deterministic");
        assert!(
            !a.is_empty(),
            "action {action:?} should move at least one bone"
        );
        for (bone, q) in &a {
            assert!(bone_set.contains(bone.as_str()), "unknown bone '{bone}'");
            assert!(q.is_finite(), "non-finite quat in {action:?}");
            assert!(
                (q.length() - 1.0).abs() < 1e-4,
                "non-unit quat in {action:?}"
            );
        }
    }

    let walk_0 = sample_action_primitive(&ActionPrimitive::WalkCycle, 0, 30, 7);
    let walk_8 = sample_action_primitive(&ActionPrimitive::WalkCycle, 8, 30, 7);
    assert_ne!(walk_0, walk_8, "walk_cycle must animate over time");
    assert_ne!(
        sample_action_primitive(&ActionPrimitive::Wave, 0, 30, 7),
        sample_action_primitive(&ActionPrimitive::Wave, 8, 30, 7),
    );
    assert_ne!(
        sample_action_primitive(&ActionPrimitive::Nod, 0, 30, 7),
        sample_action_primitive(&ActionPrimitive::Nod, 8, 30, 7),
    );

    let wave = sample_action_primitive(&ActionPrimitive::Wave, 10, 30, 7);
    assert_eq!(blend_poses(&walk_8, &wave, 0.0), walk_8);
    let combined = blend_poses(&walk_8, &wave, 1.0);
    assert!(combined.contains_key("upper_leg_l"));
    assert!(combined.contains_key("upper_leg_r"));
    assert!(combined.contains_key("upper_arm_r"));
    assert!(combined.contains_key("hand_r"));

    let clips = vec![
        ActionClip {
            primitive: ActionPrimitive::WalkCycle,
            start_frame: 0,
            end_frame: 30,
            weight: 1.0,
            target_id: None,
            speed: 1.0,
        },
        ActionClip {
            primitive: ActionPrimitive::Wave,
            start_frame: 5,
            end_frame: 20,
            weight: 0.75,
            target_id: None,
            speed: 1.5,
        },
    ];
    let frame_2 = sample_action_clips(&clips, 2, 30, 7);
    let frame_10 = sample_action_clips(&clips, 10, 30, 7);
    assert!(!frame_2.contains_key("hand_r"));
    assert!(frame_10.contains_key("hand_r"));
    assert!(frame_10.contains_key("upper_leg_l"));
}

#[test]
fn load_gltf_or_vrm_maps_bones_expressions_scales_faces_plus_z_and_builds_colliders() {
    let path_vrm = temp_path("sample.vrm");
    fs::write(&path_vrm, vrm_fixture::build_synthetic_vrm_glb(false))
        .unwrap_or_else(|e| panic!("write failed: {e}"));
    let ch = load_gltf_or_vrm(&path_vrm, 1.72)
        .unwrap_or_else(|e| panic!("failed to load synthetic vrm: {e}"));
    remove_temp(&path_vrm);

    for bone in HUMANOID_BONES {
        assert!(
            ch.skeleton.name_to_index.contains_key(bone),
            "missing mapped VRM bone '{bone}'"
        );
    }
    assert!(ch.expressions.contains_key("happy"));
    assert!(ch.expressions.contains_key("aa"));
    assert_eq!(ch.mesh.morph_targets.len(), 2);
    assert_eq!(ch.textures.len(), 1);
    assert_eq!((ch.textures[0].width, ch.textures[0].height), (1, 1));
    assert_eq!(ch.textures[0].rgba8.len(), 4);
    assert!(!ch.bone_colliders.is_empty());

    let (bmin, bmax) = ch.mesh.bounds().unwrap_or_else(|| panic!("empty vrm mesh"));
    assert!(
        bmin[1].abs() < 1e-3,
        "expected feet at y=0, got {}",
        bmin[1]
    );
    assert!(((bmax[1] - bmin[1]) - 1.72).abs() < 1e-3);

    let bind_pos = ch.skeleton.world_bind_positions();
    let sl = ch.skeleton.name_to_index["shoulder_l"];
    let sr = ch.skeleton.name_to_index["shoulder_r"];
    assert!(bind_pos[sl][0] > bind_pos[sr][0], "should face +Z");

    let path_flipped = temp_path("flipped.glb");
    fs::write(&path_flipped, vrm_fixture::build_synthetic_vrm_glb(true))
        .unwrap_or_else(|e| panic!("write failed: {e}"));
    let ch_flip = load_gltf_or_vrm(&path_flipped, 1.50)
        .unwrap_or_else(|e| panic!("failed to load flipped glb: {e}"));
    remove_temp(&path_flipped);
    let bind_flip = ch_flip.skeleton.world_bind_positions();
    assert!(
        bind_flip[ch_flip.skeleton.name_to_index["shoulder_l"]][0]
            > bind_flip[ch_flip.skeleton.name_to_index["shoulder_r"]][0],
        "flipped glb must be normalized to +Z facing"
    );
    let (fmin, fmax) = ch_flip
        .mesh
        .bounds()
        .unwrap_or_else(|| panic!("empty mesh"));
    assert!(((fmax[1] - fmin[1]) - 1.50).abs() < 1e-3);

    assert!(load_gltf_or_vrm(&temp_path("does_not_exist.vrm"), 1.65).is_err());
}

#[test]
fn export_scene_glb_roundtrips_through_gltf_parser() {
    let pedestal_spec = Parametric3dAsset {
        id: "pedestal".to_owned(),
        primitive: Some(PrimitiveKind::Box),
        size: Some([0.8, 0.4, 0.8]),
        radius: None,
        height: None,
        segments: None,
        profile_2d: None,
        extrude_depth: None,
        bevel: None,
        chamfer: None,
        op: None,
        children: vec![],
        material: Some(MaterialSpec {
            color: Some("#4a5568".to_owned()),
            metallic: Some(0.1),
            roughness: Some(0.7),
            emissive: None,
        }),
        closed: Some(true),
        missing_faces: vec![],
        outward_winding: Some(true),
        content_hash: None,
    };
    let hero_spec = default_humanoid(1.65);

    let mut assets = ResolvedAssetBank::default();
    assets.parametric.insert(
        pedestal_spec.id.clone(),
        build_parametric_3d(&pedestal_spec).unwrap_or_else(|e| panic!("pedestal failed: {e}")),
    );
    assets.characters.insert(
        hero_spec.id.clone(),
        build_stylized_humanoid(&hero_spec).unwrap_or_else(|e| panic!("hero failed: {e}")),
    );

    let scene = SceneIr {
        schema_version: SCHEMA_VERSION.to_owned(),
        project: ProjectSpec {
            name: "export-test".to_owned(),
            profile: ProfileId::Cinematic16x9,
            seed: 42,
            fps: 24,
            resolution: [1280, 720],
            pixels_per_unit: 100.0,
            audio_track: None,
            font_dirs: vec![],
        },
        look: LookConfig::default(),
        assets: vec![
            AssetSpec::Parametric3d(pedestal_spec),
            AssetSpec::StylizedHumanoid(hero_spec),
        ],
        cast: vec![CastMember {
            actor_id: "lead".to_owned(),
            asset_id: "hero".to_owned(),
            height_meters: 1.65,
            mask_color_hex: None,
            allowed_costumes: vec![],
        }],
        constraints: vec![],
        shots: vec![ShotSpec {
            id: "s1".to_owned(),
            duration_frames: Some(12),
            audio_cue_start_ms: None,
            audio_cue_end_ms: None,
            scale: None,
            primary_subject: Some("lead".to_owned()),
            allow_axis_cross: false,
            camera: CameraSpec {
                mode: CameraMode::Static,
                position: [0.0, 1.4, 4.0],
                target: [0.0, 0.9, 0.0],
                up: [0.0, 1.0, 0.0],
                fov_deg: 45.0,
                depth_range: Some([0.1, 30.0]),
                easing: Easing::Linear,
                end_position: None,
                end_target: None,
                orbit_center: None,
                orbit_radius: None,
                start_angle_deg: None,
                end_angle_deg: None,
                subject_id: None,
                scale: None,
                rule_of_thirds: None,
                ortho_height: None,
                keyframes: vec![],
            },
            stage: vec![
                StageEntry {
                    entity_id: "pedestal_1".to_owned(),
                    actor_id: None,
                    asset_id: Some("pedestal".to_owned()),
                    height_meters: None,
                    mask_color_hex: None,
                    costume_id: None,
                    role: None,
                    contact_intent: None,
                    position: [1.0, 0.2, 0.0],
                    rotation_deg: None,
                    rotation_quat: None,
                    scale: [1.0, 1.0, 1.0],
                    visible: true,
                    teleport: false,
                    keyframes: vec![],
                    actions: vec![],
                    bone_keyframes: Default::default(),
                    expressions: Default::default(),
                    visemes: vec![],
                    variants: Default::default(),
                    variant_keyframes: vec![],
                },
                StageEntry {
                    entity_id: "lead_1".to_owned(),
                    actor_id: Some("lead".to_owned()),
                    asset_id: Some("hero".to_owned()),
                    height_meters: Some(1.65),
                    mask_color_hex: None,
                    costume_id: None,
                    role: None,
                    contact_intent: None,
                    position: [0.0, 0.0, 0.0],
                    rotation_deg: None,
                    rotation_quat: None,
                    scale: [1.0, 1.0, 1.0],
                    visible: true,
                    teleport: false,
                    keyframes: vec![TransformKeyframe {
                        frame: 11,
                        position: Some([0.5, 0.0, 0.0]),
                        rotation_deg: None,
                        rotation_quat: None,
                        scale: None,
                        easing: Some(Easing::Linear),
                        teleport: false,
                    }],
                    actions: vec![
                        ActionClip {
                            primitive: ActionPrimitive::WalkCycle,
                            start_frame: 0,
                            end_frame: 12,
                            weight: 1.0,
                            target_id: None,
                            speed: 1.0,
                        },
                        ActionClip {
                            primitive: ActionPrimitive::Wave,
                            start_frame: 0,
                            end_frame: 12,
                            weight: 0.8,
                            target_id: None,
                            speed: 1.0,
                        },
                    ],
                    bone_keyframes: Default::default(),
                    expressions: Default::default(),
                    visemes: vec![],
                    variants: Default::default(),
                    variant_keyframes: vec![],
                },
            ],
            exempt_pairs: vec![],
            captions: vec![],
        }],
        outputs: OutputsSpec::default(),
        exempt_pairs: vec![],
    };

    let timeline = evaluate_timeline(&scene, &assets)
        .unwrap_or_else(|e| panic!("evaluate_timeline failed: {e}"));
    let out_path = temp_path("scene.glb");
    export_scene_glb(&timeline, &assets, &out_path)
        .unwrap_or_else(|e| panic!("export_scene_glb failed: {e}"));

    let bytes = fs::read(&out_path).unwrap_or_else(|e| panic!("read scene glb failed: {e}"));
    remove_temp(&out_path);

    let parsed = gltf::Gltf::from_slice(&bytes)
        .unwrap_or_else(|e| panic!("gltf::Gltf::from_slice failed: {e}"));
    assert!(parsed.meshes().count() >= 2);
    assert_eq!(parsed.skins().count(), 1);
    assert_eq!(parsed.cameras().count(), 1);
    assert_eq!(parsed.animations().count(), 1);

    let (doc, bufs, _imgs) =
        gltf::import_slice(&bytes).unwrap_or_else(|e| panic!("gltf::import_slice failed: {e}"));
    assert!(!bufs.is_empty());
    let skin = doc.skins().next().unwrap_or_else(|| panic!("missing skin"));
    assert_eq!(skin.joints().count(), 19);
    let anim = doc
        .animations()
        .next()
        .unwrap_or_else(|| panic!("missing animation"));
    assert!(anim.channels().count() >= 19 + 8);
}

#[test]
fn stylized_humanoid_builds_palette_texture_and_swatch_uvs() {
    let mut spec_a = default_humanoid(1.65);
    spec_a.palette = Some(HumanoidPalette {
        skin: Some("#f0c8a8".to_owned()),
        hair: Some("#1e293b".to_owned()),
        primary: Some("#2563eb".to_owned()),
        secondary: Some("#334155".to_owned()),
        accent: Some("#f59e0b".to_owned()),
    });
    let mut spec_b = default_humanoid(1.65);
    spec_b.palette = Some(HumanoidPalette {
        skin: Some("#e5b48e".to_owned()),
        hair: Some("#4a2c2a".to_owned()),
        primary: Some("#dc2626".to_owned()),
        secondary: Some("#1f2937".to_owned()),
        accent: Some("#e2e8f0".to_owned()),
    });

    let ch_a = build_stylized_humanoid(&spec_a).unwrap_or_else(|e| panic!("humanoid a: {e}"));
    let ch_b = build_stylized_humanoid(&spec_b).unwrap_or_else(|e| panic!("humanoid b: {e}"));

    assert_eq!(ch_a.textures.len(), 1);
    assert_eq!(ch_b.textures.len(), 1);
    let tex_a = &ch_a.textures[0];
    let tex_b = &ch_b.textures[0];
    assert_eq!((tex_a.width, tex_a.height), (64, 8));
    assert_eq!((tex_b.width, tex_b.height), (64, 8));

    let sample = |tex: &rostra_geom::TextureData, slot: usize| -> [u8; 4] {
        let x = slot * 8 + 4;
        let y = 4;
        let idx = (y * tex.width as usize + x) * 4;
        [
            tex.rgba8[idx],
            tex.rgba8[idx + 1],
            tex.rgba8[idx + 2],
            tex.rgba8[idx + 3],
        ]
    };

    assert_eq!(sample(tex_a, 2), [0x25, 0x63, 0xeb, 0xff]);
    assert_eq!(sample(tex_b, 2), [0xdc, 0x26, 0x26, 0xff]);
    assert_eq!(sample(tex_a, 0), [0xf0, 0xc8, 0xa8, 0xff]);
    assert_eq!(sample(tex_a, 1), [0x1e, 0x29, 0x3b, 0xff]);
    assert_eq!(sample(tex_a, 3), [0x33, 0x41, 0x55, 0xff]);
    assert_eq!(sample(tex_a, 4), [0xf5, 0x9e, 0x0b, 0xff]);

    let bone_idx = |name: &str| ch_a.skeleton.name_to_index[name] as u16;
    let head_b = bone_idx("head");
    let chest_b = bone_idx("chest");
    let leg_b = bone_idx("upper_leg_l");
    let has_uv_slot = |bone: u16, slot: usize| -> bool {
        let target_u = (slot as f32 + 0.5) / 8.0;
        ch_a.mesh.joints.iter().zip(&ch_a.mesh.uvs).any(|(j, uv)| {
            j[0] == bone && (uv[0] - target_u).abs() < 1e-4 && (uv[1] - 0.5).abs() < 1e-4
        })
    };
    assert!(has_uv_slot(head_b, 0), "head should map to skin slot 0");
    assert!(
        has_uv_slot(chest_b, 2),
        "chest should map to primary slot 2"
    );
    assert!(
        has_uv_slot(leg_b, 3),
        "upper_leg_l should map to secondary slot 3"
    );
}
