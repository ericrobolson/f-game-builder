pub mod add;
pub mod check;
pub mod init;
pub mod inspect;
pub mod schedule;

use crate::compiler::{DefinitionKind, Project, Registry, parse_name};
use clap::{Parser, Subcommand};
use std::io::{self, IsTerminal};
use std::path::Path;

/// Build and inspect declarative game projects.
#[derive(Debug, Parser)]
#[command(name = "fgb", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Available project commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize a new project.
    Init,
    /// Validate project files.
    Check,
    /// Compile the project.
    Build,
    /// Inspect compiled definitions or execution schedules.
    #[command(subcommand)]
    Inspect(InspectCommand),
    /// Add a new definition.
    #[command(subcommand)]
    Add(add::AddCommand),
    /// Append a system to the dispatch file.
    Schedule {
        /// Declared system name, as used in dispatch.json.
        #[arg(value_parser = parse_name)]
        system_id: String,
    },
}

/// Available project inspection commands.
#[derive(Debug, Subcommand)]
pub enum InspectCommand {
    /// List registered structs, components, and systems.
    Definitions,

    /// Display parallel execution batches.
    Schedule,
}

/// Render compiler diagnostics to stderr, respecting terminal colors.
pub fn report_diagnostics(project: &mut Project) -> io::Result<()> {
    let mut stderr = io::stderr().lock();
    let color = stderr.is_terminal();

    for diagnostic in &project.diagnostics {
        diagnostic.write(&mut project.sources, &mut stderr, color)?;
    }

    Ok(())
}

/// Load and validate an existing project without modifying its files.
fn load_project(root: &Path) -> io::Result<Option<Project>> {
    if !root.try_exists()? {
        eprintln!("Error: No fgb project found.");
        eprintln!("Help: Run `fgb init` to initialize a project.");
        return Ok(None);
    }

    let mut project = Project::load(root);

    report_diagnostics(&mut project)?;

    if !project.diagnostics.is_empty() {
        return Ok(None);
    }

    Ok(Some(project))
}

/// Edits can fix unresolved references. Only require a complete index of the
/// namespace being edited, so an unreadable file cannot hide a duplicate.
fn registry_for_edit(
    root: &Path,
    folder: &str,
    kind: DefinitionKind,
) -> io::Result<Option<Registry>> {
    let directory = root.join(folder);
    if !directory.is_dir() || !root.join(crate::DISPATCH_FILE).is_file() {
        eprintln!("Error: No initialized fgb project found. Run `fgb init` first.");
        return Ok(None);
    }
    let mut project = Project::default();
    project.load_definition_dir(&directory, kind);
    if !project.diagnostics.is_empty() {
        report_diagnostics(&mut project)?;
        return Ok(None);
    }
    Ok(Some(project.registry))
}
