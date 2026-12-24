use super::*;

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];

    // check type resolution
    for field in ctx.field_groups().flatten() {
        let ty = &field.ty;

        // Built in types + registered structs are valid.
        if ctx.registry.resolve_type(&ty.value).is_some() {
            continue;
        }

        // A known component deserves a more specific diagnostic.
        if let Some(component) = ctx.registry.get(DefinitionKind::Component, &ty.value) {
            diagnostics.push(Diagnostic::ComponentAsFieldType {
                reference: ty.clone(),
                declaration: component.span.clone(),
            });
            continue;
        }

        diagnostics.push(Diagnostic::UnknownType(field.ty.clone()));
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_unknown_types_in_order_and_accepts_forward_references() {
        let project = struct_fixture("struct A { B b; Missing x; i32 y; Other z; }; struct B {};");
        let errors = validate(&project.validation_context());
        let fields = &project.parsed_structs[0].fields;
        let [
            Diagnostic::UnknownType(first),
            Diagnostic::UnknownType(second),
        ] = errors.as_slice()
        else {
            panic!("{errors:?}");
        };
        assert_eq!(first, &fields[1].ty);
        assert_eq!(second, &fields[3].ty);
    }
}
