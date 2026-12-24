//! Render compiler errors using the source snapshots from the same project load.

use super::{DefinitionKind, Sources, Span, Spanned};
use ariadne::{Color, Config, IndexType, Label, Report, ReportKind};
use std::{
    io::{self, Write},
    path::PathBuf,
};

/// A validation or loading error that can be rendered after the scan finishes.
#[derive(Debug)]
pub enum Diagnostic {
    /// E001 links a later declaration to the first one in its namespace.
    DuplicateDefinition {
        kind: DefinitionKind,
        name: String,
        original: Span,
        duplicate: Span,
    },
    /// E003 marks a dispatch entry with no registered system.
    UnknownSystem(Spanned<String>),
    /// E004 reports an unresolved type reference.
    UnknownType(Spanned<String>),
    /// E005 duplicate fields in a struct or component.
    DuplicateField {
        original: Span,
        duplicate: Spanned<String>,
    },
    /// E007 reports a recursive by-value struct cycle.
    RecursiveStruct {
        /// The reference that completes the cycle.
        closing: Spanned<String>,
        /// The preceding references in traversal order.
        via: Vec<Spanned<String>>,
    },
    /// E009 reports invalid DSL syntax.
    InvalidSyntax { span: Span, message: String },
    /// E010 reports a traversal, file read, or JSON error at a path.
    SourceError {
        /// File or directory involved in the failure.
        path: PathBuf,
        /// Underlying error with any available line and column information.
        message: String,
    },
    /// E011 reports a component used as a field type.
    ComponentAsFieldType {
        /// The invalid field type reference.
        reference: Spanned<String>,
        /// Where the component was originally declared.
        declaration: Span,
    },
    /// E012 reports an unknown component referenced by a system.
    UnknownComponent(Spanned<String>),
    /// E013 reports a repeated component within an access list.
    DuplicateComponentAccess {
        /// The first reference to the component.
        original: Span,
        /// The repeated component reference.
        duplicate: Spanned<String>,
    },
    /// E014 reports a component declared for both reading and writing.
    ConflictingComponentAccess {
        /// The explicit read reference.
        read: Spanned<String>,
        /// The write reference, which already implies read access.
        write: Span,
    },
    /// E015 reports a repeated clause within a system declaration.
    DuplicateSystemClause {
        /// The repeated keyword: reads, writes, or description.
        clause: &'static str,
        /// The first occurrence of the clause.
        original: Span,
        /// The repeated occurrence.
        duplicate: Span,
    },
}

impl Diagnostic {
    /// Write one diagnostic to a terminal or buffer. The caller supplies the
    /// source cache for all referenced spans and controls ANSI color output.
    pub fn write(&self, sources: &mut Sources, mut out: impl Write, color: bool) -> io::Result<()> {
        // Parser offsets count UTF-8 bytes, including bytes in multibyte characters.
        let config = Config::default()
            .with_index_type(IndexType::Byte)
            .with_color(color);
        match self {
            Self::UnknownSystem(system) => Report::build(ReportKind::Error, system.span.clone())
                .with_config(config)
                .with_code("E003")
                .with_message(format!("Unknown system `{}`", system.value))
                .with_label(
                    Label::new(system.span.clone())
                        .with_color(Color::Red)
                        .with_message("No system with this name was defined"),
                )
                .with_help("Check the spelling or remove this dispatch entry.")
                .finish()
                .write(sources, out),
            Self::SourceError { path, message } => {
                // A failed read may leave no source text for Ariadne to highlight.
                writeln!(out, "Error [E010]: {}: {message}", path.display())
            }
            Self::DuplicateDefinition {
                kind,
                name,
                original,
                duplicate,
            } => {
                let noun = match kind {
                    DefinitionKind::System => "system",
                    DefinitionKind::Component => "component",
                    DefinitionKind::Struct => "struct",
                };
                // Anchor the report at the new declaration and show the original for context.
                Report::build(ReportKind::Error, duplicate.clone())
                    .with_config(config)
                    .with_code("E001")
                    .with_message(format!("Duplicate {noun} `{name}`"))
                    .with_label(
                        Label::new(original.clone())
                            .with_color(Color::Blue)
                            .with_message("First defined here"),
                    )
                    .with_label(
                        Label::new(duplicate.clone())
                            .with_color(Color::Red)
                            .with_message("Duplicate definition"),
                    )
                    .with_help(format!("Rename or remove one of these {noun} definitions."))
                    .finish()
                    .write(sources, out)
            }
            Diagnostic::InvalidSyntax { span, message } => {
                Report::build(ReportKind::Error, span.clone())
                    .with_config(config)
                    .with_code("E009")
                    .with_message("Syntax error")
                    .with_label(
                        Label::new(span.clone())
                            .with_color(Color::Red)
                            .with_message(message),
                    )
                    .finish()
                    .write(sources, out)
            }
            Diagnostic::DuplicateField {
                original,
                duplicate,
            } => Report::build(ReportKind::Error, duplicate.span.clone())
                .with_config(config)
                .with_code("E005")
                .with_message(format!("Duplicate field `{}`", duplicate.value))
                .with_label(
                    Label::new(original.clone())
                        .with_color(Color::Blue)
                        .with_message("First declared here"),
                )
                .with_label(
                    Label::new(duplicate.span.clone())
                        .with_color(Color::Red)
                        .with_message("Repeated in this declaration"),
                )
                .finish()
                .write(sources, out),
            Diagnostic::UnknownType(ty) => Report::build(ReportKind::Error, ty.span.clone())
                .with_config(config)
                .with_code("E004")
                .with_message(format!("Unknown type `{}`", ty.value))
                .with_label(
                    Label::new(ty.span.clone())
                        .with_color(Color::Red)
                        .with_message("Expected a built-in type or a declared struct"),
                )
                .finish()
                .write(sources, out),
            Diagnostic::RecursiveStruct { closing, via } => {
                let mut chain = closing.value.clone();

                let mut report = Report::build(ReportKind::Error, closing.span.clone())
                    .with_config(config)
                    .with_code("E007");

                // Highlight every field participating in the cycle.
                for edge in via.iter().chain([closing]) {
                    chain.push_str(" -> ");
                    chain.push_str(&edge.value);

                    report = report.with_label(
                        Label::new(edge.span.clone())
                            .with_color(Color::Red)
                            .with_message(format!("Contains `{}` by value", edge.value)),
                    );
                }

                report
                    .with_message(format!("Recursive struct: {chain}"))
                    .with_help("Remove or change a field to break the cycle.")
                    .finish()
                    .write(sources, out)
            }
            Diagnostic::ComponentAsFieldType {
                reference,
                declaration,
            } => Report::build(ReportKind::Error, reference.span.clone())
                .with_config(config)
                .with_code("E011")
                .with_message(format!(
                    "Component `{}` cannot be used as a field type",
                    reference.value
                ))
                .with_label(
                    Label::new(reference.span.clone())
                        .with_color(Color::Red)
                        .with_message("Components cannot be embedded as fields"),
                )
                .with_label(
                    Label::new(declaration.clone())
                        .with_color(Color::Blue)
                        .with_message("Component declared here"),
                )
                .with_help("Use a struct for shared data or EntityId to reference another entity.")
                .finish()
                .write(sources, out),
            Diagnostic::UnknownComponent(component) => {
                Report::build(ReportKind::Error, component.span.clone())
                    .with_config(config)
                    .with_code("E012")
                    .with_message(format!("Unknown component `{}`", component.value))
                    .with_label(
                        Label::new(component.span.clone())
                            .with_color(Color::Red)
                            .with_message("No component with this name was defined"),
                    )
                    .with_help("Check the spelling or declare the missing component.")
                    .finish()
                    .write(sources, out)
            }
            Diagnostic::DuplicateComponentAccess {
                original,
                duplicate,
            } => Report::build(ReportKind::Error, duplicate.span.clone())
                .with_config(config)
                .with_code("E013")
                .with_message(format!("Duplicate component access `{}`", duplicate.value))
                .with_label(
                    Label::new(original.clone())
                        .with_color(Color::Blue)
                        .with_message("First referenced here"),
                )
                .with_label(
                    Label::new(duplicate.span.clone())
                        .with_color(Color::Red)
                        .with_message("Repeated reference"),
                )
                .with_help("Remove the repeated component from the access list.")
                .finish()
                .write(sources, out),
            Diagnostic::ConflictingComponentAccess { read, write } => Report::build(
                ReportKind::Error,
                read.span.clone(),
            )
            .with_config(config)
            .with_code("E014")
            .with_message(format!("Conflicting component access `{}`", read.value))
            .with_label(
                Label::new(read.span.clone())
                    .with_color(Color::Red)
                    .with_message("Read access declared here"),
            )
            .with_label(
                Label::new(write.clone())
                    .with_color(Color::Blue)
                    .with_message("Write access declared here"),
            )
            .with_help(
                "Write access already permits reading. Remove this component from the reads list.",
            )
            .finish()
            .write(sources, out),
            Diagnostic::DuplicateSystemClause {
                clause,
                original,
                duplicate,
            } => Report::build(ReportKind::Error, duplicate.clone())
                .with_config(config)
                .with_code("E015")
                .with_message(format!("Duplicate system clause `{clause}`"))
                .with_label(
                    Label::new(original.clone())
                        .with_color(Color::Blue)
                        .with_message("First declared here"),
                )
                .with_label(
                    Label::new(duplicate.clone())
                        .with_color(Color::Red)
                        .with_message("Repeated declaration"),
                )
                .with_help(format!("A system may contain only one `{clause}` clause."))
                .finish()
                .write(sources, out),
        }
    }
}
