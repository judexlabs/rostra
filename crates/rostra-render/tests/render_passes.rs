mod common;

use std::collections::BTreeMap;
use std::path::Path;

use glam::Quat;
use rostra_geom::load_puppet_2d;
use rostra_ir::{
    LightingPreset, LookConfig, LookPreset, OutlineConfig, Puppet2dAsset, Puppet2dJoint,
    ToneMapping,
};
use rostra_render::{
    CardTexture, Puppet2dPose, RenderBackend, RenderContext, rasterize_25d_card_texture,
    render_3d_passes,
};

use common::{
    build_frame, build_test_assets, distinct_rgba_count, expected_depth_u16, parse_hex_rgb,
    pixel_rgb, verify_mask_exact, verify_unit_normals,
};

#[test]
fn headless_device_initializes_and_reports_backend() {
    let ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to initialize headless context: {err}"));
    eprintln!(
        "active wgpu adapter: {} (backend: {})",
        ctx.adapter_id,
        ctx.backend.as_str()
    );
    assert!(!ctx.adapter_id.is_empty(), "adapter_id must not be empty");
    assert!(matches!(
        ctx.backend,
        RenderBackend::Hardware | RenderBackend::Software
    ));
    if ctx.backend == RenderBackend::Hardware {
        let strict_ctx = RenderContext::new_headless(true)
            .unwrap_or_else(|err| panic!("strict GPU init failed on hardware host: {err}"));
        assert_eq!(strict_ctx.backend, RenderBackend::Hardware);
    }
}

#[test]
fn toon_clean_editorial_and_minimal_pbr_render_aovs_and_exact_occlusion() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init context: {err}"));
    let assets = build_test_assets();

    let toon_look = LookConfig {
        preset: LookPreset::ToonClean,
        tone_mapping: ToneMapping::Linear,
        outline: OutlineConfig {
            enabled: true,
            width_px: 2.0,
            color: "#111114".to_owned(),
        },
        lighting: LightingPreset::StudioThreePoint,
        background_color: Some("#dbe4f0".to_owned()),
    };
    let editorial_look = LookConfig {
        preset: LookPreset::ToonEditorial,
        ..toon_look.clone()
    };
    let pbr_look = LookConfig {
        preset: LookPreset::MinimalPbr,
        tone_mapping: ToneMapping::Agx,
        outline: OutlineConfig {
            enabled: false,
            width_px: 2.0,
            color: "#111114".to_owned(),
        },
        lighting: LightingPreset::StudioThreePoint,
        background_color: Some("#dbe4f0".to_owned()),
    };

    let frame_narrow = build_frame(toon_look, [1.0, 10.0], BTreeMap::new(), BTreeMap::new());
    let fb_toon = render_3d_passes(&mut ctx, &frame_narrow, &assets)
        .unwrap_or_else(|err| panic!("toon render failed: {err}"));

    assert_eq!(fb_toon.width, 160);
    assert_eq!(fb_toon.height, 120);
    assert_eq!(fb_toon.beauty_rgba.len(), 160 * 120 * 4);
    assert_eq!(fb_toon.depth_u16.len(), 160 * 120);
    assert_eq!(fb_toon.normal_rgb.len(), 160 * 120 * 3);
    assert_eq!(fb_toon.mask_rgb.len(), 160 * 120 * 3);

    assert!(
        distinct_rgba_count(&fb_toon.beauty_rgba) > 12,
        "expected rich shaded toon colors"
    );
    let has_outline_dark = fb_toon
        .beauty_rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px| px[0] < 45 && px[1] < 45 && px[2] < 50);
    assert!(
        has_outline_dark,
        "expected dark Sobel outline pixels in toon-clean beauty output"
    );

    verify_mask_exact(&fb_toon, &frame_narrow);
    verify_unit_normals(&fb_toon);

    // Center pixel hits opaque 2.5D card (z=0.8 -> dist ~ 3.6m from camera z=4.4).
    let (cx, cy) = (80u32, 60u32);
    let card_rgb = parse_hex_rgb(&frame_narrow.mask_colors["card"]);
    let bg_cube_rgb = parse_hex_rgb(&frame_narrow.mask_colors["bg_cube"]);
    assert_eq!(
        pixel_rgb(&fb_toon.mask_rgb, 160, cx, cy),
        card_rgb,
        "center pixel must belong to opaque 2.5D card"
    );
    let card_depth = fb_toon.depth_u16[(cy * 160 + cx) as usize];
    let expected_card_depth = expected_depth_u16(4.4 - 0.8, 1.0, 10.0);
    assert!(
        (card_depth as i32 - expected_card_depth as i32).abs() <= 1200,
        "card depth {card_depth} diverged from linear expected {expected_card_depth}"
    );

    // Transparent region inside the 2.5D card quad footprint reveals bg_cube behind it.
    let (corner_x, corner_y) = (68u32, 60u32);
    assert_eq!(
        pixel_rgb(&fb_toon.mask_rgb, 160, corner_x, corner_y),
        bg_cube_rgb,
        "transparent region inside 2.5D card quad must reveal bg_cube behind it"
    );
    let cube_depth = fb_toon.depth_u16[(corner_y * 160 + corner_x) as usize];
    let expected_cube_depth = expected_depth_u16(4.4 - (-1.0), 1.0, 10.0);
    assert!(
        card_depth > cube_depth && cube_depth > 0,
        "expected monotonic depth order card({card_depth}) > bg_cube({cube_depth}) > bg(0)"
    );
    assert!(
        (cube_depth as i32 - expected_cube_depth as i32).abs() <= 1600,
        "cube depth {cube_depth} diverged from linear expected {expected_cube_depth}"
    );

    // Shot-fixed depth range check: doubling far bound shifts exact linear normalization.
    let frame_wide = build_frame(
        frame_narrow.look.clone(),
        [1.0, 20.0],
        BTreeMap::new(),
        BTreeMap::new(),
    );
    let fb_wide = render_3d_passes(&mut ctx, &frame_wide, &assets)
        .unwrap_or_else(|err| panic!("wide depth render failed: {err}"));
    let card_depth_wide = fb_wide.depth_u16[(cy * 160 + cx) as usize];
    let expected_card_wide = expected_depth_u16(4.4 - 0.8, 1.0, 20.0);
    assert!(
        card_depth_wide > card_depth + 4000,
        "expected fixed depthRange=[1,20] ({card_depth_wide}) > [1,10] ({card_depth})"
    );
    assert!(
        (card_depth_wide as i32 - expected_card_wide as i32).abs() <= 1200,
        "wide card depth {card_depth_wide} diverged from expected {expected_card_wide}"
    );

    let frame_ed = build_frame(
        editorial_look,
        [1.0, 10.0],
        BTreeMap::new(),
        BTreeMap::new(),
    );
    let fb_ed = render_3d_passes(&mut ctx, &frame_ed, &assets)
        .unwrap_or_else(|err| panic!("editorial render failed: {err}"));
    assert!(distinct_rgba_count(&fb_ed.beauty_rgba) > 12);

    let frame_pbr = build_frame(pbr_look, [1.0, 10.0], BTreeMap::new(), BTreeMap::new());
    let fb_pbr = render_3d_passes(&mut ctx, &frame_pbr, &assets)
        .unwrap_or_else(|err| panic!("pbr render failed: {err}"));
    assert!(distinct_rgba_count(&fb_pbr.beauty_rgba) > 12);
    let diff_bytes: usize = fb_toon
        .beauty_rgba
        .iter()
        .zip(&fb_pbr.beauty_rgba)
        .filter(|(a, b)| a.abs_diff(**b) > 8)
        .count();
    assert!(
        diff_bytes > 500,
        "expected toon-clean and minimal-pbr outputs to differ materially (diff_bytes={diff_bytes})"
    );
}

#[test]
fn puppet_2d_card_caches_and_preserves_prebaked_svg_transforms() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init context: {err}"));

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <g id="shifted" data-part="shifted" transform="translate(20, 20)">
            <rect x="0" y="0" width="40" height="40" fill="#ff0000" />
        </g>
        <g id="alt" data-layer="alt">
            <rect x="65" y="65" width="25" height="25" fill="#00ff00" />
        </g>
        <g id="base" data-layer="base">
            <rect x="5" y="65" width="25" height="25" fill="#0000ff" />
        </g>
    </svg>"##;
    let variants = BTreeMap::from([
        ("base".to_owned(), vec!["base".to_owned()]),
        ("alt".to_owned(), vec!["alt".to_owned()]),
    ]);
    let puppet = load_puppet_2d(
        &Puppet2dAsset {
            id: "transform_test".to_owned(),
            svg_path: None,
            inline_svg: Some(svg.to_owned()),
            content_hash: None,
            width_px: Some(100.0),
            height_px: Some(100.0),
            joints: vec![Puppet2dJoint {
                name: "shifted".to_owned(),
                parent: None,
                pivot: [40.0, 40.0],
                min_angle_deg: Some(-90.0),
                max_angle_deg: Some(90.0),
            }],
            variants,
            card_mode: true,
        },
        Path::new("."),
    )
    .unwrap_or_else(|err| panic!("failed to load transform test svg: {err}"));

    let pose_a = Puppet2dPose {
        joint_angles_deg: BTreeMap::new(),
        active_variants: vec!["base".to_owned()],
        slot_variants: BTreeMap::new(),
        resolution_px: [100, 100],
    };
    let card_1: CardTexture = rasterize_25d_card_texture(&mut ctx, &puppet, &pose_a)
        .unwrap_or_else(|err| panic!("card rasterization 1 failed: {err}"));
    let card_2: CardTexture = rasterize_25d_card_texture(&mut ctx, &puppet, &pose_a)
        .unwrap_or_else(|err| panic!("card rasterization 2 failed: {err}"));
    assert_eq!(card_1.cache_key, card_2.cache_key);
    assert_eq!(card_1.rgba8, card_2.rgba8);

    // Pixel (30, 30) must be red (inside [20..60, 20..60]); (70, 50) must be transparent.
    let p_in = ((30 * 100 + 30) * 4) as usize;
    assert!(
        card_1.rgba8[p_in] > 230 && card_1.rgba8[p_in + 1] < 20 && card_1.rgba8[p_in + 3] > 230,
        "expected red at (30,30), got {:?}",
        &card_1.rgba8[p_in..p_in + 4]
    );
    let p_out = ((50 * 100 + 70) * 4) as usize;
    assert!(
        card_1.rgba8[p_out + 3] < 20,
        "expected transparent at (70,50) (no double transform), got {:?}",
        &card_1.rgba8[p_out..p_out + 4]
    );

    let pose_b = Puppet2dPose {
        joint_angles_deg: BTreeMap::from([("shifted".to_owned(), 35.0)]),
        active_variants: vec!["alt".to_owned()],
        slot_variants: BTreeMap::new(),
        resolution_px: [100, 100],
    };
    let card_b = rasterize_25d_card_texture(&mut ctx, &puppet, &pose_b)
        .unwrap_or_else(|err| panic!("card rasterization b failed: {err}"));
    assert_ne!(card_1.cache_key, card_b.cache_key);
    assert_ne!(card_1.rgba8, card_b.rgba8);
}

#[test]
fn skinning_and_morph_targets_change_rendered_pixels() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init context: {err}"));
    let assets = build_test_assets();
    let look = LookConfig::default();

    let rest = build_frame(look.clone(), [1.0, 10.0], BTreeMap::new(), BTreeMap::new());
    let fb_rest = render_3d_passes(&mut ctx, &rest, &assets)
        .unwrap_or_else(|err| panic!("rest render failed: {err}"));

    let bones = BTreeMap::from([
        ("upper_arm_l".to_owned(), Quat::from_rotation_z(1.1)),
        ("upper_arm_r".to_owned(), Quat::from_rotation_z(-1.1)),
    ]);
    let fb_skinned = render_3d_passes(
        &mut ctx,
        &build_frame(look.clone(), [1.0, 10.0], bones, BTreeMap::new()),
        &assets,
    )
    .unwrap_or_else(|err| panic!("skinned render failed: {err}"));

    let changed_mask = fb_rest
        .mask_rgb
        .iter()
        .zip(&fb_skinned.mask_rgb)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed_mask > 50,
        "expected skinning pose to change hero silhouette pixels (changed={changed_mask})"
    );

    let exprs = BTreeMap::from([("aa".to_owned(), 1.0), ("happy".to_owned(), 1.0)]);
    let fb_morphed = render_3d_passes(
        &mut ctx,
        &build_frame(look, [1.0, 10.0], BTreeMap::new(), exprs),
        &assets,
    )
    .unwrap_or_else(|err| panic!("morphed render failed: {err}"));
    let changed_beauty = fb_rest
        .beauty_rgba
        .iter()
        .zip(&fb_morphed.beauty_rgba)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        changed_beauty > 0,
        "expected morph target expressions to change rendered hero beauty pixels"
    );
}
