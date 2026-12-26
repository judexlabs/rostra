//! Synthetic minimal `.glb` fixture containing `VRMC_vrm`, ignored extensions, morphs, and PNG texture.

use serde_json::json;

const GLB_MAGIC: u32 = 0x4654_6C67;
const GLB_VERSION: u32 = 2;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

fn pad4(buf: &mut Vec<u8>, fill: u8) {
    while !buf.len().is_multiple_of(4) {
        buf.push(fill);
    }
}

/// 1x1 solid RGBA PNG (RFC 2083).
const ONE_PX_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Synthesize a minimal valid `.glb` with `VRMC_vrm`, ignored `VRMC_springBone` &
/// `VRMC_materials_mtoon`, skinned mesh, morph targets, and an embedded 1x1 PNG texture.
pub fn build_synthetic_vrm_glb(flip_facing_neg_z: bool) -> Vec<u8> {
    let x_sign = if flip_facing_neg_z { -1.0_f32 } else { 1.0_f32 };
    let positions: [[f32; 3]; 4] = [
        [-0.25, 0.0, 0.0],
        [0.25, 0.0, 0.0],
        [0.25, 2.0, 0.0],
        [-0.25, 2.0, 0.2],
    ];
    let normals: [[f32; 3]; 4] = [[0.0, 0.0, 1.0]; 4];
    let uvs: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let joints: [[u16; 4]; 4] = [[0, 0, 0, 0], [0, 0, 0, 0], [4, 0, 0, 0], [4, 0, 0, 0]];
    let weights: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0]; 4];
    let indices: [u32; 6] = [0, 1, 2, 0, 2, 3];
    let morph_happy: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.02, 0.04, 0.01],
        [-0.02, 0.04, 0.01],
    ];
    let morph_aa: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, -0.05, 0.02],
        [0.0, -0.05, 0.02],
    ];

    let mut bin = Vec::new();
    let push_vec3 = |buf: &mut Vec<u8>, data: &[[f32; 3]]| -> (usize, usize) {
        let off = buf.len();
        for v in data {
            for c in v {
                buf.extend_from_slice(&c.to_le_bytes());
            }
        }
        (off, buf.len() - off)
    };
    let (pos_off, pos_len) = push_vec3(&mut bin, &positions);
    let (norm_off, norm_len) = push_vec3(&mut bin, &normals);
    let uv_off = bin.len();
    for uv in uvs {
        for c in uv {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let uv_len = bin.len() - uv_off;
    let jnt_off = bin.len();
    for j in joints {
        for c in j {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let jnt_len = bin.len() - jnt_off;
    let wgt_off = bin.len();
    for w in weights {
        for c in w {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let wgt_len = bin.len() - wgt_off;
    let idx_off = bin.len();
    for i in indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let idx_len = bin.len() - idx_off;
    let (m1_off, m1_len) = push_vec3(&mut bin, &morph_happy);
    let (m2_off, m2_len) = push_vec3(&mut bin, &morph_aa);

    let ibm_off = bin.len();
    let identity = [
        1.0_f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    for _ in 0..19 {
        for c in identity {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let ibm_len = bin.len() - ibm_off;
    let img_off = bin.len();
    bin.extend_from_slice(ONE_PX_PNG);
    let img_len = bin.len() - img_off;
    pad4(&mut bin, 0x00);

    let vrm_bone_names = [
        ("hips", [0.0_f32, 1.0, 0.0], None),
        ("spine", [0.0, 0.15, 0.0], Some(0_usize)),
        ("chest", [0.0, 0.2, 0.0], Some(1)),
        ("neck", [0.0, 0.2, 0.0], Some(2)),
        ("head", [0.0, 0.15, 0.0], Some(3)),
        ("leftShoulder", [0.08 * x_sign, 0.12, 0.0], Some(2)),
        ("leftUpperArm", [0.14 * x_sign, 0.0, 0.0], Some(5)),
        ("leftLowerArm", [0.22 * x_sign, 0.0, 0.0], Some(6)),
        ("leftHand", [0.2 * x_sign, 0.0, 0.0], Some(7)),
        ("rightShoulder", [-0.08 * x_sign, 0.12, 0.0], Some(2)),
        ("rightUpperArm", [-0.14 * x_sign, 0.0, 0.0], Some(9)),
        ("rightLowerArm", [-0.22 * x_sign, 0.0, 0.0], Some(10)),
        ("rightHand", [-0.2 * x_sign, 0.0, 0.0], Some(11)),
        ("leftUpperLeg", [0.1 * x_sign, -0.05, 0.0], Some(0)),
        ("leftLowerLeg", [0.0, -0.45, 0.0], Some(13)),
        ("leftFoot", [0.0, -0.45, 0.05], Some(14)),
        ("rightUpperLeg", [-0.1 * x_sign, -0.05, 0.0], Some(0)),
        ("rightLowerLeg", [0.0, -0.45, 0.0], Some(16)),
        ("rightFoot", [0.0, -0.45, 0.05], Some(17)),
    ];

    let mut nodes: Vec<serde_json::Value> = vrm_bone_names
        .iter()
        .enumerate()
        .map(|(idx, (name, trans, _))| {
            let children: Vec<usize> = vrm_bone_names
                .iter()
                .enumerate()
                .filter_map(|(ci, (_, _, p))| (*p == Some(idx)).then_some(ci))
                .collect();
            let mut node = json!({ "name": name, "translation": trans });
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            node
        })
        .collect();
    nodes.push(json!({ "name": "BodyMesh", "mesh": 0, "skin": 0 }));

    let mut human_bones = serde_json::Map::new();
    for (idx, (vrm_name, _, _)) in vrm_bone_names.iter().enumerate() {
        human_bones.insert((*vrm_name).to_owned(), json!({ "node": idx }));
    }

    let joint_indices: Vec<usize> = (0..19).collect();
    let gltf = json!({
        "asset": { "version": "2.0", "generator": "rostra-test" },
        "extensionsUsed": ["VRMC_vrm", "VRMC_springBone", "VRMC_materials_mtoon"],
        "extensions": {
            "VRMC_vrm": {
                "specVersion": "1.0",
                "humanoid": { "humanBones": human_bones },
                "expressions": {
                    "preset": {
                        "happy": { "morphTargetBinds": [{ "node": 19, "index": 0, "weight": 1.0 }] },
                        "aa": { "morphTargetBinds": [{ "node": 19, "index": 1, "weight": 1.0 }] }
                    }
                }
            },
            "VRMC_springBone": { "specVersion": "1.0", "springs": [] }
        },
        "scene": 0,
        "scenes": [{ "nodes": [0, 19] }],
        "nodes": nodes,
        "skins": [{ "inverseBindMatrices": 8, "skeleton": 0, "joints": joint_indices }],
        "images": [{ "name": "base_albedo", "mimeType": "image/png", "bufferView": 9 }],
        "textures": [{ "source": 0 }],
        "materials": [{
            "name": "BodyMat",
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.7
            },
            "extensions": { "VRMC_materials_mtoon": { "specVersion": "1.0" } }
        }],
        "meshes": [{
            "name": "Body",
            "extras": { "targetNames": ["happy", "aa"] },
            "primitives": [{
                "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "JOINTS_0": 3, "WEIGHTS_0": 4 },
                "indices": 5,
                "material": 0,
                "targets": [{ "POSITION": 6 }, { "POSITION": 7 }]
            }]
        }],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": pos_off, "byteLength": pos_len, "target": 34962 },
            { "buffer": 0, "byteOffset": norm_off, "byteLength": norm_len, "target": 34962 },
            { "buffer": 0, "byteOffset": uv_off, "byteLength": uv_len, "target": 34962 },
            { "buffer": 0, "byteOffset": jnt_off, "byteLength": jnt_len, "target": 34962 },
            { "buffer": 0, "byteOffset": wgt_off, "byteLength": wgt_len, "target": 34962 },
            { "buffer": 0, "byteOffset": idx_off, "byteLength": idx_len, "target": 34963 },
            { "buffer": 0, "byteOffset": m1_off, "byteLength": m1_len, "target": 34962 },
            { "buffer": 0, "byteOffset": m2_off, "byteLength": m2_len, "target": 34962 },
            { "buffer": 0, "byteOffset": ibm_off, "byteLength": ibm_len },
            { "buffer": 0, "byteOffset": img_off, "byteLength": img_len }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.25, 0.0, 0.0], "max": [0.25, 2.0, 0.2] },
            { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2" },
            { "bufferView": 3, "componentType": 5123, "count": 4, "type": "VEC4" },
            { "bufferView": 4, "componentType": 5126, "count": 4, "type": "VEC4" },
            { "bufferView": 5, "componentType": 5125, "count": 6, "type": "SCALAR" },
            { "bufferView": 6, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.02, 0.0, 0.0], "max": [0.02, 0.04, 0.01] },
            { "bufferView": 7, "componentType": 5126, "count": 4, "type": "VEC3", "min": [0.0, -0.05, 0.0], "max": [0.0, 0.0, 0.02] },
            { "bufferView": 8, "componentType": 5126, "count": 19, "type": "MAT4" }
        ]
    });

    let mut json_bytes = serde_json::to_vec(&gltf).unwrap_or_default();
    pad4(&mut json_bytes, 0x20);
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&GLB_VERSION.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}
