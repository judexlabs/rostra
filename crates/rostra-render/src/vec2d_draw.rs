//! Shared `vello_hybrid` / `vello_cpu` 2D vector drawing, alpha-over compositing, and non-AA masks.

use std::collections::{BTreeMap, HashMap};

use rostra_geom::{
    FillRule2d, LineCap2d, LineJoin2d, PathSegment2d, Puppet2dScene, PuppetPart, PuppetStroke,
};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Rect, RoundedRect, Shape, Stroke};
use vello_cpu::peniko::Fill;
use vello_hybrid::{RenderSize, Scene as HybridScene, TextureBindings};

use crate::device::RenderContext;
use crate::error::RenderError;
use crate::uniforms::{create_readback_buffer, encode_texture_copy, read_mapped_rows};

/// Parse `#rgb`, `#rgba`, `#rrggbb`, or `#rrggbbaa` hex color into straight RGBA8 bytes.
pub(crate) fn parse_hex_rgba(hex: &str, fallback: [u8; 4]) -> [u8; 4] {
    let s = hex.trim().trim_start_matches('#');
    match s.len() {
        3 => {
            let Some(r) = hex_nibble(s.as_bytes()[0]) else {
                return fallback;
            };
            let Some(g) = hex_nibble(s.as_bytes()[1]) else {
                return fallback;
            };
            let Some(b) = hex_nibble(s.as_bytes()[2]) else {
                return fallback;
            };
            [r * 17, g * 17, b * 17, 255]
        }
        4 => {
            let Some(r) = hex_nibble(s.as_bytes()[0]) else {
                return fallback;
            };
            let Some(g) = hex_nibble(s.as_bytes()[1]) else {
                return fallback;
            };
            let Some(b) = hex_nibble(s.as_bytes()[2]) else {
                return fallback;
            };
            let Some(a) = hex_nibble(s.as_bytes()[3]) else {
                return fallback;
            };
            [r * 17, g * 17, b * 17, a * 17]
        }
        6 => {
            let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&s[0..2], 16),
                u8::from_str_radix(&s[2..4], 16),
                u8::from_str_radix(&s[4..6], 16),
            ) else {
                return fallback;
            };
            [r, g, b, 255]
        }
        8 => {
            let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                u8::from_str_radix(&s[0..2], 16),
                u8::from_str_radix(&s[2..4], 16),
                u8::from_str_radix(&s[4..6], 16),
                u8::from_str_radix(&s[6..8], 16),
            ) else {
                return fallback;
            };
            [r, g, b, a]
        }
        _ => fallback,
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Compute per-part 2D affine transforms from articulated `Joint2d` rotations (cycle-safe).
pub(crate) fn compute_part_transforms_2d(
    puppet: &Puppet2dScene,
    joint_angles_deg: &BTreeMap<String, f32>,
) -> HashMap<String, Affine> {
    let by_name: HashMap<&str, usize> = puppet
        .joints
        .iter()
        .enumerate()
        .map(|(i, j)| (j.name.as_str(), i))
        .collect();
    let mut cache: Vec<Option<Affine>> = vec![None; puppet.joints.len()];
    let mut visiting = vec![false; puppet.joints.len()];
    let mut part_joint: HashMap<&str, usize> = HashMap::new();

    for (idx, joint) in puppet.joints.iter().enumerate() {
        resolve_joint(
            puppet,
            idx,
            joint_angles_deg,
            &by_name,
            &mut cache,
            &mut visiting,
        );
        if let Some(pid) = joint.part_id.as_deref() {
            part_joint.insert(pid, idx);
        }
    }

    let part_by_id: HashMap<&str, &PuppetPart> =
        puppet.parts.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut out = HashMap::with_capacity(puppet.parts.len());
    for part in &puppet.parts {
        let mut cur: Option<&str> = Some(part.id.as_str());
        let mut seen = Vec::new();
        let mut chosen = Affine::IDENTITY;
        while let Some(id) = cur {
            if seen.contains(&id) {
                break;
            }
            seen.push(id);
            if let Some(&ji) = part_joint.get(id) {
                chosen = cache[ji].unwrap_or(Affine::IDENTITY);
                break;
            }
            cur = part_by_id.get(id).and_then(|p| p.parent_id.as_deref());
        }
        out.insert(part.id.clone(), chosen);
    }
    out
}

fn resolve_joint(
    puppet: &Puppet2dScene,
    idx: usize,
    angles: &BTreeMap<String, f32>,
    by_name: &HashMap<&str, usize>,
    cache: &mut [Option<Affine>],
    visiting: &mut [bool],
) -> Affine {
    if let Some(aff) = cache[idx] {
        return aff;
    }
    if visiting[idx] {
        return Affine::IDENTITY;
    }
    visiting[idx] = true;
    let joint = &puppet.joints[idx];
    let mut deg = angles.get(&joint.name).copied().unwrap_or(0.0);
    if !deg.is_finite() {
        deg = 0.0;
    }
    if let Some(min_a) = joint.min_angle_deg {
        deg = deg.max(min_a);
    }
    if let Some(max_a) = joint.max_angle_deg {
        deg = deg.min(max_a);
    }
    let px = f64::from(joint.pivot[0]);
    let py = f64::from(joint.pivot[1]);
    let local = Affine::translate((px, py))
        * Affine::rotate(f64::from(deg.to_radians()))
        * Affine::translate((-px, -py));
    let world = match joint
        .parent
        .as_deref()
        .and_then(|p| by_name.get(p).copied())
    {
        Some(pi) if pi != idx => {
            resolve_joint(puppet, pi, angles, by_name, cache, visiting) * local
        }
        _ => local,
    };
    visiting[idx] = false;
    cache[idx] = Some(world);
    world
}

fn build_bez_path(segments: &[PathSegment2d]) -> BezPath {
    let mut path = BezPath::new();
    for seg in segments {
        match *seg {
            PathSegment2d::MoveTo { p } => path.move_to((f64::from(p[0]), f64::from(p[1]))),
            PathSegment2d::LineTo { p } => path.line_to((f64::from(p[0]), f64::from(p[1]))),
            PathSegment2d::QuadTo { c, p } => path.quad_to(
                (f64::from(c[0]), f64::from(c[1])),
                (f64::from(p[0]), f64::from(p[1])),
            ),
            PathSegment2d::CubicTo { c1, c2, p } => path.curve_to(
                (f64::from(c1[0]), f64::from(c1[1])),
                (f64::from(c2[0]), f64::from(c2[1])),
                (f64::from(p[0]), f64::from(p[1])),
            ),
            PathSegment2d::Close => path.close_path(),
        }
    }
    path
}

fn convert_fill_rule(rule: FillRule2d) -> Fill {
    match rule {
        FillRule2d::NonZero => Fill::NonZero,
        FillRule2d::EvenOdd => Fill::EvenOdd,
    }
}

fn convert_stroke(stroke: &PuppetStroke) -> Stroke {
    let cap = match stroke.cap {
        LineCap2d::Butt => Cap::Butt,
        LineCap2d::Round => Cap::Round,
        LineCap2d::Square => Cap::Square,
    };
    let join = match stroke.join {
        LineJoin2d::Miter => Join::Miter,
        LineJoin2d::Round => Join::Round,
        LineJoin2d::Bevel => Join::Bevel,
    };
    Stroke::new(f64::from(stroke.width.max(0.0)))
        .with_caps(cap)
        .with_join(join)
        .with_miter_limit(f64::from(stroke.miter_limit.max(1.0)))
}

fn rgba_paint(rgba: [u8; 4]) -> AlphaColor<Srgb> {
    AlphaColor::<Srgb>::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3])
}

/// Rasterize a puppet/vector scene onto a transparent premultiplied RGBA8 canvas using
/// the shared `wgpu` `vello_hybrid` renderer (hardware) or `vello_cpu` (software fallback).
///
/// Note: `path.segments` already bake SVG transforms and RGBA already multiplies group opacity;
/// never re-apply `PuppetPath::transform` or `PuppetPart::opacity`.
pub(crate) fn rasterize_puppet_overlay_premul(
    ctx: &mut RenderContext,
    puppet: &Puppet2dScene,
    part_affines: &HashMap<String, Affine>,
    world_tf: Affine,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    let w_u16 = u16::try_from(width)
        .map_err(|_| RenderError::InvalidInput("2D overlay width exceeds u16::MAX".to_owned()))?;
    let h_u16 = u16::try_from(height)
        .map_err(|_| RenderError::InvalidInput("2D overlay height exceeds u16::MAX".to_owned()))?;

    if let (Some(renderer), Some(resources)) =
        (ctx.vello_renderer.as_mut(), ctx.vello_resources.as_mut())
    {
        let mut scene = HybridScene::new(w_u16, h_u16);
        for part in &puppet.parts {
            if !part.visible {
                continue;
            }
            let tf = world_tf
                * part_affines
                    .get(&part.id)
                    .copied()
                    .unwrap_or(Affine::IDENTITY);
            scene.set_transform(tf);
            for path in &part.paths {
                if !path.visible || path.segments.is_empty() {
                    continue;
                }
                let bez = build_bez_path(&path.segments);
                if let Some(fill) = &path.fill {
                    scene.set_fill_rule(convert_fill_rule(fill.fill_rule));
                    scene.set_paint(rgba_paint(fill.rgba));
                    scene.fill_path(&bez);
                }
                if let Some(stroke) = &path.stroke {
                    scene.set_stroke(convert_stroke(stroke));
                    scene.set_paint(rgba_paint(stroke.rgba));
                    scene.stroke_path(&bez);
                }
            }
        }
        render_hybrid_to_premul(
            &ctx.device,
            &ctx.queue,
            renderer,
            resources,
            &scene,
            width,
            height,
        )
    } else {
        let mut rc = vello_cpu::RenderContext::new(w_u16, h_u16);
        let mut resources = vello_cpu::Resources::new();
        for part in &puppet.parts {
            if !part.visible {
                continue;
            }
            let tf = world_tf
                * part_affines
                    .get(&part.id)
                    .copied()
                    .unwrap_or(Affine::IDENTITY);
            rc.set_transform(tf);
            for path in &part.paths {
                if !path.visible || path.segments.is_empty() {
                    continue;
                }
                let bez = build_bez_path(&path.segments);
                if let Some(fill) = &path.fill {
                    rc.set_fill_rule(convert_fill_rule(fill.fill_rule));
                    rc.set_paint(rgba_paint(fill.rgba));
                    rc.fill_path(&bez);
                }
                if let Some(stroke) = &path.stroke {
                    rc.set_stroke(convert_stroke(stroke));
                    rc.set_paint(rgba_paint(stroke.rgba));
                    rc.stroke_path(&bez);
                }
            }
        }
        rc.flush();
        let mut pixmap = vello_cpu::Pixmap::new(w_u16, h_u16);
        rc.render(&mut pixmap, &mut resources);
        Ok(pixmap.data_as_u8_slice().to_vec())
    }
}

/// Rasterize a solid rounded backing rectangle (for captions/annotations) to premultiplied RGBA8.
pub(crate) fn rasterize_rounded_rect_premul(
    ctx: &mut RenderContext,
    rect: [f64; 4],
    radius: f64,
    fill_rgba: [u8; 4],
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    let w_u16 = u16::try_from(width)
        .map_err(|_| RenderError::InvalidInput("2D overlay width exceeds u16::MAX".to_owned()))?;
    let h_u16 = u16::try_from(height)
        .map_err(|_| RenderError::InvalidInput("2D overlay height exceeds u16::MAX".to_owned()))?;
    let rr = RoundedRect::from_rect(Rect::new(rect[0], rect[1], rect[2], rect[3]), radius);
    let path = rr.to_path(0.1);

    if let (Some(renderer), Some(resources)) =
        (ctx.vello_renderer.as_mut(), ctx.vello_resources.as_mut())
    {
        let mut scene = HybridScene::new(w_u16, h_u16);
        scene.set_paint(rgba_paint(fill_rgba));
        scene.fill_path(&path);
        render_hybrid_to_premul(
            &ctx.device,
            &ctx.queue,
            renderer,
            resources,
            &scene,
            width,
            height,
        )
    } else {
        let mut rc = vello_cpu::RenderContext::new(w_u16, h_u16);
        let mut resources = vello_cpu::Resources::new();
        rc.set_paint(rgba_paint(fill_rgba));
        rc.fill_path(&path);
        rc.flush();
        let mut pixmap = vello_cpu::Pixmap::new(w_u16, h_u16);
        rc.render(&mut pixmap, &mut resources);
        Ok(pixmap.data_as_u8_slice().to_vec())
    }
}

fn render_hybrid_to_premul(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut vello_hybrid::Renderer,
    resources: &mut vello_hybrid::Resources,
    scene: &HybridScene,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, RenderError> {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rostra-2d-overlay-texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("rostra-2d-overlay-encoder"),
    });
    renderer
        .render(
            scene,
            resources,
            device,
            queue,
            &mut encoder,
            &RenderSize { width, height },
            &view,
            &TextureBindings::new(),
        )
        .map_err(|err| RenderError::VelloHybrid(err.to_string()))?;
    let (rb, padded_row) = create_readback_buffer(device, "overlay-readback", width, height, 4);
    encode_texture_copy(&mut encoder, &tex, &rb, padded_row, width, height);
    queue.submit(Some(encoder.finish()));
    read_mapped_rows(device, &rb, width, height, 4, padded_row)
}

/// Premultiplied RGBA8 alpha-over composite onto straight-alpha RGBA8 destination buffer.
pub(crate) fn composite_premul_over_straight(dst_rgba: &mut [u8], src_premul: &[u8]) {
    for (dst, src) in dst_rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src_premul.as_chunks::<4>().0.iter())
    {
        let sa = f32::from(src[3]) / 255.0;
        if sa <= 0.0 {
            continue;
        }
        if src[3] == 255 {
            *dst = *src;
            continue;
        }
        let da = f32::from(dst[3]) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            *dst = [0, 0, 0, 0];
            continue;
        }
        let blend = |dc: u8, sc_premul: u8| -> u8 {
            let df = (f32::from(dc) / 255.0) * da;
            let sf = f32::from(sc_premul) / 255.0;
            (((sf + df * (1.0 - sa)) / out_a) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        dst[0] = blend(dst[0], src[0]);
        dst[1] = blend(dst[1], src[1]);
        dst[2] = blend(dst[2], src[2]);
        dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// Write non-anti-aliased coverage mask (`alpha >= 128`, i.e. `>= 0.5`) with exact locked RGB.
pub(crate) fn write_non_aa_mask(mask_rgb: &mut [u8], src_premul: &[u8], color: [u8; 3]) {
    for (dst, src) in mask_rgb
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(src_premul.as_chunks::<4>().0.iter())
    {
        if src[3] >= 128 {
            *dst = color;
        }
    }
}
