//! Frame execution orchestrating shadow map, Pass 1 MRT G-Buffer, Pass 2 beauty, and readback.

use rostra_ir::EvaluatedFrame;
use wgpu::util::DeviceExt;

use crate::card_25d::{
    build_card_quad, card_normal_matrix, derive_puppet_pose, rasterize_25d_card_texture,
};
use crate::device::{RenderContext, RenderPipelines};
use crate::error::RenderError;
use crate::gpu_mesh::prepare_mesh_draw;
use crate::pass_gbuffer::GBufferTargets;
use crate::pass_record::{
    MeshDrawBundle, PreparedCardDraw, record_beauty_pass, record_gbuffer_pass, record_outline_pass,
    record_shadow_pass,
};
use crate::types::{FrameBuffers3d, GpuAssetBank};
use crate::uniforms::{
    CardUniforms, build_frame_uniforms, create_readback_buffer, encode_texture_copy,
    normalize_depth_u16, parse_hex_rgb, read_mapped_rows, strip_alpha_rgb,
};

/// Execute Pass 1 (shadow + MRT G-Buffer) and Pass 2 (Toon/PBR + 2.5D cards + Sobel/AgX)
/// for one evaluated frame, returning CPU-readable `beauty_rgba`, `depth_u16`, `normal_rgb`, and `mask_rgb`.
pub fn render_3d_passes(
    ctx: &mut RenderContext,
    frame: &EvaluatedFrame,
    assets: &GpuAssetBank,
) -> Result<FrameBuffers3d, RenderError> {
    let width = frame.resolution[0];
    let height = frame.resolution[1];
    let max_dim = ctx.device.limits().max_texture_dimension_2d;
    if width == 0 || height == 0 || width > max_dim || height > max_dim {
        return Err(RenderError::InvalidInput(format!(
            "invalid render resolution {width}x{height} (max {max_dim})"
        )));
    }

    // Rasterize (or reuse cached) 2.5D card textures before borrowing compiled pipelines.
    let mut card_keys: Vec<(String, String)> = Vec::new();
    for entity in frame.entities.values() {
        if !entity.visible {
            continue;
        }
        if let Some(puppet) = assets.puppets.get(&entity.asset_id) {
            let pose = derive_puppet_pose(entity, assets.puppet_poses.get(&entity.asset_id));
            let card = rasterize_25d_card_texture(ctx, puppet, &pose)?;
            card_keys.push((entity.entity_id.clone(), card.cache_key));
        }
    }

    let _ = ctx.ensure_pipelines();
    let pipelines = ctx
        .pipelines
        .as_ref()
        .ok_or_else(|| RenderError::InvalidInput("pipelines failed to initialize".to_owned()))?;
    let (frame_uniforms, depth_range) = build_frame_uniforms(frame);
    let frame_buf = ctx
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame-uniforms"),
            contents: bytemuck::bytes_of(&frame_uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });

    let targets = GBufferTargets::allocate(&ctx.device, width, height);
    let beauty_hdr = create_color_tex(
        &ctx.device,
        "beauty-hdr",
        width,
        height,
        wgpu::TextureFormat::Rgba16Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let beauty_hdr_view = beauty_hdr.create_view(&wgpu::TextureViewDescriptor::default());
    let beauty_out = create_color_tex(
        &ctx.device,
        "beauty-out",
        width,
        height,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let beauty_out_view = beauty_out.create_view(&wgpu::TextureViewDescriptor::default());

    let mesh_draws = build_mesh_draws(ctx, pipelines, frame, assets);
    let card_draws = build_card_draws(ctx, pipelines, frame, assets, &card_keys);

    let gbuf_frame_bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gbuf-frame-bg"),
        layout: &pipelines.gbuffer.frame_bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: frame_buf.as_entire_binding(),
        }],
    });
    let beauty_frame_bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("beauty-frame-bg"),
        layout: &pipelines.beauty.frame_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&targets.shadow_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&pipelines.beauty.shadow_sampler),
            },
        ],
    });
    let outline_bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("outline-bg"),
        layout: &pipelines.beauty.outline_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&beauty_hdr_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&targets.linear_depth_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&targets.normal_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&targets.mask_view),
            },
        ],
    });

    let mut encoder = ctx
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rostra-3d-frame-encoder"),
        });

    record_shadow_pass(
        &mut encoder,
        pipelines,
        &targets,
        &gbuf_frame_bg,
        &mesh_draws,
        &card_draws,
    );
    record_gbuffer_pass(
        &mut encoder,
        pipelines,
        &targets,
        &gbuf_frame_bg,
        &mesh_draws,
        &card_draws,
    );
    record_beauty_pass(
        &mut encoder,
        pipelines,
        frame.look.preset,
        &frame_uniforms,
        &targets,
        &beauty_hdr_view,
        &gbuf_frame_bg,
        &beauty_frame_bg,
        &mesh_draws,
        &card_draws,
    );
    record_outline_pass(&mut encoder, pipelines, &beauty_out_view, &outline_bg);

    let (rb_beauty, pr_beauty) = create_readback_buffer(&ctx.device, "rb-beauty", width, height, 4);
    let (rb_depth, pr_depth) = create_readback_buffer(&ctx.device, "rb-depth", width, height, 4);
    let (rb_normal, pr_normal) = create_readback_buffer(&ctx.device, "rb-normal", width, height, 4);
    let (rb_mask, pr_mask) = create_readback_buffer(&ctx.device, "rb-mask", width, height, 4);

    encode_texture_copy(
        &mut encoder,
        &beauty_out,
        &rb_beauty,
        pr_beauty,
        width,
        height,
    );
    encode_texture_copy(
        &mut encoder,
        &targets.linear_depth_tex,
        &rb_depth,
        pr_depth,
        width,
        height,
    );
    encode_texture_copy(
        &mut encoder,
        &targets.normal_tex,
        &rb_normal,
        pr_normal,
        width,
        height,
    );
    encode_texture_copy(
        &mut encoder,
        &targets.mask_tex,
        &rb_mask,
        pr_mask,
        width,
        height,
    );

    ctx.queue.submit(Some(encoder.finish()));

    let beauty_rgba = read_mapped_rows(&ctx.device, &rb_beauty, width, height, 4, pr_beauty)?;
    let depth_raw = read_mapped_rows(&ctx.device, &rb_depth, width, height, 4, pr_depth)?;
    let normal_rgba = read_mapped_rows(&ctx.device, &rb_normal, width, height, 4, pr_normal)?;
    let mask_rgba = read_mapped_rows(&ctx.device, &rb_mask, width, height, 4, pr_mask)?;

    Ok(FrameBuffers3d {
        width,
        height,
        beauty_rgba,
        depth_u16: normalize_depth_u16(&depth_raw, depth_range),
        normal_rgb: strip_alpha_rgb(&normal_rgba),
        mask_rgb: strip_alpha_rgb(&mask_rgba),
        depth_range,
        backend: ctx.backend,
        adapter_id: ctx.adapter_id.clone(),
    })
}

fn create_color_tex(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn build_mesh_draws(
    ctx: &RenderContext,
    pipelines: &RenderPipelines,
    frame: &EvaluatedFrame,
    assets: &GpuAssetBank,
) -> Vec<MeshDrawBundle> {
    let mut draws = Vec::new();
    for entity in frame.entities.values() {
        if !entity.visible {
            continue;
        }
        let Some(asset) = assets.meshes.get(&entity.asset_id) else {
            continue;
        };
        let Some(draw) = prepare_mesh_draw(&ctx.device, &ctx.queue, frame, entity, asset) else {
            continue;
        };
        let gbuf_bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh-gbuf-bg"),
            layout: &pipelines.gbuffer.entity_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: draw.entity_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: draw.joint_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: draw.morph_pos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: draw.morph_nrm_buf.as_entire_binding(),
                },
            ],
        });
        let beauty_bg = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh-beauty-bg"),
            layout: &pipelines.beauty.entity_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: draw.entity_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: draw.joint_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: draw.morph_pos_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: draw.morph_nrm_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&draw.base_tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&pipelines.beauty.linear_sampler),
                },
            ],
        });
        draws.push((draw, gbuf_bg, beauty_bg));
    }
    draws
}

fn build_card_draws(
    ctx: &RenderContext,
    pipelines: &RenderPipelines,
    frame: &EvaluatedFrame,
    assets: &GpuAssetBank,
    card_keys: &[(String, String)],
) -> Vec<PreparedCardDraw> {
    let mut draws = Vec::new();
    for (entity_id, cache_key) in card_keys {
        let Some(entity) = frame.entities.get(entity_id) else {
            continue;
        };
        let Some(puppet) = assets.puppets.get(&entity.asset_id) else {
            continue;
        };
        let Some(tex) = ctx.card_gpu_texture(cache_key) else {
            continue;
        };
        let (verts, indices) = build_card_quad(puppet, frame.pixels_per_unit);
        let vertex_buf = ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("card-vb"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buf = ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("card-ib"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let model = entity.matrix();
        let mask_bytes = frame
            .mask_colors
            .get(entity_id)
            .map(|h| parse_hex_rgb(h, [255, 255, 255]))
            .unwrap_or([255, 255, 255]);
        let uniforms = CardUniforms {
            model: model.to_cols_array_2d(),
            normal_matrix: card_normal_matrix(model),
            mask_color: [
                f32::from(mask_bytes[0]) / 255.0,
                f32::from(mask_bytes[1]) / 255.0,
                f32::from(mask_bytes[2]) / 255.0,
                1.0,
            ],
        };
        let card_buf = ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("card-uniforms"),
                contents: bytemuck::bytes_of(&uniforms),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let tex_view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("card-bg"),
            layout: &pipelines.gbuffer.card_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: card_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&pipelines.gbuffer.card_sampler),
                },
            ],
        });
        draws.push(PreparedCardDraw {
            vertex_buf,
            index_buf,
            bind_group,
        });
    }
    draws
}
