//! `BLAKE3` per-frame disk cache and PNG encode/decode helpers.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::codecs::png::{PngDecoder, PngEncoder};
use image::{ColorType, ImageDecoder, ImageEncoder};

use crate::error::RenderError;
use crate::pass_pose::{CameraFrameRecord, PoseFrameRecord};

/// Full set of cached per-frame AOV images and structured metadata.
#[derive(Debug, Clone)]
pub struct CachedFrame {
    pub beauty_rgba: Vec<u8>,
    pub depth_u16: Vec<u16>,
    pub normal_rgb: Vec<u8>,
    pub mask_rgb: Vec<u8>,
    pub pose_rgb: Vec<u8>,
    pub pose: PoseFrameRecord,
    pub camera: CameraFrameRecord,
}

/// Resolve `<cache_root>/frames/<blake3>/`.
pub fn frame_cache_dir(cache_root: &Path, hash: &str) -> PathBuf {
    cache_root.join("frames").join(hash)
}

/// Load a cached frame if all artifacts exist, parse cleanly, and match `width x height`.
pub fn load_cached_frame(
    cache_root: &Path,
    hash: &str,
    width: u32,
    height: u32,
) -> Result<Option<CachedFrame>, RenderError> {
    let frames_root = cache_root.join("frames");
    let dir = frames_root.join(hash);
    refuse_symlink_dest(cache_root)?;
    refuse_symlink_dest(&frames_root)?;
    refuse_symlink_dest(&dir)?;
    let beauty_path = dir.join("beauty.png");
    let depth_path = dir.join("depth.png");
    let normal_path = dir.join("normal.png");
    let mask_path = dir.join("mask.png");
    let pose_png_path = dir.join("pose.png");
    let pose_json_path = dir.join("pose.json");
    let camera_json_path = dir.join("camera.json");

    for path in [
        &beauty_path,
        &depth_path,
        &normal_path,
        &mask_path,
        &pose_png_path,
        &pose_json_path,
        &camera_json_path,
    ] {
        refuse_symlink_dest(path)?;
        if !path.is_file() {
            return Ok(None);
        }
    }

    let (Ok(beauty_rgba), Ok(depth_u16), Ok(normal_rgb), Ok(mask_rgb), Ok(pose_rgb)) = (
        decode_rgba8_png(&beauty_path, width, height),
        decode_gray16_png(&depth_path, width, height),
        decode_rgb8_png(&normal_path, width, height),
        decode_rgb8_png(&mask_path, width, height),
        decode_rgb8_png(&pose_png_path, width, height),
    ) else {
        return Ok(None);
    };

    let Ok(pose_bytes) = fs::read(&pose_json_path) else {
        return Ok(None);
    };
    let Ok(pose) = serde_json::from_slice::<PoseFrameRecord>(&pose_bytes) else {
        return Ok(None);
    };
    let Ok(cam_bytes) = fs::read(&camera_json_path) else {
        return Ok(None);
    };
    let Ok(camera) = serde_json::from_slice::<CameraFrameRecord>(&cam_bytes) else {
        return Ok(None);
    };

    Ok(Some(CachedFrame {
        beauty_rgba,
        depth_u16,
        normal_rgb,
        mask_rgb,
        pose_rgb,
        pose,
        camera,
    }))
}

/// Persist all frame artifacts into `<cache_root>/frames/<blake3>/` atomically via temp files.
pub fn store_cached_frame(
    cache_root: &Path,
    hash: &str,
    width: u32,
    height: u32,
    frame: &CachedFrame,
) -> Result<(), RenderError> {
    let frames_root = cache_root.join("frames");
    let dir = frames_root.join(hash);
    refuse_symlink_dest(cache_root)?;
    refuse_symlink_dest(&frames_root)?;
    refuse_symlink_dest(&dir)?;
    fs::create_dir_all(&dir)?;

    write_atomic(&dir.join("beauty.png"), |p| {
        write_rgba8_png(p, width, height, &frame.beauty_rgba)
    })?;
    write_atomic(&dir.join("depth.png"), |p| {
        write_gray16_png(p, width, height, &frame.depth_u16)
    })?;
    write_atomic(&dir.join("normal.png"), |p| {
        write_rgb8_png(p, width, height, &frame.normal_rgb)
    })?;
    write_atomic(&dir.join("mask.png"), |p| {
        write_rgb8_png(p, width, height, &frame.mask_rgb)
    })?;
    write_atomic(&dir.join("pose.png"), |p| {
        write_rgb8_png(p, width, height, &frame.pose_rgb)
    })?;
    write_atomic(&dir.join("pose.json"), |p| {
        let json = serde_json::to_vec_pretty(&frame.pose)?;
        fs::write(p, json)?;
        Ok(())
    })?;
    write_atomic(&dir.join("camera.json"), |p| {
        let json = serde_json::to_vec_pretty(&frame.camera)?;
        fs::write(p, json)?;
        Ok(())
    })?;
    Ok(())
}

pub(crate) fn refuse_symlink_dest(path: &Path) -> Result<(), RenderError> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(RenderError::InvalidInput(format!(
            "RST-SEC-001: refusing to write through symlink '{}'",
            path.display()
        )));
    }
    Ok(())
}

fn write_atomic(
    target: &Path,
    writer: impl FnOnce(&Path) -> Result<(), RenderError>,
) -> Result<(), RenderError> {
    refuse_symlink_dest(target)?;
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    let tmp = target.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    refuse_symlink_dest(&tmp)?;
    let res = writer(&tmp);
    if let Err(err) = res {
        let _ignored = fs::remove_file(&tmp);
        return Err(err);
    }
    fs::rename(&tmp, target)?;
    Ok(())
}

pub(crate) fn write_rgba8_png(
    path: &Path,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<(), RenderError> {
    let expected = (width as usize) * (height as usize) * 4;
    if data.len() != expected {
        return Err(RenderError::Image(format!(
            "RGBA8 buffer length {} != expected {expected} ({width}x{height})",
            data.len()
        )));
    }
    refuse_symlink_dest(path)?;
    let file = File::create(path)?;
    let encoder = PngEncoder::new(BufWriter::new(file));
    encoder
        .write_image(data, width, height, ColorType::Rgba8.into())
        .map_err(|err| RenderError::Image(err.to_string()))
}

pub(crate) fn write_rgb8_png(
    path: &Path,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<(), RenderError> {
    let expected = (width as usize) * (height as usize) * 3;
    if data.len() != expected {
        return Err(RenderError::Image(format!(
            "RGB8 buffer length {} != expected {expected} ({width}x{height})",
            data.len()
        )));
    }
    refuse_symlink_dest(path)?;
    let file = File::create(path)?;
    let encoder = PngEncoder::new(BufWriter::new(file));
    encoder
        .write_image(data, width, height, ColorType::Rgb8.into())
        .map_err(|err| RenderError::Image(err.to_string()))
}

pub(crate) fn write_gray16_png(
    path: &Path,
    width: u32,
    height: u32,
    data: &[u16],
) -> Result<(), RenderError> {
    let expected = (width as usize) * (height as usize);
    if data.len() != expected {
        return Err(RenderError::Image(format!(
            "L16 buffer length {} != expected {expected} ({width}x{height})",
            data.len()
        )));
    }
    // `image::codecs::png::PngEncoder::write_image` expects native-endian `L16` samples and
    // reorders them to PNG big-endian internally.
    let mut ne_bytes = Vec::with_capacity(expected * 2);
    for &sample in data {
        ne_bytes.extend_from_slice(&sample.to_ne_bytes());
    }
    refuse_symlink_dest(path)?;
    let file = File::create(path)?;
    let encoder = PngEncoder::new(BufWriter::new(file));
    encoder
        .write_image(&ne_bytes, width, height, ColorType::L16.into())
        .map_err(|err| RenderError::Image(err.to_string()))
}

fn decode_rgba8_png(path: &Path, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
    let decoder = PngDecoder::new(std::io::BufReader::new(File::open(path)?))
        .map_err(|err| RenderError::Image(err.to_string()))?;
    if decoder.dimensions() != (width, height) || decoder.color_type() != ColorType::Rgba8 {
        return Err(RenderError::Image("cached beauty.png mismatch".to_owned()));
    }
    let mut buf = vec![0u8; decoder.total_bytes() as usize];
    decoder
        .read_image(&mut buf)
        .map_err(|err| RenderError::Image(err.to_string()))?;
    Ok(buf)
}

fn decode_rgb8_png(path: &Path, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
    let decoder = PngDecoder::new(std::io::BufReader::new(File::open(path)?))
        .map_err(|err| RenderError::Image(err.to_string()))?;
    if decoder.dimensions() != (width, height) || decoder.color_type() != ColorType::Rgb8 {
        return Err(RenderError::Image("cached rgb png mismatch".to_owned()));
    }
    let mut buf = vec![0u8; decoder.total_bytes() as usize];
    decoder
        .read_image(&mut buf)
        .map_err(|err| RenderError::Image(err.to_string()))?;
    Ok(buf)
}

fn decode_gray16_png(path: &Path, width: u32, height: u32) -> Result<Vec<u16>, RenderError> {
    let decoder = PngDecoder::new(std::io::BufReader::new(File::open(path)?))
        .map_err(|err| RenderError::Image(err.to_string()))?;
    if decoder.dimensions() != (width, height) || decoder.color_type() != ColorType::L16 {
        return Err(RenderError::Image("cached depth.png mismatch".to_owned()));
    }
    let mut raw = vec![0u8; decoder.total_bytes() as usize];
    decoder
        .read_image(&mut raw)
        .map_err(|err| RenderError::Image(err.to_string()))?;
    // `image::codecs::png::PngDecoder::read_image` returns native-endian `L16` bytes.
    let mut out = Vec::with_capacity(raw.len() / 2);
    for chunk in raw.as_chunks::<2>().0 {
        out.push(u16::from_ne_bytes(*chunk));
    }
    Ok(out)
}
