//! Subcommand handlers for all 10 `rostra` CLI commands.

pub mod bench;
mod bench_verify;
pub mod check;
pub mod explain;
pub mod export;
pub mod fix;
pub mod init;
pub mod inspect;
pub mod mcp;
pub mod render;

use crate::cli::Command;
use crate::error::{CliError, CliExit};

/// Dispatch a parsed CLI [`Command`] and return its deterministic exit status (`0`/`1`/`2`).
pub fn dispatch(command: Command) -> Result<CliExit, CliError> {
    match command {
        Command::Init(args) => init::run(args),
        Command::Check(args) => check::run(args),
        Command::Fix(args) => fix::run(args),
        Command::Inspect(args) => inspect::run(args),
        Command::Render(args) => render::run(args),
        Command::ExportModel(args) => export::run_model(args),
        Command::ExportScene(args) => export::run_scene(args),
        Command::Explain(args) => explain::run(args),
        Command::Bench(args) => bench::run(args),
        Command::Mcp(args) => mcp::run(args),
    }
}
