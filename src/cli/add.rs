//! Generate one new declaration without overwriting existing source files.
use crate::{
    COMPONENTS_DIR, STRUCTS_DIR, SYSTEMS_DIR,
    compiler::{DefinitionKind, ParsedField, parse_field, parse_name},
};
use clap::{Args, Subcommand};
use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

#[derive(Debug, Subcommand)]
pub enum AddCommand {
    /// Create a data-only component.
    Component(RecordArgs),
    /// Create a reusable struct.
    Struct(RecordArgs),
    /// Create a system without scheduling it.
    System(SystemArgs),
}

#[derive(Debug, Args)]
pub struct RecordArgs {
    #[arg(value_parser = parse_name)]
    name: String,
    /// Repeat for each field, e.g. -f "i32 health".
    #[arg(short, long = "field", value_name = "TYPE NAME", value_parser = parse_field)]
    fields: Vec<ParsedField>,
}

#[derive(Debug, Args)]
pub struct SystemArgs {
    #[arg(value_parser = parse_name)]
    name: String,
    /// Component names separated by commas.
    #[arg(short, long, value_delimiter = ',', value_parser = parse_name)]
    reads: Vec<String>,
    /// Component names separated by commas. Write access includes reading.
    #[arg(short, long, value_delimiter = ',', value_parser = parse_name)]
    writes: Vec<String>,
    /// Human-readable description of the system.
    #[arg(short, long)]
    description: Option<String>,
}

/// Validate local constraints while allowing references to future declarations.
fn record_body(args: &RecordArgs) -> Result<String, String> {
    let mut seen = HashSet::new();
    let mut body = String::new();
    for field in &args.fields {
        let name = &field.name.value;
        if !seen.insert(name) {
            return Err(format!("Duplicate field `{name}`"));
        }
        body.push_str(&format!("    {} {name};\n", field.ty.value));
    }
    Ok(body)
}

fn system_body(args: &SystemArgs) -> Result<String, String> {
    let mut seen = HashSet::new();
    let mut body = String::new();
    for (clause, names) in [("reads", &args.reads), ("writes", &args.writes)] {
        for name in names {
            if !seen.insert(name) {
                return Err(format!(
                    "Duplicate or conflicting component access `{name}`"
                ));
            }
        }
        if !names.is_empty() {
            body.push_str(&format!("    {clause} [{}];\n", names.join(", ")));
        }
    }
    if let Some(description) = &args.description {
        // The DSL uses JSON string escaping, including quotes and newlines.
        let literal = serde_json::to_string(description).expect("strings serialize to JSON");
        body.push_str(&format!("    description {literal};\n"));
    }
    Ok(body)
}

pub fn run(root: &Path, command: AddCommand) -> io::Result<ExitCode> {
    let (kind, folder, keyword, name, body) = match &command {
        AddCommand::Component(args) => (
            DefinitionKind::Component,
            COMPONENTS_DIR,
            "component",
            &args.name,
            record_body(args),
        ),
        AddCommand::Struct(args) => (
            DefinitionKind::Struct,
            STRUCTS_DIR,
            "struct",
            &args.name,
            record_body(args),
        ),
        AddCommand::System(args) => (
            DefinitionKind::System,
            SYSTEMS_DIR,
            "system",
            &args.name,
            system_body(args),
        ),
    };
    let body = match body {
        Ok(body) => body,
        Err(message) => {
            eprintln!("Error: {message}");
            return Ok(ExitCode::FAILURE);
        }
    };
    let Some(registry) = super::registry_for_edit(root, folder, kind)? else {
        return Ok(ExitCode::FAILURE);
    };
    if let Some(existing) = registry.get(kind, name) {
        eprintln!(
            "Error: {keyword} `{name}` already exists in {}",
            existing.span.0.display()
        );
        return Ok(ExitCode::FAILURE);
    }

    let path = root.join(folder).join(format!("{name}.fg"));
    let source = format!("{keyword} {name} {{\n{body}}};\n");
    // An unrelated file may occupy this path even when the name is available.
    match fs::File::create_new(&path) {
        Ok(mut file) => file.write_all(source.as_bytes())?,
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            eprintln!("Error: {} already exists", path.display());
            return Ok(ExitCode::FAILURE);
        }
        Err(err) => return Err(err),
    }
    println!("Created {}", path.display());
    Ok(ExitCode::SUCCESS)
}
