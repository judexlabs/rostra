//! Rendered-frame visibility, occluder, and WCAG contrast metrics helper (no `rostra-gate` dep).

use std::collections::{BTreeMap, BTreeSet};

use rostra_ir::EvaluatedFrame;
use serde::{Deserialize, Serialize};

use crate::pass_2d::Evaluated2dLayer;
use crate::uniforms::parse_hex_rgb;

/// WCAG contrast sample shaped identically to `rostra_gate::ContrastSample`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedContrastSample {
    pub label: String,
    #[serde(default)]
    pub foreground_hex: Option<String>,
    #[serde(default)]
    pub background_hex: Option<String>,
    pub contrast_ratio: f32,
    pub min_required: f32,
    #[serde(default)]
    pub entities: Vec<String>,
}

/// Per-frame rendered metrics shaped identically to `rostra_gate::RenderedFrameMetrics`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedFrameStats {
    pub frame: u32,
    pub shot_id: String,
    #[serde(default)]
    pub mask_visibility: BTreeMap<String, f32>,
    #[serde(default)]
    pub mask_occluders: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub contrast_samples: Vec<RenderedContrastSample>,
}

/// Compute per-entity mask visibility, detected occluders, and caption/foreground contrast samples
/// from CPU-readable `beauty_rgba` and non-AA `mask_rgb` buffers.
pub fn compute_rendered_frame_metrics(
    frame: &EvaluatedFrame,
    beauty_rgba: &[u8],
    mask_rgb: &[u8],
    projected_boxes: Option<&BTreeMap<String, [u32; 4]>>,
) -> RenderedFrameStats {
    compute_rendered_frame_metrics_with_layer(frame, beauty_rgba, mask_rgb, projected_boxes, None)
}

/// Variant of [`compute_rendered_frame_metrics`] using actual rendered caption positions and
/// colors from `layer_2d` so profile safe-margin offsets stay aligned with contrast sampling.
pub fn compute_rendered_frame_metrics_with_layer(
    frame: &EvaluatedFrame,
    beauty_rgba: &[u8],
    mask_rgb: &[u8],
    projected_boxes: Option<&BTreeMap<String, [u32; 4]>>,
    layer_2d: Option<&Evaluated2dLayer>,
) -> RenderedFrameStats {
    let w = frame.resolution[0] as usize;
    let h = frame.resolution[1] as usize;
    let mut color_to_entity: BTreeMap<[u8; 3], String> = BTreeMap::new();
    let mut pixel_counts: BTreeMap<String, u64> = BTreeMap::new();

    for (entity_id, hex) in &frame.mask_colors {
        let rgb = parse_hex_rgb(hex, [0, 0, 0]);
        if rgb != [0, 0, 0] {
            color_to_entity.insert(rgb, entity_id.clone());
            pixel_counts.insert(entity_id.clone(), 0);
        }
    }

    for px in mask_rgb.as_chunks::<3>().0 {
        if let Some(eid) = color_to_entity.get(px) {
            *pixel_counts.entry(eid.clone()).or_insert(0) += 1;
        }
    }

    let mut mask_visibility = BTreeMap::new();
    let mut mask_occluders = BTreeMap::new();
    let mut contrast_samples = Vec::new();

    for (entity_id, &count) in &pixel_counts {
        if let Some(box_px) = projected_boxes.and_then(|m| m.get(entity_id)) {
            let x0 = (*box_px)[0].min(frame.resolution[0]) as usize;
            let y0 = (*box_px)[1].min(frame.resolution[1]) as usize;
            let x1 = (*box_px)[2].min(frame.resolution[0]) as usize;
            let y1 = (*box_px)[3].min(frame.resolution[1]) as usize;
            let mut total_fg = 0u64;
            let mut self_px = 0u64;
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
                    total_fg += 1;
                    if let Some(owner) = color_to_entity.get(&rgb) {
                        if owner == entity_id {
                            self_px += 1;
                        } else {
                            occ_set.insert(owner.clone());
                        }
                    }
                }
            }
            let ratio = if total_fg == 0 {
                0.0
            } else {
                (self_px as f32) / (total_fg as f32)
            };
            mask_visibility.insert(entity_id.clone(), ratio);
            if !occ_set.is_empty() {
                mask_occluders.insert(entity_id.clone(), occ_set.into_iter().collect());
            }
        } else {
            let ratio = if count > 0 { 1.0 } else { 0.0 };
            mask_visibility.insert(entity_id.clone(), ratio);
        }

        if count > 0
            && let Some(entity) = frame.entities.get(entity_id)
            && entity.actor_id.is_some()
            && let Some(sample) = sample_entity_background_contrast(
                entity_id,
                beauty_rgba,
                mask_rgb,
                parse_hex_rgb(
                    frame
                        .mask_colors
                        .get(entity_id)
                        .map(String::as_str)
                        .unwrap_or("#000000"),
                    [0, 0, 0],
                ),
                w,
                h,
            )
        {
            contrast_samples.push(sample);
        }
    }

    for (idx, cue) in frame.active_captions.iter().enumerate() {
        let caption_entity = format!("caption_{idx}");
        let typo =
            layer_2d.and_then(|l| l.typography.iter().find(|t| t.entity_id == caption_entity));
        let (band_y0, band_y1, x0, x1, fg) = if let Some(t) = typo {
            let font_size = t.asset.font_size_px.unwrap_or(24.0).clamp(8.0, 256.0);
            let half_h = (font_size * 0.75).max(8.0);
            let cy = t.position_px[1];
            let y0 = (cy - half_h).floor().clamp(0.0, h.saturating_sub(1) as f32) as usize;
            let y1 = (cy + half_h).ceil().clamp((y0 + 1) as f32, h.max(1) as f32) as usize;
            let est_half_w = if t.asset.backing_color.is_some() {
                (t.asset.text.chars().count() as f32 * font_size * 0.25)
                    .clamp(16.0, (w as f32) * 0.35)
            } else {
                (w as f32) * 0.33
            };
            let cx = t.position_px[0];
            let lx = (cx - est_half_w)
                .floor()
                .clamp(0.0, w.saturating_sub(1) as f32) as usize;
            let rx = (cx + est_half_w)
                .ceil()
                .clamp((lx + 1) as f32, w.max(1) as f32) as usize;
            let fg_rgb = t
                .asset
                .color
                .as_deref()
                .map(|hex| parse_hex_rgb(hex, [255, 255, 255]))
                .unwrap_or([255, 255, 255]);
            (y0, y1, lx, rx, fg_rgb)
        } else {
            let y0 = ((h as f32) * (0.82 - (idx as f32) * 0.08).max(0.1)).round() as usize;
            let y1 = (y0 + (h / 10).max(8)).min(h);
            (y0, y1, w / 6, (w * 5) / 6, [255u8, 255, 255])
        };
        let bg = average_region_rgb(beauty_rgba, w, band_y0, band_y1, x0, x1);
        let ratio = contrast_ratio_rgb(fg, bg);
        contrast_samples.push(RenderedContrastSample {
            label: format!("caption:{idx}:{}", cue.text),
            foreground_hex: Some(rgb_hex(fg)),
            background_hex: Some(rgb_hex(bg)),
            contrast_ratio: ratio,
            min_required: 4.5,
            entities: vec![caption_entity],
        });
    }

    RenderedFrameStats {
        frame: frame.frame,
        shot_id: frame.shot_id.clone(),
        mask_visibility,
        mask_occluders,
        contrast_samples,
    }
}

fn sample_entity_background_contrast(
    entity_id: &str,
    beauty_rgba: &[u8],
    mask_rgb: &[u8],
    target_rgb: [u8; 3],
    w: usize,
    h: usize,
) -> Option<RenderedContrastSample> {
    let mut fg_lum_sum = 0.0_f64;
    let mut fg_n = 0u64;
    let mut bg_lum_sum = 0.0_f64;
    let mut bg_n = 0u64;

    for y in 0..h {
        for x in 0..w {
            let m_off = (y * w + x) * 3;
            let b_off = (y * w + x) * 4;
            if m_off + 3 > mask_rgb.len() || b_off + 4 > beauty_rgba.len() {
                continue;
            }
            let px_m = [mask_rgb[m_off], mask_rgb[m_off + 1], mask_rgb[m_off + 2]];
            let lum = rel_lum_rgb([
                beauty_rgba[b_off],
                beauty_rgba[b_off + 1],
                beauty_rgba[b_off + 2],
            ]);
            if px_m == target_rgb {
                fg_lum_sum += f64::from(lum);
                fg_n += 1;
            } else if px_m == [0, 0, 0] {
                bg_lum_sum += f64::from(lum);
                bg_n += 1;
            }
        }
    }
    if fg_n == 0 || bg_n == 0 {
        return None;
    }
    let l1 = (fg_lum_sum / fg_n as f64) as f32;
    let l2 = (bg_lum_sum / bg_n as f64) as f32;
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    let ratio = (hi + 0.05) / (lo + 0.05);
    Some(RenderedContrastSample {
        label: format!("actor:{entity_id}"),
        foreground_hex: None,
        background_hex: None,
        contrast_ratio: ratio,
        min_required: 3.0,
        entities: vec![entity_id.to_owned()],
    })
}

fn average_region_rgb(
    rgba: &[u8],
    w: usize,
    y0: usize,
    y1: usize,
    x0: usize,
    x1: usize,
) -> [u8; 3] {
    let mut sum = [0u64; 3];
    let mut n = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let off = (y * w + x) * 4;
            if off + 4 > rgba.len() {
                continue;
            }
            sum[0] += u64::from(rgba[off]);
            sum[1] += u64::from(rgba[off + 1]);
            sum[2] += u64::from(rgba[off + 2]);
            n += 1;
        }
    }
    if n == 0 {
        return [17, 24, 39];
    }
    [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8]
}

fn rel_lum_rgb(rgb: [u8; 3]) -> f32 {
    let lin = |c: u8| -> f32 {
        let s = f32::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

fn contrast_ratio_rgb(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = rel_lum_rgb(a);
    let lb = rel_lum_rgb(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}
