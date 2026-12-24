use super::InspectCommand;
use crate::compiler::Project;
use std::{io, path::Path, process::ExitCode};

/// Load the project and execute the requested inspection.
pub fn run(root: &Path, command: InspectCommand) -> io::Result<ExitCode> {
    let Some(project) = super::load_project(root)? else {
        return Ok(ExitCode::FAILURE);
    };

    match command {
        InspectCommand::Definitions => definitions(&project),
        InspectCommand::Schedule => match project.lower() {
            Some(world) => {
                let batches = world.parallelized_dispatches();
                println!("Execution schedule ({} batches)", batches.len());
                for dispatch in batches {
                    let mut names = String::new();
                    for system in dispatch.systems() {
                        let name = match project.registry.system(system) {
                            Some(s) => s,
                            None => continue,
                        };

                        names.push_str(&name.value);
                        names.push(' ');
                    }
                    println!("  [ {names}]");
                }
            }
            None => {
                // Got errors, so return them.
                super::check::run(root)?;
            }
        },
    }

    Ok(ExitCode::SUCCESS)
}

/// Display registered definitions grouped by kind.
fn definitions(project: &Project) {
    print_group(
        "Structs",
        project.parsed_structs.iter().map(|d| d.name.value.as_str()),
    );

    print_group(
        "Components",
        project
            .parsed_components
            .iter()
            .map(|d| d.name.value.as_str()),
    );

    print_group(
        "Systems",
        project.parsed_systems.iter().map(|d| d.name.value.as_str()),
    );
}

/// Display a group of definition names in alphabetical order.
fn print_group<'a>(title: &str, names: impl Iterator<Item = &'a str>) {
    let mut names: Vec<_> = names.collect();
    names.sort_unstable();

    println!("{title} ({})", names.len());

    for name in names {
        println!("  {name}");
    }

    println!();
}
