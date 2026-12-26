//! Regression tests covering Task 4 review fixes (HeadFront, actions, stable seed, multi-mesh VRM, cycles).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use glam::{Mat4, Vec3};
use rostra_geom::{
    Bone, BonePoseMap, GeomError, HUMANOID_EXPRESSIONS, Skeleton, build_stylized_humanoid,
    load_gltf_or_vrm, sample_action_clips, sample_action_primitive,
};
use rostra_ir::{ActionClip, ActionPrimitive, HumanoidPalette, StylizedHumanoidAsset};
use serde_json::{Value, json};

const GLB_MAGIC: u32 = 0x4654_6C67;
const GLB_VERSION: u32 = 2;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

static FIX_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_path(name: &str) -> PathBuf {
    let seq = FIX_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("rostra_geom_task4_fix_{pid}_{seq}_{name}"))
}

fn remove_temp(path: &Path) {
    if let Err(err) = fs::remove_file(path) {
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound, "{err}");
    }
}

fn pad4(buf: &mut Vec<u8>, fill: u8) {
    while !buf.len().is_multiple_of(4) {
        buf.push(fill);
    }
}

fn pack_glb(gltf: &Value, mut bin: Vec<u8>) -> Vec<u8> {
    pad4(&mut bin, 0x00);
    let mut json_bytes = serde_json::to_vec(gltf).unwrap_or_default();
    pad4(&mut json_bytes, 0x20);
    let total = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&GLB_VERSION.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}

fn humanoid_spec() -> StylizedHumanoidAsset {
    StylizedHumanoidAsset {
        id: "hero".to_owned(),
        height_meters: 1.65,
        head_ratio: Some(0.26),
        body_type: Some("standard".to_owned()),
        hair_preset: Some("short".to_owned()),
        outfit_preset: Some("casual".to_owned()),
        palette: Some(HumanoidPalette::default()),
        accessories: vec![],
        face_style: Some("minimal".to_owned()),
        content_hash: None,
    }
}

fn push_vec3(bin: &mut Vec<u8>, data: &[[f32; 3]]) -> (usize, usize) {
    let off = bin.len();
    for v in data {
        for c in v {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    (off, bin.len() - off)
}

fn build_two_mesh_vrm_glb(include_target_names: bool) -> Vec<u8> {
    let pos_a: [[f32; 3]; 3] = [[-1.0, 0.0, 0.0], [-0.5, 0.0, 0.0], [-0.75, 1.5, 0.0]];
    let pos_b: [[f32; 3]; 3] = [[0.5, 0.0, 0.0], [1.0, 0.0, 0.0], [0.75, 1.5, 0.0]];
    let idx: [u32; 3] = [0, 1, 2];

    let a_aa = [[0.0_f32, -0.04, 0.0]; 3];
    let a_happy = [[0.0_f32, 0.05, 0.0]; 3];
    let b_happy = [[0.0_f32, 0.06, 0.0]; 3];
    let b_aa = [[0.0_f32, -0.03, 0.0]; 3];

    let mut bin = Vec::new();
    let (pa_off, pa_len) = push_vec3(&mut bin, &pos_a);
    let (pb_off, pb_len) = push_vec3(&mut bin, &pos_b);
    let idx_off = bin.len();
    for i in idx {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let idx_len = bin.len() - idx_off;
    let (aa0_off, aa0_len) = push_vec3(&mut bin, &a_aa);
    let (ha0_off, ha0_len) = push_vec3(&mut bin, &a_happy);
    let (ha1_off, ha1_len) = push_vec3(&mut bin, &b_happy);
    let (aa1_off, aa1_len) = push_vec3(&mut bin, &b_aa);

    let mut mesh0 = json!({
        "name": "FaceA",
        "primitives": [{
            "attributes": { "POSITION": 0 },
            "indices": 2,
            "targets": [{ "POSITION": 3 }, { "POSITION": 4 }]
        }]
    });
    let mut mesh1 = json!({
        "name": "FaceB",
        "primitives": [{
            "attributes": { "POSITION": 1 },
            "indices": 2,
            "targets": [{ "POSITION": 5 }, { "POSITION": 6 }]
        }]
    });
    if include_target_names {
        mesh0["extras"] = json!({ "targetNames": ["aa", "happy"] });
        mesh1["extras"] = json!({ "targetNames": ["happy", "aa"] });
    }

    let gltf = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["VRMC_vrm"],
        "extensions": {
            "VRMC_vrm": {
                "specVersion": "1.0",
                "expressions": {
                    "preset": {
                        "happy": { "morphTargetBinds": [{ "node": 1, "index": 0, "weight": 1.0 }] },
                        "aa": { "morphTargetBinds": [{ "node": 0, "index": 0, "weight": 1.0 }] },
                        "sad": { "morphTargetBinds": [{ "node": 1, "index": 99, "weight": 1.0 }] }
                    }
                }
            }
        },
        "scene": 0,
        "scenes": [{ "nodes": [0, 1] }],
        "nodes": [{ "name": "NodeA", "mesh": 0 }, { "name": "NodeB", "mesh": 1 }],
        "meshes": [mesh0, mesh1],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": pa_off, "byteLength": pa_len, "target": 34962 },
            { "buffer": 0, "byteOffset": pb_off, "byteLength": pb_len, "target": 34962 },
            { "buffer": 0, "byteOffset": idx_off, "byteLength": idx_len, "target": 34963 },
            { "buffer": 0, "byteOffset": aa0_off, "byteLength": aa0_len, "target": 34962 },
            { "buffer": 0, "byteOffset": ha0_off, "byteLength": ha0_len, "target": 34962 },
            { "buffer": 0, "byteOffset": ha1_off, "byteLength": ha1_len, "target": 34962 },
            { "buffer": 0, "byteOffset": aa1_off, "byteLength": aa1_len, "target": 34962 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-1.0, 0.0, 0.0], "max": [-0.5, 1.5, 0.0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.5, 0.0, 0.0], "max": [1.0, 1.5, 0.0] },
            { "bufferView": 2, "componentType": 5125, "count": 3, "type": "SCALAR" },
            { "bufferView": 3, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, -0.04, 0.0], "max": [0.0, -0.04, 0.0] },
            { "bufferView": 4, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, 0.05, 0.0], "max": [0.0, 0.05, 0.0] },
            { "bufferView": 5, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, 0.06, 0.0], "max": [0.0, 0.06, 0.0] },
            { "bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, -0.03, 0.0], "max": [0.0, -0.03, 0.0] }
        ]
    });
    pack_glb(&gltf, bin)
}

#[test]
fn back_of_head_vertices_stay_invariant_across_all_12_expressions() {
    let ch = build_stylized_humanoid(&humanoid_spec())
        .unwrap_or_else(|e| panic!("humanoid failed: {e}"));
    let head_idx = ch.skeleton.name_to_index["head"] as u16;
    let back_head_indices: Vec<usize> = ch
        .mesh
        .positions
        .iter()
        .enumerate()
        .filter_map(|(vi, p)| (ch.mesh.joints[vi][0] == head_idx && p[2] < -0.01).then_some(vi))
        .collect();
    assert!(
        !back_head_indices.is_empty(),
        "expected back-of-head vertices"
    );

    for expr in HUMANOID_EXPRESSIONS {
        let mt = &ch.mesh.morph_targets[ch.expressions[expr]];
        for &vi in &back_head_indices {
            assert_eq!(
                mt.position_deltas[vi],
                [0.0, 0.0, 0.0],
                "back-of-head vertex {vi} moved in '{expr}'"
            );
            assert_eq!(
                mt.normal_deltas[vi],
                [0.0, 0.0, 0.0],
                "back-of-head normal {vi} changed in '{expr}'"
            );
        }
    }

    // Confirm front-of-head vertices still deform for non-neutral facial expressions.
    let happy = &ch.mesh.morph_targets[ch.expressions["happy"]];
    let moved_front = ch.mesh.positions.iter().enumerate().any(|(vi, p)| {
        ch.mesh.joints[vi][0] == head_idx && p[2] > 0.01 && happy.position_deltas[vi] != [0.0; 3]
    });
    assert!(
        moved_front,
        "expected front-of-head vertices to deform for 'happy'"
    );
}

#[test]
fn walk_cycle_knee_bends_backward_and_point_at_reaches_forward_plus_z() {
    let ch = build_stylized_humanoid(&humanoid_spec())
        .unwrap_or_else(|e| panic!("humanoid failed: {e}"));
    let ul = ch.skeleton.name_to_index["upper_leg_l"];
    let ll = ch.skeleton.name_to_index["lower_leg_l"];
    let fl = ch.skeleton.name_to_index["foot_l"];

    let mut saw_bent_knee = false;
    for frame in 0..30 {
        let pose = sample_action_primitive(&ActionPrimitive::WalkCycle, frame, 30, 0);
        let mats = ch.skeleton.world_transforms(&pose);
        let shin_local = mats[ul]
            .inverse()
            .transform_point3(mats[fl].transform_point3(Vec3::ZERO))
            - mats[ul]
                .inverse()
                .transform_point3(mats[ll].transform_point3(Vec3::ZERO));
        // Shin must never hyperextend forward (+Z) past rest offset in thigh-local space.
        assert!(
            shin_local.z <= 0.06,
            "frame {frame}: left knee hyperextended forward: z={}",
            shin_local.z
        );
        if shin_local.z < -0.05 {
            saw_bent_knee = true;
        }
    }
    assert!(saw_bent_knee, "walk cycle must bend knee backward (-Z)");

    let point_pose = sample_action_primitive(&ActionPrimitive::PointAt, 5, 30, 7);
    let mats = ch.skeleton.world_transforms(&point_pose);
    let shoulder = mats[ch.skeleton.name_to_index["upper_arm_r"]].transform_point3(Vec3::ZERO);
    let hand = mats[ch.skeleton.name_to_index["hand_r"]].transform_point3(Vec3::ZERO);
    let delta = hand - shoulder;
    assert!(
        delta.z > 0.25,
        "point_at hand must reach forward (+Z), got {delta:?}"
    );
    assert!(
        delta.z > delta.x.abs() * 2.5,
        "point_at arm must point forward rather than sideways, got {delta:?}"
    );
}

#[test]
fn action_clip_phase_is_invariant_when_earlier_clip_expires() {
    let walk = ActionClip {
        primitive: ActionPrimitive::WalkCycle,
        start_frame: 0,
        end_frame: 10,
        weight: 1.0,
        target_id: None,
        speed: 1.0,
    };
    let wave = ActionClip {
        primitive: ActionPrimitive::Wave,
        start_frame: 5,
        end_frame: 30,
        weight: 1.0,
        target_id: Some("camera".to_owned()),
        speed: 1.0,
    };
    let with_expired = sample_action_clips(&[walk, wave.clone()], 15, 30, 42);
    let without_expired = sample_action_clips(&[wave], 15, 30, 42);
    assert_eq!(with_expired, without_expired);
}

#[test]
fn multi_mesh_vrm_maps_expressions_by_node_and_local_index() {
    // Case A: named targets with reversed order across two nodes + out-of-bounds 'sad'.
    let path_named = temp_path("two_mesh_named.vrm");
    fs::write(&path_named, build_two_mesh_vrm_glb(true))
        .unwrap_or_else(|e| panic!("write failed: {e}"));
    let ch = load_gltf_or_vrm(&path_named, 1.5).unwrap_or_else(|e| panic!("load failed: {e}"));
    remove_temp(&path_named);

    assert!(
        !ch.expressions.contains_key("sad"),
        "out-of-bounds bind must be dropped"
    );
    let happy_mt = &ch.mesh.morph_targets[ch.expressions["happy"]];
    let aa_mt = &ch.mesh.morph_targets[ch.expressions["aa"]];
    // Vertex 0 is on NodeA (x < 0); vertex 3 is on NodeB (x > 0).
    assert!((happy_mt.position_deltas[0][1] - 0.05).abs() < 1e-4);
    assert!((happy_mt.position_deltas[3][1] - 0.06).abs() < 1e-4);
    assert!((aa_mt.position_deltas[0][1] - -0.04).abs() < 1e-4);
    assert!((aa_mt.position_deltas[3][1] - -0.03).abs() < 1e-4);

    // Case B: unnamed targets must bind strictly via (node, local_index) without positional merge.
    let path_unnamed = temp_path("two_mesh_unnamed.vrm");
    fs::write(&path_unnamed, build_two_mesh_vrm_glb(false))
        .unwrap_or_else(|e| panic!("write failed: {e}"));
    let ch_u =
        load_gltf_or_vrm(&path_unnamed, 1.5).unwrap_or_else(|e| panic!("load unnamed failed: {e}"));
    remove_temp(&path_unnamed);

    let happy_u = &ch_u.mesh.morph_targets[ch_u.expressions["happy"]];
    assert!(
        happy_u.position_deltas[0][1].abs() < 1e-5,
        "NodeA must not move on NodeB bind"
    );
    assert!((happy_u.position_deltas[3][1] - 0.06).abs() < 1e-4);
    let aa_u = &ch_u.mesh.morph_targets[ch_u.expressions["aa"]];
    assert!((aa_u.position_deltas[0][1] - -0.04).abs() < 1e-4);
    assert!(
        aa_u.position_deltas[3][1].abs() < 1e-5,
        "NodeB must not move on NodeA bind"
    );
}

#[test]
fn cyclic_gltf_node_graph_returns_error_and_cyclic_skeleton_terminates() {
    let gltf = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [
            { "name": "a", "children": [1] },
            { "name": "b", "children": [0] }
        ]
    });
    let path = temp_path("cyclic.glb");
    fs::write(&path, pack_glb(&gltf, Vec::new())).unwrap_or_else(|e| panic!("write failed: {e}"));
    let err = load_gltf_or_vrm(&path, 1.65);
    remove_temp(&path);
    assert!(
        matches!(err, Err(GeomError::GltfLoad { .. })),
        "expected GltfLoad error on cyclic glTF graph, got {err:?}"
    );

    let cyclic_skel = Skeleton {
        bones: vec![
            Bone {
                name: "a".to_owned(),
                parent: Some(1),
                local_translation: [0.0, 1.0, 0.0],
                inverse_bind_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            },
            Bone {
                name: "b".to_owned(),
                parent: Some(0),
                local_translation: [0.0, 0.5, 0.0],
                inverse_bind_matrix: Mat4::IDENTITY.to_cols_array_2d(),
            },
        ],
        name_to_index: HashMap::from([("a".to_owned(), 0), ("b".to_owned(), 1)]),
    };
    let bind = cyclic_skel.world_bind_positions();
    let xf = cyclic_skel.world_transforms(&BonePoseMap::new());
    assert_eq!(bind.len(), 2);
    assert_eq!(xf.len(), 2);
    assert!(xf[0].is_finite() && xf[1].is_finite());
}
