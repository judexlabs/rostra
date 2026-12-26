//! Shared headless `wgpu` device/queue owner with hardware/software detection and `vello_hybrid`.

use std::collections::HashMap;

use vello_hybrid::{RenderTargetConfig, Renderer, Resources};

use crate::error::{ENV_GPU_ERROR_CODE, RenderBackend, RenderError};
use crate::pass_beauty::BeautyPipelines;
use crate::pass_gbuffer::GBufferPipelines;
use crate::types::CardTexture;

/// Cached compiled pipelines for Pass 1 (G-Buffer/shadow/cards) and Pass 2 (toon/PBR/outline).
pub(crate) struct RenderPipelines {
    pub gbuffer: GBufferPipelines,
    pub beauty: BeautyPipelines,
}

/// Shared headless rendering context owning a single `wgpu::Device`/`wgpu::Queue` and caches.
pub struct RenderContext {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub backend: RenderBackend,
    pub adapter_id: String,
    pub(crate) vello_renderer: Option<Renderer>,
    pub(crate) vello_resources: Option<Resources>,
    pub(crate) card_cache: HashMap<String, CardTexture>,
    pub(crate) card_gpu_cache: HashMap<String, wgpu::Texture>,
    pub(crate) pipelines: Option<RenderPipelines>,
}

impl RenderContext {
    /// Initialize a headless `wgpu` device/queue without any window surface.
    ///
    /// When `strict_gpu` is `true`, returns [`RenderError::EnvGpu`] (`RST-ENV-002`) if no
    /// hardware GPU adapter is available. Otherwise falls back to a CPU software adapter
    /// paired with `vello_cpu`.
    pub fn new_headless(strict_gpu: bool) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter_res =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            }));

        let (adapter, backend) = match adapter_res {
            Ok(adapter) => {
                let info = adapter.get_info();
                if info.device_type == wgpu::DeviceType::Cpu {
                    if strict_gpu {
                        return Err(RenderError::EnvGpu {
                            code: ENV_GPU_ERROR_CODE,
                            message: format!(
                                "strict GPU mode rejected software adapter '{}'",
                                info.name
                            ),
                        });
                    }
                    (adapter, RenderBackend::Software)
                } else {
                    (adapter, RenderBackend::Hardware)
                }
            }
            Err(primary_err) => {
                if strict_gpu {
                    return Err(RenderError::EnvGpu {
                        code: ENV_GPU_ERROR_CODE,
                        message: format!("no hardware GPU adapter available: {primary_err}"),
                    });
                }
                let fallback =
                    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::LowPower,
                        compatible_surface: None,
                        force_fallback_adapter: true,
                    }))
                    .map_err(|fb_err| RenderError::EnvGpu {
                        code: ENV_GPU_ERROR_CODE,
                        message: format!("no hardware or software adapter available: {fb_err}"),
                    })?;
                (fallback, RenderBackend::Software)
            }
        };

        let info = adapter.get_info();
        let adapter_id = format!("{}:{:?}:{:?}", info.name, info.backend, info.device_type);

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rostra-headless-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        }))
        .map_err(|err| RenderError::DeviceCreation(err.to_string()))?;

        let (vello_renderer, vello_resources) = if backend == RenderBackend::Hardware {
            let (renderer, resources) = Renderer::new(
                &device,
                &RenderTargetConfig {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    width: 256,
                    height: 256,
                },
            );
            (Some(renderer), Some(resources))
        } else {
            (None, None)
        };

        Ok(Self {
            device,
            queue,
            backend,
            adapter_id,
            vello_renderer,
            vello_resources,
            card_cache: HashMap::new(),
            card_gpu_cache: HashMap::new(),
            pipelines: None,
        })
    }

    /// Borrow the cached GPU texture for a previously rasterized 2.5D card.
    pub(crate) fn card_gpu_texture(&self, cache_key: &str) -> Option<&wgpu::Texture> {
        self.card_gpu_cache.get(cache_key)
    }

    /// Lazily compile and cache all Pass 1 and Pass 2 `wgpu` pipelines.
    pub(crate) fn ensure_pipelines(&mut self) -> &RenderPipelines {
        if self.pipelines.is_none() {
            let gbuffer = GBufferPipelines::new(&self.device);
            let beauty = BeautyPipelines::new(&self.device, &gbuffer);
            self.pipelines = Some(RenderPipelines { gbuffer, beauty });
        }
        // Safe because we just populated `self.pipelines` above if it was `None`.
        match self.pipelines.as_ref() {
            Some(p) => p,
            None => unreachable!("pipelines initialized immediately above"),
        }
    }
}
