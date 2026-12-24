mod cycles;
mod dispatch;
mod fields;
mod types;

use super::*;

pub struct ValidationContext<'a> {
    pub dispatch: &'a [Spanned<String>],
    pub registry: &'a Registry,
    pub structs: &'a [ParsedStruct],
}

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];

    diagnostics.extend(dispatch::validate(ctx));
    diagnostics.extend(types::validate(ctx));
    diagnostics.extend(fields::validate(ctx));
    diagnostics.extend(cycles::validate(ctx));

    diagnostics
}

/// Build validation inputs in memory without running any of the passes.
#[cfg(test)]
fn struct_fixture(text: &str) -> Project {
    let mut project = Project::default();
    let kind = DefinitionKind::Struct;
    for def in parser::parse(kind, Path::new("test.fg"), text).unwrap() {
        let ParsedDefinition::Struct(decl) = def;
        project.registry.register(kind, decl.name.clone()).unwrap();
        project.parsed_structs.push(decl);
    }
    project
}
