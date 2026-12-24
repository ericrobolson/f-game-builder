#[macro_use]
mod macros;

mod cli;
pub mod compiler;
mod dsl;

use clap::{CommandFactory, Parser};
use std::{io, path::Path, process::ExitCode};

const PROJECT_DIR: &str = "_f-game-builder/";
const SYSTEMS_DIR: &str = "systems/";
const STRUCTS_DIR: &str = "structs/";
const COMPONENTS_DIR: &str = "components/";
const DISPATCH_FILE: &str = "dispatch.json";

/// Parse and dispatch CLI commands.
fn main() -> io::Result<ExitCode> {
    let cli = cli::Cli::parse();
    let root = Path::new(PROJECT_DIR);

    match cli.command {
        Some(cli::Command::Init) => {
            cli::init::run(root)?;
            println!("Initialized project at {}", root.display());
            Ok(ExitCode::SUCCESS)
        }
        Some(cli::Command::Check) => cli::check::run(root),
        Some(cli::Command::Inspect(command)) => cli::inspect::run(root, command),

        Some(cli::Command::Add(command)) => cli::add::run(root, command),
        Some(cli::Command::Schedule { system_id }) => cli::schedule::run(root, &system_id),
        Some(command) => {
            eprintln!("Command {command:?} is not implemented yet.");
            Ok(ExitCode::FAILURE)
        }

        None => {
            cli::Cli::command().print_long_help()?;
            println!();
            Ok(ExitCode::SUCCESS)
        }
    }
}
