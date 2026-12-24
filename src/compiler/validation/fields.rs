use super::*;
use std::collections::{HashMap, hash_map::Entry};

pub fn validate(ctx: &ValidationContext) -> Vec<Diagnostic> {
    let mut diagnostics = vec![];

    for fields in ctx.field_groups() {
        let mut seen = HashMap::new();
        for field in fields {
            let name = &field.name;
            match seen.entry(name.value.as_str()) {
                Entry::Vacant(slot) => {
                    slot.insert(&name.span);
                }
                Entry::Occupied(occupied_entry) => diagnostics.push(Diagnostic::DuplicateField {
                    original: (*occupied_entry.get()).clone(),
                    duplicate: name.clone(),
                }),
            }
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_duplicate_points_to_the_first_field_in_its_struct() {
        let project = struct_fixture("struct A { i32 x; bool x; u8 x; }; struct B { i32 x; };");
        let errors = validate(&project.validation_context());
        let fields = &project.parsed_structs[0].fields;
        assert_eq!(errors.len(), 2);
        for (error, field) in errors.iter().zip(&fields[1..]) {
            let Diagnostic::DuplicateField {
                original,
                duplicate,
            } = error
            else {
                panic!("{error:?}")
            };
            assert_eq!(original, &fields[0].name.span);
            assert_eq!(duplicate, &field.name);
        }
    }
}
