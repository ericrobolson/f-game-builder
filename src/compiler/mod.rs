//! Discover project files, register declarations, then validate dispatch references.

mod diagnostic;
mod lowering;
mod parser;
mod registry;
mod source;
mod validation;

pub use diagnostic::Diagnostic;
use parser::ParsedDefinition;
pub use parser::{ParsedField, ParsedStruct};
pub(crate) use parser::{parse_field, parse_name};
pub use registry::{Definition, DefinitionKind, Registry};
pub use source::{Sources, Span, Spanned};

use crate::{
    COMPONENTS_DIR, DISPATCH_FILE, STRUCTS_DIR, SYSTEMS_DIR,
    compiler::parser::{ParsedComponent, ParsedSystem},
    dsl,
};
use std::{fs, path::Path};
use walkdir::WalkDir;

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
    /// Successfully registered components awaiting semantic valdiation.
    pub parsed_components: Vec<ParsedComponent>,
    /// Successfully registered systems awaiting semantic validation.
    pub parsed_systems: Vec<ParsedSystem>,
    /// System names in dispatch order, including repeated invocations.
    pub dispatch: Vec<Spanned<String>>,
}

impl Project {
    /// Scan an existing project root and collect errors across files.
    /// Inspect [`Self::diagnostics`] before using the registry to build a world.
    pub fn load(root: &Path) -> Self {
        let mut project = Self::default();
        project.load_definitions(root);
        project.load_dispatch(&root.join(DISPATCH_FILE));
        project.validate();
        project
    }

    /// Lowers the project to a DSL world if it's valid.
    pub fn lower(&self) -> Option<dsl::World> {
        if !self.diagnostics.is_empty() {
            return None;
        }
        Some(lowering::lower(self))
    }

    /// Scan definition folders in stable order so duplicate reports always
    /// point to the same first declaration.
    fn load_definitions(&mut self, root: &Path) {
        for (folder, kind) in [
            (SYSTEMS_DIR, DefinitionKind::System),
            (COMPONENTS_DIR, DefinitionKind::Component),
            (STRUCTS_DIR, DefinitionKind::Struct),
        ] {
            self.load_definition_dir(&root.join(folder), kind);
        }
    }

    /// Index a single namespace for edits without requiring all references to resolve.
    pub(crate) fn load_definition_dir(&mut self, dir: &Path, kind: DefinitionKind) {
        for entry in WalkDir::new(dir).sort_by_file_name() {
            match entry {
                Ok(file) if file.file_type().is_file() => {
                    self.load_definition_file(kind, file.path());
                }
                Ok(_) => {}
                Err(error) => self.diagnostics.push(Diagnostic::SourceError {
                    path: error.path().unwrap_or(dir).to_owned(),
                    message: error.to_string(),
                }),
            }
        }
    }

    /// Register declarations and cache the source even when parsing fails.
    fn load_definition_file(&mut self, kind: DefinitionKind, path: &Path) {
        let Some(text) = self.read(path) else { return };
        match parser::parse(kind, path, &text) {
            Ok(definitions) => {
                for definition in definitions {
                    match definition {
                        ParsedDefinition::Struct(decl) => {
                            match self.registry.register(kind, decl.name.clone()) {
                                Ok(()) => self.parsed_structs.push(decl),
                                Err(error) => self.diagnostics.push(error),
                            }
                        }
                        ParsedDefinition::Component(decl) => {
                            match self.registry.register(kind, decl.name.clone()) {
                                Ok(()) => self.parsed_components.push(decl),
                                Err(error) => self.diagnostics.push(error),
                            }
                        }
                        ParsedDefinition::System(decl) => {
                            match self.registry.register(kind, decl.name.clone()) {
                                Ok(()) => self.parsed_systems.push(decl),
                                Err(error) => self.diagnostics.push(error),
                            }
                        }
                    }
                }
            }
            Err(errors) => {
                for error in errors {
                    self.diagnostics.push(Diagnostic::InvalidSyntax {
                        message: error.to_string(),
                        span: (path.to_owned(), error.span().into_range()),
                    });
                }
            }
        }
        self.sources.insert(path.to_owned(), text);
    }

    /// Only publish a complete dispatch list. Other passes still run on a parse error.
    fn load_dispatch(&mut self, path: &Path) {
        let Some(text) = self.read(path) else { return };
        match parser::parse_dispatch(path, &text) {
            Ok(entries) => self.dispatch = entries,
            Err(error) => self.diagnostics.push(Diagnostic::SourceError {
                path: path.to_owned(),
                message: format!("Expected a JSON array of system names: {error}"),
            }),
        }
        self.sources.insert(path.to_owned(), text);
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

    fn validation_context(&self) -> validation::ValidationContext<'_> {
        validation::ValidationContext {
            registry: &self.registry,
            components: &self.parsed_components,
            structs: &self.parsed_structs,
            dispatch: &self.dispatch,
            systems: &self.parsed_systems,
        }
    }

    fn validate(&mut self) {
        let diagnostics = validation::validate(&self.validation_context());
        self.diagnostics.extend(diagnostics);
    }
}

#[cfg(test)]
mod tests;
