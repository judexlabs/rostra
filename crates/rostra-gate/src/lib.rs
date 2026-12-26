//! Deterministic geometry, spatial, framing, and continuity verification gate for Rostra.

pub mod audio_probe;
pub mod catalog;
pub mod diagnostic;
pub mod fixer;
mod fixer_normals;
pub mod format;
pub mod profile;
pub mod rules;

pub use audio_probe::{AUDIO_PROBE_UNAVAILABLE, AudioProbeResult, probe_audio_duration_ms};
pub use catalog::{RuleCatalog, RuleCatalogEntry, RuleFixtures, lookup_rule, rule_catalog};
pub use diagnostic::{
    ContrastSample, Diagnostic, DiagnosticSeverity, GateError, GateReport, RenderedFrameMetrics,
    SkippedCheck,
};
pub use fixer::{AppliedFix, FixResult, fix_mesh_normals, fix_scene};
pub use format::{ReportFormat, format_report};
pub use profile::{
    ProfilePolicy, REQUIRED_CONTROL_CHANNELS, effective_severity, is_rule_enabled,
    missing_control_channels, profile_policy,
};
pub use rules::GateInput;
pub use rules::frame::{RENDERED_METRICS_UNAVAILABLE, wcag_contrast_ratio};

/// Evaluate all active deterministic rules across geometry, spatial, framing, and continuity layers.
pub fn check_scene(input: &GateInput<'_>) -> GateReport {
    let mut diagnostics = Vec::new();
    let mut skipped_checks = Vec::new();

    rules::geom::evaluate(input, &mut diagnostics);
    rules::spatial::evaluate(input, &mut diagnostics);
    rules::frame::evaluate(input, &mut diagnostics, &mut skipped_checks);
    rules::continuity::evaluate(input, &mut diagnostics, &mut skipped_checks);

    GateReport::finalize(input.scene.project.profile, diagnostics, skipped_checks)
}
