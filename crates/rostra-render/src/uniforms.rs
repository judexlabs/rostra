//! Shared GPU uniform structs, color/lighting helpers, shadow bounds, and texture readback.

use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use rostra_ir::{EvaluatedFrame, LightingPreset, LookPreset, ToneMapping};

use crate::error::RenderError;

pub(crate) const SHADOW_MAP_SIZE: u32 = 1024;
pub(crate) const MAX_MORPH_TARGETS: usize = 16;

/// Shared per-frame uniform buffer bound at `@group(0) @binding(0)` across all 3D/card/post passes.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct FrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub depth_range: [f32; 4],
    pub key_dir_and_type: [f32; 4],
    pub fill_dir_and_tm: [f32; 4],
    pub rim_dir_and_pad: [f32; 4],
    pub key_color: [f32; 4],
    pub fill_color: [f32; 4],
    pub rim_color: [f32; 4],
    pub ambient_color: [f32; 4],
    pub outline_color: [f32; 4],
    pub bg_color: [f32; 4],
    pub camera_pos: [f32; 4],
}

/// Per-entity uniform buffer bound at `@group(1) @binding(0)` for 3D meshes.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct EntityUniforms {
    pub model: [[f32; 4]; 4],
    pub normal_matrix: [[f32; 4]; 4],
    pub mask_color: [f32; 4],
    pub base_color: [f32; 4],
    pub pbr_params: [f32; 4],
    pub morph_meta: [f32; 4],
    pub morph_weights: [[f32; 4]; 4],
}

/// Per-card uniform buffer bound at `@group(1) @binding(0)` for 2.5D puppet quads.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct CardUniforms {
    pub model: [[f32; 4]; 4],
    pub normal_matrix: [[f32; 4]; 4],
    pub mask_color: [f32; 4],
}

/// Parse `#rrggbb` or `#rgb` hex color into raw `[r, g, b]` bytes.
pub(crate) fn parse_hex_rgb(hex: &str, fallback: [u8; 3]) -> [u8; 3] {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        )
    {
        return [r, g, b];
    }
    if trimmed.len() == 3 {
        let mut out = [0u8; 3];
        for (idx, ch) in trimmed.chars().enumerate() {
            let Ok(v) = u8::from_str_radix(&ch.to_string(), 16) else {
                return fallback;
            };
            out[idx] = v * 17;
        }
        return out;
    }
    fallback
}

/// Convert sRGB byte `[0..=255]` into linear light `[0.0..=1.0]`.
pub(crate) fn srgb_byte_to_linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub(crate) fn hex_to_linear_rgb(hex: &str, fallback: [u8; 3]) -> [f32; 3] {
    let bytes = parse_hex_rgb(hex, fallback);
    [
        srgb_byte_to_linear(bytes[0]),
        srgb_byte_to_linear(bytes[1]),
        srgb_byte_to_linear(bytes[2]),
    ]
}

pub(crate) fn normal_matrix_from_model(model: Mat4) -> Mat4 {
    let inv = model.inverse();
    if inv.is_finite() {
        inv.transpose()
    } else {
        Mat4::IDENTITY
    }
}

struct LightRig {
    key_dir: Vec3,
    fill_dir: Vec3,
    rim_dir: Vec3,
    key_color: [f32; 4],
    fill_color: [f32; 4],
    rim_color: [f32; 4],
    ambient_color: [f32; 4],
}

fn build_light_rig(preset: LightingPreset) -> LightRig {
    match preset {
        LightingPreset::StudioThreePoint => LightRig {
            key_dir: Vec3::new(0.55, 0.78, 0.62).normalize(),
            fill_dir: Vec3::new(-0.72, 0.35, 0.45).normalize(),
            rim_dir: Vec3::new(-0.25, 0.55, -0.82).normalize(),
            key_color: [1.0, 0.97, 0.92, 1.05],
            fill_color: [0.80, 0.88, 1.0, 0.65],
            rim_color: [0.95, 0.97, 1.0, 0.90],
            ambient_color: [0.68, 0.72, 0.80, 0.35],
        },
        LightingPreset::SoftDaylight => LightRig {
            key_dir: Vec3::new(0.42, 0.90, 0.38).normalize(),
            fill_dir: Vec3::new(-0.60, 0.48, 0.40).normalize(),
            rim_dir: Vec3::new(-0.18, 0.60, -0.78).normalize(),
            key_color: [1.0, 0.98, 0.94, 1.15],
            fill_color: [0.74, 0.85, 1.0, 0.85],
            rim_color: [1.0, 0.97, 0.92, 0.55],
            ambient_color: [0.78, 0.84, 0.92, 0.45],
        },
        LightingPreset::RimDramatic => LightRig {
            key_dir: Vec3::new(0.70, 0.62, 0.35).normalize(),
            fill_dir: Vec3::new(-0.65, 0.25, 0.40).normalize(),
            rim_dir: Vec3::new(-0.35, 0.58, -0.74).normalize(),
            key_color: [1.0, 0.92, 0.82, 1.25],
            fill_color: [0.58, 0.68, 0.92, 0.32],
            rim_color: [0.88, 0.94, 1.0, 1.45],
            ambient_color: [0.42, 0.46, 0.56, 0.22],
        },
        LightingPreset::Flat => LightRig {
            key_dir: Vec3::new(0.25, 0.85, 0.75).normalize(),
            fill_dir: Vec3::new(-0.45, 0.65, 0.65).normalize(),
            rim_dir: Vec3::new(0.0, 0.6, -0.8).normalize(),
            key_color: [1.0, 1.0, 1.0, 0.85],
            fill_color: [1.0, 1.0, 1.0, 0.80],
            rim_color: [1.0, 1.0, 1.0, 0.35],
            ambient_color: [0.95, 0.95, 0.95, 0.75],
        },
    }
}

/// Build the shared [`FrameUniforms`] for one evaluated frame.
pub(crate) fn build_frame_uniforms(frame: &EvaluatedFrame) -> (FrameUniforms, [f32; 2]) {
    let w = frame.resolution[0].max(1) as f32;
    let h = frame.resolution[1].max(1) as f32;
    let aspect = w / h;
    let near = frame.camera.depth_range[0].max(1e-3);
    let far = frame.camera.depth_range[1].max(near + 0.1);
    let view = frame.camera.view_matrix();
    let proj = frame.camera.proj_matrix(aspect);
    let view_proj = proj * view;

    let rig = build_light_rig(frame.look.lighting);
    let center = frame.camera.target;
    let light_pos = center + rig.key_dir * 10.0;
    let light_view = glam::camera::rh::view::look_at_mat4(light_pos, center, Vec3::Y);
    let light_proj = glam::camera::rh::proj::directx::orthographic(-5.0, 5.0, -5.0, 5.0, 0.5, 24.0);
    let light_view_proj = light_proj * light_view;

    let preset_id = match frame.look.preset {
        LookPreset::ToonClean => 0.0,
        LookPreset::ToonEditorial => 1.0,
        LookPreset::MinimalPbr => 2.0,
    };
    let outline_enabled = if frame.look.outline.enabled
        && matches!(
            frame.look.preset,
            LookPreset::ToonClean | LookPreset::ToonEditorial
        ) {
        1.0
    } else {
        0.0
    };
    let tm_id = match frame.look.tone_mapping {
        ToneMapping::Agx => 0.0,
        ToneMapping::Linear => 1.0,
        ToneMapping::Reinhard => 2.0,
    };
    let outline_bytes = parse_hex_rgb(&frame.look.outline.color, [24, 24, 27]);
    let bg_lin = frame
        .look
        .background_color
        .as_deref()
        .map(|s| hex_to_linear_rgb(s, [238, 240, 243]))
        .unwrap_or([0.04, 0.04, 0.05]);

    let uniforms = FrameUniforms {
        view_proj: view_proj.to_cols_array_2d(),
        view: view.to_cols_array_2d(),
        light_view_proj: light_view_proj.to_cols_array_2d(),
        depth_range: [
            near,
            far,
            outline_enabled,
            frame.look.outline.width_px.max(1.0),
        ],
        key_dir_and_type: [rig.key_dir.x, rig.key_dir.y, rig.key_dir.z, preset_id],
        fill_dir_and_tm: [rig.fill_dir.x, rig.fill_dir.y, rig.fill_dir.z, tm_id],
        rim_dir_and_pad: [rig.rim_dir.x, rig.rim_dir.y, rig.rim_dir.z, 0.0],
        key_color: rig.key_color,
        fill_color: rig.fill_color,
        rim_color: rig.rim_color,
        ambient_color: rig.ambient_color,
        outline_color: [
            f32::from(outline_bytes[0]) / 255.0,
            f32::from(outline_bytes[1]) / 255.0,
            f32::from(outline_bytes[2]) / 255.0,
            1.0,
        ],
        bg_color: [bg_lin[0], bg_lin[1], bg_lin[2], 1.0],
        camera_pos: [
            frame.camera.position.x,
            frame.camera.position.y,
            frame.camera.position.z,
            0.0,
        ],
    };
    (uniforms, [near, far])
}

/// Align `bytes_per_row` up to `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT` (256 bytes).
pub(crate) fn aligned_bytes_per_row(width: u32, bytes_per_pixel: u32) -> u32 {
    let raw = width.saturating_mul(bytes_per_pixel);
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    raw.div_ceil(align) * align
}

pub(crate) fn create_readback_buffer(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
) -> (wgpu::Buffer, u32) {
    let padded_row = aligned_bytes_per_row(width, bytes_per_pixel);
    let size = u64::from(padded_row) * u64::from(height);
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    (buf, padded_row)
}

pub(crate) fn encode_texture_copy(
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    buffer: &wgpu::Buffer,
    padded_row: u32,
    width: u32,
    height: u32,
) {
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

pub(crate) fn read_mapped_rows(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
    padded_row: u32,
) -> Result<Vec<u8>, RenderError> {
    let slice = buffer.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ignored = tx.send(res);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|err| RenderError::Readback(err.to_string()))?;
    let map_res = rx
        .recv()
        .map_err(|err| RenderError::Readback(err.to_string()))?;
    map_res.map_err(|err| RenderError::Readback(err.to_string()))?;
    let bytes = unpack_mapped_rows(buffer, width, height, bytes_per_pixel, padded_row);
    buffer.unmap();
    Ok(bytes)
}

pub(crate) fn unpack_mapped_rows(
    buffer: &wgpu::Buffer,
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
    padded_row: u32,
) -> Vec<u8> {
    let view = buffer.slice(..).get_mapped_range();
    let unpadded_row = (width * bytes_per_pixel) as usize;
    let stride = padded_row as usize;
    let mut out = Vec::with_capacity(unpadded_row * height as usize);
    for y in 0..height as usize {
        let start = y * stride;
        out.extend_from_slice(&view[start..start + unpadded_row]);
    }
    drop(view);
    out
}

/// Normalize linear view-space depth (`R32Float` meters) over Shot-fixed `[near, far]`.
pub(crate) fn normalize_depth_u16(raw_depth_bytes: &[u8], depth_range: [f32; 2]) -> Vec<u16> {
    let near = depth_range[0].max(1e-3);
    let far = depth_range[1].max(near + 1e-3);
    let inv_span = 1.0 / (far - near);
    let mut out = Vec::with_capacity(raw_depth_bytes.len() / 4);
    for chunk in raw_depth_bytes.as_chunks::<4>().0 {
        let d = f32::from_le_bytes(*chunk);
        if !d.is_finite() || d <= 0.0 {
            out.push(0);
        } else {
            let t = ((d - near) * inv_span).clamp(0.0, 1.0);
            out.push(((1.0 - t) * 65535.0).round() as u16);
        }
    }
    out
}

/// Strip alpha bytes from an tightly packed RGBA8 buffer to produce RGB8.
pub(crate) fn strip_alpha_rgb(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity((rgba.len() / 4) * 3);
    for px in rgba.as_chunks::<4>().0 {
        out.push(px[0]);
        out.push(px[1]);
        out.push(px[2]);
    }
    out
}

/// Convert premultiplied RGBA8 bytes (from `vello_hybrid` / `vello_cpu`) into straight RGBA8.
pub(crate) fn unpremultiply_rgba8(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for px in premul.as_chunks::<4>().0 {
        let a = px[3];
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(px);
        } else {
            let af = f32::from(a) / 255.0;
            let unp = |c: u8| ((f32::from(c) / af).round().clamp(0.0, 255.0)) as u8;
            out.extend_from_slice(&[unp(px[0]), unp(px[1]), unp(px[2]), a]);
        }
    }
    out
}
