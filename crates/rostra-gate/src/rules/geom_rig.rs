//! Rig bone, expression, viseme, variant, and skinning-weight validation (`rostra/geom/valid-rig-binding`).

use std::collections::{BTreeMap, BTreeSet};

use rostra_ir::{AssetSpec, STANDARD_EXPRESSIONS, STANDARD_HUMANOID_BONES, StageEntry};
use serde_json::{Value, json};

use crate::diagnostic::{Diagnostic, DiagnosticSeverity, build_diagnostic};
use crate::rules::{GateInput, asset_spec, rule_sev};

const RULE_VALID_RIG: &str = "rostra/geom/valid-rig-binding";
const SKIN_WEIGHT_MIN: f32 = 0.99;
const SKIN_WEIGHT_MAX: f32 = 1.01;

struct VariantBindings {
    by_slot: BTreeMap<String, BTreeSet<String>>,
    svg_names: BTreeSet<String>,
}

impl VariantBindings {
    fn is_valid(&self, slot: &str, value: &str) -> bool {
        match self.by_slot.get(slot) {
            Some(allowed) => allowed.contains(value),
            None => self.svg_names.contains(value),
        }
    }
}

struct RigBindings {
    bones: Option<BTreeSet<String>>,
    exprs: Option<BTreeSet<String>>,
    variants: Option<VariantBindings>,
}

pub(super) fn check_valid_rig_binding(input: &GateInput<'_>, out: &mut Vec<Diagnostic>) {
    let Some(severity) = rule_sev(RULE_VALID_RIG, input) else {
        return;
    };
    if let Some(bank) = input.assets {
        for (id, ch) in &bank.characters {
            let bone_count = ch.skeleton.bones.len();
            if ch.mesh.weights.len() != ch.mesh.joints.len() {
                out.push(build_diagnostic(
                    RULE_VALID_RIG,
                    severity,
                    None,
                    None,
                    vec![id.clone()],
                    format!("character '{id}' joints/weights buffer length mismatch"),
                    json!({
                        "jointsLen": ch.mesh.joints.len(),
                        "weightsLen": ch.mesh.weights.len()
                    }),
                ));
                continue;
            }
            let bad_vertices = ch
                .mesh
                .joints
                .iter()
                .zip(&ch.mesh.weights)
                .filter(|(joints, weights)| {
                    let sum: f32 = weights.iter().sum();
                    let bad_entry = joints.iter().zip(weights.iter()).any(|(&j, &w)| {
                        !w.is_finite() || w < 0.0 || (w > 0.0 && usize::from(j) >= bone_count)
                    });
                    bad_entry || !(SKIN_WEIGHT_MIN..=SKIN_WEIGHT_MAX).contains(&sum)
                })
                .count();
            if bad_vertices > 0 {
                out.push(build_diagnostic(
                    RULE_VALID_RIG,
                    severity,
                    None,
                    None,
                    vec![id.clone()],
                    format!(
                        "character '{id}' has {bad_vertices} vertices with invalid skin weights or joint indices"
                    ),
                    json!({
                        "assetId": id,
                        "badVertexCount": bad_vertices,
                        "boneCount": bone_count
                    }),
                ));
            }
        }
    }
    for shot in &input.scene.shots {
        for entry in &shot.stage {
            let aid = entry.asset_id.as_deref().or_else(|| {
                entry.actor_id.as_deref().and_then(|aid| {
                    input
                        .scene
                        .cast
                        .iter()
                        .find(|c| c.actor_id == aid)
                        .map(|c| c.asset_id.as_str())
                })
            });
            if let Some(spec) = aid.and_then(|id| asset_spec(input.scene, id)) {
                check_entry_bindings(input, severity, &shot.id, spec, entry, out);
            }
        }
    }
}

fn push_rig_diag(
    out: &mut Vec<Diagnostic>,
    severity: DiagnosticSeverity,
    shot_id: &str,
    frames: Option<[u32; 2]>,
    entity_id: &str,
    summary: String,
    evidence: Value,
) {
    out.push(build_diagnostic(
        RULE_VALID_RIG,
        severity,
        Some(shot_id.to_owned()),
        frames,
        vec![entity_id.to_owned()],
        summary,
        evidence,
    ));
}

fn collect_rig_bindings(input: &GateInput<'_>, spec: &AssetSpec) -> RigBindings {
    match spec {
        AssetSpec::StylizedHumanoid(_) => RigBindings {
            bones: Some(
                STANDARD_HUMANOID_BONES
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
            ),
            exprs: Some(
                STANDARD_EXPRESSIONS
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
            ),
            variants: None,
        },
        AssetSpec::GltfVrm(g) => match input.assets.and_then(|b| b.characters.get(&g.id)) {
            Some(ch) => RigBindings {
                bones: Some(ch.skeleton.name_to_index.keys().cloned().collect()),
                exprs: Some(ch.expressions.keys().cloned().collect()),
                variants: None,
            },
            None => RigBindings {
                bones: None,
                exprs: None,
                variants: None,
            },
        },
        AssetSpec::Puppet2d(p) => {
            let by_slot: BTreeMap<String, BTreeSet<String>> = p
                .variants
                .iter()
                .map(|(slot, layers)| (slot.clone(), layers.iter().cloned().collect()))
                .collect();
            let mut svg_names = BTreeSet::new();
            if let Some(sp) = input.assets.and_then(|b| b.puppets.get(&p.id)) {
                for part in &sp.parts {
                    svg_names.insert(part.id.clone());
                    svg_names.extend(part.data_part.iter().cloned());
                    svg_names.extend(part.data_layer.iter().cloned());
                }
            }
            RigBindings {
                bones: Some(p.joints.iter().map(|j| j.name.clone()).collect()),
                exprs: None,
                variants: Some(VariantBindings { by_slot, svg_names }),
            }
        }
        _ => RigBindings {
            bones: None,
            exprs: None,
            variants: None,
        },
    }
}

fn check_entry_bindings(
    input: &GateInput<'_>,
    severity: DiagnosticSeverity,
    shot_id: &str,
    spec: &AssetSpec,
    entry: &StageEntry,
    out: &mut Vec<Diagnostic>,
) {
    let bindings = collect_rig_bindings(input, spec);
    let eid = entry.entity_id.as_str();
    let aid = spec.id();

    if let Some(bones) = &bindings.bones {
        for bone in entry.bone_keyframes.keys().filter(|b| !bones.contains(*b)) {
            push_rig_diag(
                out,
                severity,
                shot_id,
                None,
                eid,
                format!("entity '{eid}' references unknown bone '{bone}' on asset '{aid}'"),
                json!({ "assetId": aid, "bone": bone }),
            );
        }
    }
    if let Some(exprs) = &bindings.exprs {
        for expr in entry.expressions.keys().filter(|e| !exprs.contains(*e)) {
            push_rig_diag(
                out,
                severity,
                shot_id,
                None,
                eid,
                format!("entity '{eid}' references unknown expression '{expr}' on asset '{aid}'"),
                json!({ "assetId": aid, "expression": expr }),
            );
        }
        for cue in entry.visemes.iter().filter(|c| !exprs.contains(&c.phoneme)) {
            push_rig_diag(
                out,
                severity,
                shot_id,
                Some([cue.start_frame, cue.end_frame]),
                eid,
                format!(
                    "entity '{eid}' references unknown viseme '{}' on asset '{aid}'",
                    cue.phoneme
                ),
                json!({ "assetId": aid, "viseme": cue.phoneme }),
            );
        }
    }
    if let Some(vars) = &bindings.variants {
        for (slot, value) in entry
            .variants
            .iter()
            .filter(|(slot, val)| !vars.is_valid(slot, val))
        {
            push_rig_diag(
                out,
                severity,
                shot_id,
                None,
                eid,
                format!("entity '{eid}' references unknown 2D variant '{value}' for slot '{slot}'"),
                json!({ "assetId": aid, "slot": slot, "variant": value }),
            );
        }
        for vk in entry
            .variant_keyframes
            .iter()
            .filter(|k| !vars.is_valid(&k.slot, &k.value))
        {
            push_rig_diag(
                out,
                severity,
                shot_id,
                Some([vk.frame, vk.frame]),
                eid,
                format!(
                    "entity '{eid}' references unknown 2D variant '{}' for slot '{}'",
                    vk.value, vk.slot
                ),
                json!({ "assetId": aid, "slot": vk.slot, "variant": vk.value }),
            );
        }
    }
}
