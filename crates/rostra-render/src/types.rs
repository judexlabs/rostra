//! Shared GPU asset bank, vertex layouts, 2.5D puppet pose types, and AOV frame buffers.

use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use rostra_geom::{Puppet2dScene, ResolvedAssetBank, RiggedCharacter, Skeleton, TriMesh};
use rostra_ir::MaterialSpec;

use crate::error::RenderBackend;

/// Interleaved vertex layout uploaded to `wgpu` for both rigid and skinned 3D meshes.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GpuVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

impl GpuVertex {
    /// Vertex buffer layout matching `skin_gbuffer.wgsl`, `beauty_toon.wgsl`, and `beauty_pbr.wgsl`.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32x2,
            3 => Uint32x4,
            4 => Float32x4,
        ];
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

/// CPU-side vertex layout for alpha-tested 2.5D card quads (`card_25d.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct CardVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

impl CardVertex {
    /// Vertex buffer layout matching `card_25d.wgsl`.
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32x2,
        ];
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

/// Prepared 3D mesh asset (rigid prop or rigged character) stored in [`GpuAssetBank`].
#[derive(Debug, Clone)]
pub struct GpuMeshAsset {
    pub mesh: TriMesh,
    pub skeleton: Option<Skeleton>,
    pub expressions: BTreeMap<String, usize>,
    pub material: Option<MaterialSpec>,
    pub texture_rgba8: Option<(u32, u32, Vec<u8>)>,
}

/// Articulation, variant, and raster resolution state for a 2.5D SVG puppet card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Puppet2dPose {
    pub joint_angles_deg: BTreeMap<String, f32>,
    pub active_variants: Vec<String>,
    /// Target raster texture dimensions `[width, height]`; `[0, 0]` uses `puppet.viewbox_px`.
    pub resolution_px: [u32; 2],
}

impl Puppet2dPose {
    /// Resolve clamped target pixel dimensions for `puppet`.
    pub fn resolve_dimensions(&self, puppet: &Puppet2dScene, max_dim: u32) -> [u32; 2] {
        let cap = max_dim.clamp(1, 4096);
        let raw_w = if self.resolution_px[0] > 0 {
            self.resolution_px[0]
        } else {
            puppet.viewbox_px[0].ceil().max(1.0) as u32
        };
        let raw_h = if self.resolution_px[1] > 0 {
            self.resolution_px[1]
        } else {
            puppet.viewbox_px[1].ceil().max(1.0) as u32
        };
        [raw_w.clamp(1, cap), raw_h.clamp(1, cap)]
    }

    /// Compute a deterministic `BLAKE3` cache key over asset hash, joint poses, variants, and size.
    pub fn cache_key(&self, puppet: &Puppet2dScene, dims: [u32; 2]) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"rostra-card-v1:");
        hasher.update(puppet.source_svg_blake3.as_bytes());
        hasher.update(b":");
        hasher.update(&dims[0].to_le_bytes());
        hasher.update(&dims[1].to_le_bytes());
        for (name, angle) in &self.joint_angles_deg {
            hasher.update(b"|j:");
            hasher.update(name.as_bytes());
            hasher.update(b"=");
            let norm = if *angle == 0.0 { 0.0_f32 } else { *angle };
            hasher.update(&norm.to_bits().to_le_bytes());
        }
        let mut sorted_variants = self.active_variants.clone();
        sorted_variants.sort();
        sorted_variants.dedup();
        for variant in sorted_variants {
            hasher.update(b"|v:");
            hasher.update(variant.as_bytes());
        }
        hasher.update(b"|vis:");
        for part in &puppet.parts {
            hasher.update(&[u8::from(part.visible)]);
            for path in &part.paths {
                hasher.update(&[u8::from(path.visible)]);
            }
        }
        hasher.finalize().to_hex().to_string()
    }
}

/// Cached straight-alpha RGBA8 raster texture produced for a posed 2.5D puppet card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardTexture {
    pub cache_key: String,
    pub width: u32,
    pub height: u32,
    /// Straight (non-premultiplied) RGBA8 pixel buffer of length `width * height * 4`.
    pub rgba8: Vec<u8>,
}

/// Asset bank binding `asset_id` strings to renderable 3D meshes, characters, and 2.5D puppets.
#[derive(Debug, Clone, Default)]
pub struct GpuAssetBank {
    pub meshes: BTreeMap<String, GpuMeshAsset>,
    pub puppets: BTreeMap<String, Puppet2dScene>,
    pub puppet_poses: BTreeMap<String, Puppet2dPose>,
}

impl GpuAssetBank {
    /// Create an empty asset bank.
    pub fn new() -> Self {
        Self::default()
    }

    /// Populate meshes, characters, and 2D puppets from a `rostra_geom::ResolvedAssetBank`.
    pub fn from_resolved(resolved: &ResolvedAssetBank) -> Self {
        let mut bank = Self::new();
        for (id, param) in &resolved.parametric {
            bank.insert_mesh(id.clone(), param.mesh.clone(), param.material.clone());
        }
        for (id, character) in &resolved.characters {
            bank.insert_character(id.clone(), character.clone(), None);
        }
        for (id, puppet) in &resolved.puppets {
            bank.insert_puppet_2d(id.clone(), puppet.clone());
        }
        bank
    }

    /// Insert a rigid parametric or custom 3D triangle mesh.
    pub fn insert_mesh(
        &mut self,
        id: impl Into<String>,
        mesh: TriMesh,
        material: Option<MaterialSpec>,
    ) {
        self.meshes.insert(
            id.into(),
            GpuMeshAsset {
                mesh,
                skeleton: None,
                expressions: BTreeMap::new(),
                material,
                texture_rgba8: None,
            },
        );
    }

    /// Insert a rigged 3D character with optional material override.
    pub fn insert_character(
        &mut self,
        id: impl Into<String>,
        character: RiggedCharacter,
        material: Option<MaterialSpec>,
    ) {
        let expressions = character.expressions.into_iter().collect();
        let texture_rgba8 = character
            .textures
            .first()
            .map(|t| (t.width, t.height, t.rgba8.clone()));
        self.meshes.insert(
            id.into(),
            GpuMeshAsset {
                mesh: character.mesh,
                skeleton: Some(character.skeleton),
                expressions,
                material,
                texture_rgba8,
            },
        );
    }

    /// Insert a layered 2D/2.5D SVG puppet scene.
    pub fn insert_puppet_2d(&mut self, id: impl Into<String>, puppet: Puppet2dScene) {
        self.puppets.insert(id.into(), puppet);
    }

    /// Optionally attach an explicit default [`Puppet2dPose`] for a puppet asset.
    pub fn set_puppet_pose(&mut self, id: impl Into<String>, pose: Puppet2dPose) {
        self.puppet_poses.insert(id.into(), pose);
    }
}

/// Multi-AOV output buffers emitted by [`crate::render_3d_passes`].
#[derive(Debug, Clone)]
pub struct FrameBuffers3d {
    pub width: u32,
    pub height: u32,
    /// Display-ready sRGB-encoded RGBA8 beauty buffer (`width * height * 4`).
    pub beauty_rgba: Vec<u8>,
    /// Linearly normalized 16-bit depth (`near = 65535`, `far/background = 0`, `width * height`).
    pub depth_u16: Vec<u16>,
    /// Unit view-space normals mapped from `[-1, 1]` to `[0, 255]` (`width * height * 3`).
    pub normal_rgb: Vec<u8>,
    /// Non-AA entity ID mask (`#000000` background, `width * height * 3`).
    pub mask_rgb: Vec<u8>,
    pub depth_range: [f32; 2],
    pub backend: RenderBackend,
    pub adapter_id: String,
}
