//! Shared GPU mesh/skinning/morph/texture upload helpers reused by Pass 1 and Pass 2.

use glam::Mat4;
use rostra_geom::{blend_poses, sample_action_clips};
use rostra_ir::{EntityTransform, EvaluatedFrame};
use wgpu::util::DeviceExt;

use crate::types::{GpuMeshAsset, GpuVertex};
use crate::uniforms::{
    EntityUniforms, MAX_MORPH_TARGETS, hex_to_linear_rgb, normal_matrix_from_model, parse_hex_rgb,
};

/// Uploaded GPU buffers and bind-group backing resources for one visible 3D mesh entity.
pub(crate) struct PreparedMeshDraw {
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
    pub index_count: u32,
    pub entity_buf: wgpu::Buffer,
    pub joint_buf: wgpu::Buffer,
    pub morph_pos_buf: wgpu::Buffer,
    pub morph_nrm_buf: wgpu::Buffer,
    pub base_tex_view: wgpu::TextureView,
}

/// Upload a visible 3D entity's geometry, pose skinning matrices, morph targets, and albedo texture.
pub(crate) fn prepare_mesh_draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    frame: &EvaluatedFrame,
    entity: &EntityTransform,
    asset: &GpuMeshAsset,
) -> Option<PreparedMeshDraw> {
    let mesh = &asset.mesh;
    if mesh.positions.is_empty() || mesh.indices.is_empty() {
        return None;
    }

    let vert_count = mesh.positions.len();
    let has_skin = asset.skeleton.as_ref().is_some_and(|s| !s.bones.is_empty())
        && mesh.joints.len() == vert_count
        && mesh.weights.len() == vert_count;

    let mut vertices = Vec::with_capacity(vert_count);
    for i in 0..vert_count {
        let j = if has_skin {
            let raw = mesh.joints[i];
            [
                u32::from(raw[0]),
                u32::from(raw[1]),
                u32::from(raw[2]),
                u32::from(raw[3]),
            ]
        } else {
            [0, 0, 0, 0]
        };
        let w = if has_skin {
            mesh.weights[i]
        } else {
            [0.0, 0.0, 0.0, 0.0]
        };
        vertices.push(GpuVertex {
            position: mesh.positions[i],
            normal: mesh.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]),
            uv: mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]),
            joints: j,
            weights: w,
        });
    }

    let vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh-vb"),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh-ib"),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX,
    });

    let joint_mats: Vec<[[f32; 4]; 4]> = if has_skin && let Some(skel) = asset.skeleton.as_ref() {
        let clip_pose = frame
            .active_actions
            .get(&entity.entity_id)
            .map(|clips| sample_action_clips(clips, frame.local_frame, frame.fps, 0))
            .unwrap_or_default();
        let combined = blend_poses(&clip_pose, &entity.bone_rotations, 1.0);
        let world = skel.world_transforms(&combined);
        skel.bones
            .iter()
            .zip(world.iter())
            .map(|(bone, wmat)| {
                let ibm = Mat4::from_cols_array_2d(&bone.inverse_bind_matrix);
                (*wmat * ibm).to_cols_array_2d()
            })
            .collect()
    } else {
        vec![Mat4::IDENTITY.to_cols_array_2d()]
    };
    let joint_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh-joints"),
        contents: bytemuck::cast_slice(&joint_mats),
        usage: wgpu::BufferUsages::STORAGE,
    });

    let morph_count = mesh.morph_targets.len().min(MAX_MORPH_TARGETS);
    let mut morph_weights = [[0.0_f32; 4]; 4];
    let mut pos_deltas: Vec<[f32; 4]> = Vec::new();
    let mut nrm_deltas: Vec<[f32; 4]> = Vec::new();
    if morph_count > 0 {
        pos_deltas.reserve(morph_count * vert_count);
        nrm_deltas.reserve(morph_count * vert_count);
        for (ti, target) in mesh.morph_targets.iter().take(morph_count).enumerate() {
            let mut weight = entity.expressions.get(&target.name).copied().unwrap_or(0.0);
            if let Some(visemes) = frame.active_visemes.get(&entity.entity_id) {
                for (name, vw) in visemes {
                    if name == &target.name {
                        weight = weight.max(*vw);
                    }
                }
            }
            morph_weights[ti / 4][ti % 4] = weight.clamp(-1.0, 2.0);
            for vi in 0..vert_count {
                let dp = target
                    .position_deltas
                    .get(vi)
                    .copied()
                    .unwrap_or([0.0, 0.0, 0.0]);
                let dn = target
                    .normal_deltas
                    .get(vi)
                    .copied()
                    .unwrap_or([0.0, 0.0, 0.0]);
                pos_deltas.push([dp[0], dp[1], dp[2], 0.0]);
                nrm_deltas.push([dn[0], dn[1], dn[2], 0.0]);
            }
        }
    } else {
        pos_deltas.push([0.0; 4]);
        nrm_deltas.push([0.0; 4]);
    }
    let morph_pos_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh-morph-pos"),
        contents: bytemuck::cast_slice(&pos_deltas),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let morph_nrm_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh-morph-nrm"),
        contents: bytemuck::cast_slice(&nrm_deltas),
        usage: wgpu::BufferUsages::STORAGE,
    });

    let model = entity.matrix();
    let normal_matrix = normal_matrix_from_model(model);
    let mask_bytes = frame
        .mask_colors
        .get(&entity.entity_id)
        .map(|h| parse_hex_rgb(h, [255, 255, 255]))
        .unwrap_or([255, 255, 255]);
    let default_albedo = if asset.skeleton.is_some() {
        [216, 207, 196]
    } else {
        [204, 208, 214]
    };
    let base_rgb = asset
        .material
        .as_ref()
        .and_then(|m| m.color.as_deref())
        .map(|h| hex_to_linear_rgb(h, default_albedo))
        .unwrap_or_else(|| {
            [
                crate::uniforms::srgb_byte_to_linear(default_albedo[0]),
                crate::uniforms::srgb_byte_to_linear(default_albedo[1]),
                crate::uniforms::srgb_byte_to_linear(default_albedo[2]),
            ]
        });
    let metallic = asset
        .material
        .as_ref()
        .and_then(|m| m.metallic)
        .unwrap_or(0.05)
        .clamp(0.0, 1.0);
    let roughness = asset
        .material
        .as_ref()
        .and_then(|m| m.roughness)
        .unwrap_or(0.55)
        .clamp(0.05, 1.0);

    let (base_tex_view, use_texture) =
        upload_albedo_texture(device, queue, asset.texture_rgba8.as_ref());

    let uniforms = EntityUniforms {
        model: model.to_cols_array_2d(),
        normal_matrix: normal_matrix.to_cols_array_2d(),
        mask_color: [
            f32::from(mask_bytes[0]) / 255.0,
            f32::from(mask_bytes[1]) / 255.0,
            f32::from(mask_bytes[2]) / 255.0,
            1.0,
        ],
        base_color: [base_rgb[0], base_rgb[1], base_rgb[2], 1.0],
        pbr_params: [
            metallic,
            roughness,
            morph_count as f32,
            if has_skin { 1.0 } else { 0.0 },
        ],
        morph_meta: [vert_count as f32, use_texture, 0.0, 0.0],
        morph_weights,
    };
    let entity_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh-entity-uniform"),
        contents: bytemuck::bytes_of(&uniforms),
        usage: wgpu::BufferUsages::UNIFORM,
    });

    Some(PreparedMeshDraw {
        vertex_buf,
        index_buf,
        index_count: mesh.indices.len() as u32,
        entity_buf,
        joint_buf,
        morph_pos_buf,
        morph_nrm_buf,
        base_tex_view,
    })
}

fn upload_albedo_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: Option<&(u32, u32, Vec<u8>)>,
) -> (wgpu::TextureView, f32) {
    let (w, h, bytes, used) = match data {
        Some((w, h, rgba)) if *w > 0 && *h > 0 && rgba.len() == (*w * *h * 4) as usize => {
            (*w, *h, rgba.as_slice(), 1.0)
        }
        _ => (1, 1, &[255u8, 255, 255, 255][..], 0.0),
    };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mesh-base-tex"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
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
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    (
        tex.create_view(&wgpu::TextureViewDescriptor::default()),
        used,
    )
}
