//! Append one invocation to the project's ordered dispatch list.
use crate::{DISPATCH_FILE, SYSTEMS_DIR, compiler::DefinitionKind};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

pub fn run(root: &Path, name: &str) -> io::Result<ExitCode> {
    let Some(registry) = super::registry_for_edit(root, SYSTEMS_DIR, DefinitionKind::System)?
    else {
        return Ok(ExitCode::FAILURE);
    };
    if registry.get(DefinitionKind::System, name).is_none() {
        eprintln!("Error: Unknown system `{name}`");
        return Ok(ExitCode::FAILURE);
    }

    // Reserve the staging file before reading so concurrent appends cannot
    // silently overwrite each other. Never truncate the original dispatch file.
    let path = root.join(DISPATCH_FILE);
    let pending = root.join(".dispatch.json.tmp");
    let mut file = fs::File::create_new(&pending)?;
    let result = (|| -> io::Result<()> {
        let mut entries: Vec<String> =
            serde_json::from_reader(fs::File::open(&path)?).map_err(|err| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid {DISPATCH_FILE}: {err}"),
                )
            })?;
        entries.push(name.to_owned());
        serde_json::to_writer_pretty(&mut file, &entries)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending, &path)
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&pending);
        eprintln!("Error: {err}");
        return Ok(ExitCode::FAILURE);
    }
    println!("Scheduled {name}");
    Ok(ExitCode::SUCCESS)
}
