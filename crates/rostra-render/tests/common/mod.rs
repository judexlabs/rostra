use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use glam::{Quat, Vec3};
use rostra_geom::{build_parametric_3d, build_stylized_humanoid, load_puppet_2d};
use rostra_ir::{
    CameraMode, DEFAULT_PIXELS_PER_UNIT, EntityRole, EntityTransform, EvaluatedFrame, LookConfig,
    MaterialSpec, Parametric3dAsset, PrimitiveKind, Puppet2dAsset, Puppet2dJoint, SolvedCamera,
    StylizedHumanoidAsset,
};
use rostra_render::{FrameBuffers3d, GpuAssetBank};

pub fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let digits = hex.trim_start_matches('#');
    assert_eq!(digits.len(), 6, "expected #rrggbb hex color, got {hex}");
    [
        u8::from_str_radix(&digits[0..2], 16).unwrap_or(0),
        u8::from_str_radix(&digits[2..4], 16).unwrap_or(0),
        u8::from_str_radix(&digits[4..6], 16).unwrap_or(0),
    ]
}

pub fn build_test_assets() -> GpuAssetBank {
    let humanoid = build_stylized_humanoid(&StylizedHumanoidAsset {
        id: "hero_asset".to_owned(),
        height_meters: 1.7,
        head_ratio: Some(0.25),
        body_type: Some("standard".to_owned()),
        hair_preset: None,
        outfit_preset: None,
        palette: None,
        accessories: Vec::new(),
        face_style: None,
        content_hash: None,
    })
    .unwrap_or_else(|err| panic!("failed to build humanoid: {err}"));

    let prop_box = build_parametric_3d(&Parametric3dAsset {
        id: "prop_asset".to_owned(),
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
        material: Some(MaterialSpec {
            color: Some("#3b82f6".to_owned()),
            metallic: Some(0.85),
            roughness: Some(0.25),
            emissive: None,
        }),
        closed: Some(true),
        missing_faces: Vec::new(),
        outward_winding: Some(true),
        content_hash: None,
    })
    .unwrap_or_else(|err| panic!("failed to build prop box: {err}"));

    let bg_cube = build_parametric_3d(&Parametric3dAsset {
        id: "bg_cube_asset".to_owned(),
        primitive: Some(PrimitiveKind::Box),
        size: Some([1.4, 1.4, 0.4]),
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
            color: Some("#10b981".to_owned()),
            metallic: Some(0.1),
            roughness: Some(0.6),
            emissive: None,
        }),
        closed: Some(true),
        missing_faces: Vec::new(),
        outward_winding: Some(true),
        content_hash: None,
    })
    .unwrap_or_else(|err| panic!("failed to build bg cube: {err}"));

    // Transparent 120x120 SVG with an opaque central stripe leaving corners transparent
    // so the background cube peeks through the card's transparent corners while occluded at center.
    let card_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120">
        <g id="card_body" data-part="body">
            <rect x="40" y="20" width="40" height="80" fill="#f59e0b" />
        </g>
        <g id="badge_a" data-layer="badge_a">
            <circle cx="60" cy="60" r="14" fill="#ef4444" />
        </g>
        <g id="badge_b" data-layer="badge_b">
            <rect x="46" y="46" width="28" height="28" fill="#14b8a6" />
        </g>
    </svg>"##;

    let mut variants = BTreeMap::new();
    variants.insert("a".to_owned(), vec!["badge_a".to_owned()]);
    variants.insert("b".to_owned(), vec!["badge_b".to_owned()]);

    let puppet = load_puppet_2d(
        &Puppet2dAsset {
            id: "card_asset".to_owned(),
            svg_path: None,
            inline_svg: Some(card_svg.to_owned()),
            content_hash: None,
            width_px: Some(120.0),
            height_px: Some(120.0),
            joints: vec![Puppet2dJoint {
                name: "body".to_owned(),
                parent: None,
                pivot: [60.0, 100.0],
                min_angle_deg: Some(-45.0),
                max_angle_deg: Some(45.0),
            }],
            variants,
            card_mode: true,
        },
        Path::new("."),
    )
    .unwrap_or_else(|err| panic!("failed to load puppet: {err}"));

    let mut bank = GpuAssetBank::new();
    bank.insert_character("hero_asset", humanoid, None);
    bank.insert_mesh("prop_asset", prop_box.mesh, prop_box.material);
    bank.insert_mesh("bg_cube_asset", bg_cube.mesh, bg_cube.material);
    bank.insert_puppet_2d("card_asset", puppet);
    bank
}

pub fn build_frame(
    look: LookConfig,
    depth_range: [f32; 2],
    hero_bones: BTreeMap<String, Quat>,
    hero_expressions: BTreeMap<String, f32>,
) -> EvaluatedFrame {
    let mut entities = BTreeMap::new();
    entities.insert(
        "hero".to_owned(),
        EntityTransform {
            entity_id: "hero".to_owned(),
            asset_id: "hero_asset".to_owned(),
            actor_id: Some("alice".to_owned()),
            role: EntityRole::Hero,
            contact_intent: None,
            position: Vec3::new(-1.15, 0.0, 0.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            visible: true,
            teleport: false,
            bone_rotations: hero_bones,
            expressions: hero_expressions,
            variants: BTreeMap::new(),
        },
    );
    entities.insert(
        "prop".to_owned(),
        EntityTransform {
            entity_id: "prop".to_owned(),
            asset_id: "prop_asset".to_owned(),
            actor_id: None,
            role: EntityRole::Prop,
            contact_intent: None,
            position: Vec3::new(1.15, 0.65, 0.2),
            rotation: Quat::from_rotation_y(0.45),
            scale: Vec3::ONE,
            visible: true,
            teleport: false,
            bone_rotations: BTreeMap::new(),
            expressions: BTreeMap::new(),
            variants: BTreeMap::new(),
        },
    );
    entities.insert(
        "card".to_owned(),
        EntityTransform {
            entity_id: "card".to_owned(),
            asset_id: "card_asset".to_owned(),
            actor_id: None,
            role: EntityRole::Prop,
            contact_intent: None,
            position: Vec3::new(0.0, 0.85, 0.8),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            visible: true,
            teleport: false,
            bone_rotations: BTreeMap::new(),
            expressions: BTreeMap::new(),
            variants: BTreeMap::from([("badge".to_owned(), "a".to_owned())]),
        },
    );
    entities.insert(
        "bg_cube".to_owned(),
        EntityTransform {
            entity_id: "bg_cube".to_owned(),
            asset_id: "bg_cube_asset".to_owned(),
            actor_id: None,
            role: EntityRole::Prop,
            contact_intent: None,
            position: Vec3::new(0.0, 0.85, -1.2),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            visible: true,
            teleport: false,
            bone_rotations: BTreeMap::new(),
            expressions: BTreeMap::new(),
            variants: BTreeMap::new(),
        },
    );

    let mask_colors = BTreeMap::from([
        ("hero".to_owned(), "#e04f3e".to_owned()),
        ("prop".to_owned(), "#2563eb".to_owned()),
        ("card".to_owned(), "#eab308".to_owned()),
        ("bg_cube".to_owned(), "#22c55e".to_owned()),
    ]);

    EvaluatedFrame {
        frame: 0,
        shot_id: "shot_1".to_owned(),
        local_frame: 0,
        fps: 30,
        resolution: [160, 120],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look,
        asset_hashes: BTreeMap::new(),
        mask_colors,
        entities,
        camera: SolvedCamera {
            mode: CameraMode::Static,
            position: Vec3::new(0.0, 0.9, 4.4),
            target: Vec3::new(0.0, 0.85, 0.0),
            up: Vec3::Y,
            fov_deg: 42.0,
            ortho_height: None,
            depth_range,
        },
        active_visemes: BTreeMap::new(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 42,
        residuals: Vec::new(),
    }
}

pub fn pixel_rgb(buf: &[u8], w: u32, x: u32, y: u32) -> [u8; 3] {
    let idx = ((y * w + x) * 3) as usize;
    [buf[idx], buf[idx + 1], buf[idx + 2]]
}

pub fn distinct_rgba_count(buf: &[u8]) -> usize {
    let mut set = BTreeSet::new();
    for px in buf.as_chunks::<4>().0 {
        set.insert(*px);
    }
    set.len()
}

pub fn expected_depth_u16(dist_m: f32, near: f32, far: f32) -> u16 {
    let t = ((dist_m - near) / (far - near)).clamp(0.0, 1.0);
    ((1.0 - t) * 65535.0).round() as u16
}

pub fn verify_mask_exact(fb: &FrameBuffers3d, frame: &EvaluatedFrame) {
    let mut allowed: BTreeSet<[u8; 3]> = BTreeSet::new();
    allowed.insert([0, 0, 0]);
    for hex in frame.mask_colors.values() {
        allowed.insert(parse_hex_rgb(hex));
    }
    let mut seen: BTreeSet<[u8; 3]> = BTreeSet::new();
    for px in fb.mask_rgb.as_chunks::<3>().0 {
        let rgb = *px;
        assert!(
            allowed.contains(&rgb),
            "anti-aliased or unexpected mask pixel {rgb:?}; allowed set: {allowed:?}"
        );
        seen.insert(rgb);
    }
    for color in &allowed {
        assert!(
            seen.contains(color),
            "expected mask color {color:?} missing from mask buffer; seen: {seen:?}"
        );
    }
}

pub fn verify_unit_normals(fb: &FrameBuffers3d) {
    let mut fg_count = 0usize;
    for (n_px, m_px) in fb
        .normal_rgb
        .as_chunks::<3>()
        .0
        .iter()
        .zip(fb.mask_rgb.as_chunks::<3>().0.iter())
    {
        let n = Vec3::new(
            (n_px[0] as f32 / 255.0) * 2.0 - 1.0,
            (n_px[1] as f32 / 255.0) * 2.0 - 1.0,
            (n_px[2] as f32 / 255.0) * 2.0 - 1.0,
        );
        let len = n.length();
        assert!(
            (0.92..=1.08).contains(&len),
            "normal pixel {n_px:?} is not unit length (len={len}, mask={m_px:?})"
        );
        if *m_px != [0, 0, 0] {
            fg_count += 1;
        }
    }
    assert!(fg_count > 100, "expected foreground geometry in scene");
}
