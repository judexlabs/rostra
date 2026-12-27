//! 2D layered SVG puppet loader supporting `data-part` / `data-layer` / `id` semantics.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use parry2d::bounding_volume::Aabb;
use parry2d::math::Vec2 as ParryVec2;
use parry2d::shape::SharedShape;
use rostra_ir::Puppet2dAsset;
use serde::{Deserialize, Serialize};

use crate::fonts::EMBEDDED_LATIN_FONT_BYTES;
use crate::mesh::GeomError;
use crate::puppet_2d_svg::{ExtractState, build_collider_shape, preprocess_svg_metadata};

pub use crate::puppet_2d_svg::{
    FillRule2d, LineCap2d, LineJoin2d, PathSegment2d, PuppetFill, PuppetPath, PuppetStroke,
};

/// Layered SVG semantic group (`data-part`, `data-layer`, or `id`) with direct draw primitives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuppetPart {
    pub id: String,
    pub data_part: Option<String>,
    pub data_layer: Option<String>,
    pub parent_id: Option<String>,
    pub visible: bool,
    pub opacity: f32,
    pub transform: [f32; 6],
    pub bounds_px: [f32; 4],
    pub paths: Vec<PuppetPath>,
}

/// Articulated 2D puppet joint linked to an optional SVG part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Joint2d {
    pub name: String,
    pub parent: Option<String>,
    pub pivot: [f32; 2],
    pub min_angle_deg: Option<f32>,
    pub max_angle_deg: Option<f32>,
    pub part_id: Option<String>,
}

/// `parry2d` collision/bounds proxy for a single puppet part.
#[derive(Debug, Clone)]
pub struct Collider2dProxy {
    pub part_id: String,
    pub data_part: Option<String>,
    pub data_layer: Option<String>,
    pub bounds_px: [f32; 4],
    pub shape: SharedShape,
}

impl Collider2dProxy {
    /// Axis-aligned bounding box in SVG pixel space.
    pub fn aabb(&self) -> Aabb {
        Aabb::new(
            ParryVec2::new(self.bounds_px[0], self.bounds_px[1]),
            ParryVec2::new(self.bounds_px[2], self.bounds_px[3]),
        )
    }
}

/// Parsed 2D/2.5D layered SVG puppet scene ready for gating and vector rasterization.
#[derive(Debug, Clone)]
pub struct Puppet2dScene {
    pub id: String,
    pub parts: Vec<PuppetPart>,
    pub joints: Vec<Joint2d>,
    pub variants: HashMap<String, Vec<String>>,
    pub bounds_px: [f32; 4],
    pub viewbox_px: [f32; 2],
    pub colliders_2d: Vec<Collider2dProxy>,
    pub source_svg_blake3: String,
    pub card_mode: bool,
    pub(crate) authored_part_visible: Vec<bool>,
    pub(crate) authored_path_visible: Vec<Vec<bool>>,
}

impl Puppet2dScene {
    /// Toggle layer/part visibility for a single named variant.
    ///
    /// Layers referenced anywhere in `self.variants` become visible iff they belong to
    /// `variant_name`; unrelated structural parts keep their existing visibility.
    pub fn apply_variant(&mut self, variant_name: &str) -> Result<(), GeomError> {
        if !self.variants.contains_key(variant_name) {
            return Err(GeomError::InvalidAsset {
                id: self.id.clone(),
                reason: format!("unknown variant '{variant_name}'"),
            });
        }
        self.set_active_variants(&[variant_name.to_owned()])
    }

    /// Toggle visibility for the union of active variant names.
    pub fn set_active_variants(&mut self, active_variants: &[String]) -> Result<(), GeomError> {
        let mut controlled: HashSet<&str> = HashSet::new();
        for layers in self.variants.values() {
            for layer in layers {
                controlled.insert(layer.as_str());
            }
        }
        let mut enabled: HashSet<&str> = HashSet::new();
        for name in active_variants {
            let Some(layers) = self.variants.get(name) else {
                return Err(GeomError::InvalidAsset {
                    id: self.id.clone(),
                    reason: format!("unknown variant '{name}'"),
                });
            };
            for layer in layers {
                enabled.insert(layer.as_str());
            }
        }
        apply_controlled_layer_visibility(
            &mut self.parts,
            &self.authored_part_visible,
            &self.authored_path_visible,
            &controlled,
            &enabled,
        );
        Ok(())
    }

    /// Toggle visibility per canonical Scene IR slot map (`slot -> chosen_layer`).
    ///
    /// Layers managed by `self.variants` are hidden unless selected for their slot (or defaulted
    /// to the slot's first declared layer when that slot is absent from `slot_variants`).
    pub fn apply_slot_variants(
        &mut self,
        slot_variants: &std::collections::BTreeMap<String, String>,
    ) -> Result<(), GeomError> {
        let mut controlled: HashSet<&str> = HashSet::new();
        for layers in self.variants.values() {
            for layer in layers {
                controlled.insert(layer.as_str());
            }
        }
        let mut enabled: HashSet<&str> = HashSet::new();
        let mut covered_slots: HashSet<&str> = HashSet::new();

        for (slot, chosen) in slot_variants {
            if let Some(layers) = self.variants.get(slot)
                && layers.iter().any(|l| l == chosen)
            {
                enabled.insert(chosen.as_str());
                covered_slots.insert(slot.as_str());
            } else if let Some(layers) = self.variants.get(chosen) {
                // Legacy flat-key fallback when `chosen` names a variant map key directly.
                for layer in layers {
                    enabled.insert(layer.as_str());
                }
                covered_slots.insert(chosen.as_str());
            } else if self.parts.iter().any(|p| {
                p.id == *chosen
                    || p.data_part.as_deref() == Some(chosen.as_str())
                    || p.data_layer.as_deref() == Some(chosen.as_str())
            }) {
                enabled.insert(chosen.as_str());
            }
        }

        for (slot, layers) in &self.variants {
            if !covered_slots.contains(slot.as_str())
                && let Some(first_layer) = layers.first()
            {
                enabled.insert(first_layer.as_str());
            }
        }

        apply_controlled_layer_visibility(
            &mut self.parts,
            &self.authored_part_visible,
            &self.authored_path_visible,
            &controlled,
            &enabled,
        );
        Ok(())
    }
}

fn apply_controlled_layer_visibility(
    parts: &mut [PuppetPart],
    authored_part_visible: &[bool],
    authored_path_visible: &[Vec<bool>],
    controlled: &HashSet<&str>,
    enabled: &HashSet<&str>,
) {
    let mut own_visible = Vec::with_capacity(parts.len());
    let mut id_to_idx: HashMap<String, usize> = HashMap::with_capacity(parts.len());
    for (idx, part) in parts.iter().enumerate() {
        id_to_idx.insert(part.id.clone(), idx);
        let authored = authored_part_visible.get(idx).copied().unwrap_or(true);
        let keys = [
            Some(part.id.as_str()),
            part.data_part.as_deref(),
            part.data_layer.as_deref(),
        ];
        let is_controlled = keys.iter().flatten().any(|k| controlled.contains(k));
        let is_on = !is_controlled || keys.iter().flatten().any(|k| enabled.contains(k));
        own_visible.push(authored && is_on);
    }
    let parent_indices: Vec<Option<usize>> = parts
        .iter()
        .map(|p| {
            p.parent_id
                .as_deref()
                .and_then(|pid| id_to_idx.get(pid).copied())
        })
        .collect();
    let mut effective: Vec<Option<bool>> = vec![None; parts.len()];
    let mut visiting = vec![false; parts.len()];
    for (idx, part) in parts.iter_mut().enumerate() {
        let eff = resolve_effective_visibility(
            idx,
            &own_visible,
            &parent_indices,
            &mut effective,
            &mut visiting,
        );
        part.visible = eff;
        for (pi, path) in part.paths.iter_mut().enumerate() {
            let path_authored = authored_path_visible
                .get(idx)
                .and_then(|v| v.get(pi))
                .copied()
                .unwrap_or(true);
            path.visible = eff && path_authored;
        }
    }
}

fn resolve_effective_visibility(
    idx: usize,
    own_visible: &[bool],
    parent_indices: &[Option<usize>],
    cache: &mut [Option<bool>],
    visiting: &mut [bool],
) -> bool {
    if let Some(v) = cache[idx] {
        return v;
    }
    if visiting[idx] {
        return false;
    }
    visiting[idx] = true;
    let eff = own_visible[idx]
        && parent_indices[idx].is_none_or(|p| {
            resolve_effective_visibility(p, own_visible, parent_indices, cache, visiting)
        });
    visiting[idx] = false;
    cache[idx] = Some(eff);
    eff
}

fn load_svg_source(spec: &Puppet2dAsset, base_dir: &Path) -> Result<String, GeomError> {
    if let Some(inline) = spec.inline_svg.as_deref() {
        return Ok(inline.to_owned());
    }
    let Some(rel) = spec.svg_path.as_deref().filter(|s| !s.is_empty()) else {
        return Err(GeomError::InvalidAsset {
            id: spec.id.clone(),
            reason: "puppet_2d requires either svgPath or inlineSvg".to_owned(),
        });
    };
    let path = {
        let p = Path::new(rel);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            base_dir.join(p)
        }
    };
    fs::read_to_string(&path).map_err(|err| GeomError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })
}

fn validate_and_resolve_joints(
    spec: &Puppet2dAsset,
    parts: &[PuppetPart],
) -> Result<Vec<Joint2d>, GeomError> {
    let mut joints = Vec::with_capacity(spec.joints.len());
    for j in &spec.joints {
        if !j.pivot[0].is_finite() || !j.pivot[1].is_finite() {
            return Err(GeomError::InvalidAsset {
                id: spec.id.clone(),
                reason: format!("joint '{}' pivot must be finite", j.name),
            });
        }
        if let (Some(min_a), Some(max_a)) = (j.min_angle_deg, j.max_angle_deg)
            && min_a > max_a
        {
            return Err(GeomError::InvalidAsset {
                id: spec.id.clone(),
                reason: format!(
                    "joint '{}' minAngleDeg ({min_a}) > maxAngleDeg ({max_a})",
                    j.name
                ),
            });
        }
        let part_id = parts
            .iter()
            .find(|p| {
                p.id == j.name
                    || p.data_part.as_deref() == Some(j.name.as_str())
                    || p.data_layer.as_deref() == Some(j.name.as_str())
            })
            .map(|p| p.id.clone());
        joints.push(Joint2d {
            name: j.name.clone(),
            parent: j.parent.clone(),
            pivot: j.pivot,
            min_angle_deg: j.min_angle_deg,
            max_angle_deg: j.max_angle_deg,
            part_id,
        });
    }
    Ok(joints)
}

/// Load a `Miter`-compatible layered SVG puppet via `usvg`, preserving `data-part`/`data-layer`/`id`.
pub fn load_puppet_2d(spec: &Puppet2dAsset, base_dir: &Path) -> Result<Puppet2dScene, GeomError> {
    let raw_svg = load_svg_source(spec, base_dir)?;
    let source_svg_blake3 = blake3::hash(raw_svg.as_bytes()).to_hex().to_string();
    if let Some(expected) = spec.content_hash.as_deref()
        && expected != source_svg_blake3
    {
        return Err(GeomError::InvalidAsset {
            id: spec.id.clone(),
            reason: format!(
                "contentHash mismatch: expected {expected}, computed {source_svg_blake3}"
            ),
        });
    }

    let (normalized_svg, meta_map) = preprocess_svg_metadata(&raw_svg, &spec.id)?;
    let mut fontdb = fontdb::Database::new();
    fontdb.load_font_data(EMBEDDED_LATIN_FONT_BYTES.to_vec());
    let opts = usvg::Options {
        fontdb: Arc::new(fontdb),
        font_family: "Inter".to_owned(),
        ..usvg::Options::default()
    };
    let tree =
        usvg::Tree::from_str(&normalized_svg, &opts).map_err(|err| GeomError::InvalidAsset {
            id: spec.id.clone(),
            reason: format!("failed to parse SVG via usvg: {err}"),
        })?;

    let mut extractor = ExtractState::new(&meta_map);
    let content_bounds = extractor.visit_group(tree.root(), None, 1.0);
    let view_size = tree.size();
    let viewbox_px = [
        spec.width_px.unwrap_or_else(|| view_size.width()),
        spec.height_px.unwrap_or_else(|| view_size.height()),
    ];
    let bounds_px = content_bounds.unwrap_or([0.0, 0.0, viewbox_px[0], viewbox_px[1]]);

    let colliders_2d: Vec<Collider2dProxy> = extractor
        .parts
        .iter()
        .zip(extractor.part_points.iter())
        .filter(|(part, pts)| !pts.is_empty() || part.bounds_px != [0.0, 0.0, 0.0, 0.0])
        .map(|(part, pts)| Collider2dProxy {
            part_id: part.id.clone(),
            data_part: part.data_part.clone(),
            data_layer: part.data_layer.clone(),
            bounds_px: part.bounds_px,
            shape: build_collider_shape(pts, part.bounds_px),
        })
        .collect();

    let joints = validate_and_resolve_joints(spec, &extractor.parts)?;
    let variants = spec
        .variants
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let authored_part_visible: Vec<bool> = extractor.parts.iter().map(|p| p.visible).collect();
    let authored_path_visible: Vec<Vec<bool>> = extractor
        .parts
        .iter()
        .map(|p| p.paths.iter().map(|path| path.visible).collect())
        .collect();

    Ok(Puppet2dScene {
        id: spec.id.clone(),
        parts: extractor.parts,
        joints,
        variants,
        bounds_px,
        viewbox_px,
        colliders_2d,
        source_svg_blake3,
        card_mode: spec.card_mode,
        authored_part_visible,
        authored_path_visible,
    })
}
