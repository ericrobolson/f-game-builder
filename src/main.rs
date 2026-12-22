//! Initialize the project layout and report validation errors on standard error.

use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::Path,
    process::ExitCode,
};

#[macro_use]
mod macros;

pub mod compiler;
mod dsl;

const PROJECT_DIR: &str = "_f-game-builder/";
const SYSTEMS_DIR: &str = "systems/";
const STRUCTS_DIR: &str = "structs/";
const COMPONENTS_DIR: &str = "components/";
const DISPATCH_FILE: &str = "dispatch.json";

/// Print all collected diagnostics before returning a failing exit status.
fn main() -> io::Result<ExitCode> {
    let mut project = FileStore::init()?;
    let mut stderr = io::stderr().lock();
    // Keep redirected output and captured test logs free of ANSI escapes.
    let color = stderr.is_terminal();
    for diagnostic in &project.diagnostics {
        diagnostic.write(&mut project.sources, &mut stderr, color)?;
    }
    Ok(if project.diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Creates the on-disk project layout relative to the working directory.
pub struct FileStore;
impl FileStore {
    /// Create missing folders and an empty dispatch list, then load the project.
    /// Setup failures return an I/O error. Validation errors stay on the project.
    pub fn init() -> io::Result<compiler::Project> {
        let root = Path::new(PROJECT_DIR);
        for folder in [SYSTEMS_DIR, STRUCTS_DIR, COMPONENTS_DIR] {
            fs::create_dir_all(root.join(folder))?;
        }
        // Atomic creation preserves an existing dispatch list even during concurrent starts.
        match fs::File::create_new(root.join(DISPATCH_FILE)) {
            Ok(mut file) => file.write_all(b"[]")?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        Ok(compiler::Project::load(root))
    }
}
