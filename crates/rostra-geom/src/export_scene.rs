//! Full animated 3D scene `.glb` exporter reusing shared GLB chunk framing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use glam::{Quat, Vec3};
use rostra_ir::{
    BoundsProvider, CameraMode, DEFAULT_PIXELS_PER_UNIT, EvaluatedTimeline, LocalBounds,
};
use serde_json::json;

use crate::actions::{blend_poses, sample_action_clips};
use crate::export::{pack_glb_bytes, pad_to_4, write_bytes};
use crate::glb_builder::{GlbBuilder, quat_to_array};
use crate::humanoid::RiggedCharacter;
use crate::mesh::{BuiltParametricAsset, GeomError};
use crate::puppet_2d::Puppet2dScene;

/// Resolved parametric 3D solids, rigged characters, and 2D puppets keyed by `asset_id`.
#[derive(Debug, Clone, Default)]
pub struct ResolvedAssetBank {
    pub parametric: BTreeMap<String, BuiltParametricAsset>,
    pub characters: BTreeMap<String, RiggedCharacter>,
    pub puppets: BTreeMap<String, Puppet2dScene>,
}

impl BoundsProvider for ResolvedAssetBank {
    fn local_bounds(&self, asset_id: &str) -> Option<LocalBounds> {
        if let Some(bounds) = self
            .parametric
            .get(asset_id)
            .and_then(|a| a.mesh.bounds())
            .or_else(|| self.characters.get(asset_id).and_then(|c| c.mesh.bounds()))
        {
            return Some(LocalBounds {
                min: Vec3::from_array(bounds.0),
                max: Vec3::from_array(bounds.1),
            });
        }
        let puppet = self.puppets.get(asset_id)?;
        let vb_w = puppet.viewbox_px[0];
        let vb_h = puppet.viewbox_px[1];
        let [min_x, min_y, max_x, max_y] = puppet.bounds_px;
        let ppu = DEFAULT_PIXELS_PER_UNIT;
        Some(LocalBounds {
            min: Vec3::new(
                (min_x - vb_w * 0.5) / ppu,
                (vb_h * 0.5 - max_y) / ppu,
                -0.005,
            ),
            max: Vec3::new(
                (max_x - vb_w * 0.5) / ppu,
                (vb_h * 0.5 - min_y) / ppu,
                0.005,
            ),
        })
    }
}

/// Export an evaluated multi-frame scene (meshes, skeletons, camera, and baked animation) as `.glb`.
pub fn export_scene_glb(
    scene: &EvaluatedTimeline,
    assets: &ResolvedAssetBank,
    out: &Path,
) -> Result<(), GeomError> {
    if scene.frames.is_empty() {
        return Err(GeomError::EmptyMesh);
    }
    let first = &scene.frames[0];
    let mut builder = GlbBuilder::new();
    let mut root_nodes = Vec::new();
    let mut mesh_cache: BTreeMap<String, (usize, bool)> = BTreeMap::new();

    let mut entity_ids = BTreeSet::new();
    for frame in &scene.frames {
        for eid in frame.entities.keys() {
            entity_ids.insert(eid.clone());
        }
    }

    let safe_fps = if scene.fps == 0 {
        30.0
    } else {
        scene.fps as f32
    };
    let times: Vec<f32> = scene
        .frames
        .iter()
        .map(|f| f.frame as f32 / safe_fps)
        .collect();
    let time_acc = (scene.frames.len() > 1).then(|| builder.push_scalar_f32_accessor(&times));

    for entity_id in entity_ids {
        let Some(sample_entity) = scene.frames.iter().find_map(|f| f.entities.get(&entity_id))
        else {
            continue;
        };
        let asset_id = &sample_entity.asset_id;
        let (mesh_idx, is_skinned) = if let Some(&cached) = mesh_cache.get(asset_id) {
            cached
        } else if let Some(param) = assets.parametric.get(asset_id) {
            let mat = builder.push_material(asset_id, param.material.as_ref());
            let mi = builder.push_mesh(asset_id, &param.mesh, mat, false);
            mesh_cache.insert(asset_id.clone(), (mi, false));
            (mi, false)
        } else if let Some(ch) = assets.characters.get(asset_id) {
            let mat = builder.push_material(asset_id, None);
            let skinned = !ch.skeleton.bones.is_empty();
            let mi = builder.push_mesh(asset_id, &ch.mesh, mat, skinned);
            mesh_cache.insert(asset_id.clone(), (mi, skinned));
            (mi, skinned)
        } else {
            continue;
        };

        let init_t = sample_entity.position.to_array();
        let init_r = quat_to_array(sample_entity.rotation);
        let init_s = sample_entity.scale.to_array();
        let entity_node_idx = builder.nodes.len();
        root_nodes.push(entity_node_idx);

        let mut bone_node_map: BTreeMap<String, usize> = BTreeMap::new();
        if is_skinned && let Some(ch) = assets.characters.get(asset_id) {
            emit_skinned_entity_nodes(
                &mut builder,
                &entity_id,
                mesh_idx,
                ch,
                (init_t, init_r, init_s),
                entity_node_idx,
                &mut bone_node_map,
            );
        } else {
            builder.nodes.push(json!({
                "name": entity_id,
                "mesh": mesh_idx,
                "translation": init_t,
                "rotation": init_r,
                "scale": init_s,
            }));
        }

        if let Some(t_acc) = time_acc {
            emit_entity_animation(
                &mut builder,
                scene,
                &entity_id,
                sample_entity,
                entity_node_idx,
                &bone_node_map,
                t_acc,
                first.noise_seed,
            );
        }
    }

    emit_camera_and_animation(&mut builder, scene, time_acc, &mut root_nodes);

    pad_to_4(&mut builder.bin, 0x00);
    let mut doc = json!({
        "asset": { "version": "2.0", "generator": "rostra-geom" },
        "scene": 0,
        "scenes": [{ "nodes": root_nodes }],
        "nodes": builder.nodes,
        "cameras": builder.cameras,
        "buffers": [{ "byteLength": builder.bin.len() }],
        "bufferViews": builder.buffer_views,
        "accessors": builder.accessors,
    });
    if !builder.materials.is_empty() {
        doc["materials"] = json!(builder.materials);
    }
    if !builder.meshes.is_empty() {
        doc["meshes"] = json!(builder.meshes);
    }
    if !builder.skins.is_empty() {
        doc["skins"] = json!(builder.skins);
    }
    if !builder.channels.is_empty() {
        doc["animations"] = json!([{
            "name": "timeline",
            "samplers": builder.samplers,
            "channels": builder.channels,
        }]);
    }
    let bytes = pack_glb_bytes(&doc, &builder.bin)?;
    write_bytes(out, &bytes)
}

fn emit_skinned_entity_nodes(
    builder: &mut GlbBuilder,
    entity_id: &str,
    mesh_idx: usize,
    ch: &RiggedCharacter,
    init_trs: ([f32; 3], [f32; 4], [f32; 3]),
    entity_node_idx: usize,
    bone_node_map: &mut BTreeMap<String, usize>,
) {
    let mesh_node_idx = entity_node_idx + 1;
    let bone_base = mesh_node_idx + 1;
    let mut entity_children = vec![mesh_node_idx];
    let mut child_lists: Vec<Vec<usize>> = vec![Vec::new(); ch.skeleton.bones.len()];
    for (bi, bone) in ch.skeleton.bones.iter().enumerate() {
        if let Some(p) = bone.parent
            && p < ch.skeleton.bones.len()
            && p != bi
        {
            child_lists[p].push(bone_base + bi);
        } else {
            entity_children.push(bone_base + bi);
        }
    }
    let ibm_mats: Vec<[[f32; 4]; 4]> = ch
        .skeleton
        .bones
        .iter()
        .map(|b| b.inverse_bind_matrix)
        .collect();
    let ibm_acc = builder.push_mat4_accessor(&ibm_mats);
    let joint_nodes: Vec<usize> = (0..ch.skeleton.bones.len())
        .map(|bi| bone_base + bi)
        .collect();
    let skin_idx = builder.skins.len();
    builder.skins.push(json!({
        "name": format!("{entity_id}_skin"),
        "inverseBindMatrices": ibm_acc,
        "skeleton": entity_children.get(1).copied().unwrap_or(bone_base),
        "joints": joint_nodes,
    }));

    builder.nodes.push(json!({
        "name": entity_id,
        "translation": init_trs.0,
        "rotation": init_trs.1,
        "scale": init_trs.2,
        "children": entity_children,
    }));
    builder.nodes.push(json!({
        "name": format!("{entity_id}_mesh"),
        "mesh": mesh_idx,
        "skin": skin_idx,
    }));
    for (bi, bone) in ch.skeleton.bones.iter().enumerate() {
        let mut bn = json!({
            "name": bone.name,
            "translation": bone.local_translation,
        });
        if !child_lists[bi].is_empty() {
            bn["children"] = json!(child_lists[bi]);
        }
        bone_node_map.insert(bone.name.clone(), builder.nodes.len());
        builder.nodes.push(bn);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_entity_animation(
    builder: &mut GlbBuilder,
    scene: &EvaluatedTimeline,
    entity_id: &str,
    sample_entity: &rostra_ir::EntityTransform,
    entity_node_idx: usize,
    bone_node_map: &BTreeMap<String, usize>,
    t_acc: usize,
    clip_seed: u64,
) {
    let mut tr = Vec::with_capacity(scene.frames.len());
    let mut rt = Vec::with_capacity(scene.frames.len());
    let mut sc = Vec::with_capacity(scene.frames.len());
    for frame in &scene.frames {
        let e = frame.entities.get(entity_id).unwrap_or(sample_entity);
        tr.push(e.position.to_array());
        rt.push(quat_to_array(e.rotation));
        sc.push(e.scale.to_array());
    }
    let tr_acc = builder.push_vec3_accessor(&tr, None, false);
    let rt_acc = builder.push_vec4_f32_accessor(&rt, None);
    let sc_acc = builder.push_vec3_accessor(&sc, None, false);
    builder.push_channel(entity_node_idx, "translation", t_acc, tr_acc);
    builder.push_channel(entity_node_idx, "rotation", t_acc, rt_acc);
    builder.push_channel(entity_node_idx, "scale", t_acc, sc_acc);

    if bone_node_map.is_empty() {
        return;
    }
    let mut per_bone: BTreeMap<String, Vec<[f32; 4]>> = bone_node_map
        .keys()
        .map(|k| (k.clone(), Vec::with_capacity(scene.frames.len())))
        .collect();
    for frame in &scene.frames {
        let clip_pose = frame
            .active_actions
            .get(entity_id)
            .map(|clips| sample_action_clips(clips, frame.local_frame, frame.fps, clip_seed))
            .unwrap_or_default();
        let authored = frame.entities.get(entity_id).map(|e| &e.bone_rotations);
        let combined = match authored {
            Some(map) => blend_poses(&clip_pose, map, 1.0),
            None => clip_pose,
        };
        for (bname, buf) in &mut per_bone {
            buf.push(quat_to_array(
                combined.get(bname).copied().unwrap_or(Quat::IDENTITY),
            ));
        }
    }
    for (bname, quats) in per_bone {
        if let Some(&bnode) = bone_node_map.get(&bname) {
            let b_acc = builder.push_vec4_f32_accessor(&quats, None);
            builder.push_channel(bnode, "rotation", t_acc, b_acc);
        }
    }
}

fn emit_camera_and_animation(
    builder: &mut GlbBuilder,
    scene: &EvaluatedTimeline,
    time_acc: Option<usize>,
    root_nodes: &mut Vec<usize>,
) {
    let first = &scene.frames[0];
    let aspect = (scene.resolution[0].max(1) as f32) / (scene.resolution[1].max(1) as f32);
    let cam0 = &first.camera;
    let cam_json = if cam0.mode == CameraMode::Orthographic {
        let half_h = cam0.ortho_height.unwrap_or(10.8).max(1e-3) * 0.5;
        json!({
            "type": "orthographic",
            "orthographic": {
                "xmag": half_h * aspect,
                "ymag": half_h,
                "znear": cam0.depth_range[0].max(1e-3),
                "zfar": cam0.depth_range[1].max(cam0.depth_range[0] + 0.1),
            }
        })
    } else {
        json!({
            "type": "perspective",
            "perspective": {
                "aspectRatio": aspect,
                "yfov": cam0.fov_deg.to_radians(),
                "znear": cam0.depth_range[0].max(1e-3),
                "zfar": cam0.depth_range[1].max(cam0.depth_range[0] + 0.1),
            }
        })
    };
    let cam_idx = builder.cameras.len();
    builder.cameras.push(cam_json);
    let (_, cam0_rot, cam0_pos) = cam0.view_matrix().inverse().to_scale_rotation_translation();
    let cam_node_idx = builder.nodes.len();
    builder.nodes.push(json!({
        "name": "camera",
        "camera": cam_idx,
        "translation": cam0_pos.to_array(),
        "rotation": quat_to_array(cam0_rot),
    }));
    root_nodes.push(cam_node_idx);

    if let Some(t_acc) = time_acc {
        let mut cam_t = Vec::with_capacity(scene.frames.len());
        let mut cam_r = Vec::with_capacity(scene.frames.len());
        for frame in &scene.frames {
            let (_, r, p) = frame
                .camera
                .view_matrix()
                .inverse()
                .to_scale_rotation_translation();
            cam_t.push(p.to_array());
            cam_r.push(quat_to_array(r));
        }
        let ct_acc = builder.push_vec3_accessor(&cam_t, None, false);
        let cr_acc = builder.push_vec4_f32_accessor(&cam_r, None);
        builder.push_channel(cam_node_idx, "translation", t_acc, ct_acc);
        builder.push_channel(cam_node_idx, "rotation", t_acc, cr_acc);
    }
}
