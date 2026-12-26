//! Pretty JSON formatter for [`GateReport`].

use crate::diagnostic::{GateError, GateReport};

pub(super) fn format_json(report: &GateReport) -> Result<String, GateError> {
    Ok(serde_json::to_string_pretty(report)?)
}
