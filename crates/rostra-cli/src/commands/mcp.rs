//! `rostra mcp` placeholder (local stdio MCP server lands in Task 10).

use crate::cli::McpArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: McpArgs) -> Result<CliExit, CliError> {
    let ws = args
        .workspace
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ".".to_owned());
    Err(CliError::input(format!(
        "MCP server implemented in Task 10 (workspace='{ws}')"
    )))
}
