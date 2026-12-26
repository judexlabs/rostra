//! In-memory rendered-frame sampling bridge mapping `rostra-render` stats to `rostra-gate`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use glam::Vec3;
use rostra_gate::{ContrastSample, RenderedFrameMetrics};
use rostra_geom::{FontRegistry, Puppet2dScene, ResolvedAssetBank};
use rostra_ir::{
    AssetSpec, BoundsProvider, ConstraintSpec, EntityRole, EvaluatedFrame, SceneIr, TypographyAsset,
};
use rostra_render::{
    Evaluated2dLayer, GpuAssetBank, Puppet2dPose, RenderContext, RenderedFrameStats,
    TypographyItem, Vector2dItem, composite_2d_pass_with_report, compute_rendered_frame_metrics,
    render_3d_passes,
};

use crate::assets::LoadedWorkspace;
use crate::error::CliError;

/// Render sampled frames purely in memory and map stats 1:1 to `rostra_gate::RenderedFrameMetrics`.
pub fn sample_rendered_metrics(
    ws: &LoadedWorkspace,
    sample_step: u32,
    strict_gpu: bool,
    strict_env: bool,
) -> Result<Vec<RenderedFrameMetrics>, CliError> {
    let step = sample_step.max(1);
    let mut ctx = RenderContext::new_headless(strict_gpu)?;
    let gpu_bank = GpuAssetBank::from_resolved(&ws.bank);
    let card_bank = card_only_bank(&gpu_bank);
    let font_dirs = ws.collect_font_dirs()?;
    let fonts = FontRegistry::new(&font_dirs);
    let typo_map: BTreeMap<&str, &TypographyAsset> = ws
        .scene
        .assets
        .iter()
        .filter_map(|a| match a {
            AssetSpec::Typography(t) => Some((t.id.as_str(), t)),
            _ => None,
        })
        .collect();

    let mut out = Vec::new();
    for frame in &ws.timeline.frames {
        if frame.local_frame != 0 && !frame.local_frame.is_multiple_of(step) {
            continue;
        }
        let mut fb = render_3d_passes(&mut ctx, frame, &card_bank)?;
        let layer_2d = build_2d_layer(
            frame,
            &gpu_bank,
            &ws.vector_scenes,
            &typo_map,
            &ws.base_dir,
            &font_dirs,
            strict_env,
        );
        let _report = composite_2d_pass_with_report(&mut ctx, &mut fb, &layer_2d, &fonts)?;
        let projected_boxes = project_entity_boxes(frame, &ws.bank);
        let stats = compute_rendered_frame_metrics(
            frame,
            &fb.beauty_rgba,
            &fb.mask_rgb,
            Some(&projected_boxes),
        );
        let mut metrics = map_rendered_stats(stats);
        refine_mask_visibility(
            frame,
            &ws.scene,
            &fb.mask_rgb,
            &projected_boxes,
            &mut metrics,
        );
        out.push(metrics);
    }
    Ok(out)
}

/// Filter a full [`GpuAssetBank`] down to rigid/skinned 3D meshes and `card_mode` 2.5D puppets.
pub fn card_only_bank(full: &GpuAssetBank) -> GpuAssetBank {
    let mut bank = GpuAssetBank {
        meshes: full.meshes.clone(),
        puppets: BTreeMap::new(),
        puppet_poses: full.puppet_poses.clone(),
    };
    for (id, puppet) in &full.puppets {
        if puppet.card_mode {
            bank.puppets.insert(id.clone(), puppet.clone());
        }
    }
    bank
}

fn map_rendered_stats(stats: RenderedFrameStats) -> RenderedFrameMetrics {
    RenderedFrameMetrics {
        frame: stats.frame,
        shot_id: stats.shot_id,
        mask_visibility: stats.mask_visibility,
        mask_occluders: stats.mask_occluders,
        contrast_samples: stats
            .contrast_samples
            .into_iter()
            .map(|c| ContrastSample {
                label: c.label,
                foreground_hex: c.foreground_hex,
                background_hex: c.background_hex,
                contrast_ratio: c.contrast_ratio,
                min_required: c.min_required,
                entities: c.entities,
            })
            .collect(),
    }
}

fn parse_hex_rgb(hex: &str) -> Option<[u8; 3]> {
    let raw = hex.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&raw[0..2], 16).ok()?;
    let g = u8::from_str_radix(&raw[2..4], 16).ok()?;
    let b = u8::from_str_radix(&raw[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Exclude `Floor` / `Backdrop` / `Background` and `attach_to` children from mask occlusion so
/// rendered-layer `subject-visibility` matches the `parry3d` raycast contract.
fn refine_mask_visibility(
    frame: &EvaluatedFrame,
    scene: &SceneIr,
    mask_rgb: &[u8],
    projected_boxes: &BTreeMap<String, [u32; 4]>,
    metrics: &mut RenderedFrameMetrics,
) {
    let w = frame.resolution[0] as usize;
    let mut color_to_entity: BTreeMap<[u8; 3], String> = BTreeMap::new();
    for (eid, hex) in &frame.mask_colors {
        if let Some(rgb) = parse_hex_rgb(hex)
            && rgb != [0, 0, 0]
        {
            color_to_entity.insert(rgb, eid.clone());
        }
    }
    let excluded_roles: BTreeSet<&str> = frame
        .entities
        .iter()
        .filter(|(_, e)| {
            matches!(
                e.role,
                EntityRole::Floor | EntityRole::Backdrop | EntityRole::Background
            )
        })
        .map(|(id, _)| id.as_str())
        .collect();

    for (eid, box_px) in projected_boxes {
        let attached_children: BTreeSet<&str> = scene
            .constraints
            .iter()
            .filter_map(|c| match c {
                ConstraintSpec::AttachTo {
                    entity_id,
                    parent_id,
                    ..
                } if parent_id == eid => Some(entity_id.as_str()),
                _ => None,
            })
            .collect();
        let x0 = (*box_px)[0].min(frame.resolution[0]) as usize;
        let y0 = (*box_px)[1].min(frame.resolution[1]) as usize;
        let x1 = (*box_px)[2].min(frame.resolution[0]) as usize;
        let y1 = (*box_px)[3].min(frame.resolution[1]) as usize;
        let mut self_px = 0u64;
        let mut occ_px = 0u64;
        let mut occ_set = BTreeSet::new();
        for y in y0..y1 {
            for x in x0..x1 {
                let off = (y * w + x) * 3;
                if off + 3 > mask_rgb.len() {
                    continue;
                }
                let rgb = [mask_rgb[off], mask_rgb[off + 1], mask_rgb[off + 2]];
                if rgb == [0, 0, 0] {
                    continue;
                }
                if let Some(owner) = color_to_entity.get(&rgb) {
                    if owner == eid {
                        self_px += 1;
                    } else if !excluded_roles.contains(owner.as_str())
                        && !attached_children.contains(owner.as_str())
                    {
                        occ_px += 1;
                        occ_set.insert(owner.clone());
                    }
                }
            }
        }
        let denom = self_px + occ_px;
        let ratio = if denom == 0 {
            0.0
        } else {
            (self_px as f32) / (denom as f32)
        };
        metrics.mask_visibility.insert(eid.clone(), ratio);
        if occ_set.is_empty() {
            metrics.mask_occluders.remove(eid);
        } else {
            metrics
                .mask_occluders
                .insert(eid.clone(), occ_set.into_iter().collect());
        }
    }
}

fn project_entity_boxes(
    frame: &EvaluatedFrame,
    bank: &ResolvedAssetBank,
) -> BTreeMap<String, [u32; 4]> {
    let w = frame.resolution[0].max(1) as f32;
    let h = frame.resolution[1].max(1) as f32;
    let vp = frame.camera.proj_matrix(w / h) * frame.camera.view_matrix();
    let mut map = BTreeMap::new();
    for (id, entity) in &frame.entities {
        if !entity.visible {
            continue;
        }
        let Some(lb) = bank.local_bounds(&entity.asset_id) else {
            continue;
        };
        let (wmin, wmax) = lb.world_aabb(entity);
        let mut x0 = f32::INFINITY;
        let mut y0 = f32::INFINITY;
        let mut x1 = f32::NEG_INFINITY;
        let mut y1 = f32::NEG_INFINITY;
        for ix in [wmin.x, wmax.x] {
            for iy in [wmin.y, wmax.y] {
                for iz in [wmin.z, wmax.z] {
                    let clip = vp * Vec3::new(ix, iy, iz).extend(1.0);
                    if clip.w > 1e-4 && clip.w.is_finite() {
                        let ndc = clip.truncate() / clip.w;
                        let sx = (ndc.x * 0.5 + 0.5) * w;
                        let sy = (0.5 - ndc.y * 0.5) * h;
                        x0 = x0.min(sx);
                        y0 = y0.min(sy);
                        x1 = x1.max(sx);
                        y1 = y1.max(sy);
                    }
                }
            }
        }
        if x0.is_finite() && x1 > x0 && y1 > y0 {
            let bx0 = x0.clamp(0.0, w).floor() as u32;
            let by0 = y0.clamp(0.0, h).floor() as u32;
            let bx1 = x1.clamp(0.0, w).ceil() as u32;
            let by1 = y1.clamp(0.0, h).ceil() as u32;
            if bx1 > bx0 && by1 > by0 {
                map.insert(id.clone(), [bx0, by0, bx1, by1]);
            }
        }
    }
    map
}

fn build_2d_layer(
    frame: &EvaluatedFrame,
    assets: &GpuAssetBank,
    vector_scenes: &BTreeMap<String, Puppet2dScene>,
    typo_map: &BTreeMap<&str, &TypographyAsset>,
    base_dir: &Path,
    font_dirs: &[PathBuf],
    strict_env: bool,
) -> Evaluated2dLayer {
    let mut layer = Evaluated2dLayer {
        base_dir: base_dir.to_path_buf(),
        font_dirs: font_dirs.to_vec(),
        strict_env,
        ..Evaluated2dLayer::default()
    };
    let w = frame.resolution[0].max(1) as f32;
    let h = frame.resolution[1].max(1) as f32;
    let vp = frame.camera.proj_matrix(w / h) * frame.camera.view_matrix();

    for entity in frame.entities.values() {
        if !entity.visible {
            continue;
        }
        let clip = vp * entity.position.extend(1.0);
        if !clip.w.is_finite() || clip.w <= 1e-4 {
            continue;
        }
        let ndc = clip.truncate() / clip.w;
        if !(0.0..=1.0).contains(&ndc.z) {
            continue;
        }
        let pos_px = [(ndc.x * 0.5 + 0.5) * w, (0.5 - ndc.y * 0.5) * h];
        let v = entity.rotation.normalize() * Vec3::X;
        let rot_deg = v.y.atan2(v.x).to_degrees();
        let mask_color_hex = frame.mask_colors.get(&entity.entity_id).cloned();

        if let Some(puppet) = assets.puppets.get(&entity.asset_id)
            && !puppet.card_mode
        {
            layer.puppets.push(Vector2dItem {
                entity_id: entity.entity_id.clone(),
                scene: puppet.clone(),
                position_px: pos_px,
                scale: [entity.scale.x, entity.scale.y],
                rotation_deg: rot_deg,
                pose: Puppet2dPose::default(),
                mask_color_hex,
                visible: true,
            });
        } else if let Some(vec_scene) = vector_scenes.get(&entity.asset_id)
            && !vec_scene.card_mode
        {
            layer.vectors.push(Vector2dItem {
                entity_id: entity.entity_id.clone(),
                scene: vec_scene.clone(),
                position_px: pos_px,
                scale: [entity.scale.x, entity.scale.y],
                rotation_deg: rot_deg,
                pose: Puppet2dPose::default(),
                mask_color_hex,
                visible: true,
            });
        } else if let Some(typo) = typo_map.get(entity.asset_id.as_str())
            && !typo.card_mode
        {
            layer.typography.push(TypographyItem {
                entity_id: entity.entity_id.clone(),
                asset: (*typo).clone(),
                position_px: pos_px,
                max_width_px: w * 0.85,
                mask_color_hex,
                visible: true,
            });
        }
    }

    for (idx, cue) in frame.active_captions.iter().enumerate() {
        let mut asset = cue
            .asset_id
            .as_deref()
            .and_then(|id| typo_map.get(id).copied().cloned())
            .unwrap_or_else(|| TypographyAsset {
                id: format!("caption_{idx}"),
                text: cue.text.clone(),
                font_family: None,
                font_path: None,
                font_size_px: Some((h * 0.04).clamp(14.0, 52.0)),
                color: Some("#ffffff".to_owned()),
                backing_color: Some("#0f172ae6".to_owned()),
                card_mode: false,
                content_hash: None,
            });
        asset.text = cue.text.clone();
        layer.typography.push(TypographyItem {
            entity_id: format!("caption_{idx}"),
            asset,
            position_px: [w * 0.5, h * (0.86 - (idx as f32) * 0.08).max(0.15)],
            max_width_px: w * 0.84,
            mask_color_hex: None,
            visible: true,
        });
    }
    layer
}
