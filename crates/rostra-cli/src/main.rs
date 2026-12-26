use std::process::ExitCode;

fn main() -> ExitCode {
    rostra_cli::run_cli().into_process_code()
}
