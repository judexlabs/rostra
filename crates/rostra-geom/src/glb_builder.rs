//! Low-level glTF 2.0 JSON + binary accessor accumulator for scene `.glb` export.

use glam::Quat;
use rostra_ir::MaterialSpec;
use serde_json::{Value, json};

use crate::export::pad_to_4;
use crate::mesh::TriMesh;

pub(crate) struct GlbBuilder {
    pub bin: Vec<u8>,
    pub buffer_views: Vec<Value>,
    pub accessors: Vec<Value>,
    pub materials: Vec<Value>,
    pub meshes: Vec<Value>,
    pub skins: Vec<Value>,
    pub nodes: Vec<Value>,
    pub cameras: Vec<Value>,
    pub samplers: Vec<Value>,
    pub channels: Vec<Value>,
}

impl GlbBuilder {
    pub fn new() -> Self {
        Self {
            bin: Vec::new(),
            buffer_views: Vec::new(),
            accessors: Vec::new(),
            materials: Vec::new(),
            meshes: Vec::new(),
            skins: Vec::new(),
            nodes: Vec::new(),
            cameras: Vec::new(),
            samplers: Vec::new(),
            channels: Vec::new(),
        }
    }

    fn push_bytes(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        pad_to_4(&mut self.bin, 0x00);
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut bv = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            bv["target"] = json!(t);
        }
        let idx = self.buffer_views.len();
        self.buffer_views.push(bv);
        idx
    }

    pub fn push_vec3_accessor(
        &mut self,
        data: &[[f32; 3]],
        target: Option<u32>,
        with_bounds: bool,
    ) -> usize {
        let mut bytes = Vec::with_capacity(data.len() * 12);
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for v in data {
            for axis in 0..3 {
                min[axis] = min[axis].min(v[axis]);
                max[axis] = max[axis].max(v[axis]);
                bytes.extend_from_slice(&v[axis].to_le_bytes());
            }
        }
        let bv = self.push_bytes(&bytes, target);
        let mut acc = json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": data.len(),
            "type": "VEC3",
        });
        if with_bounds && !data.is_empty() {
            acc["min"] = json!(min);
            acc["max"] = json!(max);
        }
        let idx = self.accessors.len();
        self.accessors.push(acc);
        idx
    }

    pub fn push_vec2_accessor(&mut self, data: &[[f32; 2]]) -> usize {
        let mut bytes = Vec::with_capacity(data.len() * 8);
        for v in data {
            bytes.extend_from_slice(&v[0].to_le_bytes());
            bytes.extend_from_slice(&v[1].to_le_bytes());
        }
        let bv = self.push_bytes(&bytes, Some(34962));
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": data.len(),
            "type": "VEC2",
        }));
        idx
    }

    pub fn push_vec4_f32_accessor(&mut self, data: &[[f32; 4]], target: Option<u32>) -> usize {
        let mut bytes = Vec::with_capacity(data.len() * 16);
        for v in data {
            for c in v {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_bytes(&bytes, target);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": data.len(),
            "type": "VEC4",
        }));
        idx
    }

    pub fn push_vec4_u16_accessor(&mut self, data: &[[u16; 4]]) -> usize {
        let mut bytes = Vec::with_capacity(data.len() * 8);
        for v in data {
            for c in v {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        let bv = self.push_bytes(&bytes, Some(34962));
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5123,
            "count": data.len(),
            "type": "VEC4",
        }));
        idx
    }

    pub fn push_u32_indices(&mut self, indices: &[u32]) -> usize {
        let mut bytes = Vec::with_capacity(indices.len() * 4);
        for &i in indices {
            bytes.extend_from_slice(&i.to_le_bytes());
        }
        let bv = self.push_bytes(&bytes, Some(34963));
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5125,
            "count": indices.len(),
            "type": "SCALAR",
        }));
        idx
    }

    pub fn push_scalar_f32_accessor(&mut self, values: &[f32]) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 4);
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for &v in values {
            min = min.min(v);
            max = max.max(v);
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let bv = self.push_bytes(&bytes, None);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": values.len(),
            "type": "SCALAR",
            "min": [min],
            "max": [max],
        }));
        idx
    }

    pub fn push_mat4_accessor(&mut self, mats: &[[[f32; 4]; 4]]) -> usize {
        let mut bytes = Vec::with_capacity(mats.len() * 64);
        for m in mats {
            for col in m {
                for c in col {
                    bytes.extend_from_slice(&c.to_le_bytes());
                }
            }
        }
        let bv = self.push_bytes(&bytes, None);
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": mats.len(),
            "type": "MAT4",
        }));
        idx
    }

    pub fn push_material(&mut self, name: &str, mat: Option<&MaterialSpec>) -> usize {
        let base_color = mat
            .and_then(|m| m.color.as_deref())
            .and_then(parse_hex_rgba)
            .unwrap_or([0.78, 0.78, 0.80, 1.0]);
        let metallic = mat.and_then(|m| m.metallic).unwrap_or(0.0).clamp(0.0, 1.0);
        let roughness = mat
            .and_then(|m| m.roughness)
            .unwrap_or(0.65)
            .clamp(0.0, 1.0);
        let idx = self.materials.len();
        self.materials.push(json!({
            "name": name,
            "pbrMetallicRoughness": {
                "baseColorFactor": base_color,
                "metallicFactor": metallic,
                "roughnessFactor": roughness,
            }
        }));
        idx
    }

    pub fn push_mesh(
        &mut self,
        name: &str,
        mesh: &TriMesh,
        material_idx: usize,
        skinned: bool,
    ) -> usize {
        let vcount = mesh.positions.len();
        let pos_acc = self.push_vec3_accessor(&mesh.positions, Some(34962), true);
        let norm_data = if mesh.normals.len() == vcount {
            mesh.normals.clone()
        } else {
            vec![[0.0, 1.0, 0.0]; vcount]
        };
        let norm_acc = self.push_vec3_accessor(&norm_data, Some(34962), false);
        let uv_data = if mesh.uvs.len() == vcount {
            mesh.uvs.clone()
        } else {
            vec![[0.0, 0.0]; vcount]
        };
        let uv_acc = self.push_vec2_accessor(&uv_data);
        let idx_acc = self.push_u32_indices(&mesh.indices);

        let mut attrs = json!({
            "POSITION": pos_acc,
            "NORMAL": norm_acc,
            "TEXCOORD_0": uv_acc,
        });
        if skinned && mesh.joints.len() == vcount && mesh.weights.len() == vcount {
            let j_acc = self.push_vec4_u16_accessor(&mesh.joints);
            let w_acc = self.push_vec4_f32_accessor(&mesh.weights, Some(34962));
            attrs["JOINTS_0"] = json!(j_acc);
            attrs["WEIGHTS_0"] = json!(w_acc);
        }

        let mut prim = json!({
            "attributes": attrs,
            "indices": idx_acc,
            "material": material_idx,
        });
        let mut mesh_json = json!({ "name": name });
        if !mesh.morph_targets.is_empty() {
            let mut targets = Vec::with_capacity(mesh.morph_targets.len());
            let mut target_names = Vec::with_capacity(mesh.morph_targets.len());
            for mt in &mesh.morph_targets {
                let p_acc = self.push_vec3_accessor(&mt.position_deltas, Some(34962), true);
                let mut t = json!({ "POSITION": p_acc });
                if mt.normal_deltas.len() == vcount {
                    let n_acc = self.push_vec3_accessor(&mt.normal_deltas, Some(34962), false);
                    t["NORMAL"] = json!(n_acc);
                }
                targets.push(t);
                target_names.push(mt.name.clone());
            }
            prim["targets"] = json!(targets);
            mesh_json["extras"] = json!({ "targetNames": target_names });
        }
        mesh_json["primitives"] = json!([prim]);
        let idx = self.meshes.len();
        self.meshes.push(mesh_json);
        idx
    }

    pub fn push_channel(
        &mut self,
        node_idx: usize,
        path: &str,
        input_acc: usize,
        output_acc: usize,
    ) {
        let samp_idx = self.samplers.len();
        self.samplers.push(json!({
            "input": input_acc,
            "output": output_acc,
            "interpolation": "LINEAR",
        }));
        self.channels.push(json!({
            "sampler": samp_idx,
            "target": { "node": node_idx, "path": path },
        }));
    }
}

pub(crate) fn quat_to_array(q: Quat) -> [f32; 4] {
    let n = q.normalize();
    [n.x, n.y, n.z, n.w]
}

fn parse_hex_rgba(raw: &str) -> Option<[f32; 4]> {
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()? as f32 / 255.0;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()? as f32 / 255.0;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()? as f32 / 255.0;
    Some([r.powf(2.2), g.powf(2.2), b.powf(2.2), 1.0])
}
