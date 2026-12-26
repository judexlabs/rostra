//! Core gate diagnostics, skipped-check records, rendered metrics hooks, and error types.

use std::collections::BTreeMap;

use rostra_ir::{ProfileId, RuleSeverity};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog::lookup_rule;

/// Emitted diagnostic severity (rules marked `off` emit no diagnostic).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    Error,
    Warn,
}

impl DiagnosticSeverity {
    /// Convert a `rostra_ir::RuleSeverity` into an emittable diagnostic severity.
    pub fn from_rule_severity(sev: RuleSeverity) -> Option<Self> {
        match sev {
            RuleSeverity::Error => Some(Self::Error),
            RuleSeverity::Warn => Some(Self::Warn),
            RuleSeverity::Off => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
        }
    }
}

/// Structured diagnostic payload populated with catalog `why`, `fix`, and `doNot` guidance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub rule_id: String,
    pub category: String,
    pub layer: String,
    pub severity: DiagnosticSeverity,
    pub autofixable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_range: Option<[u32; 2]>,
    #[serde(default)]
    pub entities: Vec<String>,
    pub summary: String,
    #[serde(default)]
    pub evidence: serde_json::Value,
    pub why: String,
    pub fix: String,
    pub do_not: String,
}

/// Explicit record for a check that could not run due to missing optional input or tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedCheck {
    pub rule_id: String,
    pub reason: String,
    pub detail: String,
}

/// Per-frame contrast measurement supplied by `rostra-render` for `readability-contrast`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContrastSample {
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

/// Optional GPU-rendered frame metrics passed into `rostra-gate` without pulling `wgpu`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedFrameMetrics {
    pub frame: u32,
    pub shot_id: String,
    #[serde(default)]
    pub mask_visibility: BTreeMap<String, f32>,
    #[serde(default)]
    pub mask_occluders: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub contrast_samples: Vec<ContrastSample>,
}

/// Deterministic report returned by [`crate::check_scene`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateReport {
    pub profile: ProfileId,
    pub diagnostics: Vec<Diagnostic>,
    pub skipped_checks: Vec<SkippedCheck>,
    pub error_count: usize,
    pub warn_count: usize,
}

impl GateReport {
    /// Sort diagnostics deterministically and recompute `error_count` / `warn_count`.
    pub fn finalize(
        profile: ProfileId,
        mut diagnostics: Vec<Diagnostic>,
        mut skipped_checks: Vec<SkippedCheck>,
    ) -> Self {
        diagnostics.sort_by(|a, b| {
            a.severity
                .cmp(&b.severity)
                .then_with(|| a.rule_id.cmp(&b.rule_id))
                .then_with(|| a.shot_id.cmp(&b.shot_id))
                .then_with(|| a.frame_range.cmp(&b.frame_range))
                .then_with(|| a.entities.cmp(&b.entities))
                .then_with(|| a.summary.cmp(&b.summary))
        });
        skipped_checks.sort_by(|a, b| {
            a.rule_id
                .cmp(&b.rule_id)
                .then_with(|| a.reason.cmp(&b.reason))
                .then_with(|| a.detail.cmp(&b.detail))
        });
        skipped_checks.dedup();
        let error_count = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count();
        let warn_count = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warn)
            .count();
        Self {
            profile,
            diagnostics,
            skipped_checks,
            error_count,
            warn_count,
        }
    }
}

/// Errors emitted while formatting or serializing gate reports.
#[derive(Debug, Error)]
pub enum GateError {
    #[error("failed to serialize gate report: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Construct a [`Diagnostic`] enriched strictly from the embedded `specs/dist/catalog.json`.
pub(crate) fn build_diagnostic(
    rule_id: &str,
    severity: DiagnosticSeverity,
    shot_id: Option<String>,
    frame_range: Option<[u32; 2]>,
    entities: Vec<String>,
    summary: String,
    evidence: serde_json::Value,
) -> Diagnostic {
    let meta = lookup_rule(rule_id);
    Diagnostic {
        rule_id: rule_id.to_owned(),
        category: meta.map(|m| m.category.clone()).unwrap_or_default(),
        layer: meta.map(|m| m.layer.clone()).unwrap_or_default(),
        severity,
        autofixable: meta.is_some_and(|m| m.autofixable),
        shot_id,
        frame_range,
        entities,
        summary,
        evidence,
        why: meta.map(|m| m.why.clone()).unwrap_or_default(),
        fix: meta
            .map(|m| m.implement_and_fix.clone())
            .unwrap_or_default(),
        do_not: meta.map(|m| m.do_not.clone()).unwrap_or_default(),
    }
}
