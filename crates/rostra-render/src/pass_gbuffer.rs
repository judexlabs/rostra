//! Pass 1: shadow map and MRT G-Buffer (`linear_depth`, `normal_rgb`, non-AA `mask_rgb`).

use std::borrow::Cow;

use crate::types::{CardVertex, GpuVertex};
use crate::uniforms::SHADOW_MAP_SIZE;

/// Compiled pipelines and bind-group layouts for shadow map and Pass 1 G-Buffer MRT.
pub(crate) struct GBufferPipelines {
    pub frame_bgl: wgpu::BindGroupLayout,
    pub entity_bgl: wgpu::BindGroupLayout,
    pub card_bgl: wgpu::BindGroupLayout,
    pub mesh_gbuffer_pipeline: wgpu::RenderPipeline,
    pub mesh_shadow_pipeline: wgpu::RenderPipeline,
    pub card_gbuffer_pipeline: wgpu::RenderPipeline,
    pub card_shadow_pipeline: wgpu::RenderPipeline,
    pub card_sampler: wgpu::Sampler,
}

/// Allocated Pass 1 textures reused across Pass 2 beauty and readback.
pub(crate) struct GBufferTargets {
    pub linear_depth_tex: wgpu::Texture,
    pub linear_depth_view: wgpu::TextureView,
    pub normal_tex: wgpu::Texture,
    pub normal_view: wgpu::TextureView,
    pub mask_tex: wgpu::Texture,
    pub mask_view: wgpu::TextureView,
    pub hw_depth_view: wgpu::TextureView,
    pub shadow_view: wgpu::TextureView,
}

impl GBufferTargets {
    pub(crate) fn allocate(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let linear_depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gbuf-linear-depth"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let normal_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gbuf-normal"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mask_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gbuf-mask"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // MUST stay Rgba8Unorm (not sRGB) so exact locked hex mask bytes survive verbatim.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let hw_depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gbuf-hw-depth"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow-depth"),
            size: wgpu::Extent3d {
                width: SHADOW_MAP_SIZE,
                height: SHADOW_MAP_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            linear_depth_view: linear_depth_tex
                .create_view(&wgpu::TextureViewDescriptor::default()),
            normal_view: normal_tex.create_view(&wgpu::TextureViewDescriptor::default()),
            mask_view: mask_tex.create_view(&wgpu::TextureViewDescriptor::default()),
            hw_depth_view: hw_depth_tex.create_view(&wgpu::TextureViewDescriptor::default()),
            shadow_view: shadow_tex.create_view(&wgpu::TextureViewDescriptor::default()),
            linear_depth_tex,
            normal_tex,
            mask_tex,
        }
    }
}

impl GBufferPipelines {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gbuf-frame-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let entity_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gbuf-entity-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage_entry(1, wgpu::ShaderStages::VERTEX),
                storage_entry(2, wgpu::ShaderStages::VERTEX),
                storage_entry(3, wgpu::ShaderStages::VERTEX),
            ],
        });

        let card_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("card-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let skin_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("skin-gbuffer-wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!(
                "shaders/skin_gbuffer.wgsl"
            ))),
        });
        let card_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("card-25d-wgsl"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("shaders/card_25d.wgsl"))),
        });

        let mesh_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh-gbuf-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&entity_bgl)],
            immediate_size: 0,
        });
        let card_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("card-gbuf-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&card_bgl)],
            immediate_size: 0,
        });

        let mrt_targets = [
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            }),
        ];

        let mesh_gbuffer_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("mesh-gbuffer-pipeline"),
                layout: Some(&mesh_layout),
                vertex: wgpu::VertexState {
                    module: &skin_shader,
                    entry_point: Some("vs_gbuffer"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[GpuVertex::layout()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &skin_shader,
                    entry_point: Some("fs_gbuffer"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &mrt_targets,
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Back),
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(depth_state(wgpu::CompareFunction::Less, true)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let mesh_shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh-shadow-pipeline"),
            layout: Some(&mesh_layout),
            vertex: wgpu::VertexState {
                module: &skin_shader,
                entry_point: Some("vs_shadow"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[GpuVertex::layout()],
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.5,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let card_gbuffer_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("card-gbuffer-pipeline"),
                layout: Some(&card_layout),
                vertex: wgpu::VertexState {
                    module: &card_shader,
                    entry_point: Some("vs_card"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[CardVertex::layout()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &card_shader,
                    entry_point: Some("fs_card_gbuffer"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &mrt_targets,
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(depth_state(wgpu::CompareFunction::Less, true)),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let card_shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("card-shadow-pipeline"),
            layout: Some(&card_layout),
            vertex: wgpu::VertexState {
                module: &card_shader,
                entry_point: Some("vs_card_shadow"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[CardVertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &card_shader,
                entry_point: Some("fs_card_shadow"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(depth_state(wgpu::CompareFunction::Less, true)),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let card_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("card-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..wgpu::SamplerDescriptor::default()
        });

        Self {
            frame_bgl,
            entity_bgl,
            card_bgl,
            mesh_gbuffer_pipeline,
            mesh_shadow_pipeline,
            card_gbuffer_pipeline,
            card_shadow_pipeline,
            card_sampler,
        }
    }
}

pub(crate) fn storage_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn depth_state(compare: wgpu::CompareFunction, write: bool) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: wgpu::TextureFormat::Depth32Float,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}
