//! Built-in zero-dependency stylized humanoid generator (19 bones, 12 morph targets).

use std::collections::{BTreeMap, HashMap};

use glam::{Mat4, Quat, Vec3};
use rostra_ir::StylizedHumanoidAsset;
use serde::{Deserialize, Serialize};

use crate::humanoid_morphs::build_morph_targets;
use crate::humanoid_parts::{PartBuilder, populate_body_parts};
use crate::mesh::{GeomError, TriMesh};

/// Standard 19 humanoid bones matching [`rostra_ir::STANDARD_HUMANOID_BONES`].
pub const HUMANOID_BONES: [&str; 19] = rostra_ir::STANDARD_HUMANOID_BONES;

/// Standard 12 expression and lip-sync viseme morph slots matching [`rostra_ir::STANDARD_EXPRESSIONS`].
pub const HUMANOID_EXPRESSIONS: [&str; 12] = rostra_ir::STANDARD_EXPRESSIONS;

/// Deterministic bone rotation map keyed by standard humanoid bone name.
pub type BonePoseMap = BTreeMap<String, Quat>;

/// Single bone in a hierarchical character skeleton (column-major glTF inverse bind matrix).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub local_translation: [f32; 3],
    pub inverse_bind_matrix: [[f32; 4]; 4],
}

/// Hierarchical character skeleton with fast name-to-index lookup.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub name_to_index: HashMap<String, usize>,
}

impl Skeleton {
    /// Look up a bone index by name.
    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.name_to_index.get(name).copied()
    }

    /// Compute rest-pose world positions for every bone by walking the parent hierarchy.
    pub fn world_bind_positions(&self) -> Vec<[f32; 3]> {
        let mut cache: Vec<Option<Vec3>> = vec![None; self.bones.len()];
        let mut visiting = vec![false; self.bones.len()];
        for idx in 0..self.bones.len() {
            resolve_bind_pos(&self.bones, idx, &mut cache, &mut visiting);
        }
        cache
            .into_iter()
            .map(|p| p.unwrap_or(Vec3::ZERO).to_array())
            .collect()
    }

    /// Recompute translation-only inverse bind matrices from current `local_translation` offsets.
    pub fn recompute_inverse_bind_matrices(&mut self) {
        let world = self.world_bind_positions();
        for (bone, wp) in self.bones.iter_mut().zip(world) {
            bone.inverse_bind_matrix =
                Mat4::from_translation(-Vec3::from_array(wp)).to_cols_array_2d();
        }
    }

    /// Evaluate posed world-space bone matrices from local bone rotations.
    pub fn world_transforms(&self, pose: &BonePoseMap) -> Vec<Mat4> {
        let mut cache: Vec<Option<Mat4>> = vec![None; self.bones.len()];
        let mut visiting = vec![false; self.bones.len()];
        for idx in 0..self.bones.len() {
            resolve_posed_mat(&self.bones, idx, pose, &mut cache, &mut visiting);
        }
        cache
            .into_iter()
            .map(|m| m.unwrap_or(Mat4::IDENTITY))
            .collect()
    }
}

fn resolve_bind_pos(
    bones: &[Bone],
    idx: usize,
    cache: &mut [Option<Vec3>],
    visiting: &mut [bool],
) -> Vec3 {
    if let Some(p) = cache[idx] {
        return p;
    }
    if visiting[idx] {
        return Vec3::ZERO;
    }
    visiting[idx] = true;
    let bone = &bones[idx];
    let local = Vec3::from_array(bone.local_translation);
    let world = match bone.parent {
        Some(pi) if pi != idx && pi < bones.len() => {
            resolve_bind_pos(bones, pi, cache, visiting) + local
        }
        _ => local,
    };
    visiting[idx] = false;
    cache[idx] = Some(world);
    world
}

fn resolve_posed_mat(
    bones: &[Bone],
    idx: usize,
    pose: &BonePoseMap,
    cache: &mut [Option<Mat4>],
    visiting: &mut [bool],
) -> Mat4 {
    if let Some(m) = cache[idx] {
        return m;
    }
    if visiting[idx] {
        return Mat4::IDENTITY;
    }
    visiting[idx] = true;
    let bone = &bones[idx];
    let rot = pose
        .get(&bone.name)
        .copied()
        .unwrap_or(Quat::IDENTITY)
        .normalize();
    let local = Mat4::from_rotation_translation(rot, Vec3::from_array(bone.local_translation));
    let world = match bone.parent {
        Some(pi) if pi != idx && pi < bones.len() => {
            resolve_posed_mat(bones, pi, pose, cache, visiting) * local
        }
        _ => local,
    };
    visiting[idx] = false;
    cache[idx] = Some(world);
    world
}

/// Rest-world capsule collision proxy bound to a single skeleton bone.
#[derive(Debug, Clone)]
pub struct BoneColliderProxy {
    pub bone_name: String,
    pub bone_index: usize,
    pub capsule: parry3d::shape::Capsule,
}

/// Decoded 8-bit RGBA texture extracted from a glTF/VRM asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureData {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
}

/// Rigged 3D character combining mesh, skeleton, expression indices, colliders, and textures.
#[derive(Debug, Clone)]
pub struct RiggedCharacter {
    pub mesh: TriMesh,
    pub skeleton: Skeleton,
    pub expressions: HashMap<String, usize>,
    pub bone_colliders: Vec<BoneColliderProxy>,
    pub textures: Vec<TextureData>,
}

/// Build bone-aligned `parry3d` capsule collision proxies from a skeleton and target height.
pub(crate) fn build_bone_colliders(skeleton: &Skeleton, height_m: f32) -> Vec<BoneColliderProxy> {
    let bind = skeleton.world_bind_positions();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); skeleton.bones.len()];
    for (idx, bone) in skeleton.bones.iter().enumerate() {
        if let Some(p) = bone.parent
            && p < skeleton.bones.len()
            && p != idx
        {
            children[p].push(idx);
        }
    }

    skeleton
        .bones
        .iter()
        .enumerate()
        .map(|(idx, bone)| {
            let a = Vec3::from_array(bind[idx]);
            let b = if let Some(&child_idx) = children[idx].first() {
                Vec3::from_array(bind[child_idx])
            } else {
                let dir = match bone.name.as_str() {
                    "head" => Vec3::new(0.0, height_m * 0.12, 0.0),
                    "hand_l" => Vec3::new(height_m * 0.05, 0.0, 0.0),
                    "hand_r" => Vec3::new(-height_m * 0.05, 0.0, 0.0),
                    "foot_l" | "foot_r" => Vec3::new(0.0, 0.0, height_m * 0.08),
                    _ => Vec3::new(0.0, height_m * 0.05, 0.0),
                };
                a + dir
            };
            let end = if (b - a).length_squared() < 1e-6 {
                a + Vec3::new(0.0, (height_m * 0.02).max(0.01), 0.0)
            } else {
                b
            };
            let mut radius = match bone.name.as_str() {
                "head" => height_m * 0.085,
                "hips" | "spine" | "chest" => height_m * 0.075,
                "upper_leg_l" | "upper_leg_r" => height_m * 0.048,
                "lower_leg_l" | "lower_leg_r" => height_m * 0.038,
                "upper_arm_l" | "upper_arm_r" | "lower_arm_l" | "lower_arm_r" => height_m * 0.030,
                _ => height_m * 0.028,
            }
            .max(0.005);
            if a.y < radius {
                radius = radius.min(a.y.max(0.005));
            }
            let mut end = end;
            if a.y > end.y && end.y - radius < 0.0 {
                let t = ((radius - end.y) / (a.y - end.y)).clamp(0.0, 1.0);
                end = end.lerp(a, t);
            }
            let capsule = parry3d::shape::Capsule::new(
                parry3d::math::Vec3::from_array(a.to_array()),
                parry3d::math::Vec3::from_array(end.to_array()),
                radius,
            );
            BoneColliderProxy {
                bone_name: bone.name.clone(),
                bone_index: idx,
                capsule,
            }
        })
        .collect()
}

fn build_unit_skeleton() -> Skeleton {
    // Parent index and local translation in normalized 1.0m reference proportions (+Y up, +Z front, +X left).
    let defs: [(usize, Option<usize>, [f32; 3]); 19] = [
        (0, None, [0.0, 0.48, 0.0]),         // hips
        (1, Some(0), [0.0, 0.09, 0.0]),      // spine
        (2, Some(1), [0.0, 0.11, 0.0]),      // chest
        (3, Some(2), [0.0, 0.09, 0.0]),      // neck
        (4, Some(3), [0.0, 0.10, 0.0]),      // head
        (5, Some(2), [0.08, 0.06, 0.0]),     // shoulder_l
        (6, Some(5), [0.07, -0.02, 0.0]),    // upper_arm_l
        (7, Some(6), [0.13, -0.05, 0.0]),    // lower_arm_l
        (8, Some(7), [0.12, -0.03, 0.0]),    // hand_l
        (9, Some(2), [-0.08, 0.06, 0.0]),    // shoulder_r
        (10, Some(9), [-0.07, -0.02, 0.0]),  // upper_arm_r
        (11, Some(10), [-0.13, -0.05, 0.0]), // lower_arm_r
        (12, Some(11), [-0.12, -0.03, 0.0]), // hand_r
        (13, Some(0), [0.075, -0.03, 0.0]),  // upper_leg_l
        (14, Some(13), [0.0, -0.21, 0.0]),   // lower_leg_l
        (15, Some(14), [0.0, -0.20, 0.03]),  // foot_l
        (16, Some(0), [-0.075, -0.03, 0.0]), // upper_leg_r
        (17, Some(16), [0.0, -0.21, 0.0]),   // lower_leg_r
        (18, Some(17), [0.0, -0.20, 0.03]),  // foot_r
    ];
    let mut bones = Vec::with_capacity(19);
    let mut name_to_index = HashMap::with_capacity(19);
    for (idx, parent, local_translation) in defs {
        let name = HUMANOID_BONES[idx].to_owned();
        name_to_index.insert(name.clone(), idx);
        bones.push(Bone {
            name,
            parent,
            local_translation,
            inverse_bind_matrix: Mat4::IDENTITY.to_cols_array_2d(),
        });
    }
    let mut skel = Skeleton {
        bones,
        name_to_index,
    };
    skel.recompute_inverse_bind_matrices();
    skel
}

/// Generate a zero-dependency watertight stylized humanoid rig normalized to `spec.height_meters`.
pub fn build_stylized_humanoid(spec: &StylizedHumanoidAsset) -> Result<RiggedCharacter, GeomError> {
    if !spec.height_meters.is_finite() || spec.height_meters <= 0.0 {
        return Err(GeomError::InvalidAsset {
            id: spec.id.clone(),
            reason: "heightMeters must be finite and > 0".to_owned(),
        });
    }
    let head_ratio = spec.head_ratio.unwrap_or(0.26);
    if !head_ratio.is_finite() || !(0.12..=0.55).contains(&head_ratio) {
        return Err(GeomError::InvalidAsset {
            id: spec.id.clone(),
            reason: "headRatio must be finite and within [0.12, 0.55]".to_owned(),
        });
    }
    let width_mul = match spec.body_type.as_deref().unwrap_or("standard") {
        "slim" => 0.90_f32,
        "stocky" => 1.14_f32,
        _ => 1.0_f32,
    };

    let mut skeleton = build_unit_skeleton();
    let bind = skeleton.world_bind_positions();
    let mut pb = PartBuilder::new();
    populate_body_parts(&mut pb, spec, &bind, head_ratio, width_mul)?;

    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &pb.positions {
        min_y = min_y.min(p[1]);
        max_y = max_y.max(p[1]);
    }
    let raw_h = (max_y - min_y).max(1e-5);
    let scale = spec.height_meters / raw_h;
    for p in &mut pb.positions {
        p[0] *= scale;
        p[1] = (p[1] - min_y) * scale;
        p[2] *= scale;
    }
    for (idx, bone) in skeleton.bones.iter_mut().enumerate() {
        let y_off = if idx == 0 { min_y } else { 0.0 };
        bone.local_translation = [
            bone.local_translation[0] * scale,
            (bone.local_translation[1] - y_off) * scale,
            bone.local_translation[2] * scale,
        ];
    }
    skeleton.recompute_inverse_bind_matrices();

    let (morph_targets, expressions) = build_morph_targets(&pb.zones, scale);
    let mesh = TriMesh {
        positions: pb.positions,
        normals: pb.normals,
        uvs: pb.uvs,
        indices: pb.indices,
        joints: pb.joints,
        weights: pb.weights,
        morph_targets,
    };
    let bone_colliders = build_bone_colliders(&skeleton, spec.height_meters);

    Ok(RiggedCharacter {
        mesh,
        skeleton,
        expressions,
        bone_colliders,
        textures: vec![build_palette_texture(spec)],
    })
}

fn parse_palette_hex(raw: Option<&str>, fallback: [u8; 3]) -> [u8; 3] {
    let Some(hex) = raw.map(|s| s.trim().trim_start_matches('#')) else {
        return fallback;
    };
    match hex.len() {
        3 => {
            let b = hex.as_bytes();
            let nibble = |c: u8| match c {
                b'0'..=b'9' => Some(c - b'0'),
                b'a'..=b'f' => Some(c - b'a' + 10),
                b'A'..=b'F' => Some(c - b'A' + 10),
                _ => None,
            };
            match (nibble(b[0]), nibble(b[1]), nibble(b[2])) {
                (Some(r), Some(g), Some(bl)) => [r * 17, g * 17, bl * 17],
                _ => fallback,
            }
        }
        6 => match (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            (Ok(r), Ok(g), Ok(b)) => [r, g, b],
            _ => fallback,
        },
        _ => fallback,
    }
}

fn build_palette_texture(spec: &StylizedHumanoidAsset) -> TextureData {
    let pal = spec.palette.as_ref();
    let skin = parse_palette_hex(pal.and_then(|p| p.skin.as_deref()), [0xf0, 0xc8, 0xa8]);
    let hair = parse_palette_hex(pal.and_then(|p| p.hair.as_deref()), [0x2c, 0x25, 0x30]);
    let primary = parse_palette_hex(pal.and_then(|p| p.primary.as_deref()), [0x3b, 0x82, 0xf6]);
    let secondary = parse_palette_hex(pal.and_then(|p| p.secondary.as_deref()), [0x33, 0x41, 0x55]);
    let accent = parse_palette_hex(pal.and_then(|p| p.accent.as_deref()), [0xe0, 0x4f, 0x3e]);
    let eye = [0x18, 0x18, 0x1b];
    let mouth = [0xb4, 0x53, 0x53];
    let cheek = [
        skin[0].saturating_add(14),
        skin[1].saturating_sub(18),
        skin[2].saturating_sub(18),
    ];
    let swatches = [skin, hair, primary, secondary, accent, eye, mouth, cheek];
    let width = 64u32;
    let height = 8u32;
    let mut rgba8 = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let color = swatches[(x / 8) as usize];
            let idx = ((y * width + x) * 4) as usize;
            rgba8[idx] = color[0];
            rgba8[idx + 1] = color[1];
            rgba8[idx + 2] = color[2];
            rgba8[idx + 3] = 255;
        }
    }
    TextureData {
        name: format!("{}_palette", spec.id),
        width,
        height,
        rgba8,
    }
}
