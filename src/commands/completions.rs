use std::io;

use clap::CommandFactory;
use clap_complete::generate;

use crate::cli::{Cli, CompletionsArgs};
use crate::error::AppError;

pub fn run(args: CompletionsArgs) -> Result<(), AppError> {
    let mut cmd = Cli::command();
    generate(args.shell, &mut cmd, "reframe", &mut io::stdout());
    Ok(())
}
