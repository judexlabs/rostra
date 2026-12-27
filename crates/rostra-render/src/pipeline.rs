//! End-to-end sequence renderer with `BLAKE3` cache, font hashing, `ffmpeg` pipe, and Control Pack.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use rostra_geom::{FontRegistry, Puppet2dScene, ResolvedFontReport, load_puppet_2d};
use rostra_ir::{
    AssetSpec, EvaluatedFrame, EvaluatedTimeline, FrameHashContext, Puppet2dAsset, SceneIr,
    TypographyAsset, compute_frame_hash,
};
use serde::{Deserialize, Serialize};

use crate::cache::{
    CachedFrame, load_cached_frame, refuse_symlink_dest, store_cached_frame, write_rgba8_png,
};
use crate::control_pack::{ControlPackFrameEntry, ControlPackWriter};
use crate::device::RenderContext;
use crate::error::RenderError;
use crate::ffmpeg::{
    FFMPEG_UNAVAILABLE_REASON, FfmpegPipe, FfmpegResolution, VideoEncodingReport,
    resolve_ffmpeg_binary, video_codec_for_path,
};
use crate::metrics::{RenderedFrameStats, compute_rendered_frame_metrics_with_layer};
use crate::pass_2d::{build_evaluated_2d_layer, composite_2d_pass_with_report};
use crate::pass_pose::{
    camera_frame_record, project_pose_body18_with_assets, render_pose_image_rgb,
};
use crate::render_exec::render_3d_passes;
use crate::types::GpuAssetBank;

/// Input specification for [`render_sequence`].
pub struct RenderRequest<'a> {
    pub scene: &'a SceneIr,
    pub timeline: &'a EvaluatedTimeline,
    pub assets: &'a GpuAssetBank,
    pub vector_assets: &'a BTreeMap<String, Puppet2dScene>,
    pub base_dir: &'a Path,
    pub out_path: &'a Path,
    pub control_pack_dir: Option<&'a Path>,
    pub cache_dir: &'a Path,
    pub only_frames: Option<Range<u32>>,
    pub no_cache: bool,
    pub strict_env: bool,
    pub ffmpeg_path: Option<&'a Path>,
    pub font_dirs: &'a [PathBuf],
    pub compute_metrics: bool,
}

/// Summary report emitted by [`render_sequence`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderSummary {
    pub total_frames: u32,
    pub rendered_frames: u32,
    pub cache_hits: u32,
    pub cache_misses: u32,
    pub frame_hashes: BTreeMap<u32, String>,
    pub backend: String,
    pub adapter_id: String,
    pub video_encoding: VideoEncodingReport,
    pub control_pack_dir: Option<PathBuf>,
    pub render_manifest_path: Option<PathBuf>,
    pub frames_dir: Option<PathBuf>,
    pub resolved_fonts: Vec<ResolvedFontReport>,
    pub font_warnings: Vec<String>,
    pub frame_metrics: Vec<RenderedFrameStats>,
}

/// Execute full sequence rendering with incremental `BLAKE3` caching, Decision 1A font hashing,
/// streaming `ffmpeg` H.264 pipe (with PNG + `FFMPEG_UNAVAILABLE` fallback), and Control Pack export.
pub fn render_sequence(
    ctx: &mut RenderContext,
    req: &RenderRequest<'_>,
) -> Result<RenderSummary, RenderError> {
    let all_font_dirs = collect_font_dirs(req.scene, req.base_dir, req.font_dirs);
    let fonts = FontRegistry::new(&all_font_dirs);
    let vector_scenes = load_vector_scenes(req.scene, req.vector_assets, req.base_dir)?;
    let assets_3d = filter_3d_card_assets(req.assets);

    let selected_frames: Vec<&EvaluatedFrame> = match &req.only_frames {
        Some(range) => req
            .timeline
            .frames
            .iter()
            .filter(|f| range.contains(&f.frame))
            .collect(),
        None => req.timeline.frames.iter().collect(),
    };
    if selected_frames.is_empty() {
        return Err(RenderError::InvalidInput(
            "no frames matched requested range".to_owned(),
        ));
    }

    let wants_video = is_video_output(req.scene, req.out_path);
    let mut ffmpeg_pipe: Option<FfmpegPipe> = None;
    let mut video_encoding = VideoEncodingReport {
        status: "skipped".to_owned(),
        reason: Some("PNG_OUTPUT".to_owned()),
        detail: None,
        path: None,
        codec: None,
        audio_muxed: false,
        ffmpeg_path: None,
    };

    if wants_video {
        let codec_name = video_codec_for_path(req.out_path)?;
        match resolve_ffmpeg_binary(req.ffmpeg_path, req.strict_env)? {
            FfmpegResolution::Available(bin) => {
                let audio_path = req
                    .scene
                    .project
                    .audio_track
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|p| {
                        let candidate = Path::new(p);
                        if candidate.is_absolute() {
                            candidate.to_path_buf()
                        } else {
                            req.base_dir.join(candidate)
                        }
                    });
                let pipe = FfmpegPipe::spawn(
                    &bin,
                    req.timeline.resolution[0],
                    req.timeline.resolution[1],
                    req.timeline.fps,
                    audio_path.as_deref(),
                    req.out_path,
                )?;
                video_encoding = VideoEncodingReport {
                    status: "encoded".to_owned(),
                    reason: None,
                    detail: None,
                    path: Some(req.out_path.display().to_string()),
                    codec: Some(codec_name.to_owned()),
                    audio_muxed: audio_path.is_some(),
                    ffmpeg_path: Some(bin.display().to_string()),
                };
                ffmpeg_pipe = Some(pipe);
            }
            FfmpegResolution::Unavailable(detail) => {
                video_encoding = VideoEncodingReport {
                    status: "skipped".to_owned(),
                    reason: Some(FFMPEG_UNAVAILABLE_REASON.to_owned()),
                    detail: Some(detail),
                    path: None,
                    codec: None,
                    audio_muxed: false,
                    ffmpeg_path: None,
                };
            }
        }
    }

    let png_out_root = resolve_output_root(req.out_path);
    refuse_symlink_dest(&png_out_root)?;
    let write_png_frames = ffmpeg_pipe.is_none();
    let frames_dir = if write_png_frames {
        let dir = png_out_root.join("frames");
        refuse_symlink_dest(&dir)?;
        fs::create_dir_all(&dir)?;
        Some(dir)
    } else {
        None
    };

    let effective_cp_dir = req.control_pack_dir.map(Path::to_path_buf).or_else(|| {
        req.scene.outputs.control_pack.enabled.then(|| {
            let p = Path::new(&req.scene.outputs.control_pack.dir);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                req.base_dir.join(p)
            }
        })
    });
    let mut cp_writer = match effective_cp_dir.as_deref() {
        Some(cp_dir) => Some(ControlPackWriter::new(
            cp_dir,
            &req.scene.outputs.control_pack.channels,
            req.timeline.resolution,
        )?),
        None => None,
    };

    let mut cache_hits = 0u32;
    let mut cache_misses = 0u32;
    let mut frame_hashes = BTreeMap::new();
    let mut resolved_fonts_map: BTreeMap<String, ResolvedFontReport> = BTreeMap::new();
    let mut font_warnings = Vec::new();
    let mut frame_metrics = Vec::new();
    let w = req.timeline.resolution[0];
    let h = req.timeline.resolution[1];

    for frame in &selected_frames {
        let font_res =
            resolve_frame_font_hashes(frame, req.scene, req.base_dir, req.strict_env, &fonts)?;
        for rf in font_res.reports {
            resolved_fonts_map.insert(rf.font_blake3.clone(), rf);
        }
        font_warnings.extend(font_res.warnings);

        let hash_ctx = FrameHashContext {
            font_hashes: font_res.hashes,
            adapter_id: ctx.adapter_id.clone(),
            render_backend: ctx.backend.as_str().to_owned(),
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        };
        let hash = compute_frame_hash(frame, &hash_ctx);
        frame_hashes.insert(frame.frame, hash.clone());

        let (cached, from_cache) = if !req.no_cache
            && let Some(hit) = load_cached_frame(req.cache_dir, &hash, w, h)?
        {
            cache_hits += 1;
            (hit, true)
        } else {
            cache_misses += 1;
            let mut fb = render_3d_passes(ctx, frame, &assets_3d)?;
            let layer_2d = build_evaluated_2d_layer(
                frame,
                req.scene,
                req.assets,
                &vector_scenes,
                req.base_dir,
                &all_font_dirs,
                req.strict_env,
            );
            let _report = composite_2d_pass_with_report(ctx, &mut fb, &layer_2d, &fonts)?;
            let pose = project_pose_body18_with_assets(frame, req.assets, w, h);
            let pose_rgb = render_pose_image_rgb(&pose);
            let camera = camera_frame_record(frame);
            let built = CachedFrame {
                beauty_rgba: fb.beauty_rgba,
                depth_u16: fb.depth_u16,
                normal_rgb: fb.normal_rgb,
                mask_rgb: fb.mask_rgb,
                pose_rgb,
                pose,
                camera,
            };
            store_cached_frame(req.cache_dir, &hash, w, h, &built)?;
            (built, false)
        };

        if let Some(pipe) = ffmpeg_pipe.as_mut() {
            pipe.write_frame(&cached.beauty_rgba)?;
        } else if let Some(dir) = frames_dir.as_ref() {
            let file_path = dir.join(format!("{:06}.png", frame.frame.saturating_add(1)));
            write_rgba8_png(&file_path, w, h, &cached.beauty_rgba)?;
        }

        if let Some(writer) = cp_writer.as_mut() {
            let entry = ControlPackFrameEntry {
                frame_index: frame.frame,
                hash: &hash,
                cached: &cached,
                from_cache,
            };
            writer.write_frame(&entry, req.cache_dir)?;
        }

        if req.compute_metrics {
            let layer_2d = build_evaluated_2d_layer(
                frame,
                req.scene,
                req.assets,
                &vector_scenes,
                req.base_dir,
                &all_font_dirs,
                req.strict_env,
            );
            frame_metrics.push(compute_rendered_frame_metrics_with_layer(
                frame,
                &cached.beauty_rgba,
                &cached.mask_rgb,
                None,
                Some(&layer_2d),
            ));
        }
    }

    if let Some(pipe) = ffmpeg_pipe {
        pipe.finish()?;
    }

    let resolved_fonts: Vec<ResolvedFontReport> = resolved_fonts_map.into_values().collect();
    font_warnings.sort();
    font_warnings.dedup();

    if let Some(writer) = cp_writer {
        let _manifest = writer.finish(
            req.timeline,
            ctx.backend.as_str(),
            &ctx.adapter_id,
            &resolved_fonts,
        )?;
    }

    fs::create_dir_all(&png_out_root)?;
    let manifest_path = png_out_root.join("render-manifest.json");
    refuse_symlink_dest(&manifest_path)?;
    let summary = RenderSummary {
        total_frames: req.timeline.total_frames,
        rendered_frames: selected_frames.len() as u32,
        cache_hits,
        cache_misses,
        frame_hashes,
        backend: ctx.backend.as_str().to_owned(),
        adapter_id: ctx.adapter_id.clone(),
        video_encoding,
        control_pack_dir: effective_cp_dir,
        render_manifest_path: Some(manifest_path.clone()),
        frames_dir,
        resolved_fonts,
        font_warnings,
        frame_metrics,
    };
    fs::write(&manifest_path, serde_json::to_vec_pretty(&summary)?)?;
    Ok(summary)
}

fn collect_font_dirs(scene: &SceneIr, base_dir: &Path, extra_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for raw in &scene.project.font_dirs {
        let p = Path::new(raw);
        dirs.push(if p.is_absolute() {
            p.to_path_buf()
        } else {
            base_dir.join(p)
        });
    }
    dirs.extend(extra_dirs.iter().cloned());
    dirs
}

fn load_vector_scenes(
    scene: &SceneIr,
    preloaded: &BTreeMap<String, Puppet2dScene>,
    base_dir: &Path,
) -> Result<BTreeMap<String, Puppet2dScene>, RenderError> {
    let mut map = preloaded.clone();
    for asset in &scene.assets {
        if let AssetSpec::Vector2d(vec_spec) = asset
            && !map.contains_key(&vec_spec.id)
        {
            let as_puppet = Puppet2dAsset {
                id: vec_spec.id.clone(),
                svg_path: vec_spec.svg_path.clone(),
                inline_svg: vec_spec.inline_svg.clone(),
                content_hash: vec_spec.content_hash.clone(),
                width_px: vec_spec.width_px,
                height_px: vec_spec.height_px,
                joints: Vec::new(),
                variants: BTreeMap::new(),
                card_mode: vec_spec.card_mode,
            };
            map.insert(vec_spec.id.clone(), load_puppet_2d(&as_puppet, base_dir)?);
        }
    }
    Ok(map)
}

fn filter_3d_card_assets(assets: &GpuAssetBank) -> GpuAssetBank {
    let mut filtered = GpuAssetBank {
        meshes: assets.meshes.clone(),
        puppets: BTreeMap::new(),
        puppet_poses: assets.puppet_poses.clone(),
    };
    for (id, puppet) in &assets.puppets {
        if puppet.card_mode {
            filtered.puppets.insert(id.clone(), puppet.clone());
        }
    }
    filtered
}

fn is_video_output(_scene: &SceneIr, out_path: &Path) -> bool {
    out_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp4" | "mkv" | "mov" | "webm"
            )
        })
}

fn resolve_output_root(out_path: &Path) -> PathBuf {
    if out_path.extension().is_some() {
        out_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    } else {
        out_path.to_path_buf()
    }
}

struct FrameFontResolution {
    hashes: BTreeMap<String, String>,
    reports: Vec<ResolvedFontReport>,
    warnings: Vec<String>,
}

fn resolve_frame_font_hashes(
    frame: &EvaluatedFrame,
    scene: &SceneIr,
    base_dir: &Path,
    strict_env: bool,
    fonts: &FontRegistry,
) -> Result<FrameFontResolution, RenderError> {
    let typo_map: BTreeMap<&str, &TypographyAsset> = scene
        .assets
        .iter()
        .filter_map(|a| match a {
            AssetSpec::Typography(t) => Some((t.id.as_str(), t)),
            _ => None,
        })
        .collect();
    let mut font_hashes = BTreeMap::new();
    let mut reports = Vec::new();
    let mut warnings = Vec::new();

    for entity in frame.entities.values() {
        if entity.visible
            && let Some(typo) = typo_map.get(entity.asset_id.as_str())
        {
            let rep = fonts.resolve_typography(typo, base_dir, strict_env)?;
            if rep.fell_back_to_os || rep.missing_glyphs > 0 {
                warnings.push(format!(
                    "typography '{}' resolved to '{}' (os_fallback={}, missing_glyphs={})",
                    typo.id, rep.resolved_family, rep.fell_back_to_os, rep.missing_glyphs
                ));
            }
            font_hashes.insert(typo.id.clone(), rep.font_blake3.clone());
            reports.push(rep);
        }
    }

    for (idx, cue) in frame.active_captions.iter().enumerate() {
        let mut typo = cue
            .asset_id
            .as_deref()
            .and_then(|id| typo_map.get(id).copied().cloned())
            .unwrap_or_else(|| TypographyAsset {
                id: format!("caption_{idx}"),
                text: cue.text.clone(),
                font_family: None,
                font_path: None,
                font_size_px: None,
                color: None,
                backing_color: None,
                card_mode: false,
                content_hash: None,
            });
        typo.text = cue.text.clone();
        let rep = fonts.resolve_typography(&typo, base_dir, strict_env)?;
        if rep.fell_back_to_os || rep.missing_glyphs > 0 {
            warnings.push(format!(
                "caption '{}' resolved to '{}' (os_fallback={}, missing_glyphs={})",
                typo.id, rep.resolved_family, rep.fell_back_to_os, rep.missing_glyphs
            ));
        }
        font_hashes.insert(
            format!("caption:{idx}:{}", typo.id),
            rep.font_blake3.clone(),
        );
        reports.push(rep);
    }

    Ok(FrameFontResolution {
        hashes: font_hashes,
        reports,
        warnings,
    })
}
