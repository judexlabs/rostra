use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rostra_geom::{build_parametric_3d, build_stylized_humanoid, load_puppet_2d};
use rostra_ir::{
    AssetSpec, BeautyOutput, CameraMode, CameraSpec, ControlPackOutput, DEFAULT_PIXELS_PER_UNIT,
    Easing, EntityRole, LookConfig, MaterialSpec, OutputsSpec, Parametric3dAsset, PrimitiveKind,
    ProfileId, ProjectSpec, SceneIr, ShotSpec, StageEntry, StylizedHumanoidAsset,
};
use rostra_render::GpuAssetBank;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn make_temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "rostra_render_t8_{}_{}_{}",
        std::process::id(),
        seq,
        label
    ));
    let _ignored = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("mkdir failed: {err}"));
    dir
}

pub fn cleanup_dir(dir: &Path) {
    let _ignored = fs::remove_dir_all(dir);
}

pub fn make_box_asset(id: &str, color_hex: &str, size: [f32; 3]) -> AssetSpec {
    AssetSpec::Parametric3d(Parametric3dAsset {
        id: id.to_owned(),
        primitive: Some(PrimitiveKind::Box),
        size: Some(size),
        radius: None,
        height: None,
        segments: None,
        profile_2d: None,
        extrude_depth: None,
        bevel: None,
        chamfer: None,
        op: None,
        children: Vec::new(),
        material: Some(MaterialSpec {
            color: Some(color_hex.to_owned()),
            metallic: Some(0.1),
            roughness: Some(0.5),
            emissive: None,
        }),
        closed: Some(true),
        missing_faces: Vec::new(),
        outward_winding: Some(true),
        content_hash: None,
    })
}

pub fn make_humanoid_asset(id: &str) -> AssetSpec {
    AssetSpec::StylizedHumanoid(StylizedHumanoidAsset {
        id: id.to_owned(),
        height_meters: 1.68,
        head_ratio: Some(0.25),
        body_type: Some("standard".to_owned()),
        hair_preset: None,
        outfit_preset: None,
        palette: None,
        accessories: Vec::new(),
        face_style: None,
        content_hash: None,
    })
}

pub fn build_two_shot_scene(prop_b_color: &str, cp_dir: &Path, out_path: &Path) -> SceneIr {
    let static_cam = CameraSpec {
        mode: CameraMode::Static,
        position: [0.0, 1.0, 4.2],
        target: [0.0, 0.85, 0.0],
        up: [0.0, 1.0, 0.0],
        fov_deg: 42.0,
        depth_range: Some([0.5, 12.0]),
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
        keyframes: Vec::new(),
    };

    let make_stage = |prop_id: &str, prop_asset: &str| {
        vec![
            StageEntry {
                entity_id: "hero".to_owned(),
                actor_id: Some("alice".to_owned()),
                asset_id: Some("hero_asset".to_owned()),
                height_meters: Some(1.68),
                mask_color_hex: Some("#e04f3e".to_owned()),
                costume_id: None,
                role: Some(EntityRole::Hero),
                contact_intent: None,
                position: [-0.45, 0.0, 0.0],
                rotation_deg: None,
                rotation_quat: None,
                scale: [1.0, 1.0, 1.0],
                visible: true,
                teleport: false,
                keyframes: Vec::new(),
                actions: Vec::new(),
                bone_keyframes: BTreeMap::new(),
                expressions: BTreeMap::new(),
                visemes: Vec::new(),
                variants: BTreeMap::new(),
                variant_keyframes: Vec::new(),
            },
            StageEntry {
                entity_id: prop_id.to_owned(),
                actor_id: None,
                asset_id: Some(prop_asset.to_owned()),
                height_meters: None,
                mask_color_hex: None,
                costume_id: None,
                role: Some(EntityRole::Prop),
                contact_intent: None,
                position: [0.75, 0.35, 0.1],
                rotation_deg: None,
                rotation_quat: None,
                scale: [1.0, 1.0, 1.0],
                visible: true,
                teleport: false,
                keyframes: Vec::new(),
                actions: Vec::new(),
                bone_keyframes: BTreeMap::new(),
                expressions: BTreeMap::new(),
                visemes: Vec::new(),
                variants: BTreeMap::new(),
                variant_keyframes: Vec::new(),
            },
        ]
    };

    SceneIr {
        schema_version: "1.0".to_owned(),
        project: ProjectSpec {
            name: "two-shot-cache-test".to_owned(),
            profile: ProfileId::ControlPack,
            seed: 42,
            fps: 30,
            resolution: [160, 120],
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            audio_track: None,
            font_dirs: Vec::new(),
        },
        look: LookConfig::default(),
        assets: vec![
            make_humanoid_asset("hero_asset"),
            make_box_asset("prop_a_asset", "#10b981", [0.45, 0.45, 0.45]),
            make_box_asset("prop_b_asset", prop_b_color, [0.45, 0.45, 0.45]),
        ],
        cast: vec![rostra_ir::CastMember {
            actor_id: "alice".to_owned(),
            asset_id: "hero_asset".to_owned(),
            height_meters: 1.68,
            mask_color_hex: Some("#e04f3e".to_owned()),
            allowed_costumes: Vec::new(),
        }],
        constraints: Vec::new(),
        shots: vec![
            ShotSpec {
                id: "shot_1".to_owned(),
                duration_frames: Some(5),
                audio_cue_start_ms: None,
                audio_cue_end_ms: None,
                scale: None,
                primary_subject: Some("hero".to_owned()),
                allow_axis_cross: false,
                camera: static_cam.clone(),
                stage: make_stage("prop_a", "prop_a_asset"),
                exempt_pairs: Vec::new(),
                captions: Vec::new(),
            },
            ShotSpec {
                id: "shot_2".to_owned(),
                duration_frames: Some(5),
                audio_cue_start_ms: None,
                audio_cue_end_ms: None,
                scale: None,
                primary_subject: Some("hero".to_owned()),
                allow_axis_cross: false,
                camera: static_cam,
                stage: make_stage("prop_b", "prop_b_asset"),
                exempt_pairs: Vec::new(),
                captions: Vec::new(),
            },
        ],
        outputs: OutputsSpec {
            beauty: BeautyOutput {
                format: "png".to_owned(),
                path: out_path.display().to_string(),
            },
            control_pack: ControlPackOutput {
                enabled: true,
                dir: cp_dir.display().to_string(),
                channels: vec![
                    "depth".to_owned(),
                    "normal".to_owned(),
                    "mask".to_owned(),
                    "pose".to_owned(),
                    "camera".to_owned(),
                ],
            },
        },
        exempt_pairs: Vec::new(),
    }
}

pub fn build_gpu_assets(scene: &SceneIr) -> GpuAssetBank {
    let mut bank = GpuAssetBank::new();
    for asset in &scene.assets {
        match asset {
            AssetSpec::Parametric3d(spec) => {
                let built = build_parametric_3d(spec)
                    .unwrap_or_else(|err| panic!("parametric build failed: {err}"));
                bank.insert_mesh(spec.id.clone(), built.mesh, built.material);
            }
            AssetSpec::StylizedHumanoid(spec) => {
                let hero = build_stylized_humanoid(spec)
                    .unwrap_or_else(|err| panic!("humanoid build failed: {err}"));
                bank.insert_character(spec.id.clone(), hero, None);
            }
            AssetSpec::Puppet2d(spec) => {
                let puppet = load_puppet_2d(spec, Path::new("."))
                    .unwrap_or_else(|err| panic!("puppet build failed: {err}"));
                bank.insert_puppet_2d(spec.id.clone(), puppet);
            }
            _ => {}
        }
    }
    bank
}

pub fn build_bounds_bank(scene: &SceneIr) -> rostra_geom::ResolvedAssetBank {
    let mut resolved = rostra_geom::ResolvedAssetBank::default();
    for asset in &scene.assets {
        match asset {
            AssetSpec::Parametric3d(spec) => {
                let built = build_parametric_3d(spec)
                    .unwrap_or_else(|err| panic!("parametric build failed: {err}"));
                resolved.parametric.insert(spec.id.clone(), built);
            }
            AssetSpec::StylizedHumanoid(spec) => {
                let hero = build_stylized_humanoid(spec)
                    .unwrap_or_else(|err| panic!("humanoid build failed: {err}"));
                resolved.characters.insert(spec.id.clone(), hero);
            }
            _ => {}
        }
    }
    resolved
}
