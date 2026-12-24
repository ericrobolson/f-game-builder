mod cycles;
mod dispatch;
mod fields;
mod systems;
mod types;

use crate::compiler::parser::ParsedSystem;

use super::*;

pub struct ValidationContext<'a> {
    pub dispatch: &'a [Spanned<String>],
    pub registry: &'a Registry,
    pub structs: &'a [ParsedStruct],
    pub components: &'a [ParsedComponent],
    pub systems: &'a [ParsedSystem],
}

impl ValidationContext<'_> {
    /// Returns the field groups of each component + struct
    pub fn field_groups(&self) -> impl Iterator<Item = &[ParsedField]> {
        self.structs
            .iter()
            .map(|decl| decl.fields.as_slice())
            .chain(self.components.iter().map(|decl| decl.fields.as_slice()))
    }
}

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];

    diagnostics.extend(dispatch::validate(ctx));
    diagnostics.extend(types::validate(ctx));
    diagnostics.extend(fields::validate(ctx));
    diagnostics.extend(cycles::validate(ctx));
    diagnostics.extend(systems::validate(ctx));

    diagnostics
}

/// Build validation inputs in memory without running any of the passes.
#[cfg(test)]
fn struct_fixture(text: &str) -> Project {
    let mut project = Project::default();
    let kind = DefinitionKind::Struct;
    for def in parser::parse(kind, Path::new("test.fg"), text).unwrap() {
        match def {
            ParsedDefinition::Struct(decl) => {
                project.registry.register(kind, decl.name.clone()).unwrap();
                project.parsed_structs.push(decl);
            }
            ParsedDefinition::Component(decl) => {
                project.registry.register(kind, decl.name.clone()).unwrap();
                project.parsed_components.push(decl);
            }
            ParsedDefinition::System(decl) => {
                project.registry.register(kind, decl.name.clone()).unwrap();
                project.parsed_systems.push(decl);
            }
        }
    }
    project
}
