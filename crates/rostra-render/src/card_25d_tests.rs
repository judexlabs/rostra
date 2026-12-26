use std::collections::BTreeMap;
use std::path::Path;

use rostra_geom::load_puppet_2d;
use rostra_ir::Puppet2dAsset;
use vello_cpu::kurbo::Affine;

use super::{compute_part_transforms, rasterize_with_cpu, rasterize_with_hybrid};
use crate::device::RenderContext;
use crate::uniforms::unpremultiply_rgba8;

#[test]
fn vello_cpu_fallback_matches_vello_hybrid_and_preserves_group_opacity() {
    let mut ctx = RenderContext::new_headless(false)
        .unwrap_or_else(|err| panic!("failed to init headless context: {err}"));

    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80" viewBox="0 0 80 80">
        <g id="grp" data-part="grp" opacity="0.5" transform="translate(10, 10)">
            <rect x="0" y="0" width="40" height="40" fill="#ff0000" opacity="0.5" />
        </g>
        <circle cx="55" cy="55" r="14" fill="#2563eb" />
    </svg>"##;
    let puppet = load_puppet_2d(
        &Puppet2dAsset {
            id: "parity_svg".to_owned(),
            svg_path: None,
            inline_svg: Some(svg.to_owned()),
            content_hash: None,
            width_px: Some(80.0),
            height_px: Some(80.0),
            joints: Vec::new(),
            variants: BTreeMap::new(),
            card_mode: true,
        },
        Path::new("."),
    )
    .unwrap_or_else(|err| panic!("failed to load parity svg: {err}"));

    let affines = compute_part_transforms(&puppet, &BTreeMap::new());
    let (_, cpu_premul) = rasterize_with_cpu(
        &ctx.device,
        &ctx.queue,
        &puppet,
        &affines,
        Affine::IDENTITY,
        [80, 80],
    )
    .unwrap_or_else(|err| panic!("vello_cpu raster failed: {err}"));
    let cpu_straight = unpremultiply_rgba8(&cpu_premul);

    // Rect at [10..50, 10..50] has combined opacity 0.5 * 0.5 = 0.25 -> alpha ~ 64, NOT ~16.
    let p_rect = ((30 * 80 + 30) * 4) as usize;
    let alpha = cpu_straight[p_rect + 3];
    assert!(
        (58..=70).contains(&alpha),
        "expected combined alpha ~64 (no double opacity), got {:?}",
        &cpu_straight[p_rect..p_rect + 4]
    );

    if let (Some(renderer), Some(resources)) =
        (ctx.vello_renderer.as_mut(), ctx.vello_resources.as_mut())
    {
        let (_, hybrid_premul) = rasterize_with_hybrid(
            &ctx.device,
            &ctx.queue,
            renderer,
            resources,
            &puppet,
            &affines,
            Affine::IDENTITY,
            [80, 80],
        )
        .unwrap_or_else(|err| panic!("vello_hybrid raster failed: {err}"));
        let max_diff = cpu_premul
            .iter()
            .zip(&hybrid_premul)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        assert!(
            max_diff <= 4,
            "expected vello_cpu and vello_hybrid parity (max channel diff={max_diff})"
        );
    }
}
