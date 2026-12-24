use std::{io, path::Path, process::ExitCode};

/// Validate an existing project.
pub fn run(root: &Path) -> io::Result<ExitCode> {
    match super::load_project(root)? {
        Some(_) => Ok(ExitCode::SUCCESS),
        None => Ok(ExitCode::FAILURE),
    }
}
