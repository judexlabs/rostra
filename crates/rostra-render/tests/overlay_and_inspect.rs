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
    AssetSpec, CameraMode, CameraSpec, CaptionCue, DEFAULT_PIXELS_PER_UNIT, Easing, EntityRole,
    EntityTransform, EvaluatedFrame, LookConfig, OutputsSpec, ProfileId, ProjectSpec,
    Puppet2dAsset, SCHEMA_VERSION, SceneIr, ShotSpec, SolvedCamera, StageEntry, TypographyAsset,
    evaluate_timeline,
};
use rostra_render::{
    Evaluated2dLayer, FrameBuffers3d, GpuAssetBank, InspectViewMode, Puppet2dPose, RenderContext,
    TypographyItem, Vector2dItem, build_evaluated_2d_layer, composite_2d_pass,
    compute_rendered_frame_metrics, compute_rendered_frame_metrics_with_layer,
    project_pose_body18_with_assets, rasterize_25d_card_texture,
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

#[test]
fn puppet_2d_slot_variants_switch_pixels_in_2d_and_25d_card_modes() {
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80" viewBox="0 0 80 80">
        <g id="badge_a" data-layer="badge_a"><rect x="10" y="10" width="60" height="60" fill="#ff0000" /></g>
        <g id="badge_b" data-layer="badge_b"><rect x="10" y="10" width="60" height="60" fill="#0000ff" /></g>
    </svg>"##;
    let load = |card_mode: bool| {
        load_puppet_2d(
            &Puppet2dAsset {
                id: "slot_card".to_owned(),
                svg_path: None,
                inline_svg: Some(svg.to_owned()),
                content_hash: None,
                width_px: Some(80.0),
                height_px: Some(80.0),
                joints: Vec::new(),
                variants: BTreeMap::from([(
                    "badge".to_owned(),
                    vec!["badge_a".to_owned(), "badge_b".to_owned()],
                )]),
                card_mode,
            },
            Path::new("."),
        )
        .unwrap_or_else(|e| panic!("puppet load failed: {e}"))
    };

    // 2.5D card mode (RF-2: cache key must vary by slot_variants)
    let card_puppet = load(true);
    let pose_a = Puppet2dPose {
        slot_variants: BTreeMap::from([("badge".to_owned(), "badge_a".to_owned())]),
        resolution_px: [80, 80],
        ..Puppet2dPose::default()
    };
    let pose_b = Puppet2dPose {
        slot_variants: BTreeMap::from([("badge".to_owned(), "badge_b".to_owned())]),
        resolution_px: [80, 80],
        ..Puppet2dPose::default()
    };
    let tex_a = rasterize_25d_card_texture(&mut ctx, &card_puppet, &pose_a)
        .unwrap_or_else(|e| panic!("card a: {e}"));
    let tex_b = rasterize_25d_card_texture(&mut ctx, &card_puppet, &pose_b)
        .unwrap_or_else(|e| panic!("card b: {e}"));
    assert_ne!(
        tex_a.cache_key, tex_b.cache_key,
        "slot_variants must affect card cache_key"
    );
    let c = ((40 * 80 + 40) * 4) as usize;
    assert!(
        tex_a.rgba8[c] > 200 && tex_a.rgba8[c + 2] < 30,
        "frame 0 card must be red: {:?}",
        &tex_a.rgba8[c..c + 4]
    );
    assert!(
        tex_b.rgba8[c + 2] > 200 && tex_b.rgba8[c] < 30,
        "frame 1 card must be blue: {:?}",
        &tex_b.rgba8[c..c + 4]
    );

    // Pure 2D Pass 3 overlay mode
    let overlay_puppet = load(false);
    let mut render_overlay = |pose: Puppet2dPose| -> [u8; 4] {
        let mut fb = FrameBuffers3d {
            width: 80,
            height: 80,
            beauty_rgba: [0u8, 0, 0, 255].repeat(80 * 80),
            depth_u16: vec![0; 80 * 80],
            normal_rgb: [128u8, 128, 255].repeat(80 * 80),
            mask_rgb: vec![0; 80 * 80 * 3],
            depth_range: [0.1, 20.0],
            backend: ctx.backend,
            adapter_id: ctx.adapter_id.clone(),
        };
        let layer = Evaluated2dLayer {
            puppets: vec![Vector2dItem {
                entity_id: "card_ent".to_owned(),
                scene: overlay_puppet.clone(),
                position_px: [40.0, 40.0],
                scale: [1.0, 1.0],
                rotation_deg: 0.0,
                pose,
                mask_color_hex: None,
                visible: true,
            }],
            vectors: Vec::new(),
            typography: Vec::new(),
            base_dir: PathBuf::from("."),
            font_dirs: Vec::new(),
            strict_env: false,
        };
        composite_2d_pass(&mut ctx, &mut fb, &layer, &FontRegistry::new(&[]))
            .unwrap_or_else(|e| panic!("composite failed: {e}"));
        [
            fb.beauty_rgba[c],
            fb.beauty_rgba[c + 1],
            fb.beauty_rgba[c + 2],
            fb.beauty_rgba[c + 3],
        ]
    };
    let px_a = render_overlay(pose_a);
    let px_b = render_overlay(pose_b);
    assert!(
        px_a[0] > 200 && px_a[2] < 30,
        "frame 0 overlay must be red: {px_a:?}"
    );
    assert!(
        px_b[2] > 200 && px_b[0] < 30,
        "frame 1 overlay must be blue: {px_b:?}"
    );
}

#[test]
fn animated_puppet_2d_emits_zero_body18_actors() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80" viewBox="0 0 80 80">
        <g id="arm_l" data-part="arm_l"><rect x="10" y="10" width="20" height="40" fill="#22c55e" /></g>
    </svg>"##;
    let puppet = load_puppet_2d(
        &Puppet2dAsset {
            id: "arm_puppet".to_owned(),
            svg_path: None,
            inline_svg: Some(svg.to_owned()),
            content_hash: None,
            width_px: Some(80.0),
            height_px: Some(80.0),
            joints: Vec::new(),
            variants: BTreeMap::new(),
            card_mode: false,
        },
        Path::new("."),
    )
    .unwrap_or_else(|e| panic!("puppet load failed: {e}"));
    let mut assets = GpuAssetBank::new();
    assets.insert_puppet_2d("arm_puppet", puppet);

    let frame = EvaluatedFrame {
        frame: 0,
        shot_id: "s1".to_owned(),
        local_frame: 0,
        fps: 24,
        resolution: [160, 120],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig::default(),
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::new(),
        entities: BTreeMap::from([(
            "puppet_ent".to_owned(),
            EntityTransform {
                entity_id: "puppet_ent".to_owned(),
                asset_id: "arm_puppet".to_owned(),
                actor_id: None,
                role: EntityRole::Hero,
                contact_intent: None,
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
                visible: true,
                teleport: false,
                bone_rotations: BTreeMap::from([("arm_l".to_owned(), Quat::from_rotation_z(0.5))]),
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
            ortho_height: Some(2.0),
            depth_range: [0.1, 20.0],
        },
        active_visemes: BTreeMap::new(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 0,
        residuals: Vec::new(),
    };

    let pose = project_pose_body18_with_assets(&frame, &assets, 160, 120);
    assert!(
        pose.actors.is_empty(),
        "animated 2D puppet must not emit phantom 3D BODY_18 actors: {:?}",
        pose.actors
    );
}

#[test]
fn vector_2d_backdrop_draws_behind_puppet_2d_hero() {
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));
    let load_rect = |id: &str, size: u32, fill: &str| {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}"><rect x="0" y="0" width="{size}" height="{size}" fill="{fill}" /></svg>"##
        );
        load_puppet_2d(
            &Puppet2dAsset {
                id: id.to_owned(),
                svg_path: None,
                inline_svg: Some(svg),
                content_hash: None,
                width_px: Some(size as f32),
                height_px: Some(size as f32),
                joints: Vec::new(),
                variants: BTreeMap::new(),
                card_mode: false,
            },
            Path::new("."),
        )
        .unwrap_or_else(|e| panic!("load failed: {e}"))
    };
    let bg_vec = load_rect("bg_vec", 120, "#00ff00");
    let hero_puppet = load_rect("hero_p", 60, "#ff0000");

    let mut assets = GpuAssetBank::new();
    assets.insert_puppet_2d("hero_p", hero_puppet);
    let vector_scenes = BTreeMap::from([("bg_vec".to_owned(), bg_vec)]);

    let scene = SceneIr {
        schema_version: SCHEMA_VERSION.to_owned(),
        project: ProjectSpec {
            name: "order-test".to_owned(),
            profile: ProfileId::Cinematic16x9,
            seed: 1,
            fps: 24,
            resolution: [160, 120],
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            audio_track: None,
            font_dirs: Vec::new(),
        },
        look: LookConfig::default(),
        assets: Vec::new(),
        cast: Vec::new(),
        constraints: Vec::new(),
        shots: Vec::new(),
        outputs: OutputsSpec::default(),
        exempt_pairs: Vec::new(),
    };

    let make_ent = |id: &str, asset_id: &str, role: EntityRole| EntityTransform {
        entity_id: id.to_owned(),
        asset_id: asset_id.to_owned(),
        actor_id: None,
        role,
        contact_intent: None,
        position: Vec3::ZERO,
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
        shot_id: "s1".to_owned(),
        local_frame: 0,
        fps: 24,
        resolution: [160, 120],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig::default(),
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::new(),
        entities: BTreeMap::from([
            (
                "a_bg".to_owned(),
                make_ent("a_bg", "bg_vec", EntityRole::Background),
            ),
            (
                "b_hero".to_owned(),
                make_ent("b_hero", "hero_p", EntityRole::Hero),
            ),
        ]),
        camera: SolvedCamera {
            mode: CameraMode::Orthographic,
            position: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_deg: 45.0,
            ortho_height: Some(1.2),
            depth_range: [0.1, 20.0],
        },
        active_visemes: BTreeMap::new(),
        active_captions: Vec::new(),
        active_actions: BTreeMap::new(),
        noise_seed: 0,
        residuals: Vec::new(),
    };

    let layer = build_evaluated_2d_layer(
        &frame,
        &scene,
        &assets,
        &vector_scenes,
        Path::new("."),
        &[],
        false,
    );
    let mut fb = FrameBuffers3d {
        width: 160,
        height: 120,
        beauty_rgba: [10u8, 10, 10, 255].repeat(160 * 120),
        depth_u16: vec![0; 160 * 120],
        normal_rgb: [128u8, 128, 255].repeat(160 * 120),
        mask_rgb: vec![0; 160 * 120 * 3],
        depth_range: [0.1, 20.0],
        backend: ctx.backend,
        adapter_id: ctx.adapter_id.clone(),
    };
    composite_2d_pass(&mut ctx, &mut fb, &layer, &FontRegistry::new(&[]))
        .unwrap_or_else(|e| panic!("composite failed: {e}"));

    let center = (60 * 160 + 80) * 4;
    let px = &fb.beauty_rgba[center..center + 4];
    assert!(
        px[0] > 200 && px[1] < 40,
        "hero puppet (red) must draw above vector_2d background (green), got {px:?}"
    );
}

#[test]
fn short_vertical_caption_clears_bottom_20_percent_and_metrics_samples_matching_band() {
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));
    let (w, h) = (540u32, 960u32);
    let typo_asset = TypographyAsset {
        id: "cap_vert".to_owned(),
        text: "Short Vertical Safe Margin Check".to_owned(),
        font_family: None,
        font_path: None,
        font_size_px: Some(28.0),
        color: Some("#ffffff".to_owned()),
        backing_color: Some("#0f172af0".to_owned()),
        card_mode: false,
        content_hash: None,
    };
    let scene = SceneIr {
        schema_version: SCHEMA_VERSION.to_owned(),
        project: ProjectSpec {
            name: "vert-caption-test".to_owned(),
            profile: ProfileId::ShortVertical,
            seed: 1,
            fps: 30,
            resolution: [w, h],
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            audio_track: None,
            font_dirs: Vec::new(),
        },
        look: LookConfig::default(),
        assets: vec![AssetSpec::Typography(typo_asset)],
        cast: Vec::new(),
        constraints: Vec::new(),
        shots: vec![ShotSpec {
            id: "s1".to_owned(),
            duration_frames: Some(1),
            audio_cue_start_ms: None,
            audio_cue_end_ms: None,
            scale: None,
            primary_subject: None,
            allow_axis_cross: false,
            camera: CameraSpec {
                mode: CameraMode::Orthographic,
                position: [0.0, 0.0, 5.0],
                target: [0.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                fov_deg: 45.0,
                depth_range: Some([0.1, 20.0]),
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
                ortho_height: Some(9.6),
                keyframes: Vec::new(),
            },
            stage: Vec::<StageEntry>::new(),
            exempt_pairs: Vec::new(),
            captions: vec![CaptionCue {
                text: "Short Vertical Safe Margin Check".to_owned(),
                start_frame: 0,
                end_frame: 1,
                asset_id: Some("cap_vert".to_owned()),
            }],
        }],
        outputs: OutputsSpec::default(),
        exempt_pairs: Vec::new(),
    };
    let frame = EvaluatedFrame {
        frame: 0,
        shot_id: "s1".to_owned(),
        local_frame: 0,
        fps: 30,
        resolution: [w, h],
        pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
        look: LookConfig::default(),
        asset_hashes: BTreeMap::new(),
        mask_colors: BTreeMap::new(),
        entities: BTreeMap::new(),
        camera: SolvedCamera {
            mode: CameraMode::Orthographic,
            position: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_deg: 45.0,
            ortho_height: Some(9.6),
            depth_range: [0.1, 20.0],
        },
        active_visemes: BTreeMap::new(),
        active_captions: vec![CaptionCue {
            text: "Short Vertical Safe Margin Check".to_owned(),
            start_frame: 0,
            end_frame: 1,
            asset_id: Some("cap_vert".to_owned()),
        }],
        active_actions: BTreeMap::new(),
        noise_seed: 0,
        residuals: Vec::new(),
    };
    let layer = build_evaluated_2d_layer(
        &frame,
        &scene,
        &GpuAssetBank::new(),
        &BTreeMap::new(),
        Path::new("."),
        &[],
        false,
    );
    assert_eq!(layer.typography.len(), 1);
    assert!(
        layer.typography[0].position_px[1] <= (h as f32) * 0.78,
        "caption y={} must clear bottom 20% margin",
        layer.typography[0].position_px[1]
    );

    let bg_px = [0xf8u8, 0xfa, 0xfc, 0xff];
    let mut fb = FrameBuffers3d {
        width: w,
        height: h,
        beauty_rgba: bg_px.repeat((w * h) as usize),
        depth_u16: vec![0; (w * h) as usize],
        normal_rgb: [128u8, 128, 255].repeat((w * h) as usize),
        mask_rgb: vec![0; (w * h * 3) as usize],
        depth_range: [0.1, 20.0],
        backend: ctx.backend,
        adapter_id: ctx.adapter_id.clone(),
    };
    composite_2d_pass(&mut ctx, &mut fb, &layer, &FontRegistry::new(&[]))
        .unwrap_or_else(|e| panic!("composite failed: {e}"));

    let unsafe_off = (((h as f32 * 0.90) as usize) * w as usize + (w as usize / 2)) * 4;
    assert_eq!(
        &fb.beauty_rgba[unsafe_off..unsafe_off + 4],
        &bg_px,
        "bottom 20% unsafe zone must stay untouched"
    );

    let stats = compute_rendered_frame_metrics_with_layer(
        &frame,
        &fb.beauty_rgba,
        &fb.mask_rgb,
        None,
        Some(&layer),
    );
    assert_eq!(stats.contrast_samples.len(), 1);
    assert!(
        stats.contrast_samples[0].contrast_ratio >= 4.5,
        "caption contrast ratio must be >= 4.5, got {:?}",
        stats.contrast_samples[0]
    );
}
