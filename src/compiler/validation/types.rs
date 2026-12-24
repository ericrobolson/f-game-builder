use super::*;

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];

    // check type resolution
    for decl in ctx.structs {
        for field in &decl.fields {
            if ctx.registry.resolve_type(&field.ty.value).is_none() {
                diagnostics.push(Diagnostic::UnknownType(field.ty.clone()))
            }
        }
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
