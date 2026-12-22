use std::{collections::HashSet, path::PathBuf};

use crate::dsl::*;

#[macro_use]
mod macros;

mod dsl;

fn main() {
    println!("Hello, world!");
    FileStore::init();
}

const PROJECT_DIR: &'static str = "_f-game-builder/";
const SYSTEMS_DIR: &'static str = "systems/";
const STRUCTS_DIR: &'static str = "structs/";
const COMPONENTS_DIR: &'static str = "components/";
const DISPATCH_FILE: &'static str = "dispatch.json";

pub struct FileStore;
impl FileStore {
    fn project_dir() -> PathBuf {
        PROJECT_DIR.into()
    }

    pub fn init() {
        vec![SYSTEMS_DIR, STRUCTS_DIR, COMPONENTS_DIR]
            .iter()
            .for_each(|p| std::fs::create_dir_all(Self::project_dir().join(p)).unwrap());

        let dispatch_file = Self::project_dir().join(DISPATCH_FILE);
        if !dispatch_file.exists() {
            let contents: Vec<String> = vec![];
            std::fs::write(dispatch_file, serde_json::to_string(&contents).unwrap()).unwrap();
        }

        // Now verify things load properly
        let systems = Self::systems();
        let components = Self::components();
        let structs = Self::structs();
    }

    /// Returns all systems for the project.
    pub fn systems() -> HashSet<System> {
        let folder = Self::project_dir().join(SYSTEMS_DIR);
        todo!("Return err if duplicate ones exist");
        todo!("Parse out systems");
    }

    /// Returns all components for the project.
    pub fn components() -> HashSet<Component> {
        let folder = Self::project_dir().join(COMPONENTS_DIR);
        todo!("Return err if duplicate ones exist");
        todo!("Parse out components")
    }

    /// Returns all components for the project.
    pub fn structs() -> HashSet<Struct> {
        let folder = Self::project_dir().join(STRUCTS_DIR);
        todo!("Return err if duplicate ones exist");
        todo!("Parse out structs")
    }
}
