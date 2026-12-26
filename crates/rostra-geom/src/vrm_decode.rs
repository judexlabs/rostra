//! glTF mesh/morph extraction and image pixel conversion helpers for `vrm_gltf`.

use std::collections::{HashMap, HashSet};

use glam::{Mat4, Vec3};
use serde_json::Value;

use crate::humanoid::{HUMANOID_EXPRESSIONS, TextureData};
use crate::mesh::{GeomError, MorphTargetDelta, TriMesh, unit_face_normal_f64};

/// Per-node morph target bind parsed from `VRMC_vrm.expressions.preset.*.morphTargetBinds`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ExpressionBind {
    pub node: Option<usize>,
    pub local_index: usize,
}

/// Convert any decoded `gltf::image::Data` pixel layout into tightly packed RGBA8 bytes.
pub(crate) fn image_to_rgba8(img: &gltf::image::Data, name: String) -> TextureData {
    let pixel_count = (img.width as usize).saturating_mul(img.height as usize);
    let mut rgba8 = Vec::with_capacity(pixel_count.saturating_mul(4));
    match img.format {
        gltf::image::Format::R8 => {
            for &r in &img.pixels {
                rgba8.extend_from_slice(&[r, r, r, 255]);
            }
        }
        gltf::image::Format::R8G8 => {
            for chunk in img.pixels.as_chunks::<2>().0 {
                rgba8.extend_from_slice(&[chunk[0], chunk[1], 0, 255]);
            }
        }
        gltf::image::Format::R8G8B8 => {
            for chunk in img.pixels.as_chunks::<3>().0 {
                rgba8.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
        }
        gltf::image::Format::R8G8B8A8 => rgba8.extend_from_slice(&img.pixels),
        gltf::image::Format::R16 => {
            for chunk in img.pixels.as_chunks::<2>().0 {
                let v = (u16::from_le_bytes(*chunk) >> 8) as u8;
                rgba8.extend_from_slice(&[v, v, v, 255]);
            }
        }
        gltf::image::Format::R16G16 => {
            for chunk in img.pixels.as_chunks::<4>().0 {
                rgba8.extend_from_slice(&[chunk[1], chunk[3], 0, 255]);
            }
        }
        gltf::image::Format::R16G16B16 => {
            for chunk in img.pixels.as_chunks::<6>().0 {
                rgba8.extend_from_slice(&[chunk[1], chunk[3], chunk[5], 255]);
            }
        }
        gltf::image::Format::R16G16B16A16 => {
            for chunk in img.pixels.as_chunks::<8>().0 {
                rgba8.extend_from_slice(&[chunk[1], chunk[3], chunk[5], chunk[7]]);
            }
        }
        gltf::image::Format::R32G32B32FLOAT => {
            for chunk in img.pixels.as_chunks::<12>().0 {
                rgba8.extend_from_slice(&[
                    f32_bytes_to_u8(&chunk[0..4]),
                    f32_bytes_to_u8(&chunk[4..8]),
                    f32_bytes_to_u8(&chunk[8..12]),
                    255,
                ]);
            }
        }
        gltf::image::Format::R32G32B32A32FLOAT => {
            for chunk in img.pixels.as_chunks::<16>().0 {
                rgba8.extend_from_slice(&[
                    f32_bytes_to_u8(&chunk[0..4]),
                    f32_bytes_to_u8(&chunk[4..8]),
                    f32_bytes_to_u8(&chunk[8..12]),
                    f32_bytes_to_u8(&chunk[12..16]),
                ]);
            }
        }
    }
    TextureData {
        name,
        width: img.width,
        height: img.height,
        rgba8,
    }
}

fn f32_bytes_to_u8(bytes: &[u8]) -> u8 {
    let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
    (f32::from_le_bytes(arr).clamp(0.0, 1.0) * 255.0) as u8
}

fn read_target_names(mesh: &gltf::Mesh) -> Vec<String> {
    mesh.extras()
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Value>(raw.get()).ok())
        .and_then(|v| v.get("targetNames").and_then(Value::as_array).cloned())
        .map(|arr| {
            arr.into_iter()
                .map(|x| x.as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

struct MorphAccumulator {
    names: Vec<String>,
    pos: Vec<Vec<[f32; 3]>>,
    norm: Vec<Vec<[f32; 3]>>,
    name_to_global: HashMap<String, usize>,
    node_target_to_global: HashMap<(usize, usize), usize>,
}

impl MorphAccumulator {
    fn new() -> Self {
        Self {
            names: Vec::new(),
            pos: Vec::new(),
            norm: Vec::new(),
            name_to_global: HashMap::new(),
            node_target_to_global: HashMap::new(),
        }
    }

    fn resolve_slot(
        &mut self,
        node_idx: usize,
        local_ti: usize,
        local_name: Option<&str>,
        base_vert: usize,
        node_used: &mut HashSet<usize>,
    ) -> usize {
        if let Some(&g) = self.node_target_to_global.get(&(node_idx, local_ti)) {
            node_used.insert(g);
            return g;
        }
        if let Some(name) = local_name
            && let Some(&g) = self.name_to_global.get(name)
            && !node_used.contains(&g)
        {
            self.node_target_to_global.insert((node_idx, local_ti), g);
            node_used.insert(g);
            return g;
        }
        let g = self.pos.len();
        let resolved_name = local_name
            .map(str::to_owned)
            .unwrap_or_else(|| format!("target_n{node_idx}_{local_ti}"));
        self.names.push(resolved_name.clone());
        self.pos.push(vec![[0.0; 3]; base_vert]);
        self.norm.push(vec![[0.0; 3]; base_vert]);
        if let Some(name) = local_name {
            self.name_to_global.entry(name.to_owned()).or_insert(g);
        }
        self.node_target_to_global.insert((node_idx, local_ti), g);
        node_used.insert(g);
        g
    }

    fn append_deltas(&mut self, slot: usize, base_vert: usize, dp: &[[f32; 3]], dn: &[[f32; 3]]) {
        if self.pos[slot].len() < base_vert {
            self.pos[slot].resize(base_vert, [0.0; 3]);
            self.norm[slot].resize(base_vert, [0.0; 3]);
        }
        self.pos[slot].extend_from_slice(dp);
        self.norm[slot].extend_from_slice(dn);
    }

    fn finalize(
        mut self,
        total_v: usize,
    ) -> (Vec<MorphTargetDelta>, HashMap<(usize, usize), usize>) {
        let mut out = Vec::with_capacity(self.pos.len());
        for ti in 0..self.pos.len() {
            self.pos[ti].resize(total_v, [0.0; 3]);
            self.norm[ti].resize(total_v, [0.0; 3]);
            out.push(MorphTargetDelta {
                name: self.names[ti].clone(),
                position_deltas: std::mem::take(&mut self.pos[ti]),
                normal_deltas: std::mem::take(&mut self.norm[ti]),
            });
        }
        (out, self.node_target_to_global)
    }
}

/// Extract combined geometry, remapped skinning buffers, morph targets, and expression indices.
pub(crate) fn extract_mesh_and_expressions(
    doc: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    vrm_expression_binds: &HashMap<String, Vec<ExpressionBind>>,
    worlds: &HashMap<usize, Mat4>,
    skin_to_bone: &HashMap<usize, u16>,
) -> Result<(TriMesh, HashMap<String, usize>), GeomError> {
    let mut mesh = TriMesh::default();
    let mut morphs = MorphAccumulator::new();
    let mut first_mesh_node: Option<usize> = None;

    for node in doc.nodes() {
        let Some(gltf_mesh) = node.mesh() else {
            continue;
        };
        let node_idx = node.index();
        if first_mesh_node.is_none() {
            first_mesh_node = Some(node_idx);
        }
        let node_world = if node.skin().is_some() {
            Mat4::IDENTITY
        } else {
            worlds.get(&node_idx).copied().unwrap_or(Mat4::IDENTITY)
        };
        let joint_remap: Vec<u16> = node
            .skin()
            .map(|skin| {
                skin.joints()
                    .map(|j| skin_to_bone.get(&j.index()).copied().unwrap_or(0))
                    .collect()
            })
            .unwrap_or_default();
        let target_names = read_target_names(&gltf_mesh);
        let mut node_used_globals = HashSet::new();

        for prim in gltf_mesh.primitives() {
            let reader = prim.reader(|b| buffers.get(b.index()).map(|d| d.0.as_slice()));
            let Some(pos_iter) = reader.read_positions() else {
                continue;
            };
            let base_vert = mesh.positions.len();
            let base_u32 = u32::try_from(base_vert)
                .map_err(|_| GeomError::Serialization("vertex overflow".to_owned()))?;
            let positions: Vec<[f32; 3]> = pos_iter
                .map(|p| node_world.transform_point3(Vec3::from_array(p)).to_array())
                .collect();
            let vcount = positions.len();
            let normals: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|it| {
                    it.map(|n| {
                        node_world
                            .transform_vector3(Vec3::from_array(n))
                            .normalize_or_zero()
                            .to_array()
                    })
                    .collect()
                })
                .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; vcount]);
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .map(|tc| tc.into_f32().collect())
                .unwrap_or_else(|| vec![[0.0, 0.0]; vcount]);
            let joints: Vec<[u16; 4]> = reader
                .read_joints(0)
                .map(|j| {
                    j.into_u16()
                        .map(|arr| {
                            if joint_remap.is_empty() {
                                arr
                            } else {
                                arr.map(|ji| joint_remap.get(usize::from(ji)).copied().unwrap_or(0))
                            }
                        })
                        .collect()
                })
                .unwrap_or_else(|| vec![[0, 0, 0, 0]; vcount]);
            let weights: Vec<[f32; 4]> = reader
                .read_weights(0)
                .map(|w| {
                    w.into_f32()
                        .map(|arr| {
                            let s: f32 = arr.iter().sum();
                            if s > 1e-6 {
                                arr.map(|c| c / s)
                            } else {
                                [1.0, 0.0, 0.0, 0.0]
                            }
                        })
                        .collect()
                })
                .unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; vcount]);

            if let Some(indices) = reader.read_indices() {
                mesh.indices
                    .extend(indices.into_u32().map(|i| base_u32 + i));
            } else {
                mesh.indices
                    .extend((0..vcount as u32).map(|i| base_u32 + i));
            }

            for (ti, (dp_opt, dn_opt, _)) in reader.read_morph_targets().enumerate() {
                let local_name = target_names
                    .get(ti)
                    .map(String::as_str)
                    .filter(|s| !s.is_empty());
                let slot = morphs.resolve_slot(
                    node_idx,
                    ti,
                    local_name,
                    base_vert,
                    &mut node_used_globals,
                );
                let dp_vals: Vec<[f32; 3]> = dp_opt
                    .map(|it| {
                        it.map(|d| node_world.transform_vector3(Vec3::from_array(d)).to_array())
                            .collect()
                    })
                    .unwrap_or_else(|| vec![[0.0; 3]; vcount]);
                let dn_vals: Vec<[f32; 3]> = dn_opt
                    .map(|it| {
                        it.map(|d| node_world.transform_vector3(Vec3::from_array(d)).to_array())
                            .collect()
                    })
                    .unwrap_or_else(|| vec![[0.0; 3]; vcount]);
                morphs.append_deltas(slot, base_vert, &dp_vals, &dn_vals);
            }

            mesh.positions.extend(positions);
            mesh.normals.extend(normals);
            mesh.uvs.extend(uvs);
            mesh.joints.extend(joints);
            mesh.weights.extend(weights);
        }
    }

    if mesh.positions.is_empty() {
        return Err(GeomError::EmptyMesh);
    }
    fill_missing_normals(&mut mesh);

    let total_v = mesh.positions.len();
    let (morph_targets, node_target_to_global) = morphs.finalize(total_v);
    let morph_len = morph_targets.len();
    mesh.morph_targets = morph_targets;

    let mut expressions = HashMap::new();
    for (expr, binds) in vrm_expression_binds {
        for bind in binds {
            let target_node = bind.node.or(first_mesh_node);
            if let Some(n) = target_node
                && let Some(&g_idx) = node_target_to_global.get(&(n, bind.local_index))
                && g_idx < morph_len
            {
                expressions.insert(expr.clone(), g_idx);
                break;
            }
        }
    }
    for (ti, mt) in mesh.morph_targets.iter().enumerate() {
        if let Some(std_name) = HUMANOID_EXPRESSIONS
            .iter()
            .find(|&&e| e.eq_ignore_ascii_case(&mt.name))
            && !vrm_expression_binds.contains_key(*std_name)
        {
            expressions.entry((*std_name).to_owned()).or_insert(ti);
        }
    }
    expressions.retain(|_, &mut idx| idx < morph_len);
    Ok((mesh, expressions))
}

fn fill_missing_normals(mesh: &mut TriMesh) {
    if mesh.normals.len() != mesh.positions.len()
        || !mesh
            .normals
            .iter()
            .all(|n| n[0] == 0.0 && n[1] == 1.0 && n[2] == 0.0)
        || mesh.indices.len() < 3
    {
        return;
    }
    for chunk in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [chunk[0] as usize, chunk[1] as usize, chunk[2] as usize];
        if let (Some(&p0), Some(&p1), Some(&p2)) = (
            mesh.positions.get(a),
            mesh.positions.get(b),
            mesh.positions.get(c),
        ) && let Some((fnorm, _)) =
            unit_face_normal_f64(p0.map(f64::from), p1.map(f64::from), p2.map(f64::from))
        {
            let n32 = [fnorm[0] as f32, fnorm[1] as f32, fnorm[2] as f32];
            for vi in [a, b, c] {
                mesh.normals[vi] = n32;
            }
        }
    }
}
