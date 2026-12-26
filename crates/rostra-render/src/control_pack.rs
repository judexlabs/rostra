//! Streaming Control Pack directory writer (`manifest.json`, `camera.jsonl`, `pose.jsonl`, PNGs).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use rostra_geom::ResolvedFontReport;
use rostra_ir::EvaluatedTimeline;
use serde::{Deserialize, Serialize};

use crate::cache::{
    CachedFrame, frame_cache_dir, refuse_symlink_dest, write_gray16_png, write_rgb8_png,
    write_rgba8_png,
};
use crate::error::RenderError;

/// Shot metadata entry embedded in Control Pack `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPackShot {
    pub shot_id: String,
    pub start_frame: u32,
    pub end_frame: u32,
    pub duration_frames: u32,
    pub depth_range: [f32; 2],
}

/// Top-level Control Pack manifest matching the open multi-channel contract (Spec §7.3).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPackManifest {
    pub schema_version: String,
    pub fps: u32,
    pub resolution: [u32; 2],
    pub total_frames: u32,
    pub frame_filename_base: u32,
    pub depth_range: [f32; 2],
    pub shots: Vec<ControlPackShot>,
    pub cast_mask_palette: BTreeMap<String, String>,
    pub prop_mask_palette: BTreeMap<String, String>,
    pub channels: Vec<String>,
    pub frame_hashes: BTreeMap<String, String>,
    pub backend: String,
    pub adapter_id: String,
    pub resolved_fonts: Vec<ResolvedFontReport>,
}

/// Channel copy/export descriptor for one rendered frame.
pub struct ControlPackFrameEntry<'a> {
    pub frame_index: u32,
    pub hash: &'a str,
    pub cached: &'a CachedFrame,
    pub from_cache: bool,
}

/// Incremental Control Pack writer streaming PNG passes and JSONL rows frame-by-frame so callers
/// never need to buffer full uncompressed sequences in memory.
pub struct ControlPackWriter {
    out_dir: PathBuf,
    beauty_dir: PathBuf,
    ch_set: BTreeSet<String>,
    resolution: [u32; 2],
    camera_writer: Option<BufWriter<File>>,
    pose_writer: Option<BufWriter<File>>,
    frame_hashes: BTreeMap<String, String>,
}

impl ControlPackWriter {
    /// Create output channel directories and open streaming `camera.jsonl` / `pose.jsonl` writers.
    pub fn new(
        out_dir: &Path,
        channels: &[String],
        resolution: [u32; 2],
    ) -> Result<Self, RenderError> {
        refuse_symlink_dest(out_dir)?;
        fs::create_dir_all(out_dir)?;
        let ch_set: BTreeSet<String> = if channels.is_empty() {
            ["depth", "normal", "mask", "pose", "camera"]
                .into_iter()
                .map(str::to_owned)
                .collect()
        } else {
            channels.iter().map(|s| s.to_ascii_lowercase()).collect()
        };

        let beauty_dir = out_dir.join("beauty");
        refuse_symlink_dest(&beauty_dir)?;
        fs::create_dir_all(&beauty_dir)?;
        for (ch, sub) in [
            ("depth", "depth"),
            ("normal", "normal"),
            ("mask", "mask"),
            ("pose", "pose_img"),
        ] {
            if ch_set.contains(ch) {
                let d = out_dir.join(sub);
                refuse_symlink_dest(&d)?;
                fs::create_dir_all(&d)?;
            }
        }

        let camera_writer = if ch_set.contains("camera") {
            let p = out_dir.join("camera.jsonl");
            refuse_symlink_dest(&p)?;
            Some(BufWriter::new(File::create(p)?))
        } else {
            None
        };
        let pose_writer = if ch_set.contains("pose") {
            let p = out_dir.join("pose.jsonl");
            refuse_symlink_dest(&p)?;
            Some(BufWriter::new(File::create(p)?))
        } else {
            None
        };

        Ok(Self {
            out_dir: out_dir.to_path_buf(),
            beauty_dir,
            ch_set,
            resolution,
            camera_writer,
            pose_writer,
            frame_hashes: BTreeMap::new(),
        })
    }

    /// Write one frame's PNG passes (byte-copying from `cache_dir` on cache hits) and JSONL rows.
    pub fn write_frame(
        &mut self,
        entry: &ControlPackFrameEntry<'_>,
        cache_dir: &Path,
    ) -> Result<(), RenderError> {
        let [w, h] = self.resolution;
        let file_name = format!("{:06}.png", entry.frame_index.saturating_add(1));
        let src_dir = frame_cache_dir(cache_dir, entry.hash);
        self.frame_hashes
            .insert(entry.frame_index.to_string(), entry.hash.to_owned());

        copy_or_write_rgba(
            entry.from_cache,
            &src_dir.join("beauty.png"),
            &self.beauty_dir.join(&file_name),
            w,
            h,
            &entry.cached.beauty_rgba,
        )?;
        if self.ch_set.contains("depth") {
            copy_or_write_l16(
                entry.from_cache,
                &src_dir.join("depth.png"),
                &self.out_dir.join("depth").join(&file_name),
                w,
                h,
                &entry.cached.depth_u16,
            )?;
        }
        if self.ch_set.contains("normal") {
            copy_or_write_rgb(
                entry.from_cache,
                &src_dir.join("normal.png"),
                &self.out_dir.join("normal").join(&file_name),
                w,
                h,
                &entry.cached.normal_rgb,
            )?;
        }
        if self.ch_set.contains("mask") {
            copy_or_write_rgb(
                entry.from_cache,
                &src_dir.join("mask.png"),
                &self.out_dir.join("mask").join(&file_name),
                w,
                h,
                &entry.cached.mask_rgb,
            )?;
        }
        if self.ch_set.contains("pose") {
            copy_or_write_rgb(
                entry.from_cache,
                &src_dir.join("pose.png"),
                &self.out_dir.join("pose_img").join(&file_name),
                w,
                h,
                &entry.cached.pose_rgb,
            )?;
            if let Some(pw) = self.pose_writer.as_mut() {
                let line = serde_json::to_string(&entry.cached.pose)?;
                writeln!(pw, "{line}")?;
            }
        }
        if let Some(cw) = self.camera_writer.as_mut() {
            let line = serde_json::to_string(&entry.cached.camera)?;
            writeln!(cw, "{line}")?;
        }
        Ok(())
    }

    /// Flush JSONL streams and write `manifest.json` from lightweight metadata and frame hashes.
    pub fn finish(
        mut self,
        timeline: &EvaluatedTimeline,
        backend: &str,
        adapter_id: &str,
        resolved_fonts: &[ResolvedFontReport],
    ) -> Result<ControlPackManifest, RenderError> {
        if let Some(mut cw) = self.camera_writer.take() {
            cw.flush()?;
        }
        if let Some(mut pw) = self.pose_writer.take() {
            pw.flush()?;
        }

        let shots: Vec<ControlPackShot> = timeline
            .shots
            .iter()
            .map(|s| ControlPackShot {
                shot_id: s.shot_id.clone(),
                start_frame: s.start_frame,
                end_frame: s.end_frame,
                duration_frames: s.duration_frames,
                depth_range: s.depth_range,
            })
            .collect();
        let depth_range = shots.first().map(|s| s.depth_range).unwrap_or([0.1, 50.0]);

        let manifest = ControlPackManifest {
            schema_version: "1.0".to_owned(),
            fps: timeline.fps,
            resolution: timeline.resolution,
            total_frames: timeline.total_frames,
            frame_filename_base: 1,
            depth_range,
            shots,
            cast_mask_palette: timeline.cast_mask_palette.clone(),
            prop_mask_palette: timeline.prop_mask_palette.clone(),
            channels: self.ch_set.into_iter().collect(),
            frame_hashes: self.frame_hashes,
            backend: backend.to_owned(),
            adapter_id: adapter_id.to_owned(),
            resolved_fonts: resolved_fonts.to_vec(),
        };
        let manifest_json = serde_json::to_vec_pretty(&manifest)?;
        let manifest_path = self.out_dir.join("manifest.json");
        refuse_symlink_dest(&manifest_path)?;
        fs::write(manifest_path, manifest_json)?;
        Ok(manifest)
    }
}

/// Write a complete Control Pack directory using 1-indexed 6-digit filenames (`000001.png`).
///
/// Prefer [`ControlPackWriter`] when rendering long sequences to avoid buffering all frames.
#[allow(clippy::too_many_arguments)]
pub fn write_control_pack(
    out_dir: &Path,
    timeline: &EvaluatedTimeline,
    channels: &[String],
    entries: &[ControlPackFrameEntry<'_>],
    cache_dir: &Path,
    backend: &str,
    adapter_id: &str,
    resolved_fonts: &[ResolvedFontReport],
) -> Result<ControlPackManifest, RenderError> {
    let mut writer = ControlPackWriter::new(out_dir, channels, timeline.resolution)?;
    for entry in entries {
        writer.write_frame(entry, cache_dir)?;
    }
    writer.finish(timeline, backend, adapter_id, resolved_fonts)
}

fn copy_or_write_rgba(
    from_cache: bool,
    src: &Path,
    dst: &Path,
    w: u32,
    h: u32,
    data: &[u8],
) -> Result<(), RenderError> {
    refuse_symlink_dest(dst)?;
    if from_cache && src.is_file() {
        fs::copy(src, dst)?;
        Ok(())
    } else {
        write_rgba8_png(dst, w, h, data)
    }
}

fn copy_or_write_rgb(
    from_cache: bool,
    src: &Path,
    dst: &Path,
    w: u32,
    h: u32,
    data: &[u8],
) -> Result<(), RenderError> {
    refuse_symlink_dest(dst)?;
    if from_cache && src.is_file() {
        fs::copy(src, dst)?;
        Ok(())
    } else {
        write_rgb8_png(dst, w, h, data)
    }
}

fn copy_or_write_l16(
    from_cache: bool,
    src: &Path,
    dst: &Path,
    w: u32,
    h: u32,
    data: &[u16],
) -> Result<(), RenderError> {
    refuse_symlink_dest(dst)?;
    if from_cache && src.is_file() {
        fs::copy(src, dst)?;
        Ok(())
    } else {
        write_gray16_png(dst, w, h, data)
    }
}
