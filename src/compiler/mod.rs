//! Discover project files, register declarations, then validate dispatch references.

mod diagnostic;
mod parser;
mod registry;
mod source;

pub use diagnostic::Diagnostic;
use parser::ParsedDefinition;
pub use parser::{ParsedField, ParsedStruct};
pub use registry::{Definition, DefinitionKind, Registry};
pub use source::{Sources, Span, Spanned};

use crate::{COMPONENTS_DIR, DISPATCH_FILE, STRUCTS_DIR, SYSTEMS_DIR, dsl::PrimitiveType};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};
use walkdir::WalkDir;

type Graph<'a> = HashMap<&'a str, Vec<&'a Spanned<String>>>;

/// The results of one load, including any declarations recovered before errors.
#[derive(Default)]
pub struct Project {
    /// The first declaration of each name within its namespace.
    pub registry: Registry,
    /// File snapshots used to render this load’s diagnostics.
    pub sources: Sources,
    /// Errors in discovery and validation order.
    pub diagnostics: Vec<Diagnostic>,
    /// Successfully registered structs awaiting semantic validation.
    pub parsed_structs: Vec<ParsedStruct>,
}

impl Project {
    /// Scan an existing project root and collect errors across files.
    /// Inspect [`Self::diagnostics`] before using the registry to build a world.
    pub fn load(root: &Path) -> Self {
        let mut project = Self::default();
        for (folder, kind) in [
            (SYSTEMS_DIR, DefinitionKind::System),
            (COMPONENTS_DIR, DefinitionKind::Component),
            (STRUCTS_DIR, DefinitionKind::Struct),
        ] {
            let dir = root.join(folder);
            // Stable traversal makes the first declaration reproducible across runs.
            for entry in WalkDir::new(&dir).sort_by_file_name() {
                match entry {
                    Ok(file) if file.file_type().is_file() => {
                        let path = file.path();
                        let Some(text) = project.read(path) else {
                            continue;
                        };

                        let definitions =
                            parser::parse(kind, path, &text).unwrap_or_else(|errors| {
                                for error in errors {
                                    project.diagnostics.push(Diagnostic::InvalidSyntax {
                                        message: error.to_string(),
                                        span: (path.to_owned(), error.span().into_range()),
                                    });
                                }

                                vec![]
                            });

                        for definition in definitions {
                            match definition {
                                ParsedDefinition::Struct(decl) => {
                                    match project.registry.register(kind, decl.name.clone()) {
                                        Ok(()) => project.parsed_structs.push(decl),
                                        Err(error) => project.diagnostics.push(error),
                                    }
                                }
                            }
                        }
                        project.sources.insert(path.to_owned(), text);
                    }
                    Ok(_) => {}
                    Err(error) => project.diagnostics.push(Diagnostic::SourceError {
                        path: error.path().unwrap_or(&dir).to_owned(),
                        message: error.to_string(),
                    }),
                }
            }
        }

        // Validate parsed definitions.
        project.check_duplicate_fields();

        // Type resolution
        project.check_type_resolution();

        // Check for recursive structs.
        project.check_recursive_structs();

        // Resolve references only after every definition folder has been scanned.
        let path = root.join(DISPATCH_FILE);
        if let Some(text) = project.read(&path) {
            if let Err(error) = project.check_dispatch(&path, &text) {
                project.diagnostics.push(Diagnostic::SourceError {
                    path: path.clone(),
                    message: format!("Expected a JSON array of system names: {error}"),
                });
            }
            project.sources.insert(path, text);
        }
        project
    }

    /// Record unreadable files and let the caller continue scanning.
    fn read(&mut self, path: &Path) -> Option<String> {
        fs::read_to_string(path)
            .map_err(|error| {
                self.diagnostics.push(Diagnostic::SourceError {
                    path: path.to_owned(),
                    message: error.to_string(),
                });
            })
            .ok()
    }

    /// Resolve each decoded JSON string in dispatch order. Missing systems add
    /// diagnostics and allow validation to continue. Invalid JSON or a non-string
    /// entry returns a deserialization error to the caller.
    fn check_dispatch(&mut self, path: &Path, text: &str) -> serde_json::Result<()> {
        // Borrow the original JSON tokens so escapes and repeated names retain exact spans.
        let entries: Vec<&serde_json::value::RawValue> = serde_json::from_str(text)?;
        for entry in entries {
            let raw = entry.get();
            let name: String = serde_json::from_str(raw)?;
            if self.registry.get(DefinitionKind::System, &name).is_none() {
                // Each raw token borrows from the same input buffer. Its byte offset
                // plus the token length gives the range, including any JSON escapes.
                // Exclude the two quotes when highlighting the name.
                let start = raw.as_ptr() as usize - text.as_ptr() as usize;
                self.diagnostics.push(Diagnostic::UnknownSystem(Spanned {
                    value: name,
                    span: (path.to_owned(), start + 1..start + raw.len() - 1),
                }));
            }
        }
        Ok(())
    }

    fn check_type_resolution(&mut self) {
        for decl in &self.parsed_structs {
            for field in &decl.fields {
                if self.registry.resolve_type(&field.ty.value).is_none() {
                    self.diagnostics
                        .push(Diagnostic::UnknownType(field.ty.clone()))
                }
            }
        }
    }

    fn check_duplicate_fields(&mut self) {
        use std::collections::{HashMap, hash_map::Entry};

        for decl in &self.parsed_structs {
            let mut seen = HashMap::new();

            for field in &decl.fields {
                let name = &field.name;
                match seen.entry(name.value.as_str()) {
                    Entry::Vacant(slot) => {
                        slot.insert(&name.span);
                    }
                    Entry::Occupied(occupied_entry) => {
                        self.diagnostics.push(Diagnostic::DuplicateField {
                            original: (*occupied_entry.get()).clone(),
                            duplicate: name.clone(),
                        })
                    }
                }
            }
        }
    }

    /// Builds an adjacency list of struct dependencies. Each edge retains its source.
    fn struct_dependencies(&self) -> Graph {
        let mut graph = HashMap::new();
        for decl in &self.parsed_structs {
            let mut edges = vec![];
            for field in &decl.fields {
                if let Some(PrimitiveType::Struct(_)) = self.registry.resolve_type(&field.ty.value)
                {
                    edges.push(&field.ty)
                }
            }

            graph.insert(decl.name.value.as_str(), edges);
        }

        graph
    }

    fn check_recursive_structs(&mut self) {
        let mut errors = vec![];

        for cycle in self.struct_cycles() {
            if let Some((last, rest)) = cycle.split_last() {
                errors.push(Diagnostic::RecursiveStruct {
                    closing: (**last).clone(),
                    via: rest.iter().copied().cloned().collect(),
                })
            }
        }

        self.diagnostics.extend(errors);
    }

    /// Returns recursive struct dependencies using DFS.
    fn struct_cycles(&self) -> Vec<Vec<&Spanned<String>>> {
        fn visit<'a>(
            name: &'a str,
            graph: &Graph<'a>,
            active: &mut HashMap<&'a str, usize>,
            done: &mut HashSet<&'a str>,
            path: &mut Vec<&'a Spanned<String>>,
            cycles: &mut Vec<Vec<&'a Spanned<String>>>,
        ) {
            if done.contains(name) {
                return;
            }

            active.insert(name, path.len());

            for &edge in &graph[name] {
                let next = edge.value.as_str();
                path.push(edge);

                if let Some(&start) = active.get(next) {
                    cycles.push(path[start..].to_vec());
                } else {
                    visit(next, graph, active, done, path, cycles);
                }
                path.pop();
            }

            active.remove(name);
            done.insert(name);
        }

        let graph = self.struct_dependencies();

        let mut active = HashMap::new();
        let mut done = HashSet::new();
        let mut path = vec![];
        let mut cycles = vec![];

        for decl in &self.parsed_structs {
            visit(
                &decl.name.value,
                &graph,
                &mut active,
                &mut done,
                &mut path,
                &mut cycles,
            );
        }

        cycles
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn detects_only_recursive_paths() {
        let text = r#"
            struct Root { A a; B b; };
            struct A { C c; };
            struct B { C c; };
            struct C {};

            struct X { Y y; };
            struct Y { X x; };

            struct Z { Z z; };
        "#;

        let mut project = Project::default();
        let kind = DefinitionKind::Struct;

        for def in parser::parse(kind, Path::new("test.fg"), text).unwrap() {
            let ParsedDefinition::Struct(decl) = def;

            project.registry.register(kind, decl.name.clone()).unwrap();

            project.parsed_structs.push(decl);
        }

        let cycles = project.struct_cycles();

        assert_eq!(cycles.len(), 2);

        // Indirect recursion
        assert_eq!(cycles[0].len(), 2);
        assert_eq!(cycles[0][0].value, "Y");
        assert_eq!(cycles[0][1].value, "X");

        // Direct recursion
        assert_eq!(cycles[1].len(), 1);
        assert_eq!(cycles[1][0].value, "Z");
    }

    #[test]
    fn builds_struct_dependencies() {
        let mut project = Project::default();
        let kind = DefinitionKind::Struct;

        let text = "struct A { i32 x; B b; }; struct B { A a; };";

        for def in parser::parse(kind, Path::new("test.fg"), text).unwrap() {
            let ParsedDefinition::Struct(decl) = def;

            project.registry.register(kind, decl.name.clone()).unwrap();

            project.parsed_structs.push(decl);
        }

        let graph = project.struct_dependencies();

        assert_eq!(graph["A"].len(), 1);
        assert_eq!(graph["A"][0].value, "B");
        assert_eq!(graph["B"][0].value, "A");

        // Preserve the location of the referenced type.
        assert_eq!(graph["A"][0].span.1, 18..19);
    }

    #[test]
    fn rejects_direct_recursive_struct() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());

        for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }

        fs::write(root.join(DISPATCH_FILE), "[]").unwrap();

        fs::write(
            root.join(STRUCTS_DIR).join("recursive.fg"),
            r#"
            struct A {
                A value;
            };
            "#,
        )
        .unwrap();

        let mut project = Project::load(&root);
        fs::remove_dir_all(root).unwrap();

        assert_eq!(project.diagnostics.len(), 1);

        let mut buf = Vec::new();

        project.diagnostics[0]
            .write(&mut project.sources, &mut buf, false)
            .unwrap();

        let output = String::from_utf8(buf).unwrap();

        println!("{output}");

        assert!(output.contains("E007"));
        assert!(output.contains("Recursive"));
    }

    #[test]
    fn checks_field_types_across_files() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());

        for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }

        fs::write(root.join(DISPATCH_FILE), "[]").unwrap();

        let dir = root.join(STRUCTS_DIR);

        fs::write(
            dir.join("transform.fg"),
            "struct Transform { Vec2 pos; FakeType scale; };",
        )
        .unwrap();

        fs::write(dir.join("vec2.fg"), "struct Vec2 { i32 x; i64 y; };").unwrap();

        let mut project = Project::load(&root);
        fs::remove_dir_all(root).unwrap();

        assert_eq!(project.diagnostics.len(), 1);

        let mut buf = Vec::new();

        project.diagnostics[0]
            .write(&mut project.sources, &mut buf, false)
            .unwrap();

        let output = String::from_utf8(buf).unwrap();

        println!("{output}");

        assert!(output.contains("E004"));
        assert!(output.contains("Unknown type `FakeType`"));
        assert!(output.contains("transform.fg:1:30"));
    }

    #[test]
    fn duplicate_fields_are_local_to_each_struct() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());

        for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }

        fs::write(root.join(DISPATCH_FILE), "[]").unwrap();

        fs::write(
            root.join(STRUCTS_DIR).join("math.fg"),
            "struct A { i32 x; bool x; }; struct B { i32 x; };",
        )
        .unwrap();

        let mut project = Project::load(&root);
        fs::remove_dir_all(root).unwrap();

        assert_eq!(project.diagnostics.len(), 1);

        let mut buf = Vec::new();

        project.diagnostics[0]
            .write(&mut project.sources, &mut buf, false)
            .unwrap();

        let output = String::from_utf8(buf).unwrap();

        println!("{output}");

        assert!(output.contains("E005"));
        assert!(output.contains("First declared here"));
        assert!(output.contains("math.fg:1:24"));
    }

    #[test]
    fn highlights_missing_semicolon() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());

        for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }

        fs::write(root.join(DISPATCH_FILE), "[]").unwrap();

        fs::write(
            root.join(STRUCTS_DIR).join("vec2.fg"),
            "struct Vec2 { i32 x };",
        )
        .unwrap();

        let mut project = Project::load(&root);
        fs::remove_dir_all(root).unwrap();

        assert_eq!(project.diagnostics.len(), 1);

        let mut buf = Vec::new();

        project.diagnostics[0]
            .write(&mut project.sources, &mut buf, false)
            .unwrap();

        let output = String::from_utf8(buf).unwrap();

        println!("{output}");

        assert!(output.contains("E009"));
        assert!(output.contains("vec2.fg:1:21"));
        assert!(output.contains("expected"));
    }

    #[test]
    fn dispatch_reports_missing_systems_at_their_names() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        for dir in [
            crate::SYSTEMS_DIR,
            crate::COMPONENTS_DIR,
            crate::STRUCTS_DIR,
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("dispatch.json"), r#"["Move", "Render"]"#).unwrap();
        let mut project = Project::load(&root);
        // Rendering must still work after the source files disappear.
        fs::remove_dir_all(root).unwrap();

        assert_eq!(project.diagnostics.len(), 2);
        for (error, name) in project.diagnostics.iter().zip(["Move", "Render"]) {
            let mut output = Vec::new();
            error
                .write(&mut project.sources, &mut output, false)
                .unwrap();
            let output = String::from_utf8(output).unwrap();
            assert!(
                output.contains(&format!("Unknown system `{name}`")),
                "{output}"
            );
            assert!(output.contains("dispatch.json"), "{output}");
        }
    }

    #[test]
    fn dispatch_uses_decoded_names_and_original_byte_ranges() {
        let mut project = Project::default();
        project
            .registry
            .register(
                DefinitionKind::System,
                Definition {
                    value: "Move".into(),
                    span: ("move.fg".into(), 0..4),
                },
            )
            .unwrap();
        // The escaped spelling resolves to Move. Each repeated é needs its own span.
        let text = r#"["M\u006fve","é","é","\u0041"]"#;
        project
            .check_dispatch(Path::new(DISPATCH_FILE), text)
            .unwrap();
        let errors: Vec<_> = project
            .diagnostics
            .iter()
            .map(|error| {
                let Diagnostic::UnknownSystem(name) = error else {
                    panic!("{error:?}")
                };
                (name.value.as_str(), name.span.1.clone())
            })
            .collect();
        assert_eq!(errors, [("é", 14..16), ("é", 19..21), ("A", 24..30)]);
    }

    #[test]
    fn malformed_dispatch_is_rejected() {
        // Cover wrong container types, a non-string entry, and truncated JSON.
        for text in ["{}", "[1]", "[", "null"] {
            assert!(
                Project::default()
                    .check_dispatch(Path::new(DISPATCH_FILE), text)
                    .is_err()
            );
        }
    }

    #[test]
    fn project_loads_struct_from_fg_file() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());

        for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }

        fs::write(root.join(DISPATCH_FILE), "[]").unwrap();

        fs::write(
            root.join(STRUCTS_DIR).join("vec2.fg"),
            r#"
            struct Vec2 {
                i32 x;
                i32 y;
            };
            "#,
        )
        .unwrap();

        let project = Project::load(&root);

        fs::remove_dir_all(root).unwrap();

        assert!(project.diagnostics.is_empty());

        assert!(
            project
                .registry
                .get(DefinitionKind::Struct, "Vec2")
                .is_some()
        );

        assert_eq!(project.parsed_structs.len(), 1);

        let s = &project.parsed_structs[0];

        assert_eq!(s.name.value, "Vec2");
        assert_eq!(s.fields.len(), 2);
        assert_eq!(s.fields[0].ty.value, "i32");
        assert_eq!(s.fields[0].name.value, "x");
        assert_eq!(s.fields[1].name.value, "y");
    }
}
