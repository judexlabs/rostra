//! XML semantic pre-pass and `usvg` vector path/style/collider extraction for 2D puppets.

use std::collections::{HashMap, HashSet};

use parry2d::math::Vec2 as ParryVec2;
use parry2d::shape::{ConvexPolygon, Cuboid, SharedShape};
use serde::{Deserialize, Serialize};
use usvg::tiny_skia_path::{Path as SkiaPath, PathSegment as SkiaSegment, Transform};

use crate::mesh::GeomError;
use crate::puppet_2d::PuppetPart;

const CURVE_SAMPLE_STEPS: usize = 6;

/// Single 2D vector path segment in SVG user/pixel space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum PathSegment2d {
    MoveTo {
        p: [f32; 2],
    },
    LineTo {
        p: [f32; 2],
    },
    QuadTo {
        c: [f32; 2],
        p: [f32; 2],
    },
    CubicTo {
        c1: [f32; 2],
        c2: [f32; 2],
        p: [f32; 2],
    },
    Close,
}

/// Winding rule for filled vector paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRule2d {
    #[default]
    NonZero,
    EvenOdd,
}

/// Solid RGBA fill primitive extracted from `usvg::Fill` (group opacity pre-multiplied).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuppetFill {
    pub rgba: [u8; 4],
    pub fill_rule: FillRule2d,
}

/// Stroke end-cap style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineCap2d {
    #[default]
    Butt,
    Round,
    Square,
}

/// Stroke corner-join style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineJoin2d {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// Stroke primitive extracted from `usvg::Stroke` (group opacity pre-multiplied).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuppetStroke {
    pub rgba: [u8; 4],
    pub width: f32,
    pub cap: LineCap2d,
    pub join: LineJoin2d,
    pub miter_limit: f32,
}

/// Structured vector draw primitive ready for `vello_cpu` / `vello_hybrid` rasterization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PuppetPath {
    pub id: Option<String>,
    pub segments: Vec<PathSegment2d>,
    pub fill: Option<PuppetFill>,
    pub stroke: Option<PuppetStroke>,
    /// Source absolute affine 2D transform `[sx, ky, kx, sy, tx, ty]`, already baked into `segments`.
    /// Renderers consuming `segments` directly must not re-apply this transform.
    pub transform: [f32; 6],
    pub visible: bool,
    pub bounds_px: [f32; 4],
}

#[derive(Debug, Clone)]
pub(crate) struct ElementMeta {
    pub orig_id: Option<String>,
    pub data_part: Option<String>,
    pub data_layer: Option<String>,
}

/// Inject synthetic IDs onto elements carrying `data-part` or `data-layer` without `id`
/// so `usvg` preserves their grouping and attributes stay correlated after parsing.
pub(crate) fn preprocess_svg_metadata(
    svg: &str,
    asset_id: &str,
) -> Result<(String, HashMap<String, ElementMeta>), GeomError> {
    let doc = roxmltree::Document::parse(svg).map_err(|err| GeomError::InvalidAsset {
        id: asset_id.to_owned(),
        reason: format!("invalid SVG XML: {err}"),
    })?;
    let mut meta_map = HashMap::new();
    let mut insertions: Vec<(usize, String)> = Vec::new();
    let mut counter: usize = 0;

    for node in doc.descendants() {
        if !node.is_element() {
            continue;
        }
        let orig_id = node
            .attribute("id")
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let data_part = node
            .attribute("data-part")
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let data_layer = node
            .attribute("data-layer")
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        if orig_id.is_none() && data_part.is_none() && data_layer.is_none() {
            continue;
        }
        let usvg_id = if let Some(id) = orig_id.clone() {
            id
        } else {
            counter += 1;
            let synth = format!("__rostra_node_{counter}");
            if let Some(insert_at) = find_tag_name_end(svg, node.range().start) {
                insertions.push((insert_at, format!(" id=\"{synth}\"")));
            }
            synth
        };
        meta_map.entry(usvg_id).or_insert(ElementMeta {
            orig_id,
            data_part,
            data_layer,
        });
    }

    insertions.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut normalized = svg.to_owned();
    for (pos, attr) in insertions {
        normalized.insert_str(pos, &attr);
    }
    Ok((normalized, meta_map))
}

fn find_tag_name_end(xml: &str, tag_start: usize) -> Option<usize> {
    let slice = xml.get(tag_start..)?;
    if !slice.starts_with('<') {
        return None;
    }
    slice[1..]
        .char_indices()
        .find(|(_, ch)| ch.is_whitespace() || *ch == '>' || *ch == '/')
        .map(|(offset, _)| tag_start + 1 + offset)
}

pub(crate) struct ExtractState<'a> {
    meta_map: &'a HashMap<String, ElementMeta>,
    pub parts: Vec<PuppetPart>,
    used_ids: HashSet<String>,
    pub part_points: Vec<Vec<[f32; 2]>>,
}

impl<'a> ExtractState<'a> {
    pub(crate) fn new(meta_map: &'a HashMap<String, ElementMeta>) -> Self {
        Self {
            meta_map,
            parts: Vec::new(),
            used_ids: HashSet::new(),
            part_points: Vec::new(),
        }
    }

    fn alloc_part_id(&mut self, usvg_id: &str, meta: &ElementMeta) -> String {
        let preferred = meta
            .orig_id
            .as_deref()
            .or(meta.data_layer.as_deref())
            .or(meta.data_part.as_deref())
            .unwrap_or(usvg_id);
        if self.used_ids.insert(preferred.to_owned()) {
            return preferred.to_owned();
        }
        let mut suffix = 2usize;
        loop {
            let candidate = format!("{preferred}_{suffix}");
            if self.used_ids.insert(candidate.clone()) {
                return candidate;
            }
            suffix += 1;
        }
    }

    fn push_part(
        &mut self,
        id: String,
        meta: Option<&ElementMeta>,
        parent_id: Option<String>,
        opacity: f32,
        tf: Transform,
    ) -> usize {
        let idx = self.parts.len();
        self.parts.push(PuppetPart {
            id,
            data_part: meta.and_then(|m| m.data_part.clone()),
            data_layer: meta.and_then(|m| m.data_layer.clone()),
            parent_id,
            visible: true,
            opacity,
            transform: [tf.sx, tf.ky, tf.kx, tf.sy, tf.tx, tf.ty],
            bounds_px: [0.0, 0.0, 0.0, 0.0],
            paths: Vec::new(),
        });
        self.part_points.push(Vec::new());
        idx
    }

    pub(crate) fn visit_group(
        &mut self,
        group: &usvg::Group,
        current_part: Option<usize>,
        parent_opacity: f32,
    ) -> Option<[f32; 4]> {
        let opacity = parent_opacity * group.opacity().get();
        let active_idx = if let Some(meta) = self.meta_map.get(group.id()) {
            let parent_id = current_part.map(|i| self.parts[i].id.clone());
            let pid = self.alloc_part_id(group.id(), meta);
            Some(self.push_part(pid, Some(meta), parent_id, opacity, group.abs_transform()))
        } else {
            current_part
        };
        let mut group_bounds = None;
        for child in group.children() {
            let child_bounds = match child {
                usvg::Node::Group(sub) => self.visit_group(sub, active_idx, opacity),
                usvg::Node::Path(path) => self.visit_path(path, active_idx, opacity),
                usvg::Node::Text(text) => self.visit_group(text.flattened(), active_idx, opacity),
                usvg::Node::Image(_) => None,
            };
            group_bounds = union_opt_bounds(group_bounds, child_bounds);
        }
        if let Some(idx) = active_idx
            && let Some(b) = group_bounds
        {
            self.parts[idx].bounds_px = b;
        }
        group_bounds
    }

    fn visit_path(
        &mut self,
        path: &usvg::Path,
        current_part: Option<usize>,
        opacity: f32,
    ) -> Option<[f32; 4]> {
        let target_idx = if let Some(meta) = self.meta_map.get(path.id()) {
            let parent_id = current_part.map(|i| self.parts[i].id.clone());
            let pid = self.alloc_part_id(path.id(), meta);
            self.push_part(pid, Some(meta), parent_id, opacity, path.abs_transform())
        } else if let Some(idx) = current_part {
            idx
        } else {
            let root_id = if self.used_ids.insert("root".to_owned()) {
                "root".to_owned()
            } else {
                "__rostra_root".to_owned()
            };
            self.push_part(root_id, None, None, opacity, Transform::identity())
        };
        let tf = path.abs_transform();
        let (segments, pts, bounds) = extract_path_geometry(path.data(), tf);
        self.parts[target_idx].paths.push(PuppetPath {
            id: (!path.id().is_empty() && !path.id().starts_with("__rostra_node_"))
                .then(|| path.id().to_owned()),
            segments,
            fill: path.fill().and_then(|f| convert_fill(f, opacity)),
            stroke: path.stroke().and_then(|s| convert_stroke(s, opacity)),
            transform: [tf.sx, tf.ky, tf.kx, tf.sy, tf.tx, tf.ty],
            visible: path.is_visible(),
            bounds_px: bounds.unwrap_or([0.0, 0.0, 0.0, 0.0]),
        });
        self.part_points[target_idx].extend(pts);
        if let Some(b) = bounds {
            let existing = (self.parts[target_idx].bounds_px != [0.0, 0.0, 0.0, 0.0]
                || self.parts[target_idx].paths.len() > 1)
                .then_some(self.parts[target_idx].bounds_px);
            self.parts[target_idx].bounds_px = union_opt_bounds(existing, Some(b)).unwrap_or(b);
        }
        bounds
    }
}

fn paint_rgba(paint: &usvg::Paint, alpha: f32) -> Option<[u8; 4]> {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    match paint {
        usvg::Paint::Color(c) => Some([c.red, c.green, c.blue, a]),
        usvg::Paint::LinearGradient(g) => g.stops().first().map(|s| {
            [
                s.color().red,
                s.color().green,
                s.color().blue,
                ((s.opacity().get() * alpha).clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        }),
        usvg::Paint::RadialGradient(g) => g.stops().first().map(|s| {
            [
                s.color().red,
                s.color().green,
                s.color().blue,
                ((s.opacity().get() * alpha).clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        }),
        usvg::Paint::Pattern(_) => Some([128, 128, 128, a]),
    }
}

fn convert_fill(fill: &usvg::Fill, opacity: f32) -> Option<PuppetFill> {
    let rgba = paint_rgba(fill.paint(), fill.opacity().get() * opacity)?;
    let fill_rule = match fill.rule() {
        usvg::FillRule::NonZero => FillRule2d::NonZero,
        usvg::FillRule::EvenOdd => FillRule2d::EvenOdd,
    };
    Some(PuppetFill { rgba, fill_rule })
}

fn convert_stroke(stroke: &usvg::Stroke, opacity: f32) -> Option<PuppetStroke> {
    let rgba = paint_rgba(stroke.paint(), stroke.opacity().get() * opacity)?;
    let cap = match stroke.linecap() {
        usvg::LineCap::Butt => LineCap2d::Butt,
        usvg::LineCap::Round => LineCap2d::Round,
        usvg::LineCap::Square => LineCap2d::Square,
    };
    let join = match stroke.linejoin() {
        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => LineJoin2d::Miter,
        usvg::LineJoin::Round => LineJoin2d::Round,
        usvg::LineJoin::Bevel => LineJoin2d::Bevel,
    };
    Some(PuppetStroke {
        rgba,
        width: stroke.width().get(),
        cap,
        join,
        miter_limit: stroke.miterlimit().get(),
    })
}

fn apply_tf(t: Transform, x: f32, y: f32) -> [f32; 2] {
    [t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty]
}

fn extract_path_geometry(
    data: &SkiaPath,
    tf: Transform,
) -> (Vec<PathSegment2d>, Vec<[f32; 2]>, Option<[f32; 4]>) {
    let mut segments = Vec::new();
    let mut samples = Vec::new();
    let mut last = [0.0_f32; 2];
    for seg in data.segments() {
        match seg {
            SkiaSegment::MoveTo(p) => {
                let pt = apply_tf(tf, p.x, p.y);
                last = pt;
                samples.push(pt);
                segments.push(PathSegment2d::MoveTo { p: pt });
            }
            SkiaSegment::LineTo(p) => {
                let pt = apply_tf(tf, p.x, p.y);
                last = pt;
                samples.push(pt);
                segments.push(PathSegment2d::LineTo { p: pt });
            }
            SkiaSegment::QuadTo(c, p) => {
                let (ct, pt) = (apply_tf(tf, c.x, c.y), apply_tf(tf, p.x, p.y));
                for step in 1..=CURVE_SAMPLE_STEPS {
                    let u = step as f32 / CURVE_SAMPLE_STEPS as f32;
                    let inv = 1.0 - u;
                    samples.push([
                        inv * inv * last[0] + 2.0 * inv * u * ct[0] + u * u * pt[0],
                        inv * inv * last[1] + 2.0 * inv * u * ct[1] + u * u * pt[1],
                    ]);
                }
                last = pt;
                segments.push(PathSegment2d::QuadTo { c: ct, p: pt });
            }
            SkiaSegment::CubicTo(c1, c2, p) => {
                let (c1t, c2t, pt) = (
                    apply_tf(tf, c1.x, c1.y),
                    apply_tf(tf, c2.x, c2.y),
                    apply_tf(tf, p.x, p.y),
                );
                for step in 1..=CURVE_SAMPLE_STEPS {
                    let u = step as f32 / CURVE_SAMPLE_STEPS as f32;
                    let inv = 1.0 - u;
                    samples.push([
                        inv * inv * inv * last[0]
                            + 3.0 * inv * inv * u * c1t[0]
                            + 3.0 * inv * u * u * c2t[0]
                            + u * u * u * pt[0],
                        inv * inv * inv * last[1]
                            + 3.0 * inv * inv * u * c1t[1]
                            + 3.0 * inv * u * u * c2t[1]
                            + u * u * u * pt[1],
                    ]);
                }
                last = pt;
                segments.push(PathSegment2d::CubicTo {
                    c1: c1t,
                    c2: c2t,
                    p: pt,
                });
            }
            SkiaSegment::Close => segments.push(PathSegment2d::Close),
        }
    }
    let bounds = bounds_from_points(&samples);
    (segments, samples, bounds)
}

fn bounds_from_points(pts: &[[f32; 2]]) -> Option<[f32; 4]> {
    let first = *pts.first()?;
    let mut b = [first[0], first[1], first[0], first[1]];
    for p in pts[1..]
        .iter()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
    {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ];
    }
    Some(b)
}

fn union_opt_bounds(a: Option<[f32; 4]>, b: Option<[f32; 4]>) -> Option<[f32; 4]> {
    match (a, b) {
        (Some(x), Some(y)) => Some([
            x[0].min(y[0]),
            x[1].min(y[1]),
            x[2].max(y[2]),
            x[3].max(y[3]),
        ]),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

pub(crate) fn build_collider_shape(points: &[[f32; 2]], bounds: [f32; 4]) -> SharedShape {
    let parry_pts: Vec<ParryVec2> = points
        .iter()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .map(|p| ParryVec2::new(p[0], p[1]))
        .collect();
    if parry_pts.len() >= 3
        && let Some(poly) = ConvexPolygon::from_convex_hull(&parry_pts)
    {
        return SharedShape::new(poly);
    }
    let (cx, cy) = ((bounds[0] + bounds[2]) * 0.5, (bounds[1] + bounds[3]) * 0.5);
    let hx = ((bounds[2] - bounds[0]) * 0.5).max(0.5);
    let hy = ((bounds[3] - bounds[1]) * 0.5).max(0.5);
    let corners = [
        ParryVec2::new(cx - hx, cy - hy),
        ParryVec2::new(cx + hx, cy - hy),
        ParryVec2::new(cx + hx, cy + hy),
        ParryVec2::new(cx - hx, cy + hy),
    ];
    if let Some(poly) = ConvexPolygon::from_convex_hull(&corners) {
        return SharedShape::new(poly);
    }
    SharedShape::new(Cuboid::new(ParryVec2::new(hx, hy)))
}
