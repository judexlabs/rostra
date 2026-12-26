//! Gate report formatters: Compact text, JSON, and SARIF 2.1.0.

mod compact;
mod json;
mod sarif;

use serde::{Deserialize, Serialize};

use crate::diagnostic::{GateError, GateReport};

/// Supported output formats for [`format_report`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    #[default]
    Compact,
    Json,
    Sarif,
}

/// Render a [`GateReport`] into the requested output representation.
pub fn format_report(report: &GateReport, fmt: ReportFormat) -> Result<String, GateError> {
    match fmt {
        ReportFormat::Compact => Ok(compact::format_compact(report)),
        ReportFormat::Json => json::format_json(report),
        ReportFormat::Sarif => sarif::format_sarif(report),
    }
}
