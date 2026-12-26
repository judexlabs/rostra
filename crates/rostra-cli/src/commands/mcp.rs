//! `rostra mcp` local stdio JSON-RPC 2.0 MCP server entry point.

use crate::cli::McpArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: McpArgs) -> Result<CliExit, CliError> {
    let workspace = match args.workspace {
        Some(path) => path,
        None => std::env::current_dir().map_err(|e| CliError::io(".", e))?,
    };
    crate::mcp::run_stdio_mcp(&workspace)
}
