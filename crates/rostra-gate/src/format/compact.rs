//! Concise deterministic text formatter for CLI and agent feedback loops.

use crate::diagnostic::{DiagnosticSeverity, GateReport};

pub(super) fn format_compact(report: &GateReport) -> String {
    let mut out = format!(
        "rostra-gate profile={} errors={} warnings={} skipped={}\n",
        report.profile.as_str(),
        report.error_count,
        report.warn_count,
        report.skipped_checks.len()
    );

    for d in &report.diagnostics {
        let level = match d.severity {
            DiagnosticSeverity::Error => "ERR",
            DiagnosticSeverity::Warn => "WRN",
        };
        let shot = d.shot_id.as_deref().unwrap_or("-");
        let frames = d
            .frame_range
            .map_or_else(|| "-".to_owned(), |[a, b]| format!("{a}-{b}"));
        let entities = if d.entities.is_empty() {
            "-".to_owned()
        } else {
            d.entities.join(",")
        };
        let fix_tag = if d.autofixable { " [autofix]" } else { "" };
        out.push_str(&format!(
            "[{level}] {} shot={shot} frames={frames} entities={entities}{fix_tag}: {}\n",
            d.rule_id, d.summary
        ));
        if let Some(first_fix) = d.fix.lines().next()
            && !first_fix.trim().is_empty()
        {
            out.push_str(&format!("  fix: {}\n", first_fix.trim()));
        }
    }

    for s in &report.skipped_checks {
        out.push_str(&format!(
            "[SKIP] {} ({}): {}\n",
            s.rule_id, s.reason, s.detail
        ));
    }

    out
}
