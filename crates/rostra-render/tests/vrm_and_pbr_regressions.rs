use std::collections::{BTreeMap, HashMap};

use glam::{Quat, Vec3};
use rostra_geom::{
    MorphTargetDelta, RiggedCharacter, Skeleton, build_parametric_3d, build_stylized_humanoid,
};
use rostra_ir::{
    CameraMode, DEFAULT_PIXELS_PER_UNIT, EntityRole, EntityTransform, EvaluatedFrame,
    HumanoidPalette, LightingPreset, LookConfig, LookPreset, MaterialSpec, OutlineConfig,
    Parametric3dAsset, PrimitiveKind, SolvedCamera, StylizedHumanoidAsset, ToneMapping,
};
use rostra_render::{GpuAssetBank, RenderContext, render_3d_passes};

fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let digits = hex.trim_start_matches('#');
    assert_eq!(digits.len(), 6, "expected #rrggbb hex color, got {hex}");
    [
        u8::from_str_radix(&digits[0..2], 16).unwrap_or(0),
        u8::from_str_radix(&digits[2..4], 16).unwrap_or(0),
        u8::from_str_radix(&digits[4..6], 16).unwrap_or(0),
    ]
}

#[test]
fn vrm_expression_alias_and_high_index_morph_target_deform_pixels() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init context: {err}"));

    let box_asset = build_parametric_3d(&Parametric3dAsset {
        id: "vrm_head".to_owned(),
        primitive: Some(PrimitiveKind::Box),
        size: Some([0.8, 0.8, 0.8]),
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
    .unwrap_or_else(|err| panic!("failed to build box: {err}"));

    let mut mesh = box_asset.mesh;
    let v_count = mesh.positions.len();
    let mut targets: Vec<MorphTargetDelta> = (0..17)
        .map(|i| MorphTargetDelta {
            name: format!("dummy_{i}"),
            position_deltas: vec![[0.0, 0.0, 0.0]; v_count],
            normal_deltas: vec![[0.0, 0.0, 0.0]; v_count],
        })
        .collect();
    // Index 17 (>= MAX_MORPH_TARGETS=16) with non-standard VRM morph target name.
    let deltas = mesh
        .positions
        .iter()
        .map(|p| {
            if p[1] > 0.0 {
                [0.0, 0.45, 0.0]
            } else {
                [0.0, 0.0, 0.0]
            }
        })
        .collect();
    targets.push(MorphTargetDelta {
        name: "Fcl_MTH_A".to_owned(),
        position_deltas: deltas,
        normal_deltas: vec![[0.0, 0.0, 0.0]; v_count],
    });
    mesh.morph_targets = targets;

    let mut expressions = HashMap::new();
    expressions.insert("aa".to_owned(), 17);
    let character = RiggedCharacter {
        mesh,
        skeleton: Skeleton::default(),
        expressions,
        bone_colliders: Vec::new(),
        textures: Vec::new(),
    };
    let mut assets = GpuAssetBank::new();
    assets.insert_character("vrm_head", character, None);

    let make_frame = |viseme: Option<(&str, f32)>| EvaluatedFrame {
        frame: 0,
        shot_id: "shot_vrm".to_owned(),
        local_frame: 0,
        fps: 30,
        resolution: [128, 128],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig::default(),
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::from([("actor".to_owned(), "#e04f3e".to_owned())]),
        entities: BTreeMap::from([(
            "actor".to_owned(),
            EntityTransform {
                entity_id: "actor".to_owned(),
                asset_id: "vrm_head".to_owned(),
                actor_id: Some("vrm".to_owned()),
                role: EntityRole::Hero,
                contact_intent: None,
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
                visible: true,
                teleport: false,
                bone_rotations: BTreeMap::new(),
                expressions: BTreeMap::new(),
                variants: BTreeMap::new(),
            },
        )]),
        camera: SolvedCamera {
            mode: CameraMode::Static,
            position: Vec3::new(0.0, 0.2, 3.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_deg: 45.0,
            ortho_height: None,
            depth_range: [0.5, 10.0],
        },
        active_visemes: viseme
            .map(|(k, w)| BTreeMap::from([("actor".to_owned(), vec![(k.to_owned(), w)])]))
            .unwrap_or_default(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 0,
        residuals: Vec::new(),
    };

    let rest = render_3d_passes(&mut ctx, &make_frame(None), &assets)
        .unwrap_or_else(|err| panic!("rest render failed: {err}"));
    for viseme_key in ["aa", "AA"] {
        let morphed = render_3d_passes(&mut ctx, &make_frame(Some((viseme_key, 1.0))), &assets)
            .unwrap_or_else(|err| panic!("viseme '{viseme_key}' render failed: {err}"));
        let changed = rest
            .mask_rgb
            .iter()
            .zip(&morphed.mask_rgb)
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            changed > 100,
            "expected VRM alias '{viseme_key}' bound to index 17 ('Fcl_MTH_A') to deform mask silhouette (changed={changed})"
        );
    }
}

#[test]
fn minimal_pbr_backlit_half_vector_has_no_nan_blowout() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init context: {err}"));
    let sphere = build_parametric_3d(&Parametric3dAsset {
        id: "sphere_asset".to_owned(),
        primitive: Some(PrimitiveKind::Sphere),
        size: None,
        radius: Some(0.6),
        height: None,
        segments: Some(24),
        profile_2d: None,
        extrude_depth: None,
        bevel: None,
        chamfer: None,
        op: None,
        children: Vec::new(),
        material: Some(MaterialSpec {
            color: Some("#cbd5e1".to_owned()),
            metallic: Some(0.35),
            roughness: Some(0.3),
            emissive: None,
        }),
        closed: Some(true),
        missing_faces: Vec::new(),
        outward_winding: Some(true),
        content_hash: None,
    })
    .unwrap_or_else(|err| panic!("failed to build sphere: {err}"));

    let mut assets = GpuAssetBank::new();
    assets.insert_mesh("sphere_asset", sphere.mesh, sphere.material);

    // Matches StudioThreePoint key_dir: camera sits directly opposite key light so v + key_l == 0 at center.
    let key_dir = Vec3::new(0.55, 0.78, 0.62).normalize();
    let frame = EvaluatedFrame {
        frame: 0,
        shot_id: "shot_backlit".to_owned(),
        local_frame: 0,
        fps: 30,
        resolution: [128, 128],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig {
            preset: LookPreset::MinimalPbr,
            tone_mapping: ToneMapping::Agx,
            outline: OutlineConfig {
                enabled: false,
                width_px: 2.0,
                color: "#111114".to_owned(),
            },
            lighting: LightingPreset::StudioThreePoint,
            background_color: Some("#050508".to_owned()),
        },
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::from([("sphere".to_owned(), "#38bdf8".to_owned())]),
        entities: BTreeMap::from([(
            "sphere".to_owned(),
            EntityTransform {
                entity_id: "sphere".to_owned(),
                asset_id: "sphere_asset".to_owned(),
                actor_id: None,
                role: EntityRole::Prop,
                contact_intent: None,
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
                visible: true,
                teleport: false,
                bone_rotations: BTreeMap::new(),
                expressions: BTreeMap::new(),
                variants: BTreeMap::new(),
            },
        )]),
        camera: SolvedCamera {
            mode: CameraMode::Static,
            position: -key_dir * 3.0,
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_deg: 40.0,
            ortho_height: None,
            depth_range: [0.5, 10.0],
        },
        active_visemes: BTreeMap::new(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 0,
        residuals: Vec::new(),
    };

    let fb = render_3d_passes(&mut ctx, &frame, &assets)
        .unwrap_or_else(|err| panic!("backlit pbr render failed: {err}"));
    let center = (64 * 128 + 64) * 4;
    let center_rgb = [
        fb.beauty_rgba[center],
        fb.beauty_rgba[center + 1],
        fb.beauty_rgba[center + 2],
    ];
    assert!(
        center_rgb[0] > 15 || center_rgb[1] > 15 || center_rgb[2] > 15,
        "expected non-black backlit sphere center pixel, got {center_rgb:?}"
    );
    let sphere_rgb = parse_hex_rgb("#38bdf8");
    let mut fg_pixels = 0usize;
    let mut black_blowout = 0usize;
    for (b_px, m_px) in fb
        .beauty_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(fb.mask_rgb.as_chunks::<3>().0.iter())
    {
        if *m_px == sphere_rgb {
            fg_pixels += 1;
            if b_px[0] == 0 && b_px[1] == 0 && b_px[2] == 0 {
                black_blowout += 1;
            }
        }
    }
    assert!(fg_pixels > 500, "expected sphere foreground coverage");
    assert_eq!(
        black_blowout, 0,
        "unexpected pure-black NaN blowout pixels inside backlit PBR sphere ({black_blowout}/{fg_pixels})"
    );
}

#[test]
fn stylized_humanoid_renders_distinct_palette_colors_without_beige_tint() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init context: {err}"));

    let make_actor = |id: &str, primary: &str, secondary: &str, hair: &str| StylizedHumanoidAsset {
        id: id.to_owned(),
        height_meters: 1.65,
        head_ratio: Some(0.26),
        body_type: Some("standard".to_owned()),
        hair_preset: Some("short".to_owned()),
        outfit_preset: Some("jacket".to_owned()),
        palette: Some(HumanoidPalette {
            skin: Some("#e8bea0".to_owned()),
            hair: Some(hair.to_owned()),
            primary: Some(primary.to_owned()),
            secondary: Some(secondary.to_owned()),
            accent: Some(primary.to_owned()),
        }),
        accessories: Vec::new(),
        face_style: Some("minimal".to_owned()),
        content_hash: None,
    };

    let char_a = build_stylized_humanoid(&make_actor("rig_a", "#1d4ed8", "#1e3a8a", "#1e3a8a"))
        .unwrap_or_else(|e| panic!("rig_a: {e}"));
    let char_b = build_stylized_humanoid(&make_actor("rig_b", "#dc2626", "#991b1b", "#7f1d1d"))
        .unwrap_or_else(|e| panic!("rig_b: {e}"));

    let mut assets = GpuAssetBank::new();
    assets.insert_character("rig_a", char_a, None);
    assets.insert_character("rig_b", char_b, None);

    let entity = |id: &str, asset_id: &str, actor_id: &str, x: f32| EntityTransform {
        entity_id: id.to_owned(),
        asset_id: asset_id.to_owned(),
        actor_id: Some(actor_id.to_owned()),
        role: EntityRole::Hero,
        contact_intent: None,
        position: Vec3::new(x, 0.0, 0.0),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
        visible: true,
        teleport: false,
        bone_rotations: BTreeMap::new(),
        expressions: BTreeMap::new(),
        variants: BTreeMap::new(),
    };

    let frame = EvaluatedFrame {
        frame: 0,
        shot_id: "palette_shot".to_owned(),
        local_frame: 0,
        fps: 24,
        resolution: [160, 120],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig {
            preset: LookPreset::ToonEditorial,
            tone_mapping: ToneMapping::Agx,
            outline: OutlineConfig {
                enabled: false,
                width_px: 0.0,
                color: "#0b0d12".to_owned(),
            },
            lighting: LightingPreset::StudioThreePoint,
            background_color: Some("#181c24".to_owned()),
        },
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::from([
            ("a".to_owned(), "#22c55e".to_owned()),
            ("b".to_owned(), "#38bdf8".to_owned()),
        ]),
        entities: BTreeMap::from([
            ("a".to_owned(), entity("a", "rig_a", "actor_a", -0.55)),
            ("b".to_owned(), entity("b", "rig_b", "actor_b", 0.55)),
        ]),
        camera: SolvedCamera {
            mode: CameraMode::Static,
            position: Vec3::new(0.0, 1.0, 3.6),
            target: Vec3::new(0.0, 0.85, 0.0),
            up: Vec3::Y,
            fov_deg: 42.0,
            ortho_height: None,
            depth_range: [0.5, 16.0],
        },
        active_visemes: BTreeMap::new(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 0,
        residuals: Vec::new(),
    };

    let fb = render_3d_passes(&mut ctx, &frame, &assets)
        .unwrap_or_else(|err| panic!("palette render failed: {err}"));

    let mean_rgb = |mask_hex: &str| -> (f64, f64, f64, usize) {
        let target = parse_hex_rgb(mask_hex);
        let mut r = 0.0;
        let mut g = 0.0;
        let mut b = 0.0;
        let mut n = 0usize;
        for (px, mk) in fb
            .beauty_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(fb.mask_rgb.as_chunks::<3>().0.iter())
        {
            if *mk == target {
                r += f64::from(px[0]);
                g += f64::from(px[1]);
                b += f64::from(px[2]);
                n += 1;
            }
        }
        (
            r / n.max(1) as f64,
            g / n.max(1) as f64,
            b / n.max(1) as f64,
            n,
        )
    };

    let (ar, _ag, ab, an) = mean_rgb("#22c55e");
    let (br, _bg, bb, bn) = mean_rgb("#38bdf8");
    assert!(
        an > 200 && bn > 200,
        "expected both actors visible ({an}, {bn})"
    );
    assert!(
        ab > ar * 1.4,
        "blue-palette actor should render strongly blue (mean R={ar:.1}, B={ab:.1})"
    );
    assert!(
        br > bb * 1.4,
        "red-palette actor should render strongly red (mean R={br:.1}, B={bb:.1})"
    );
}
