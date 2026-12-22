//! Translate source files into declarations for the registry.

use super::{Definition, DefinitionKind};
use std::path::Path;

/// Placeholder until the DSL syntax is defined. Return spans over names only.
/// The stub yields no declarations, so every dispatch name is currently unresolved.
pub fn parse(_kind: DefinitionKind, _path: &Path, _text: &str) -> Vec<Definition> {
    Vec::new()
}
