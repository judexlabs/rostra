#[path = "common/pipeline_helpers.rs"]
mod helpers;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::{Quat, Vec3};
use helpers::{
    build_bounds_bank, build_gpu_assets, build_two_shot_scene, cleanup_dir, make_temp_dir,
};
use rostra_geom::{FontRegistry, load_puppet_2d};
use rostra_ir::{
    CameraMode, DEFAULT_PIXELS_PER_UNIT, EntityRole, EntityTransform, EvaluatedFrame, LookConfig,
    Puppet2dAsset, SolvedCamera, TypographyAsset, evaluate_timeline,
};
use rostra_render::{
    Evaluated2dLayer, FrameBuffers3d, InspectViewMode, Puppet2dPose, RenderContext, TypographyItem,
    Vector2dItem, composite_2d_pass, compute_rendered_frame_metrics,
    render_inspect_snapshots_with_assets,
};

#[test]
fn composite_2d_overlay_above_256px_uses_non_aa_mask_and_inspect_4view() {
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));
    let (w, h) = (320u32, 280u32);
    let bg_beauty = [20u8, 24, 32, 255].repeat((w * h) as usize);
    let mut base = FrameBuffers3d {
        width: w,
        height: h,
        beauty_rgba: bg_beauty.clone(),
        depth_u16: vec![0; (w * h) as usize],
        normal_rgb: [128u8, 128, 255].repeat((w * h) as usize),
        mask_rgb: vec![0; (w * h * 3) as usize],
        depth_range: [0.1, 20.0],
        backend: ctx.backend,
        adapter_id: ctx.adapter_id.clone(),
    };
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <g id="grp" data-part="grp" opacity="0.8" transform="translate(10, 10)">
            <rect x="0" y="0" width="80" height="80" fill="#ff3300" />
        </g>
    </svg>"##;
    let puppet = load_puppet_2d(
        &Puppet2dAsset {
            id: "p2d".to_owned(),
            svg_path: None,
            inline_svg: Some(svg.to_owned()),
            content_hash: None,
            width_px: Some(100.0),
            height_px: Some(100.0),
            joints: Vec::new(),
            variants: BTreeMap::new(),
            card_mode: false,
        },
        Path::new("."),
    )
    .unwrap_or_else(|e| panic!("puppet load failed: {e}"));

    let layer = Evaluated2dLayer {
        puppets: vec![Vector2dItem {
            entity_id: "p2d_ent".to_owned(),
            scene: puppet,
            position_px: [160.0, 140.0],
            scale: [1.0, 1.0],
            rotation_deg: 0.0,
            pose: Puppet2dPose::default(),
            mask_color_hex: Some("#22cc88".to_owned()),
            visible: true,
        }],
        vectors: Vec::new(),
        typography: vec![TypographyItem {
            entity_id: "cap".to_owned(),
            asset: TypographyAsset {
                id: "cap_a".to_owned(),
                text: "ROSTRA".to_owned(),
                font_family: None,
                font_path: None,
                font_size_px: Some(24.0),
                color: Some("#ffffff".to_owned()),
                backing_color: Some("#111827ee".to_owned()),
                card_mode: false,
                content_hash: None,
            },
            position_px: [160.0, 240.0],
            max_width_px: 240.0,
            mask_color_hex: None,
            visible: true,
        }],
        base_dir: PathBuf::from("."),
        font_dirs: Vec::new(),
        strict_env: false,
    };

    composite_2d_pass(&mut ctx, &mut base, &layer, &FontRegistry::new(&[]))
        .unwrap_or_else(|e| panic!("composite_2d_pass failed: {e}"));

    let expected = [0x22u8, 0xcc, 0x88];
    let mut hit_count = 0usize;
    for px in base.mask_rgb.as_chunks::<3>().0 {
        assert!(
            *px == [0, 0, 0] || *px == expected,
            "unexpected AA mask pixel {px:?}"
        );
        if *px == expected {
            hit_count += 1;
        }
    }
    assert!(hit_count > 1000, "expected solid non-AA 2D mask coverage");

    let cap_start = (225 * w as usize) * 4;
    let cap_end = (260 * w as usize) * 4;
    assert_ne!(
        &base.beauty_rgba[cap_start..cap_end],
        &bg_beauty[cap_start..cap_end],
        "expected visible typography pixels in caption region"
    );

    let tmp = make_temp_dir("inspect_4view");
    let scene = build_two_shot_scene("#2563eb", &tmp.join("cp"), &tmp.join("out.png"));
    let timeline = evaluate_timeline(&scene, &build_bounds_bank(&scene))
        .unwrap_or_else(|e| panic!("timeline failed: {e}"));
    let assets = build_gpu_assets(&scene);
    let report = render_inspect_snapshots_with_assets(
        &mut ctx,
        &timeline,
        &assets,
        &[0],
        InspectViewMode::FourView,
        &tmp.join("inspect"),
    )
    .unwrap_or_else(|e| panic!("inspect failed: {e}"));
    assert_eq!(report.frames.len(), 1);
    assert!(tmp.join("inspect/frame_000000_4view.png").is_file());
    assert!(tmp.join("inspect/inspect-report.json").is_file());

    let dummy_frame = EvaluatedFrame {
        frame: 0,
        shot_id: "s1".to_owned(),
        local_frame: 0,
        fps: 30,
        resolution: [w, h],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig::default(),
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::from([("p2d_ent".to_owned(), "#22cc88".to_owned())]),
        entities: BTreeMap::from([(
            "p2d_ent".to_owned(),
            EntityTransform {
                entity_id: "p2d_ent".to_owned(),
                asset_id: "p2d".to_owned(),
                actor_id: None,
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
            mode: CameraMode::Orthographic,
            position: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_deg: 45.0,
            ortho_height: Some(2.8),
            depth_range: [0.1, 20.0],
        },
        active_visemes: BTreeMap::new(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 1,
        residuals: Vec::new(),
    };
    let stats =
        compute_rendered_frame_metrics(&dummy_frame, &base.beauty_rgba, &base.mask_rgb, None);
    assert!(stats.mask_visibility["p2d_ent"] > 0.5);
    cleanup_dir(&tmp);
}
