//! 2.5D SVG puppet rasterization via `vello_hybrid` (hardware) or `vello_cpu` (software fallback).

use std::collections::{BTreeMap, HashMap};

use glam::{Mat4, Quat, Vec3};
use rostra_geom::{
    FillRule2d, LineCap2d, LineJoin2d, PathSegment2d, Puppet2dScene, PuppetPart, PuppetStroke,
};
use rostra_ir::EntityTransform;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Stroke};
use vello_cpu::peniko::Fill;
use vello_hybrid::{RenderSize, Scene as HybridScene, TextureBindings};

use crate::device::RenderContext;
use crate::error::RenderError;
use crate::types::{CardTexture, CardVertex, Puppet2dPose};
use crate::uniforms::{
    create_readback_buffer, encode_texture_copy, read_mapped_rows, unpremultiply_rgba8,
};

/// Build a centered quad mesh for a 2.5D card matching `rostra_geom::ResolvedAssetBank::local_bounds`.
pub(crate) fn build_card_quad(
    puppet: &Puppet2dScene,
    pixels_per_unit: f32,
) -> ([CardVertex; 4], [u32; 6]) {
    let ppu = if pixels_per_unit.is_finite() && pixels_per_unit > 0.0 {
        pixels_per_unit
    } else {
        rostra_ir::DEFAULT_PIXELS_PER_UNIT
    };
    let half_w = puppet.viewbox_px[0].max(1.0) * 0.5 / ppu;
    let half_h = puppet.viewbox_px[1].max(1.0) * 0.5 / ppu;
    let n = [0.0, 0.0, 1.0];
    let verts = [
        CardVertex {
            position: [-half_w, half_h, 0.0],
            normal: n,
            uv: [0.0, 0.0],
        },
        CardVertex {
            position: [half_w, half_h, 0.0],
            normal: n,
            uv: [1.0, 0.0],
        },
        CardVertex {
            position: [half_w, -half_h, 0.0],
            normal: n,
            uv: [1.0, 1.0],
        },
        CardVertex {
            position: [-half_w, -half_h, 0.0],
            normal: n,
            uv: [0.0, 1.0],
        },
    ];
    let indices = [0, 3, 2, 0, 2, 1];
    (verts, indices)
}

/// Derive a [`Puppet2dPose`] from an evaluated entity transform and optional explicit override.
pub(crate) fn derive_puppet_pose(
    entity: &EntityTransform,
    explicit: Option<&Puppet2dPose>,
) -> Puppet2dPose {
    let mut pose = explicit.cloned().unwrap_or_default();
    if pose.active_variants.is_empty() && !entity.variants.is_empty() {
        let mut variants: Vec<String> = entity.variants.values().cloned().collect();
        variants.sort();
        variants.dedup();
        pose.active_variants = variants;
    }
    for (bone, quat) in &entity.bone_rotations {
        let angle_deg = z_rotation_deg(*quat);
        pose.joint_angles_deg
            .entry(bone.clone())
            .or_insert(angle_deg);
    }
    pose
}

fn z_rotation_deg(q: Quat) -> f32 {
    let v = q.normalize() * Vec3::X;
    v.y.atan2(v.x).to_degrees()
}

/// Compute per-part 2D affine transforms from articulated `Joint2d` rotations (cycle-safe).
fn compute_part_transforms(
    puppet: &Puppet2dScene,
    joint_angles_deg: &BTreeMap<String, f32>,
) -> HashMap<String, Affine> {
    let joint_by_name: HashMap<&str, usize> = puppet
        .joints
        .iter()
        .enumerate()
        .map(|(i, j)| (j.name.as_str(), i))
        .collect();
    let mut joint_cache: Vec<Option<Affine>> = vec![None; puppet.joints.len()];
    let mut visiting = vec![false; puppet.joints.len()];

    let mut part_joint: HashMap<&str, usize> = HashMap::new();
    for (idx, joint) in puppet.joints.iter().enumerate() {
        resolve_joint_affine(
            puppet,
            idx,
            joint_angles_deg,
            &joint_by_name,
            &mut joint_cache,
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
                chosen = joint_cache[ji].unwrap_or(Affine::IDENTITY);
                break;
            }
            cur = part_by_id.get(id).and_then(|p| p.parent_id.as_deref());
        }
        out.insert(part.id.clone(), chosen);
    }
    out
}

fn resolve_joint_affine(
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
    let rad = f64::from(deg.to_radians());
    let px = f64::from(joint.pivot[0]);
    let py = f64::from(joint.pivot[1]);
    let local = Affine::translate((px, py)) * Affine::rotate(rad) * Affine::translate((-px, -py));
    let world = match joint
        .parent
        .as_deref()
        .and_then(|p| by_name.get(p).copied())
    {
        Some(pi) if pi != idx => {
            resolve_joint_affine(puppet, pi, angles, by_name, cache, visiting) * local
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

/// Rasterize a posed 2.5D SVG puppet card using `vello_hybrid` (hardware) or `vello_cpu` (software),
/// caching both the straight-alpha CPU buffer and the premultiplied GPU texture by pose key.
pub fn rasterize_25d_card_texture(
    ctx: &mut RenderContext,
    puppet: &Puppet2dScene,
    pose: &Puppet2dPose,
) -> Result<CardTexture, RenderError> {
    let max_dim = ctx.device.limits().max_texture_dimension_2d.min(4096);
    let dims = pose.resolve_dimensions(puppet, max_dim);
    let cache_key = pose.cache_key(puppet, dims);

    if let Some(cached) = ctx.card_cache.get(&cache_key)
        && ctx.card_gpu_cache.contains_key(&cache_key)
    {
        return Ok(cached.clone());
    }

    let posed_puppet = if !pose.active_variants.is_empty() && !puppet.variants.is_empty() {
        let mut cloned = puppet.clone();
        let active: Vec<String> = pose
            .active_variants
            .iter()
            .filter(|v| cloned.variants.contains_key(v.as_str()))
            .cloned()
            .collect();
        if !active.is_empty() {
            cloned
                .set_active_variants(&active)
                .map_err(|err| RenderError::Puppet(err.to_string()))?;
        }
        Some(cloned)
    } else {
        None
    };
    let effective = posed_puppet.as_ref().unwrap_or(puppet);
    let part_affines = compute_part_transforms(effective, &pose.joint_angles_deg);
    let vb_w = f64::from(effective.viewbox_px[0].max(1.0));
    let vb_h = f64::from(effective.viewbox_px[1].max(1.0));
    let view_scale =
        Affine::scale_non_uniform(f64::from(dims[0]) / vb_w, f64::from(dims[1]) / vb_h);

    let (gpu_texture, premul_rgba) = if let (Some(renderer), Some(resources)) =
        (ctx.vello_renderer.as_mut(), ctx.vello_resources.as_mut())
    {
        rasterize_with_hybrid(
            &ctx.device,
            &ctx.queue,
            renderer,
            resources,
            effective,
            &part_affines,
            view_scale,
            dims,
        )?
    } else {
        rasterize_with_cpu(
            &ctx.device,
            &ctx.queue,
            effective,
            &part_affines,
            view_scale,
            dims,
        )?
    };

    let card = CardTexture {
        cache_key: cache_key.clone(),
        width: dims[0],
        height: dims[1],
        rgba8: unpremultiply_rgba8(&premul_rgba),
    };
    ctx.card_gpu_cache.insert(cache_key.clone(), gpu_texture);
    ctx.card_cache.insert(cache_key, card.clone());
    Ok(card)
}

#[allow(clippy::too_many_arguments)]
fn rasterize_with_hybrid(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut vello_hybrid::Renderer,
    resources: &mut vello_hybrid::Resources,
    puppet: &Puppet2dScene,
    part_affines: &HashMap<String, Affine>,
    view_scale: Affine,
    dims: [u32; 2],
) -> Result<(wgpu::Texture, Vec<u8>), RenderError> {
    let w_u16 = u16::try_from(dims[0])
        .map_err(|_| RenderError::InvalidInput("card width exceeds u16::MAX".to_owned()))?;
    let h_u16 = u16::try_from(dims[1])
        .map_err(|_| RenderError::InvalidInput("card height exceeds u16::MAX".to_owned()))?;
    let mut scene = HybridScene::new(w_u16, h_u16);

    for part in &puppet.parts {
        if !part.visible {
            continue;
        }
        let tf = view_scale
            * part_affines
                .get(&part.id)
                .copied()
                .unwrap_or(Affine::IDENTITY);
        scene.set_transform(tf);
        for path in &part.paths {
            if !path.visible || path.segments.is_empty() {
                continue;
            }
            // Note: `path.segments` already have SVG transforms pre-baked and RGBA already has
            // group opacity pre-multiplied; never re-apply `path.transform` or `part.opacity`.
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

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rostra-25d-card-texture"),
        size: wgpu::Extent3d {
            width: dims[0],
            height: dims[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("rostra-25d-card-encoder"),
    });
    renderer
        .render(
            &scene,
            resources,
            device,
            queue,
            &mut encoder,
            &RenderSize {
                width: dims[0],
                height: dims[1],
            },
            &view,
            &TextureBindings::new(),
        )
        .map_err(|err| RenderError::VelloHybrid(err.to_string()))?;

    let (readback, padded_row) =
        create_readback_buffer(device, "card-readback", dims[0], dims[1], 4);
    encode_texture_copy(
        &mut encoder,
        &texture,
        &readback,
        padded_row,
        dims[0],
        dims[1],
    );
    queue.submit(Some(encoder.finish()));
    let premul = read_mapped_rows(device, &readback, dims[0], dims[1], 4, padded_row)?;
    Ok((texture, premul))
}

fn rasterize_with_cpu(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    puppet: &Puppet2dScene,
    part_affines: &HashMap<String, Affine>,
    view_scale: Affine,
    dims: [u32; 2],
) -> Result<(wgpu::Texture, Vec<u8>), RenderError> {
    let w_u16 = u16::try_from(dims[0])
        .map_err(|_| RenderError::InvalidInput("card width exceeds u16::MAX".to_owned()))?;
    let h_u16 = u16::try_from(dims[1])
        .map_err(|_| RenderError::InvalidInput("card height exceeds u16::MAX".to_owned()))?;
    let mut rc = vello_cpu::RenderContext::new(w_u16, h_u16);
    let mut resources = vello_cpu::Resources::new();

    for part in &puppet.parts {
        if !part.visible {
            continue;
        }
        let tf = view_scale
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
    let premul = pixmap.data_as_u8_slice().to_vec();

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rostra-25d-card-texture-cpu"),
        size: wgpu::Extent3d {
            width: dims[0],
            height: dims[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &premul,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(dims[0] * 4),
            rows_per_image: Some(dims[1]),
        },
        wgpu::Extent3d {
            width: dims[0],
            height: dims[1],
            depth_or_array_layers: 1,
        },
    );
    Ok((texture, premul))
}

/// Helper converting an entity's 3D world matrix into `normal_matrix`.
pub(crate) fn card_normal_matrix(model: Mat4) -> [[f32; 4]; 4] {
    crate::uniforms::normal_matrix_from_model(model).to_cols_array_2d()
}

#[cfg(test)]
#[path = "card_25d_tests.rs"]
mod card_25d_tests;
