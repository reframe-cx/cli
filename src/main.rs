use std::process::ExitCode;

use clap::Parser;
use reframe_cli::cli::Cli;
use reframe_cli::commands::dispatch;
use reframe_cli::error::{AppError, print_error};
use reframe_cli::output::OutputFormat;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let effective_output = cli.effective_output();
    let no_color = cli.no_color || std::env::var_os("NO_COLOR").is_some();

    match dispatch(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let code = err.exit_code();
            print_error(&err, effective_output == OutputFormat::Json, no_color);
            ExitCode::from(code)
        }
    }
}

#[allow(dead_code)]
fn _assert_send_error(_: AppError) {}
