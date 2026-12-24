use super::{DefinitionKind, Diagnostic, ValidationContext};

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    // Verify that all dispatches use valid systems
    ctx.dispatch
        .iter()
        .filter(|entry| {
            ctx.registry
                .get(DefinitionKind::System, &entry.value)
                .is_none()
        })
        .cloned()
        .map(Diagnostic::UnknownSystem)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{Registry, Spanned, parser};
    use std::path::Path;

    #[test]
    fn only_registered_systems_resolve_and_repeated_calls_keep_their_spans() {
        let mut registry = Registry::default();
        for (kind, name) in [
            (DefinitionKind::System, "Move"),
            (DefinitionKind::Component, "Health"),
            (DefinitionKind::Struct, "Vec2"),
        ] {
            registry
                .register(
                    kind,
                    Spanned {
                        value: name.into(),
                        span: ("test.fg".into(), 0..name.len()),
                    },
                )
                .unwrap();
        }
        let dispatch = parser::parse_dispatch(
            Path::new("dispatch.json"),
            r#"["M\u006fve","Health","Move","Vec2","Health"]"#,
        )
        .unwrap();
        let errors = validate(&ValidationContext {
            registry: &registry,
            components: &[],
            structs: &[],
            dispatch: &dispatch,
            systems: &[],
        });
        let unknown: Vec<_> = errors
            .iter()
            .map(|error| {
                let Diagnostic::UnknownSystem(entry) = error else {
                    panic!("{error:?}")
                };
                entry
            })
            .collect();
        assert_eq!(unknown, [&dispatch[1], &dispatch[3], &dispatch[4]]);
    }
}
