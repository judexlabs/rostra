//! SARIF 2.1.0 formatter for CI and code-scanning integrations.

use serde_json::{Value, json};

use crate::catalog::rule_catalog;
use crate::diagnostic::{DiagnosticSeverity, GateError, GateReport};

const SARIF_SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const SARIF_VERSION: &str = "2.1.0";

pub(super) fn format_sarif(report: &GateReport) -> Result<String, GateError> {
    let rules: Vec<Value> = rule_catalog()
        .rules
        .iter()
        .map(|entry| {
            let level = if entry.severity == "error" {
                "error"
            } else {
                "warning"
            };
            json!({
                "id": entry.id,
                "name": entry.slug,
                "shortDescription": { "text": entry.summary },
                "fullDescription": { "text": entry.why },
                "help": { "text": entry.implement_and_fix },
                "defaultConfiguration": { "level": level },
                "properties": {
                    "category": entry.category,
                    "layer": entry.layer,
                    "autofixable": entry.autofixable,
                    "standards": entry.standards,
                    "doNot": entry.do_not,
                }
            })
        })
        .collect();

    let results: Vec<Value> = report
        .diagnostics
        .iter()
        .map(|d| {
            let level = match d.severity {
                DiagnosticSeverity::Error => "error",
                DiagnosticSeverity::Warn => "warning",
            };
            let loc_name = match (&d.shot_id, d.entities.is_empty()) {
                (Some(shot), false) => format!("shot:{shot}:{}", d.entities.join(",")),
                (Some(shot), true) => format!("shot:{shot}"),
                (None, false) => d.entities.join(","),
                (None, true) => "scene".to_owned(),
            };
            json!({
                "ruleId": d.rule_id,
                "level": level,
                "message": { "text": d.summary },
                "locations": [{
                    "logicalLocations": [{
                        "fullyQualifiedName": loc_name,
                        "kind": if d.shot_id.is_some() { "shot" } else { "asset" },
                    }]
                }],
                "properties": {
                    "category": d.category,
                    "layer": d.layer,
                    "autofixable": d.autofixable,
                    "shotId": d.shot_id,
                    "frameRange": d.frame_range,
                    "entities": d.entities,
                    "evidence": d.evidence,
                    "why": d.why,
                    "fix": d.fix,
                    "doNot": d.do_not,
                }
            })
        })
        .collect();

    let skipped: Vec<Value> = report
        .skipped_checks
        .iter()
        .map(|s| {
            json!({
                "ruleId": s.rule_id,
                "level": "note",
                "message": { "text": format!("{}: {}", s.reason, s.detail) },
                "descriptor": { "id": s.reason }
            })
        })
        .collect();

    let doc = json!({
        "$schema": SARIF_SCHEMA,
        "version": SARIF_VERSION,
        "runs": [{
            "tool": {
                "driver": {
                    "name": "rostra-gate",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/judexlabs/rostra",
                    "rules": rules,
                }
            },
            "invocations": [{
                "executionSuccessful": report.error_count == 0,
                "toolExecutionNotifications": skipped,
            }],
            "properties": {
                "profile": report.profile.as_str(),
                "errorCount": report.error_count,
                "warnCount": report.warn_count,
            },
            "results": results,
        }]
    });

    Ok(serde_json::to_string_pretty(&doc)?)
}
