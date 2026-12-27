use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use glam::{Quat, Vec3};
use image::{ImageDecoder, codecs::png::PngDecoder};
use rostra_geom::{ResolvedAssetBank, build_stylized_humanoid, load_puppet_2d};
use rostra_ir::{
    AssetSpec, BeautyOutput, CameraMode, CameraSpec, ControlPackOutput, DEFAULT_PIXELS_PER_UNIT,
    Easing, EntityRole, EntityTransform, EvaluatedFrame, LookConfig, OutputsSpec, ProfileId,
    ProjectSpec, Puppet2dAsset, SceneIr, ShotSpec, SolvedCamera, StageEntry, StylizedHumanoidAsset,
    Vector2dAsset, evaluate_timeline,
};
use rostra_render::{
    CachedFrame, CameraFrameRecord, GpuAssetBank, PoseFrameRecord, RenderContext, RenderError,
    RenderRequest, build_ffmpeg_args, project_pose_body18_with_assets, render_sequence,
    store_cached_frame, video_codec_for_path,
};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn make_temp_dir(label: &str) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "rostra_render_fix_{}_{}_{}",
        std::process::id(),
        seq,
        label
    ));
    let _ignored = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir failed: {e}"));
    dir
}

fn cleanup_dir(dir: &Path) {
    let _ignored = fs::remove_dir_all(dir);
}

fn make_humanoid_spec(id: &str) -> StylizedHumanoidAsset {
    StylizedHumanoidAsset {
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
    }
}

fn build_vector_gpu_assets(scene: &SceneIr, base_dir: &Path) -> GpuAssetBank {
    let mut bank = GpuAssetBank::new();
    for asset in &scene.assets {
        if let AssetSpec::Vector2d(v) = asset {
            let p = load_puppet_2d(
                &Puppet2dAsset {
                    id: v.id.clone(),
                    svg_path: v.svg_path.clone(),
                    inline_svg: v.inline_svg.clone(),
                    content_hash: v.content_hash.clone(),
                    width_px: v.width_px,
                    height_px: v.height_px,
                    joints: Vec::new(),
                    variants: BTreeMap::new(),
                    card_mode: v.card_mode,
                },
                base_dir,
            )
            .unwrap_or_else(|e| panic!("load vector failed: {e}"));
            bank.insert_puppet_2d(v.id.clone(), p);
        }
    }
    bank
}

fn build_behind_camera_vector_scene(
    include_vector: bool,
    vec_z: f32,
    cp_dir: &Path,
    out_path: &Path,
) -> SceneIr {
    let mut stage = Vec::new();
    let mut assets = Vec::new();
    if include_vector {
        assets.push(AssetSpec::Vector2d(Vector2dAsset {
            id: "behind_vec".to_owned(),
            svg_path: None,
            inline_svg: Some(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120">
                    <rect x="0" y="0" width="120" height="120" fill="#ff0000" />
                </svg>"##
                    .to_owned(),
            ),
            content_hash: None,
            color: None,
            width_px: Some(120.0),
            height_px: Some(120.0),
            card_mode: false,
        }));
        stage.push(StageEntry {
            entity_id: "vec_ent".to_owned(),
            actor_id: None,
            asset_id: Some("behind_vec".to_owned()),
            height_meters: None,
            mask_color_hex: Some("#00ff88".to_owned()),
            costume_id: None,
            role: Some(EntityRole::Prop),
            contact_intent: None,
            position: [0.0, 0.0, vec_z],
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
        });
    }

    SceneIr {
        schema_version: "1.0".to_owned(),
        project: ProjectSpec {
            name: "behind-camera-test".to_owned(),
            profile: ProfileId::ControlPack,
            seed: 1,
            fps: 30,
            resolution: [120, 90],
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            audio_track: None,
            font_dirs: Vec::new(),
        },
        look: LookConfig::default(),
        assets,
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
                mode: CameraMode::Static,
                position: [0.0, 0.0, 4.0],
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
                ortho_height: None,
                keyframes: Vec::new(),
            },
            stage,
            exempt_pairs: Vec::new(),
            captions: Vec::new(),
        }],
        outputs: OutputsSpec {
            beauty: BeautyOutput {
                format: "png".to_owned(),
                path: out_path.display().to_string(),
            },
            control_pack: ControlPackOutput {
                enabled: true,
                dir: cp_dir.display().to_string(),
                channels: vec!["mask".to_owned()],
            },
        },
        exempt_pairs: Vec::new(),
    }
}

#[test]
fn pure_2d_vector_behind_camera_is_culled() {
    let tmp = make_temp_dir("behind_cam_2d");
    let cache_dir = tmp.join("cache");
    let cp_behind = tmp.join("cp_behind");
    let cp_front = tmp.join("cp_front");
    let out_png = tmp.join("out.png");
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));

    // Camera is at +Z=4 looking at origin; +Z=10 is behind the camera (clip.w < 0).
    let scene_behind = build_behind_camera_vector_scene(true, 10.0, &cp_behind, &out_png);
    let timeline_behind = evaluate_timeline(&scene_behind, &ResolvedAssetBank::default())
        .unwrap_or_else(|e| panic!("timeline failed: {e}"));
    let assets_behind = build_vector_gpu_assets(&scene_behind, &tmp);
    render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene_behind,
            timeline: &timeline_behind,
            assets: &assets_behind,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &out_png,
            control_pack_dir: Some(&cp_behind),
            cache_dir: &cache_dir,
            only_frames: None,
            no_cache: true,
            strict_env: false,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: false,
        },
    )
    .unwrap_or_else(|e| panic!("behind render failed: {e}"));

    let mask_dec = PngDecoder::new(std::io::BufReader::new(
        std::fs::File::open(cp_behind.join("mask/000001.png"))
            .unwrap_or_else(|e| panic!("open mask: {e}")),
    ))
    .unwrap_or_else(|e| panic!("decode mask: {e}"));
    let mut mask_buf = vec![0u8; mask_dec.total_bytes() as usize];
    mask_dec
        .read_image(&mut mask_buf)
        .unwrap_or_else(|e| panic!("read mask: {e}"));
    assert!(
        mask_buf.iter().all(|&b| b == 0),
        "behind-camera pure-2D vector must be culled and paint zero mask pixels"
    );

    // Sanity check: same vector in front of the camera (Z=0) IS rendered.
    let scene_front = build_behind_camera_vector_scene(true, 0.0, &cp_front, &out_png);
    let timeline_front = evaluate_timeline(&scene_front, &ResolvedAssetBank::default())
        .unwrap_or_else(|e| panic!("timeline front failed: {e}"));
    let assets_front = build_vector_gpu_assets(&scene_front, &tmp);
    render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene_front,
            timeline: &timeline_front,
            assets: &assets_front,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &out_png,
            control_pack_dir: Some(&cp_front),
            cache_dir: &cache_dir,
            only_frames: None,
            no_cache: true,
            strict_env: false,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: false,
        },
    )
    .unwrap_or_else(|e| panic!("front render failed: {e}"));

    let mask_front = PngDecoder::new(std::io::BufReader::new(
        std::fs::File::open(cp_front.join("mask/000001.png"))
            .unwrap_or_else(|e| panic!("open front mask: {e}")),
    ))
    .unwrap_or_else(|e| panic!("decode front mask: {e}"));
    let mut front_buf = vec![0u8; mask_front.total_bytes() as usize];
    mask_front
        .read_image(&mut front_buf)
        .unwrap_or_else(|e| panic!("read front mask: {e}"));
    assert!(
        front_buf.iter().any(|&b| b > 0),
        "in-front pure-2D vector should render visible mask pixels"
    );

    cleanup_dir(&tmp);
}

#[test]
fn synthetic_head_keypoints_scale_linearly_with_entity_scale() {
    let spec = make_humanoid_spec("hero_asset");
    let hero =
        build_stylized_humanoid(&spec).unwrap_or_else(|e| panic!("build humanoid failed: {e}"));
    let skel = hero.skeleton.clone();
    let mut assets = GpuAssetBank::new();
    assets.insert_character("hero_asset", hero, None);

    let eval_nose_offset = |scale: f32| -> Vec3 {
        let frame = EvaluatedFrame {
            frame: 0,
            shot_id: "s1".to_owned(),
            local_frame: 0,
            fps: 30,
            resolution: [320, 240],
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            look: LookConfig::default(),
            asset_hashes: BTreeMap::new(),
            mask_colors: BTreeMap::new(),
            entities: BTreeMap::from([(
                "hero".to_owned(),
                EntityTransform {
                    entity_id: "hero".to_owned(),
                    asset_id: "hero_asset".to_owned(),
                    actor_id: Some("alice".to_owned()),
                    role: EntityRole::Hero,
                    contact_intent: None,
                    position: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::splat(scale),
                    visible: true,
                    teleport: false,
                    bone_rotations: BTreeMap::new(),
                    expressions: BTreeMap::new(),
                    variants: BTreeMap::new(),
                },
            )]),
            camera: SolvedCamera {
                mode: CameraMode::Static,
                position: Vec3::new(0.0, 1.5, 6.0),
                target: Vec3::new(0.0, 1.5, 0.0),
                up: Vec3::Y,
                fov_deg: 45.0,
                ortho_height: None,
                depth_range: [0.1, 30.0],
            },
            active_visemes: BTreeMap::new(),
            active_captions: Vec::new(),
            active_actions: BTreeMap::new(),
            noise_seed: 0,
            residuals: Vec::new(),
        };
        let pose = project_pose_body18_with_assets(&frame, &assets, 320, 240);
        let nose = &pose.actors[0].keypoints_3d[0];
        let head_idx = skel.bone_index("head").unwrap_or(4);
        let head_world =
            frame.entities["hero"].matrix() * skel.world_transforms(&BTreeMap::new())[head_idx];
        let head_pos = head_world.transform_point3(Vec3::ZERO);
        Vec3::new(nose.x, nose.y, nose.z) - head_pos
    };

    let off_1x = eval_nose_offset(1.0);
    let off_2x = eval_nose_offset(2.0);
    let ratio = off_2x.length() / off_1x.length();
    assert!(
        (ratio - 2.0).abs() < 1e-3,
        "expected linear 2.0x scaling of synthetic nose offset, got {ratio:.4} (1x={off_1x:?}, 2x={off_2x:?})"
    );
}

#[test]
fn ffmpeg_args_match_container_codecs_and_reject_unknown_ext() {
    let to_strs = |args: Vec<std::ffi::OsString>| -> Vec<String> {
        args.into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    };
    let audio = Path::new("voice.wav");

    let mp4 = to_strs(
        build_ffmpeg_args(640, 480, 30, Some(audio), Path::new("out.mp4"))
            .unwrap_or_else(|e| panic!("mp4 args failed: {e}")),
    );
    assert_eq!(
        video_codec_for_path(Path::new("out.mp4")).ok(),
        Some("h264")
    );
    assert!(mp4.contains(&"libx264".to_owned()));
    assert!(mp4.contains(&"+faststart".to_owned()));
    assert!(mp4.contains(&"aac".to_owned()));

    let mov = to_strs(
        build_ffmpeg_args(640, 480, 30, Some(audio), Path::new("out.mov"))
            .unwrap_or_else(|e| panic!("mov args failed: {e}")),
    );
    assert!(mov.contains(&"libx264".to_owned()));
    assert!(mov.contains(&"+faststart".to_owned()));
    assert!(mov.contains(&"aac".to_owned()));

    let mkv = to_strs(
        build_ffmpeg_args(640, 480, 30, Some(audio), Path::new("out.mkv"))
            .unwrap_or_else(|e| panic!("mkv args failed: {e}")),
    );
    assert_eq!(
        video_codec_for_path(Path::new("out.mkv")).ok(),
        Some("h264")
    );
    assert!(mkv.contains(&"libx264".to_owned()));
    assert!(!mkv.contains(&"+faststart".to_owned()));
    assert!(mkv.contains(&"aac".to_owned()));

    let webm = to_strs(
        build_ffmpeg_args(640, 480, 30, Some(audio), Path::new("out.webm"))
            .unwrap_or_else(|e| panic!("webm args failed: {e}")),
    );
    assert_eq!(
        video_codec_for_path(Path::new("out.webm")).ok(),
        Some("vp9")
    );
    assert!(webm.contains(&"libvpx-vp9".to_owned()));
    assert!(!webm.contains(&"+faststart".to_owned()));
    assert!(webm.contains(&"libopus".to_owned()));

    let bad = build_ffmpeg_args(640, 480, 30, None, Path::new("out.avi"));
    assert!(matches!(bad, Err(RenderError::InvalidInput(_))));
}

#[test]
fn depth_png_writes_standard_big_endian_l16_samples() {
    let tmp = make_temp_dir("depth_l16_endianness");
    let expected: Vec<u16> = vec![0x0000, 0x4000, 0x8000, 0xfff0];
    let frame = CachedFrame {
        beauty_rgba: vec![0u8; 2 * 2 * 4],
        depth_u16: expected.clone(),
        normal_rgb: vec![128u8; 2 * 2 * 3],
        mask_rgb: vec![0u8; 2 * 2 * 3],
        pose_rgb: vec![0u8; 2 * 2 * 3],
        pose: PoseFrameRecord {
            frame: 0,
            width: 2,
            height: 2,
            actors: Vec::new(),
        },
        camera: CameraFrameRecord {
            frame: 0,
            view_matrix: [[0.0; 4]; 4],
            proj_matrix: [[0.0; 4]; 4],
            fov_deg: 45.0,
            position: [0.0, 0.0, 2.0],
            target: [0.0, 0.0, 0.0],
        },
    };
    store_cached_frame(&tmp, "abcd", 2, 2, &frame)
        .unwrap_or_else(|e| panic!("store_cached_frame failed: {e}"));
    let depth_path = tmp.join("frames/abcd/depth.png");
    let decoded = image::open(&depth_path)
        .unwrap_or_else(|e| panic!("image::open depth.png failed: {e}"))
        .into_luma16();
    assert_eq!(
        decoded.as_raw(),
        &expected,
        "16-bit depth PNG must round-trip through standard PNG decoder without byte swap"
    );
    let _ignored = fs::remove_dir_all(&tmp);
}
