//! Render pass encoders for shadow depth, Pass 1 MRT G-Buffer, Pass 2 beauty, and Sobel/AgX.

use rostra_ir::LookPreset;

use crate::device::RenderPipelines;
use crate::gpu_mesh::PreparedMeshDraw;
use crate::pass_gbuffer::GBufferTargets;
use crate::uniforms::FrameUniforms;

pub(crate) struct PreparedCardDraw {
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
}

pub(crate) type MeshDrawBundle = (PreparedMeshDraw, wgpu::BindGroup, wgpu::BindGroup);

pub(crate) fn record_shadow_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: &RenderPipelines,
    targets: &GBufferTargets,
    frame_bg: &wgpu::BindGroup,
    mesh_draws: &[MeshDrawBundle],
    card_draws: &[PreparedCardDraw],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("shadow-pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.shadow_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_bind_group(0, frame_bg, &[]);
    pass.set_pipeline(&pipelines.gbuffer.mesh_shadow_pipeline);
    for (draw, gbuf_bg, _) in mesh_draws {
        pass.set_bind_group(1, gbuf_bg, &[]);
        pass.set_vertex_buffer(0, draw.vertex_buf.slice(..));
        pass.set_index_buffer(draw.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..draw.index_count, 0, 0..1);
    }
    pass.set_pipeline(&pipelines.gbuffer.card_shadow_pipeline);
    for card in card_draws {
        pass.set_bind_group(1, &card.bind_group, &[]);
        pass.set_vertex_buffer(0, card.vertex_buf.slice(..));
        pass.set_index_buffer(card.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..6, 0, 0..1);
    }
}

pub(crate) fn record_gbuffer_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: &RenderPipelines,
    targets: &GBufferTargets,
    frame_bg: &wgpu::BindGroup,
    mesh_draws: &[MeshDrawBundle],
    card_draws: &[PreparedCardDraw],
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("gbuffer-mrt-pass"),
        color_attachments: &[
            Some(wgpu::RenderPassColorAttachment {
                view: &targets.linear_depth_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            }),
            Some(wgpu::RenderPassColorAttachment {
                view: &targets.normal_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 128.0 / 255.0,
                        g: 128.0 / 255.0,
                        b: 1.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            }),
            Some(wgpu::RenderPassColorAttachment {
                view: &targets.mask_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            }),
        ],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.hw_depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_bind_group(0, frame_bg, &[]);
    pass.set_pipeline(&pipelines.gbuffer.mesh_gbuffer_pipeline);
    for (draw, gbuf_bg, _) in mesh_draws {
        pass.set_bind_group(1, gbuf_bg, &[]);
        pass.set_vertex_buffer(0, draw.vertex_buf.slice(..));
        pass.set_index_buffer(draw.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..draw.index_count, 0, 0..1);
    }
    pass.set_pipeline(&pipelines.gbuffer.card_gbuffer_pipeline);
    for card in card_draws {
        pass.set_bind_group(1, &card.bind_group, &[]);
        pass.set_vertex_buffer(0, card.vertex_buf.slice(..));
        pass.set_index_buffer(card.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..6, 0, 0..1);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_beauty_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: &RenderPipelines,
    preset: LookPreset,
    frame_uniforms: &FrameUniforms,
    targets: &GBufferTargets,
    beauty_hdr_view: &wgpu::TextureView,
    gbuf_frame_bg: &wgpu::BindGroup,
    beauty_frame_bg: &wgpu::BindGroup,
    mesh_draws: &[MeshDrawBundle],
    card_draws: &[PreparedCardDraw],
) {
    let mesh_pipeline = match preset {
        LookPreset::ToonClean | LookPreset::ToonEditorial => &pipelines.beauty.toon_pipeline,
        LookPreset::MinimalPbr => &pipelines.beauty.pbr_pipeline,
    };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("beauty-hdr-pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: beauty_hdr_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: f64::from(frame_uniforms.bg_color[0]),
                    g: f64::from(frame_uniforms.bg_color[1]),
                    b: f64::from(frame_uniforms.bg_color[2]),
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.hw_depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_bind_group(0, beauty_frame_bg, &[]);
    pass.set_pipeline(mesh_pipeline);
    for (draw, _, beauty_bg) in mesh_draws {
        pass.set_bind_group(1, beauty_bg, &[]);
        pass.set_vertex_buffer(0, draw.vertex_buf.slice(..));
        pass.set_index_buffer(draw.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..draw.index_count, 0, 0..1);
    }
    pass.set_bind_group(0, gbuf_frame_bg, &[]);
    pass.set_pipeline(&pipelines.beauty.card_beauty_pipeline);
    for card in card_draws {
        pass.set_bind_group(1, &card.bind_group, &[]);
        pass.set_vertex_buffer(0, card.vertex_buf.slice(..));
        pass.set_index_buffer(card.index_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..6, 0, 0..1);
    }
}

pub(crate) fn record_outline_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipelines: &RenderPipelines,
    beauty_out_view: &wgpu::TextureView,
    outline_bg: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("outline-tonemap-pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: beauty_out_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(&pipelines.beauty.outline_pipeline);
    pass.set_bind_group(0, outline_bg, &[]);
    pass.draw(0..3, 0..1);
}
