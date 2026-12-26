#[path = "common/pipeline_helpers.rs"]
mod helpers;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::Mutex;

use helpers::{
    build_bounds_bank, build_gpu_assets, build_two_shot_scene, cleanup_dir, make_temp_dir,
};
use image::{ColorType, ImageDecoder, codecs::png::PngDecoder};
use rostra_geom::EMBEDDED_LATIN_FONT_BYTES;
use rostra_ir::{
    AssetSpec, BeautyOutput, CameraMode, CameraSpec, CaptionCue, ControlPackOutput,
    DEFAULT_PIXELS_PER_UNIT, Easing, LookConfig, OutputsSpec, ProfileId, ProjectSpec, SceneIr,
    ShotSpec, TypographyAsset, evaluate_timeline,
};
use rostra_render::{
    ENV_FFMPEG_ERROR_CODE, FfmpegResolution, GpuAssetBank, RenderContext, RenderError,
    RenderRequest, render_sequence, resolve_ffmpeg_binary,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn two_shot_cache_hits_bit_identical_depth_and_complete_control_pack() {
    let tmp = make_temp_dir("two_shot_cp");
    let cache_dir = tmp.join("cache");
    let cp_dir = tmp.join("control-pack");
    let out_dir = tmp.join("out.png");

    let scene1 = build_two_shot_scene("#2563eb", &cp_dir, &out_dir);
    let timeline1 = evaluate_timeline(&scene1, &build_bounds_bank(&scene1))
        .unwrap_or_else(|e| panic!("timeline1 failed: {e}"));
    let assets1 = build_gpu_assets(&scene1);
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));

    let sum1 = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene1,
            timeline: &timeline1,
            assets: &assets1,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &out_dir,
            control_pack_dir: Some(&cp_dir),
            cache_dir: &cache_dir,
            only_frames: None,
            no_cache: false,
            strict_env: false,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: true,
        },
    )
    .unwrap_or_else(|e| panic!("render run 1 failed: {e}"));

    assert_eq!((sum1.total_frames, sum1.rendered_frames), (10, 10));
    assert_eq!((sum1.cache_hits, sum1.cache_misses), (0, 10));
    assert_eq!(sum1.frame_metrics.len(), 10);
    assert!(sum1.frame_metrics[0].mask_visibility["hero"] > 0.0);

    let manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(cp_dir.join("manifest.json")).unwrap_or_else(|e| panic!("manifest: {e}")),
    )
    .unwrap_or_else(|e| panic!("manifest json: {e}"));
    assert_eq!(manifest["castMaskPalette"]["alice"], "#e04f3e");
    assert!(manifest["propMaskPalette"]["prop_a"].is_string());
    assert!(manifest["propMaskPalette"]["prop_b"].is_string());

    let cam_lines = fs::read_to_string(cp_dir.join("camera.jsonl"))
        .unwrap_or_else(|e| panic!("camera.jsonl: {e}"));
    assert_eq!(cam_lines.lines().count(), 10);
    let cam0: serde_json::Value = serde_json::from_str(cam_lines.lines().next().unwrap_or(""))
        .unwrap_or_else(|e| panic!("cam0 json: {e}"));
    for key in ["viewMatrix", "projMatrix", "fovDeg", "position", "target"] {
        assert!(!cam0[key].is_null(), "missing {key} in camera.jsonl");
    }

    let pose_lines =
        fs::read_to_string(cp_dir.join("pose.jsonl")).unwrap_or_else(|e| panic!("pose.jsonl: {e}"));
    assert_eq!(pose_lines.lines().count(), 10);
    let pose0: serde_json::Value = serde_json::from_str(pose_lines.lines().next().unwrap_or(""))
        .unwrap_or_else(|e| panic!("pose0 json: {e}"));
    let actor = &pose0["actors"][0];
    assert_eq!(actor["actorId"], "alice");
    let kps2d = actor["keypoints2d"]
        .as_array()
        .unwrap_or_else(|| panic!("kps2d"));
    assert_eq!(kps2d.len(), 18);
    assert_eq!(actor["syntheticFlags"].as_array().map(Vec::len), Some(18));
    let head_syn: BTreeSet<&str> = ["nose", "r_eye", "l_eye", "r_ear", "l_ear"]
        .into_iter()
        .collect();
    for kp in kps2d {
        let name = kp["name"].as_str().unwrap_or("");
        assert_eq!(kp["synthetic"].as_bool(), Some(head_syn.contains(name)));
        let x = kp["x"].as_f64().unwrap_or(0.0);
        let nx = kp["normX"].as_f64().unwrap_or(0.0);
        assert!((x - nx * 160.0).abs() < 0.05);
    }

    for ch in ["beauty", "depth", "normal", "mask", "pose_img"] {
        for idx in 1..=10u32 {
            let p = cp_dir.join(ch).join(format!("{idx:06}.png"));
            assert!(p.is_file(), "missing {}", p.display());
        }
    }
    let depth_dec = PngDecoder::new(std::io::BufReader::new(
        fs::File::open(cp_dir.join("depth/000001.png")).unwrap_or_else(|e| panic!("depth: {e}")),
    ))
    .unwrap_or_else(|e| panic!("decode depth: {e}"));
    assert_eq!(depth_dec.color_type(), ColorType::L16);

    let pose_dec = PngDecoder::new(std::io::BufReader::new(
        fs::File::open(cp_dir.join("pose_img/000001.png"))
            .unwrap_or_else(|e| panic!("pose_img: {e}")),
    ))
    .unwrap_or_else(|e| panic!("decode pose_img: {e}"));
    let mut pose_buf = vec![0u8; pose_dec.total_bytes() as usize];
    pose_dec
        .read_image(&mut pose_buf)
        .unwrap_or_else(|e| panic!("read pose_img: {e}"));
    assert!(
        pose_buf.iter().any(|&v| v > 0),
        "expected non-black OpenPose limb/joint pixels"
    );

    let shot1_depth_before: Vec<Vec<u8>> = (1..=5u32)
        .map(|i| {
            fs::read(cp_dir.join("depth").join(format!("{i:06}.png")))
                .unwrap_or_else(|e| panic!("read depth {i}: {e}"))
        })
        .collect();

    // Modify ONLY Shot 2 prop color and re-render.
    let scene2 = build_two_shot_scene("#ef4444", &cp_dir, &out_dir);
    let timeline2 = evaluate_timeline(&scene2, &build_bounds_bank(&scene2))
        .unwrap_or_else(|e| panic!("timeline2 failed: {e}"));
    let assets2 = build_gpu_assets(&scene2);
    let sum2 = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene2,
            timeline: &timeline2,
            assets: &assets2,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &out_dir,
            control_pack_dir: Some(&cp_dir),
            cache_dir: &cache_dir,
            only_frames: None,
            no_cache: false,
            strict_env: false,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: false,
        },
    )
    .unwrap_or_else(|e| panic!("render run 2 failed: {e}"));

    assert_eq!((sum2.cache_hits, sum2.cache_misses), (5, 5));
    for f in 0..5u32 {
        assert_eq!(sum1.frame_hashes[&f], sum2.frame_hashes[&f]);
    }
    for f in 5..10u32 {
        assert_ne!(sum1.frame_hashes[&f], sum2.frame_hashes[&f]);
    }
    for (idx, before) in shot1_depth_before.iter().enumerate() {
        let after = fs::read(cp_dir.join("depth").join(format!("{:06}.png", idx + 1)))
            .unwrap_or_else(|e| panic!("read depth after: {e}"));
        assert_eq!(before, &after, "Shot 1 depth {} changed", idx + 1);
    }

    // Verify --only-frames maps 5..10 to 000006.png..000010.png.
    let partial_cp = tmp.join("partial-cp");
    let partial_sum = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene2,
            timeline: &timeline2,
            assets: &assets2,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &tmp.join("partial.png"),
            control_pack_dir: Some(&partial_cp),
            cache_dir: &cache_dir,
            only_frames: Some(5..10),
            no_cache: false,
            strict_env: false,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: false,
        },
    )
    .unwrap_or_else(|e| panic!("partial render failed: {e}"));
    assert_eq!(
        (partial_sum.rendered_frames, partial_sum.cache_hits),
        (5, 5)
    );
    assert!(!partial_cp.join("depth/000005.png").exists());
    assert!(partial_cp.join("depth/000006.png").is_file());
    assert!(partial_cp.join("depth/000010.png").is_file());

    cleanup_dir(&tmp);
}

#[test]
fn font_file_byte_change_invalidates_frame_cache() {
    let tmp = make_temp_dir("font_cache");
    let cache_dir = tmp.join("cache");
    let font_path = tmp.join("custom.ttf");
    fs::write(&font_path, EMBEDDED_LATIN_FONT_BYTES).unwrap_or_else(|e| panic!("write font: {e}"));

    let scene = SceneIr {
        schema_version: "1.0".to_owned(),
        project: ProjectSpec {
            name: "font-cache-test".to_owned(),
            profile: ProfileId::Cinematic16x9,
            seed: 7,
            fps: 24,
            resolution: [160, 120],
            pixels_per_unit: DEFAULT_PIXELS_PER_UNIT,
            audio_track: None,
            font_dirs: Vec::new(),
        },
        look: LookConfig::default(),
        assets: vec![AssetSpec::Typography(TypographyAsset {
            id: "title".to_owned(),
            text: "Hello Rostra".to_owned(),
            font_family: None,
            font_path: Some("custom.ttf".to_owned()),
            font_size_px: Some(20.0),
            color: Some("#ffffff".to_owned()),
            backing_color: Some("#111827cc".to_owned()),
            card_mode: false,
            content_hash: None,
        })],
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
                ortho_height: Some(1.2),
                keyframes: Vec::new(),
            },
            stage: Vec::new(),
            exempt_pairs: Vec::new(),
            captions: vec![CaptionCue {
                text: "Hello Rostra".to_owned(),
                start_frame: 0,
                end_frame: 1,
                asset_id: Some("title".to_owned()),
            }],
        }],
        outputs: OutputsSpec {
            beauty: BeautyOutput {
                format: "png".to_owned(),
                path: tmp.join("out.png").display().to_string(),
            },
            control_pack: ControlPackOutput::default(),
        },
        exempt_pairs: Vec::new(),
    };

    let timeline = evaluate_timeline(&scene, &rostra_geom::ResolvedAssetBank::default())
        .unwrap_or_else(|e| panic!("timeline failed: {e}"));
    let assets = GpuAssetBank::new();
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));

    let run = |ctx: &mut RenderContext| {
        render_sequence(
            ctx,
            &RenderRequest {
                scene: &scene,
                timeline: &timeline,
                assets: &assets,
                vector_assets: &BTreeMap::new(),
                base_dir: &tmp,
                out_path: &tmp.join("out.png"),
                control_pack_dir: None,
                cache_dir: &cache_dir,
                only_frames: None,
                no_cache: false,
                strict_env: false,
                ffmpeg_path: None,
                font_dirs: &[],
                compute_metrics: false,
            },
        )
        .unwrap_or_else(|e| panic!("render failed: {e}"))
    };

    let s1 = run(&mut ctx);
    let s2 = run(&mut ctx);
    assert_eq!((s1.cache_misses, s2.cache_hits), (1, 1));
    assert_eq!(s1.frame_hashes[&0], s2.frame_hashes[&0]);

    let mut modified = EMBEDDED_LATIN_FONT_BYTES.to_vec();
    modified.push(0x00);
    fs::write(&font_path, modified).unwrap_or_else(|e| panic!("rewrite font: {e}"));

    let s3 = run(&mut ctx);
    assert_eq!((s3.cache_misses, s3.cache_hits), (1, 0));
    assert_ne!(s1.frame_hashes[&0], s3.frame_hashes[&0]);
    cleanup_dir(&tmp);
}

#[test]
fn missing_ffmpeg_env_var_skips_with_manifest_or_fails_closed_strict() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = make_temp_dir("ffmpeg_env");
    let cache_dir = tmp.join("cache");
    let out_mp4 = tmp.join("final.mp4");
    let missing_bin = tmp.join("does-not-exist-ffmpeg");

    let prev = std::env::var_os("ROSTRA_FFMPEG_PATH");
    // SAFETY: serialized by `ENV_LOCK` within this test process.
    unsafe {
        std::env::set_var("ROSTRA_FFMPEG_PATH", &missing_bin);
    }

    assert!(matches!(
        resolve_ffmpeg_binary(None, false),
        Ok(FfmpegResolution::Unavailable(_))
    ));
    assert!(matches!(
        resolve_ffmpeg_binary(None, true),
        Err(RenderError::EnvFfmpeg {
            code: ENV_FFMPEG_ERROR_CODE,
            ..
        })
    ));

    let scene = build_two_shot_scene("#2563eb", &tmp.join("cp"), &out_mp4);
    let timeline = evaluate_timeline(&scene, &build_bounds_bank(&scene))
        .unwrap_or_else(|e| panic!("timeline failed: {e}"));
    let assets = build_gpu_assets(&scene);
    let mut ctx =
        RenderContext::new_headless(false).unwrap_or_else(|e| panic!("headless init failed: {e}"));

    let sum = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene,
            timeline: &timeline,
            assets: &assets,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &out_mp4,
            control_pack_dir: None,
            cache_dir: &cache_dir,
            only_frames: Some(0..2),
            no_cache: true,
            strict_env: false,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: false,
        },
    )
    .unwrap_or_else(|e| panic!("non-strict missing ffmpeg should fall back: {e}"));

    assert_eq!(sum.video_encoding.status, "skipped");
    assert_eq!(
        sum.video_encoding.reason.as_deref(),
        Some("FFMPEG_UNAVAILABLE")
    );
    let mp = sum
        .render_manifest_path
        .as_ref()
        .unwrap_or_else(|| panic!("expected render-manifest.json"));
    assert!(
        fs::read_to_string(mp)
            .unwrap_or_default()
            .contains("FFMPEG_UNAVAILABLE")
    );
    assert!(tmp.join("frames/000001.png").is_file());
    assert!(tmp.join("frames/000002.png").is_file());

    let strict_err = render_sequence(
        &mut ctx,
        &RenderRequest {
            scene: &scene,
            timeline: &timeline,
            assets: &assets,
            vector_assets: &BTreeMap::new(),
            base_dir: &tmp,
            out_path: &out_mp4,
            control_pack_dir: None,
            cache_dir: &cache_dir,
            only_frames: Some(0..2),
            no_cache: true,
            strict_env: true,
            ffmpeg_path: None,
            font_dirs: &[],
            compute_metrics: false,
        },
    );
    assert!(matches!(
        strict_err,
        Err(RenderError::EnvFfmpeg {
            code: ENV_FFMPEG_ERROR_CODE,
            ..
        })
    ));

    // SAFETY: restore original env var while holding `ENV_LOCK`.
    unsafe {
        match prev {
            Some(v) => std::env::set_var("ROSTRA_FFMPEG_PATH", v),
            None => std::env::remove_var("ROSTRA_FFMPEG_PATH"),
        }
    }

    // Also verify explicit missing ffmpeg_path never falls back to PATH.
    assert!(matches!(
        resolve_ffmpeg_binary(Some(&missing_bin), false),
        Ok(FfmpegResolution::Unavailable(_))
    ));

    // If a real ffmpeg binary is available on PATH, exercise end-to-end H.264 MP4 piping.
    if let Ok(FfmpegResolution::Available(_)) = resolve_ffmpeg_binary(None, false) {
        let encoded_mp4 = tmp.join("encoded/final.mp4");
        let enc_sum = render_sequence(
            &mut ctx,
            &RenderRequest {
                scene: &scene,
                timeline: &timeline,
                assets: &assets,
                vector_assets: &BTreeMap::new(),
                base_dir: &tmp,
                out_path: &encoded_mp4,
                control_pack_dir: None,
                cache_dir: &cache_dir,
                only_frames: Some(0..3),
                no_cache: false,
                strict_env: true,
                ffmpeg_path: None,
                font_dirs: &[],
                compute_metrics: false,
            },
        )
        .unwrap_or_else(|e| panic!("real ffmpeg encode failed: {e}"));
        assert_eq!(enc_sum.video_encoding.status, "encoded");
        assert!(fs::metadata(&encoded_mp4).is_ok_and(|m| m.len() > 0));
    }

    cleanup_dir(&tmp);
}
