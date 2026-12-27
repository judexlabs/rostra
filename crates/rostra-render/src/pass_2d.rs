//! Pass 3: pure-2D puppet, standalone vector, and typography compositing plus non-AA 2D masks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::Vec3;
use rostra_geom::{FontRegistry, Puppet2dScene, ResolvedFontReport};
use rostra_ir::{AssetSpec, EntityRole, EntityTransform, EvaluatedFrame, SceneIr, TypographyAsset};
use vello_cpu::kurbo::Affine;

use crate::device::RenderContext;
use crate::error::RenderError;
use crate::text_2d::render_typography_item;
use crate::types::{
    FrameBuffers3d, GpuAssetBank, Puppet2dPose, apply_puppet_pose_variants, derive_puppet_pose,
};
use crate::uniforms::parse_hex_rgb;
use crate::vec2d_draw::{
    composite_premul_over_straight, compute_part_transforms_2d, rasterize_puppet_overlay_premul,
    write_non_aa_mask,
};

/// Pure-2D puppet or standalone vector graphic queued for Pass 3 compositing.
#[derive(Debug, Clone)]
pub struct Vector2dItem {
    pub entity_id: String,
    pub scene: Puppet2dScene,
    /// Canvas center position in top-left-origin pixels.
    pub position_px: [f32; 2],
    pub scale: [f32; 2],
    pub rotation_deg: f32,
    pub pose: Puppet2dPose,
    pub mask_color_hex: Option<String>,
    pub visible: bool,
}

/// Pure-2D typography or caption cue queued for Pass 3 compositing.
#[derive(Debug, Clone)]
pub struct TypographyItem {
    pub entity_id: String,
    pub asset: TypographyAsset,
    /// Canvas center position in top-left-origin pixels.
    pub position_px: [f32; 2],
    pub max_width_px: f32,
    pub mask_color_hex: Option<String>,
    pub visible: bool,
}

/// Aggregated Pass 3 overlay layers for one frame.
#[derive(Debug, Clone, Default)]
pub struct Evaluated2dLayer {
    pub puppets: Vec<Vector2dItem>,
    pub vectors: Vec<Vector2dItem>,
    pub typography: Vec<TypographyItem>,
    pub base_dir: PathBuf,
    pub font_dirs: Vec<PathBuf>,
    pub strict_env: bool,
}

impl Evaluated2dLayer {
    /// Returns `true` when there are no visible 2D puppets, vectors, or typography items.
    pub fn is_empty(&self) -> bool {
        self.puppets.iter().all(|i| !i.visible)
            && self.vectors.iter().all(|i| !i.visible)
            && self.typography.iter().all(|i| !i.visible)
    }

    /// Compute tight screen-space pixel AABBs `[x0, y0, x1, y1]` for visible pure-2D items
    /// using the exact same screen-space affine transform as Pass 3 compositing.
    pub fn screen_space_boxes(&self, width: u32, height: u32) -> BTreeMap<String, [u32; 4]> {
        let w = width.max(1) as f64;
        let h = height.max(1) as f64;
        let mut boxes = BTreeMap::new();

        for item in self.puppets.iter().chain(self.vectors.iter()) {
            if !item.visible {
                continue;
            }
            let tf = vector_item_world_tf(item, &item.scene);
            let [min_x, min_y, max_x, max_y] = item.scene.bounds_px;
            let corners = [
                (f64::from(min_x), f64::from(min_y)),
                (f64::from(max_x), f64::from(min_y)),
                (f64::from(max_x), f64::from(max_y)),
                (f64::from(min_x), f64::from(max_y)),
            ];
            let mut x0 = f64::INFINITY;
            let mut y0 = f64::INFINITY;
            let mut x1 = f64::NEG_INFINITY;
            let mut y1 = f64::NEG_INFINITY;
            for (cx, cy) in corners {
                let pt = tf * vello_cpu::kurbo::Point::new(cx, cy);
                if pt.x.is_finite() && pt.y.is_finite() {
                    x0 = x0.min(pt.x);
                    y0 = y0.min(pt.y);
                    x1 = x1.max(pt.x);
                    y1 = y1.max(pt.y);
                }
            }
            if x0.is_finite() && x1 > x0 && y1 > y0 {
                let bx0 = x0.clamp(0.0, w).floor() as u32;
                let by0 = y0.clamp(0.0, h).floor() as u32;
                let bx1 = x1.clamp(0.0, w).ceil() as u32;
                let by1 = y1.clamp(0.0, h).ceil() as u32;
                if bx1 > bx0 && by1 > by0 {
                    boxes.insert(item.entity_id.clone(), [bx0, by0, bx1, by1]);
                }
            }
        }

        for typo in &self.typography {
            if !typo.visible || typo.asset.text.trim().is_empty() {
                continue;
            }
            let font_size = typo.asset.font_size_px.unwrap_or(28.0).clamp(8.0, 256.0);
            let line_h = (font_size * 1.32).max(10.0);
            let max_w = typo.max_width_px.max(font_size * 2.0).min(w as f32);
            let est_w = (typo.asset.text.chars().count() as f32 * font_size * 0.58)
                .max(font_size)
                .min(max_w);
            let lines = ((typo.asset.text.chars().count() as f32 * font_size * 0.58) / max_w)
                .ceil()
                .max(1.0);
            let est_h = lines * line_h;
            let (pad_x, pad_y) = if typo.asset.backing_color.is_some() {
                ((font_size * 0.55).max(8.0), (font_size * 0.30).max(5.0))
            } else {
                (0.0, 0.0)
            };
            let cx = f64::from(typo.position_px[0]);
            let cy = f64::from(typo.position_px[1]);
            let hw = f64::from(est_w * 0.5 + pad_x);
            let hh = f64::from(est_h * 0.5 + pad_y);
            let bx0 = (cx - hw).clamp(0.0, w).floor() as u32;
            let by0 = (cy - hh).clamp(0.0, h).floor() as u32;
            let bx1 = (cx + hw).clamp(0.0, w).ceil() as u32;
            let by1 = (cy + hh).clamp(0.0, h).ceil() as u32;
            if bx1 > bx0 && by1 > by0 {
                boxes.insert(typo.entity_id.clone(), [bx0, by0, bx1, by1]);
            }
        }
        boxes
    }
}

fn vector_item_world_tf(item: &Vector2dItem, effective: &Puppet2dScene) -> Affine {
    let vb_w = f64::from(effective.viewbox_px[0].max(1.0));
    let vb_h = f64::from(effective.viewbox_px[1].max(1.0));
    Affine::translate((
        f64::from(item.position_px[0]),
        f64::from(item.position_px[1]),
    )) * Affine::rotate(f64::from(item.rotation_deg.to_radians()))
        * Affine::scale_non_uniform(f64::from(item.scale[0]), f64::from(item.scale[1]))
        * Affine::translate((-vb_w * 0.5, -vb_h * 0.5))
}

/// Font resolution summary returned by [`composite_2d_pass_with_report`].
#[derive(Debug, Clone, Default)]
pub struct Composite2dReport {
    pub resolved_fonts: Vec<ResolvedFontReport>,
    pub font_warnings: Vec<String>,
}

/// Composite pure-2D vectors, puppets, and typography onto `base.beauty_rgba` using the shared
/// `wgpu::Device` (`vello_hybrid` on hardware, `vello_cpu` on software), updating `base.mask_rgb`
/// with non-anti-aliased locked entity colors (`alpha >= 0.5`).
pub fn composite_2d_pass(
    ctx: &mut RenderContext,
    base: &mut FrameBuffers3d,
    layer_2d: &Evaluated2dLayer,
    fonts: &FontRegistry,
) -> Result<(), RenderError> {
    let _report = composite_2d_pass_with_report(ctx, base, layer_2d, fonts)?;
    Ok(())
}

/// Same as [`composite_2d_pass`], additionally returning resolved font metadata and warnings.
pub fn composite_2d_pass_with_report(
    ctx: &mut RenderContext,
    base: &mut FrameBuffers3d,
    layer_2d: &Evaluated2dLayer,
    fonts: &FontRegistry,
) -> Result<Composite2dReport, RenderError> {
    let mut report = Composite2dReport::default();
    if layer_2d.is_empty() {
        return Ok(report);
    }

    let expected_beauty = (base.width as usize) * (base.height as usize) * 4;
    let expected_mask = (base.width as usize) * (base.height as usize) * 3;
    if base.beauty_rgba.len() != expected_beauty || base.mask_rgb.len() != expected_mask {
        return Err(RenderError::InvalidInput(format!(
            "frame buffer size mismatch for {}x{} (beauty={}, mask={})",
            base.width,
            base.height,
            base.beauty_rgba.len(),
            base.mask_rgb.len()
        )));
    }

    for item in layer_2d.puppets.iter().chain(layer_2d.vectors.iter()) {
        if !item.visible {
            continue;
        }
        render_vector_item(ctx, base, item)?;
    }

    for typo in &layer_2d.typography {
        if !typo.visible {
            continue;
        }
        let mask_color = typo
            .mask_color_hex
            .as_deref()
            .filter(|h| !h.eq_ignore_ascii_case("#000000"))
            .map(|h| parse_hex_rgb(h, [255, 255, 255]));
        let (font_report, warning) = render_typography_item(
            ctx,
            &mut base.beauty_rgba,
            &mut base.mask_rgb,
            base.width,
            base.height,
            &typo.asset,
            typo.position_px,
            typo.max_width_px,
            mask_color,
            &layer_2d.base_dir,
            &layer_2d.font_dirs,
            layer_2d.strict_env,
            fonts,
        )?;
        report.resolved_fonts.push(font_report);
        if let Some(w) = warning {
            report.font_warnings.push(w);
        }
    }

    Ok(report)
}

fn render_vector_item(
    ctx: &mut RenderContext,
    base: &mut FrameBuffers3d,
    item: &Vector2dItem,
) -> Result<(), RenderError> {
    let posed_clone = apply_puppet_pose_variants(&item.scene, &item.pose)?;
    let effective = posed_clone.as_ref().unwrap_or(&item.scene);
    let part_affines = compute_part_transforms_2d(effective, &item.pose.joint_angles_deg);
    let world_tf = vector_item_world_tf(item, effective);

    let overlay = rasterize_puppet_overlay_premul(
        ctx,
        effective,
        &part_affines,
        world_tf,
        base.width,
        base.height,
    )?;
    composite_premul_over_straight(&mut base.beauty_rgba, &overlay);
    if let Some(hex) = item
        .mask_color_hex
        .as_deref()
        .filter(|h| !h.eq_ignore_ascii_case("#000000"))
    {
        write_non_aa_mask(
            &mut base.mask_rgb,
            &overlay,
            parse_hex_rgb(hex, [255, 255, 255]),
        );
    }
    Ok(())
}

fn role_draw_priority(role: EntityRole) -> u8 {
    match role {
        EntityRole::Floor | EntityRole::Backdrop | EntityRole::Background => 0,
        EntityRole::Hero | EntityRole::Prop => 1,
    }
}

/// Extract pure-2D puppets (`!card_mode`), `vector_2d` assets, and active typography/captions
/// from one evaluated frame into an [`Evaluated2dLayer`].
pub fn build_evaluated_2d_layer(
    frame: &EvaluatedFrame,
    scene: &SceneIr,
    assets: &GpuAssetBank,
    vector_scenes: &BTreeMap<String, Puppet2dScene>,
    base_dir: &Path,
    font_dirs: &[PathBuf],
    strict_env: bool,
) -> Evaluated2dLayer {
    let mut layer = Evaluated2dLayer {
        puppets: Vec::new(),
        vectors: Vec::new(),
        typography: Vec::new(),
        base_dir: base_dir.to_path_buf(),
        font_dirs: font_dirs.to_vec(),
        strict_env,
    };

    let w = frame.resolution[0].max(1) as f32;
    let h = frame.resolution[1].max(1) as f32;
    let typo_map: BTreeMap<&str, &TypographyAsset> = scene
        .assets
        .iter()
        .filter_map(|a| match a {
            AssetSpec::Typography(t) => Some((t.id.as_str(), t)),
            _ => None,
        })
        .collect();

    let mut ordered_entities: Vec<&EntityTransform> = frame.entities.values().collect();
    ordered_entities.sort_by(|a, b| {
        role_draw_priority(a.role)
            .cmp(&role_draw_priority(b.role))
            .then_with(|| a.position.z.total_cmp(&b.position.z))
            .then_with(|| a.entity_id.cmp(&b.entity_id))
    });

    for entity in ordered_entities {
        if !entity.visible {
            continue;
        }
        let Some(pos_px) = project_entity_px(frame, entity, w, h) else {
            continue;
        };
        let rot_deg = z_euler_deg(entity);
        let mask_color_hex = frame.mask_colors.get(&entity.entity_id).cloned();

        if let Some(puppet) = assets.puppets.get(&entity.asset_id)
            && !puppet.card_mode
        {
            let pose = derive_puppet_pose(entity, assets.puppet_poses.get(&entity.asset_id));
            layer.puppets.push(Vector2dItem {
                entity_id: entity.entity_id.clone(),
                scene: puppet.clone(),
                position_px: pos_px,
                scale: [entity.scale.x, entity.scale.y],
                rotation_deg: rot_deg,
                pose,
                mask_color_hex,
                visible: true,
            });
            continue;
        }
        if let Some(vec_scene) = vector_scenes.get(&entity.asset_id)
            && !vec_scene.card_mode
        {
            layer.puppets.push(Vector2dItem {
                entity_id: entity.entity_id.clone(),
                scene: vec_scene.clone(),
                position_px: pos_px,
                scale: [entity.scale.x, entity.scale.y],
                rotation_deg: rot_deg,
                pose: Puppet2dPose::default(),
                mask_color_hex,
                visible: true,
            });
            continue;
        }
        if let Some(typo) = typo_map.get(entity.asset_id.as_str())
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

    let safe_bottom = scene.project.profile.safe_margins().bottom;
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
                backing_color: Some("#111827cc".to_owned()),
                card_mode: false,
                content_hash: None,
            });
        asset.text = cue.text.clone();
        let bottom_y = h * (1.0 - safe_bottom - 0.06 - (idx as f32) * 0.08).clamp(0.15, 0.90);
        layer.typography.push(TypographyItem {
            entity_id: format!("caption_{idx}"),
            asset,
            position_px: [w * 0.5, bottom_y],
            max_width_px: w * 0.84,
            mask_color_hex: None,
            visible: true,
        });
    }

    layer
}

fn project_entity_px(
    frame: &EvaluatedFrame,
    entity: &EntityTransform,
    w: f32,
    h: f32,
) -> Option<[f32; 2]> {
    let aspect = w / h;
    let clip =
        frame.camera.proj_matrix(aspect) * frame.camera.view_matrix() * entity.position.extend(1.0);
    if !clip.w.is_finite() || clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.x.is_finite() || !ndc.y.is_finite() || !ndc.z.is_finite() || ndc.z < 0.0 || ndc.z > 1.0
    {
        return None;
    }
    Some([(ndc.x * 0.5 + 0.5) * w, (0.5 - ndc.y * 0.5) * h])
}

fn z_euler_deg(entity: &EntityTransform) -> f32 {
    let v = entity.rotation.normalize() * Vec3::X;
    v.y.atan2(v.x).to_degrees()
}
