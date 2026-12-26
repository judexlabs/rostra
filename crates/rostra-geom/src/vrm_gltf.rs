//! External glTF 2.0 and VRM 1.0 loader (Decision 2A: humanoid bones, morphs, base PBR textures).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec3};
use serde_json::Value;

use crate::humanoid::{
    Bone, HUMANOID_BONES, RiggedCharacter, Skeleton, TextureData, build_bone_colliders,
};
use crate::mesh::GeomError;
use crate::vrm_decode::{ExpressionBind, extract_mesh_and_expressions, image_to_rgba8};
use crate::vrm_uri::import_gltf_with_resolver;

const VRM_TO_ROSTRA_BONES: [(&str, &str); 19] = [
    ("hips", "hips"),
    ("spine", "spine"),
    ("chest", "chest"),
    ("neck", "neck"),
    ("head", "head"),
    ("leftShoulder", "shoulder_l"),
    ("leftUpperArm", "upper_arm_l"),
    ("leftLowerArm", "lower_arm_l"),
    ("leftHand", "hand_l"),
    ("rightShoulder", "shoulder_r"),
    ("rightUpperArm", "upper_arm_r"),
    ("rightLowerArm", "lower_arm_r"),
    ("rightHand", "hand_r"),
    ("leftUpperLeg", "upper_leg_l"),
    ("leftLowerLeg", "lower_leg_l"),
    ("leftFoot", "foot_l"),
    ("rightUpperLeg", "upper_leg_r"),
    ("rightLowerLeg", "lower_leg_r"),
    ("rightFoot", "foot_r"),
];

const VRM_EXPRESSION_MAP: [(&str, &str); 12] = [
    ("neutral", "neutral"),
    ("happy", "happy"),
    ("angry", "angry"),
    ("sad", "sad"),
    ("surprised", "surprised"),
    ("blink", "blink"),
    ("aa", "aa"),
    ("ih", "ih"),
    ("ou", "ou"),
    ("ee", "ee"),
    ("oh", "oh"),
    ("sil", "sil"),
];

struct VrmMetadata {
    is_vrm_zero: bool,
    node_to_bone: HashMap<usize, String>,
    expression_binds: HashMap<String, Vec<ExpressionBind>>,
}

fn parse_vrm_metadata(doc: &gltf::Document) -> VrmMetadata {
    let mut meta = VrmMetadata {
        is_vrm_zero: doc.extension_value("VRM").is_some()
            && doc.extension_value("VRMC_vrm").is_none(),
        node_to_bone: HashMap::new(),
        expression_binds: HashMap::new(),
    };
    // Decision 2A: VRMC_springBone and VRMC_materials_mtoon are intentionally ignored.
    let Some(vrm) = doc.extension_value("VRMC_vrm") else {
        return meta;
    };
    if let Some(ver) = vrm.get("specVersion").and_then(Value::as_str)
        && ver.starts_with("0.")
    {
        meta.is_vrm_zero = true;
    }

    if let Some(human_bones) = vrm
        .get("humanoid")
        .and_then(|h| h.get("humanBones"))
        .and_then(Value::as_object)
    {
        for (vrm_name, rostra_name) in VRM_TO_ROSTRA_BONES {
            if let Some(node_idx) = human_bones
                .get(vrm_name)
                .and_then(|b| b.get("node"))
                .and_then(Value::as_u64)
                .and_then(|v| usize::try_from(v).ok())
            {
                meta.node_to_bone.insert(node_idx, rostra_name.to_owned());
            }
        }
    }

    if let Some(presets) = vrm
        .get("expressions")
        .and_then(|e| e.get("preset"))
        .and_then(Value::as_object)
    {
        for (vrm_expr, rostra_expr) in VRM_EXPRESSION_MAP {
            if let Some(arr) = presets
                .get(vrm_expr)
                .and_then(|p| p.get("morphTargetBinds"))
                .and_then(Value::as_array)
            {
                let mut binds = Vec::with_capacity(arr.len());
                for b in arr {
                    let node = b
                        .get("node")
                        .and_then(Value::as_u64)
                        .and_then(|v| usize::try_from(v).ok());
                    if let Some(local_index) = b
                        .get("index")
                        .and_then(Value::as_u64)
                        .and_then(|v| usize::try_from(v).ok())
                    {
                        binds.push(ExpressionBind { node, local_index });
                    }
                }
                if !binds.is_empty() {
                    meta.expression_binds.insert(rostra_expr.to_owned(), binds);
                }
            }
        }
    }
    meta
}

type NodeGraph = (HashMap<usize, Option<usize>>, HashMap<usize, Mat4>);

fn compute_node_worlds_and_parents(
    doc: &gltf::Document,
    path: &Path,
) -> Result<NodeGraph, GeomError> {
    let mut parents: HashMap<usize, Option<usize>> = HashMap::new();
    let mut worlds: HashMap<usize, Mat4> = HashMap::new();
    for node in doc.nodes() {
        parents.entry(node.index()).or_insert(None);
        for child in node.children() {
            parents.insert(child.index(), Some(node.index()));
        }
    }
    let mut visiting = HashSet::new();
    let mut visited = HashSet::new();
    for scene in doc.scenes() {
        for root in scene.nodes() {
            walk_node(
                &root,
                Mat4::IDENTITY,
                path,
                &mut visiting,
                &mut visited,
                &mut worlds,
            )?;
        }
    }
    // Catch disconnected cyclic components that are unreachable from scene roots.
    for node in doc.nodes() {
        if visited.contains(&node.index()) {
            continue;
        }
        walk_node(
            &node,
            Mat4::IDENTITY,
            path,
            &mut visiting,
            &mut visited,
            &mut worlds,
        )?;
    }
    Ok((parents, worlds))
}

fn walk_node(
    node: &gltf::Node,
    parent_world: Mat4,
    path: &Path,
    visiting: &mut HashSet<usize>,
    visited: &mut HashSet<usize>,
    worlds: &mut HashMap<usize, Mat4>,
) -> Result<(), GeomError> {
    let idx = node.index();
    if visiting.contains(&idx) {
        return Err(GeomError::GltfLoad {
            path: path.display().to_string(),
            message: format!("cycle detected in glTF node graph at node {idx}"),
        });
    }
    if visited.contains(&idx) {
        return Ok(());
    }
    visiting.insert(idx);
    let world = parent_world * Mat4::from_cols_array_2d(&node.transform().matrix());
    worlds.insert(idx, world);
    for child in node.children() {
        walk_node(&child, world, path, visiting, visited, worlds)?;
    }
    visiting.remove(&idx);
    visited.insert(idx);
    Ok(())
}

fn extract_skeleton(
    doc: &gltf::Document,
    meta: &VrmMetadata,
    parents: &HashMap<usize, Option<usize>>,
    worlds: &HashMap<usize, Mat4>,
    path: &Path,
) -> Result<(Skeleton, HashMap<usize, u16>), GeomError> {
    let mut ordered_nodes: Vec<usize> = Vec::new();
    let mut seen = HashSet::new();

    if let Some(skin) = doc.skins().next() {
        for joint in skin.joints() {
            if seen.insert(joint.index()) {
                ordered_nodes.push(joint.index());
            }
        }
    }
    let mut extra_mapped: Vec<usize> = meta.node_to_bone.keys().copied().collect();
    extra_mapped.sort_unstable();
    for idx in extra_mapped {
        if seen.insert(idx) {
            ordered_nodes.push(idx);
        }
    }

    let nodes_by_idx: HashMap<usize, gltf::Node> = doc.nodes().map(|n| (n.index(), n)).collect();
    let node_to_skel: HashMap<usize, usize> = ordered_nodes
        .iter()
        .enumerate()
        .map(|(si, &ni)| (ni, si))
        .collect();
    let skin_to_bone: HashMap<usize, u16> = node_to_skel
        .iter()
        .filter_map(|(&ni, &si)| u16::try_from(si).ok().map(|b| (ni, b)))
        .collect();

    let mut bones = Vec::with_capacity(ordered_nodes.len());
    let mut name_to_index = HashMap::with_capacity(ordered_nodes.len());
    for (skel_idx, &node_idx) in ordered_nodes.iter().enumerate() {
        let Some(node) = nodes_by_idx.get(&node_idx) else {
            continue;
        };
        let mapped_name = meta
            .node_to_bone
            .get(&node_idx)
            .cloned()
            .unwrap_or_else(|| {
                let raw = node.name().unwrap_or("bone");
                if let Some(found) = HUMANOID_BONES.iter().find(|&&b| b == raw) {
                    (*found).to_owned()
                } else {
                    VRM_TO_ROSTRA_BONES
                        .iter()
                        .find(|&&(vrm, _)| vrm == raw)
                        .map_or_else(|| raw.to_owned(), |&(_, rostra)| rostra.to_owned())
                }
            });

        let mut cursor = parents.get(&node_idx).copied().flatten();
        let mut seen_parents = HashSet::from([node_idx]);
        let mut parent_skel = None;
        while let Some(pid) = cursor {
            if !seen_parents.insert(pid) {
                return Err(GeomError::GltfLoad {
                    path: path.display().to_string(),
                    message: format!("cycle detected in glTF bone parent chain at node {pid}"),
                });
            }
            if let Some(&psi) = node_to_skel.get(&pid) {
                parent_skel = Some(psi);
                break;
            }
            cursor = parents.get(&pid).copied().flatten();
        }

        let wp = worlds
            .get(&node_idx)
            .map_or(Vec3::ZERO, |m| m.transform_point3(Vec3::ZERO));
        let local_t = match parent_skel {
            Some(psi) => {
                let p_wp = worlds
                    .get(&ordered_nodes[psi])
                    .map_or(Vec3::ZERO, |m| m.transform_point3(Vec3::ZERO));
                (wp - p_wp).to_array()
            }
            None => wp.to_array(),
        };

        name_to_index.insert(mapped_name.clone(), skel_idx);
        bones.push(Bone {
            name: mapped_name,
            parent: parent_skel,
            local_translation: local_t,
            inverse_bind_matrix: Mat4::IDENTITY.to_cols_array_2d(),
        });
    }

    let mut skeleton = Skeleton {
        bones,
        name_to_index,
    };
    skeleton.recompute_inverse_bind_matrices();
    Ok((skeleton, skin_to_bone))
}

fn should_flip_to_plus_z(skeleton: &Skeleton, is_vrm_zero: bool) -> bool {
    if is_vrm_zero {
        return true;
    }
    let bind = skeleton.world_bind_positions();
    for (l_name, r_name) in [
        ("shoulder_l", "shoulder_r"),
        ("upper_arm_l", "upper_arm_r"),
        ("upper_leg_l", "upper_leg_r"),
    ] {
        if let (Some(li), Some(ri)) = (skeleton.bone_index(l_name), skeleton.bone_index(r_name)) {
            let dx = bind[li][0] - bind[ri][0];
            if dx.abs() > 1e-4 {
                return dx < 0.0;
            }
        }
    }
    false
}

/// Load a glTF 2.0 / `.glb` / VRM 1.0 character, normalizing facing to `+Z` and height to `target_height_m`.
pub fn load_gltf_or_vrm(path: &Path, target_height_m: f32) -> Result<RiggedCharacter, GeomError> {
    load_gltf_or_vrm_with_resolver(path, target_height_m, |p| Ok(p.to_path_buf()))
}

/// Load a glTF 2.0 / `.glb` / VRM 1.0 character validating every external buffer and image URI
/// through `resolve_uri` before any filesystem read occurs.
pub fn load_gltf_or_vrm_with_resolver<F>(
    path: &Path,
    target_height_m: f32,
    resolve_uri: F,
) -> Result<RiggedCharacter, GeomError>
where
    F: FnMut(&Path) -> Result<PathBuf, GeomError>,
{
    if !target_height_m.is_finite() || target_height_m <= 0.0 {
        return Err(GeomError::InvalidAsset {
            id: path.display().to_string(),
            reason: "target_height_m must be finite and > 0".to_owned(),
        });
    }
    let (doc, buffers, images) = import_gltf_with_resolver(path, resolve_uri)?;

    let meta = parse_vrm_metadata(&doc);
    let (parents, worlds) = compute_node_worlds_and_parents(&doc, path)?;
    let (mut skeleton, skin_to_bone) = extract_skeleton(&doc, &meta, &parents, &worlds, path)?;
    let (mut mesh, expressions) = extract_mesh_and_expressions(
        &doc,
        &buffers,
        &meta.expression_binds,
        &worlds,
        &skin_to_bone,
    )?;

    // Normalize facing to +Z via 180 deg Y rotation (preserves right-handedness and winding).
    if should_flip_to_plus_z(&skeleton, meta.is_vrm_zero) {
        for p in &mut mesh.positions {
            p[0] = -p[0];
            p[2] = -p[2];
        }
        for n in &mut mesh.normals {
            n[0] = -n[0];
            n[2] = -n[2];
        }
        for mt in &mut mesh.morph_targets {
            for d in &mut mt.position_deltas {
                d[0] = -d[0];
                d[2] = -d[2];
            }
            for d in &mut mt.normal_deltas {
                d[0] = -d[0];
                d[2] = -d[2];
            }
        }
        for bone in &mut skeleton.bones {
            bone.local_translation[0] = -bone.local_translation[0];
            bone.local_translation[2] = -bone.local_translation[2];
        }
    }

    let (bmin, bmax) = mesh.bounds().ok_or(GeomError::EmptyMesh)?;
    let raw_h = bmax[1] - bmin[1];
    if !raw_h.is_finite() || raw_h <= 1e-5 {
        return Err(GeomError::InvalidAsset {
            id: path.display().to_string(),
            reason: "mesh height is degenerate".to_owned(),
        });
    }
    let scale = target_height_m / raw_h;
    let min_y = bmin[1];
    for p in &mut mesh.positions {
        p[0] *= scale;
        p[1] = (p[1] - min_y) * scale;
        p[2] *= scale;
    }
    for mt in &mut mesh.morph_targets {
        for d in &mut mt.position_deltas {
            d[0] *= scale;
            d[1] *= scale;
            d[2] *= scale;
        }
    }
    for bone in &mut skeleton.bones {
        let y_off = if bone.parent.is_none() { min_y } else { 0.0 };
        bone.local_translation = [
            bone.local_translation[0] * scale,
            (bone.local_translation[1] - y_off) * scale,
            bone.local_translation[2] * scale,
        ];
    }
    skeleton.recompute_inverse_bind_matrices();

    let textures: Vec<TextureData> = doc
        .images()
        .zip(images.iter())
        .map(|(img_meta, data)| {
            let name = img_meta
                .name()
                .map_or_else(|| format!("texture_{}", img_meta.index()), str::to_owned);
            image_to_rgba8(data, name)
        })
        .collect();
    let bone_colliders = build_bone_colliders(&skeleton, target_height_m);

    Ok(RiggedCharacter {
        mesh,
        skeleton,
        expressions,
        bone_colliders,
        textures,
    })
}
