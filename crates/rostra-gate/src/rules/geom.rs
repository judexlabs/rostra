//! Static geometry and scale sanity rules (`rostra/geom/*`, 4 rules).

use rostra_geom::{TriMesh, validate_watertight_manifold};
use rostra_ir::AssetSpec;
use serde_json::{Value, json};

use crate::diagnostic::{Diagnostic, build_diagnostic};
use crate::rules::geom_rig::check_valid_rig_binding;
use crate::rules::{GateInput, round_f64, rule_sev};

const RULE_WATERTIGHT: &str = "rostra/geom/watertight-manifold";
const RULE_VALID_NORMALS: &str = "rostra/geom/valid-normals";
const RULE_SCALE_SANITY: &str = "rostra/geom/scale-sanity";

const MIN_HUMANOID_HEIGHT_M: f32 = 0.1;
const MAX_HUMANOID_HEIGHT_M: f32 = 10.0;
const MIN_EXTENT_M: f32 = 1e-4;
const NORMAL_LEN_TOL: f32 = 1e-3;

pub(crate) fn evaluate(input: &GateInput<'_>, diagnostics: &mut Vec<Diagnostic>) {
    check_watertight_manifold(input, diagnostics);
    check_valid_normals(input, diagnostics);
    check_valid_rig_binding(input, diagnostics);
    check_scale_sanity(input, diagnostics);
}

fn check_watertight_manifold(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_WATERTIGHT, input) else {
        return;
    };
    for asset in &input.scene.assets {
        let AssetSpec::Parametric3d(spec) = asset else {
            continue;
        };
        let declared_open = spec.closed == Some(false) || !spec.missing_faces.is_empty();
        let mesh_report = input
            .assets
            .and_then(|bank| bank.parametric.get(&spec.id))
            .map(|built| validate_watertight_manifold(&built.mesh));
        let topology_broken = mesh_report.as_ref().is_some_and(|r| {
            r.non_manifold_edges > 0
                || r.degenerate_faces > 0
                || (!r.is_watertight && r.inverted_normal_ratio == 0.0)
        });
        if declared_open || topology_broken {
            let (nm_edges, degen) = mesh_report
                .as_ref()
                .map_or((0, 0), |r| (r.non_manifold_edges, r.degenerate_faces));
            out.push(build_diagnostic(
                RULE_WATERTIGHT,
                severity,
                None,
                None,
                vec![spec.id.clone()],
                format!(
                    "parametric asset '{}' is not closed two-manifold (closed={:?}, missingFaces={:?}, nonManifoldEdges={nm_edges}, degenerateFaces={degen})",
                    spec.id, spec.closed, spec.missing_faces
                ),
                json!({
                    "assetId": spec.id,
                    "declaredClosed": spec.closed,
                    "missingFaces": spec.missing_faces,
                    "nonManifoldEdges": nm_edges,
                    "degenerateFaces": degen,
                }),
            ));
        }
    }
}

fn inspect_mesh_normals(mesh: &TriMesh) -> (usize, usize, f32) {
    let mut non_finite = mesh
        .positions
        .iter()
        .filter(|p| !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite())
        .count();
    let mut unnormalized = 0usize;
    for n in &mesh.normals {
        if !n[0].is_finite() || !n[1].is_finite() || !n[2].is_finite() {
            non_finite += 1;
            continue;
        }
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if (len - 1.0).abs() > NORMAL_LEN_TOL {
            unnormalized += 1;
        }
    }
    let inverted_ratio = if mesh.positions.is_empty() || mesh.indices.is_empty() {
        0.0
    } else {
        validate_watertight_manifold(mesh).inverted_normal_ratio
    };
    (non_finite, unnormalized, inverted_ratio)
}

fn check_valid_normals(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_VALID_NORMALS, input) else {
        return;
    };
    for asset in &input.scene.assets {
        let AssetSpec::Parametric3d(spec) = asset else {
            continue;
        };
        let declared_inverted = spec.outward_winding == Some(false);
        let (non_finite, unnormalized, inverted_ratio) = input
            .assets
            .and_then(|bank| bank.parametric.get(&spec.id))
            .map_or((0, 0, 0.0), |built| inspect_mesh_normals(&built.mesh));
        if declared_inverted || non_finite > 0 || unnormalized > 0 || inverted_ratio > 0.0 {
            let eff = if declared_inverted {
                1.0
            } else {
                inverted_ratio
            };
            out.push(build_diagnostic(
                RULE_VALID_NORMALS,
                severity,
                None,
                None,
                vec![spec.id.clone()],
                format!(
                    "asset '{}' has invalid winding or normals (outwardWinding={:?}, nonFinite={non_finite}, unnormalized={unnormalized}, invertedRatio={eff:.3})",
                    spec.id, spec.outward_winding
                ),
                json!({
                    "assetId": spec.id,
                    "outwardWinding": spec.outward_winding,
                    "nonFiniteCount": non_finite,
                    "unnormalizedCount": unnormalized,
                    "invertedNormalRatio": round_f64(eff, 4),
                }),
            ));
        }
    }
    if let Some(bank) = input.assets {
        for (id, ch) in &bank.characters {
            let (non_finite, unnormalized, _) = inspect_mesh_normals(&ch.mesh);
            if non_finite > 0 || unnormalized > 0 {
                out.push(build_diagnostic(
                    RULE_VALID_NORMALS,
                    severity,
                    None,
                    None,
                    vec![id.clone()],
                    format!(
                        "character '{id}' mesh has invalid normals (nonFinite={non_finite}, unnormalized={unnormalized})"
                    ),
                    json!({
                        "assetId": id,
                        "nonFiniteCount": non_finite,
                        "unnormalizedCount": unnormalized
                    }),
                ));
            }
        }
    }
}

fn check_scale_sanity(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_SCALE_SANITY, input) else {
        return;
    };
    let ppu = input.scene.project.pixels_per_unit.max(1e-3);
    let push_scale = |out: &mut Vec<Diagnostic>,
                      shot_id: Option<String>,
                      entity: String,
                      summary: String,
                      evidence: Value| {
        out.push(build_diagnostic(
            RULE_SCALE_SANITY,
            severity,
            shot_id,
            None,
            vec![entity],
            summary,
            evidence,
        ));
    };

    for asset in &input.scene.assets {
        match asset {
            AssetSpec::StylizedHumanoid(h) => {
                if !h.height_meters.is_finite()
                    || !(MIN_HUMANOID_HEIGHT_M..=MAX_HUMANOID_HEIGHT_M).contains(&h.height_meters)
                {
                    push_scale(
                        out,
                        None,
                        h.id.clone(),
                        format!(
                            "humanoid '{}' heightMeters ({:.3}m) is outside [{MIN_HUMANOID_HEIGHT_M}, {MAX_HUMANOID_HEIGHT_M}]m",
                            h.id, h.height_meters
                        ),
                        json!({ "assetId": h.id, "heightMeters": round_f64(h.height_meters, 4) }),
                    );
                }
            }
            AssetSpec::GltfVrm(g) => {
                if let Some(hm) = g.height_meters
                    && (!hm.is_finite()
                        || !(MIN_HUMANOID_HEIGHT_M..=MAX_HUMANOID_HEIGHT_M).contains(&hm))
                {
                    push_scale(
                        out,
                        None,
                        g.id.clone(),
                        format!(
                            "gltf/vrm asset '{}' heightMeters ({hm:.3}m) is out of range",
                            g.id
                        ),
                        json!({ "assetId": g.id, "heightMeters": round_f64(hm, 4) }),
                    );
                }
            }
            AssetSpec::Parametric3d(p) => {
                let bad_built = input
                    .assets
                    .and_then(|b| b.parametric.get(&p.id))
                    .and_then(|built| built.mesh.bounds())
                    .is_some_and(|(lo, hi)| (0..3).any(|a| (hi[a] - lo[a]) <= MIN_EXTENT_M));
                let bad_spec = p
                    .size
                    .is_some_and(|s| s.iter().any(|&v| !v.is_finite() || v <= MIN_EXTENT_M))
                    || p.radius
                        .is_some_and(|r| !r.is_finite() || r <= MIN_EXTENT_M * 0.5)
                    || p.height
                        .is_some_and(|h| !h.is_finite() || h <= MIN_EXTENT_M);
                if bad_spec || bad_built {
                    push_scale(
                        out,
                        None,
                        p.id.clone(),
                        format!(
                            "parametric asset '{}' has degenerate or non-positive bounds",
                            p.id
                        ),
                        json!({ "assetId": p.id, "size": p.size, "radius": p.radius, "height": p.height }),
                    );
                }
            }
            AssetSpec::Puppet2d(p) => {
                if p.width_px
                    .is_some_and(|w| !w.is_finite() || w / ppu <= MIN_EXTENT_M)
                    || p.height_px
                        .is_some_and(|h| !h.is_finite() || h / ppu <= MIN_EXTENT_M)
                {
                    push_scale(
                        out,
                        None,
                        p.id.clone(),
                        format!("puppet_2d asset '{}' has degenerate pixel dimensions", p.id),
                        json!({ "assetId": p.id, "widthPx": p.width_px, "heightPx": p.height_px }),
                    );
                }
            }
            AssetSpec::Vector2d(v) => {
                if v.width_px
                    .is_some_and(|w| !w.is_finite() || w / ppu <= MIN_EXTENT_M)
                    || v.height_px
                        .is_some_and(|h| !h.is_finite() || h / ppu <= MIN_EXTENT_M)
                {
                    push_scale(
                        out,
                        None,
                        v.id.clone(),
                        format!("vector_2d asset '{}' has degenerate pixel dimensions", v.id),
                        json!({ "assetId": v.id, "widthPx": v.width_px, "heightPx": v.height_px }),
                    );
                }
            }
            AssetSpec::Typography(_) => {}
        }
    }
    for shot in &input.scene.shots {
        for entry in &shot.stage {
            if entry
                .scale
                .iter()
                .any(|&s| !s.is_finite() || s.abs() <= MIN_EXTENT_M)
            {
                push_scale(
                    out,
                    Some(shot.id.clone()),
                    entry.entity_id.clone(),
                    format!(
                        "entity '{}' has degenerate scale {:?}",
                        entry.entity_id, entry.scale
                    ),
                    json!({ "scale": entry.scale }),
                );
            }
        }
    }
}
