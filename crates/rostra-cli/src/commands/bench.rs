//! `rostra bench` placeholder (offline BYO-Agent benchmark scorer lands in Task 11).

use crate::cli::BenchArgs;
use crate::error::{CliError, CliExit};

pub fn run(args: BenchArgs) -> Result<CliExit, CliError> {
    let payload = serde_json::json!({
        "status": "placeholder",
        "suite": args.suite,
        "ablation": args.ablation,
        "out": args.out.as_ref().map(|p| p.display().to_string()),
        "message": "Full deterministic benchmark scorer is implemented in Task 11.",
    });
    println!("{}", serde_json::to_string_pretty(&payload)?);
    Ok(CliExit::Pass)
}
