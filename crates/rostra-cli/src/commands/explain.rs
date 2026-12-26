//! `rostra explain <rule-id>` canonical rule documentation printer.

use rostra_gate::{ReportFormat, lookup_rule};

use crate::cli::ExplainArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: ExplainArgs) -> Result<CliExit, CliError> {
    let entry = lookup_rule(&args.rule_id)
        .ok_or_else(|| CliError::input(format!("unknown rule id '{}'", args.rule_id)))?;

    match args.format.into() {
        ReportFormat::Json => {
            println!("{}", serde_json::to_string_pretty(entry)?);
        }
        ReportFormat::Compact | ReportFormat::Sarif => {
            println!("{} ({} / {})", entry.id, entry.category, entry.layer);
            println!(
                "severity: {}  autofixable: {}",
                entry.severity, entry.autofixable
            );
            println!("\nSummary\n-------\n{}\n", entry.summary);
            println!("Why\n---\n{}\n", entry.why);
            println!(
                "Implement & Fix\n---------------\n{}\n",
                entry.implement_and_fix
            );
            println!("Do NOT\n------\n{}", entry.do_not);
        }
    }
    Ok(CliExit::Pass)
}
