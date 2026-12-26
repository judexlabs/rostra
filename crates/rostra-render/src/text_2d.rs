//! Typography shaping and glyph rasterization via `cosmic-text` using `FontRegistry` resolution.

use std::fs;
use std::path::{Path, PathBuf};

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use fontdb::Database;
use rostra_geom::{
    EMBEDDED_LATIN_FONT_BYTES, FontRegistry, ResolvedFontReport, safe_font_files_in_dir,
};
use rostra_ir::TypographyAsset;

use crate::device::RenderContext;
use crate::error::RenderError;
use crate::vec2d_draw::{
    composite_premul_over_straight, parse_hex_rgba, rasterize_rounded_rect_premul,
    write_non_aa_mask,
};

/// Resolve explicit font path against `base_dir` if relative.
pub(crate) fn resolve_font_path(asset: &TypographyAsset, base_dir: &Path) -> Option<PathBuf> {
    asset
        .font_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|raw| {
            let p = Path::new(raw);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                base_dir.join(p)
            }
        })
}

/// Build a `FontSystem` containing the resolved font bytes (never guessing another family).
fn build_font_system_for_report(
    report: &ResolvedFontReport,
    explicit_path: Option<&Path>,
    font_dirs: &[PathBuf],
) -> FontSystem {
    let mut db = Database::new();
    if let Some(path) = explicit_path
        && let Ok(bytes) = fs::read(path)
    {
        db.load_font_data(bytes);
    }
    for dir in font_dirs {
        for path in safe_font_files_in_dir(dir) {
            if let Ok(bytes) = fs::read(path) {
                db.load_font_data(bytes);
            }
        }
    }
    db.load_font_data(EMBEDDED_LATIN_FONT_BYTES.to_vec());
    if report.fell_back_to_os {
        db.load_system_fonts();
    }
    FontSystem::new_with_locale_and_db("en-US".to_owned(), db)
}

/// Rasterize one typography/caption item into an overlay buffer, blend onto `beauty_rgba`,
/// and optionally emit its non-AA coverage mask into `mask_rgb`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_typography_item(
    ctx: &mut RenderContext,
    beauty_rgba: &mut [u8],
    mask_rgb: &mut [u8],
    width: u32,
    height: u32,
    asset: &TypographyAsset,
    position_px: [f32; 2],
    max_width_px: f32,
    mask_color: Option<[u8; 3]>,
    base_dir: &Path,
    font_dirs: &[PathBuf],
    strict_env: bool,
    fonts: &FontRegistry,
) -> Result<(ResolvedFontReport, Option<String>), RenderError> {
    let report = fonts.resolve_typography(asset, base_dir, strict_env)?;
    let warning = if report.fell_back_to_os || report.missing_glyphs > 0 {
        Some(format!(
            "typography '{}' resolved to '{}' (os_fallback={}, missing_glyphs={})",
            asset.id, report.resolved_family, report.fell_back_to_os, report.missing_glyphs
        ))
    } else {
        None
    };

    if asset.text.trim().is_empty() {
        return Ok((report, warning));
    }

    let explicit_path = resolve_font_path(asset, base_dir);
    let mut font_system =
        build_font_system_for_report(&report, explicit_path.as_deref(), font_dirs);
    let font_size = asset.font_size_px.unwrap_or(28.0).clamp(8.0, 256.0);
    let line_height = (font_size * 1.32).max(10.0);
    let max_w = max_width_px.max(font_size * 2.0).min(width as f32);

    let mut buffer = Buffer::new(&mut font_system, Metrics::new(font_size, line_height));
    buffer.set_size(&mut font_system, Some(max_w), None);
    let attrs = Attrs::new().family(Family::Name(&report.resolved_family));
    buffer.set_text(
        &mut font_system,
        &asset.text,
        &attrs,
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut font_system, false);

    let mut text_w = 0.0_f32;
    let mut line_count = 0usize;
    for run in buffer.layout_runs() {
        text_w = text_w.max(run.line_w);
        line_count += 1;
    }
    if line_count == 0 {
        return Ok((report, warning));
    }
    let text_h = (line_count as f32) * line_height;
    let origin_x = (position_px[0] - text_w * 0.5).round();
    let origin_y = (position_px[1] - text_h * 0.5).round();

    let mut overlay = vec![0u8; (width * height * 4) as usize];
    if let Some(bg_hex) = asset.backing_color.as_deref() {
        let pad_x = (font_size * 0.55).max(8.0);
        let pad_y = (font_size * 0.30).max(5.0);
        let bg_rgba = parse_hex_rgba(bg_hex, [17, 24, 39, 210]);
        let rect = [
            f64::from((origin_x - pad_x).max(0.0)),
            f64::from((origin_y - pad_y).max(0.0)),
            f64::from((origin_x + text_w + pad_x).min(width as f32)),
            f64::from((origin_y + text_h + pad_y).min(height as f32)),
        ];
        if rect[2] > rect[0] && rect[3] > rect[1] {
            let bg_premul =
                rasterize_rounded_rect_premul(ctx, rect, f64::from(pad_y), bg_rgba, width, height)?;
            overlay = bg_premul;
        }
    }

    let fg = parse_hex_rgba(
        asset.color.as_deref().unwrap_or("#ffffff"),
        [255, 255, 255, 255],
    );
    let base_color = Color::rgba(fg[0], fg[1], fg[2], fg[3]);
    let mut swash_cache = SwashCache::new();
    let w_i32 = width as i32;
    let h_i32 = height as i32;

    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical = glyph.physical((origin_x, origin_y), 1.0);
            swash_cache.with_pixels(
                &mut font_system,
                physical.cache_key,
                base_color,
                |dx, dy, color| {
                    let px = physical.x + dx;
                    let py = physical.y + run.line_y.round() as i32 + dy;
                    if px < 0 || py < 0 || px >= w_i32 || py >= h_i32 {
                        return;
                    }
                    let idx = ((py as u32 * width + px as u32) * 4) as usize;
                    blend_glyph_pixel_premul(&mut overlay[idx..idx + 4], color);
                },
            );
        }
    }

    composite_premul_over_straight(beauty_rgba, &overlay);
    if let Some(color) = mask_color {
        write_non_aa_mask(mask_rgb, &overlay, color);
    }
    Ok((report, warning))
}

fn blend_glyph_pixel_premul(dst: &mut [u8], color: Color) {
    let sa = f32::from(color.a()) / 255.0;
    if sa <= 0.0 {
        return;
    }
    let sr = (f32::from(color.r()) / 255.0) * sa;
    let sg = (f32::from(color.g()) / 255.0) * sa;
    let sb = (f32::from(color.b()) / 255.0) * sa;

    let inv = 1.0 - sa;
    let dr = f32::from(dst[0]) / 255.0;
    let dg = f32::from(dst[1]) / 255.0;
    let db = f32::from(dst[2]) / 255.0;
    let da = f32::from(dst[3]) / 255.0;

    dst[0] = ((sr + dr * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[1] = ((sg + dg * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[2] = ((sb + db * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    dst[3] = ((sa + da * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
}
