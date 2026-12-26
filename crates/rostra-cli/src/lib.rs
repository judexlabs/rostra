//! Library entry point for the Rostra CLI, workspace sandbox, and local stdio MCP server.

pub mod assets;
pub mod cli;
pub mod commands;
pub mod error;
pub mod mcp;
pub mod metrics_bridge;
pub mod sandbox;

use clap::Parser;

use crate::cli::Cli;
use crate::error::CliExit;

/// Parse process arguments, execute the selected subcommand, and return its exit code (`0`/`1`/`2`).
pub fn run_cli() -> CliExit {
    let cli = Cli::parse();
    match commands::dispatch(cli.command) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            err.exit_code()
        }
    }
}
