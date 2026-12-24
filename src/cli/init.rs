use crate::{COMPONENTS_DIR, DISPATCH_FILE, STRUCTS_DIR, SYSTEMS_DIR};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub fn run(root: &Path) -> io::Result<()> {
    for folder in [SYSTEMS_DIR, STRUCTS_DIR, COMPONENTS_DIR] {
        fs::create_dir_all(root.join(folder))?;
    }

    match fs::File::create_new(root.join(DISPATCH_FILE)) {
        Ok(mut file) => file.write_all(b"[]")?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }

    Ok(())
}
