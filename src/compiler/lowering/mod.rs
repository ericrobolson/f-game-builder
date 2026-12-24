use super::{ParsedField, Registry};
use crate::{
    compiler::{
        ParsedStruct, Project,
        parser::{ParsedComponent, ParsedSystem},
    },
    dsl::{self, Component, ComponentId, FieldType, PropertyId, Struct, System, World},
};
use std::collections::HashMap;

pub(super) fn lower(project: &Project) -> World {
    let mut world = World::default();

    for decl in &project.parsed_structs {
        let def = lower_struct(&project.registry, decl);
        world.structs.insert(def.id.clone(), def);
    }

    for decl in &project.parsed_components {
        let def = lower_component(&project.registry, decl);
        world.components.insert(def.id.clone(), def);
    }

    for decl in &project.parsed_systems {
        let def = lower_system(decl);
        world.systems.insert(def.id.clone(), def);
    }

    world.system_dispatches = project
        .dispatch
        .iter()
        .map(|entry| dsl::SystemId::from(entry.value.as_str()))
        .collect();

    world
}

fn lower_fields(registery: &Registry, fields: &[ParsedField]) -> HashMap<PropertyId, FieldType> {
    fields
        .iter()
        .map(|field| {
            let id = PropertyId::from(field.name.value.as_str());

            let ty = registery
                .resolve_type(&field.ty.value)
                .expect("Field types must be validated before lowering");

            (id, ty)
        })
        .collect()
}

fn lower_struct(registry: &Registry, decl: &ParsedStruct) -> Struct {
    Struct {
        id: decl.name.value.as_str().into(),
        fields: lower_fields(registry, &decl.fields),
    }
}

fn lower_component(registry: &Registry, decl: &ParsedComponent) -> Component {
    Component {
        id: decl.name.value.as_str().into(),
        fields: lower_fields(registry, &decl.fields),
    }
}

/// Lower validated access lists directly into the system's component ID sets.
fn lower_system(decl: &ParsedSystem) -> System {
    System {
        id: decl.name.value.as_str().into(),
        reads: decl
            .reads()
            .map(|c| ComponentId::from(c.value.as_str()))
            .collect(),
        writes: decl
            .writes()
            .map(|c| ComponentId::from(c.value.as_str()))
            .collect(),
        description: decl
            .description()
            .map(|d| d.value.clone())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        compiler::{DefinitionKind, Spanned, parser::ParsedSystem},
        dsl::{StructId, SystemId},
    };

    /// Construct a name with a synthetic source span.
    fn spanned(value: &str) -> Spanned<String> {
        Spanned {
            value: value.into(),
            span: ("test.fg".into(), 0..value.len()),
        }
    }

    /// Construct a parsed field without invoking the parser.
    fn field(ty: &str, name: &str) -> ParsedField {
        ParsedField {
            ty: spanned(ty),
            name: spanned(name),
        }
    }

    #[test]
    fn lowers_system_with_component_access() {
        use crate::compiler::parser::ParsedSystemItem;
        use std::collections::HashSet;

        let decl = ParsedSystem {
            name: spanned("Combat"),
            items: vec![
                Spanned {
                    value: ParsedSystemItem::Reads(vec![spanned("Strength"), spanned("Equipment")]),
                    span: ("test.fg".into(), 0..10),
                },
                Spanned {
                    value: ParsedSystemItem::Writes(vec![spanned("Health"), spanned("Mana")]),
                    span: ("test.fg".into(), 11..20),
                },
                Spanned {
                    value: ParsedSystemItem::Description(spanned("Resolve combat.")),
                    span: ("test.fg".into(), 21..40),
                },
            ],
        };

        let lowered = lower_system(&decl);

        assert_eq!(lowered.id, SystemId::from("Combat"));
        assert_eq!(lowered.description, "Resolve combat.");

        assert_eq!(
            lowered.reads,
            HashSet::from([
                ComponentId::from("Strength"),
                ComponentId::from("Equipment"),
            ])
        );

        assert_eq!(
            lowered.writes,
            HashSet::from([ComponentId::from("Health"), ComponentId::from("Mana"),])
        );
    }

    #[test]
    fn lowers_empty_system() {
        let decl = ParsedSystem {
            name: spanned("Initialize"),
            items: vec![],
        };

        let lowered = lower_system(&decl);

        assert_eq!(lowered.id, SystemId::from("Initialize"));
        assert!(lowered.reads.is_empty());
        assert!(lowered.writes.is_empty());
        assert!(lowered.description.is_empty());
    }

    #[test]
    fn lowers_marker_component() {
        let registry = Registry::default();

        let decl = ParsedComponent {
            name: spanned("Dead"),
            fields: vec![],
        };

        let lowered = lower_component(&registry, &decl);

        assert_eq!(lowered.id, ComponentId::from("Dead"));
        assert!(lowered.fields.is_empty());
    }

    #[test]
    fn lowers_component() {
        let registry = Registry::default();

        let decl = ParsedComponent {
            name: spanned("Vec2"),
            fields: vec![field("i32", "x"), field("i32", "y")],
        };

        let lowered = lower_component(&registry, &decl);

        assert_eq!(lowered.id, ComponentId::from("Vec2"));
        assert_eq!(lowered.fields.len(), 2);

        assert_eq!(
            lowered.fields.get(&PropertyId::from("x")),
            Some(&FieldType::I32),
        );

        assert_eq!(
            lowered.fields.get(&PropertyId::from("y")),
            Some(&FieldType::I32),
        );
    }

    #[test]
    fn lowers_struct() {
        let registry = Registry::default();

        let decl = ParsedStruct {
            name: spanned("Vec2"),
            fields: vec![field("i32", "x"), field("i32", "y")],
        };

        let lowered = lower_struct(&registry, &decl);

        assert_eq!(lowered.id, StructId::from("Vec2"));
        assert_eq!(lowered.fields.len(), 2);

        assert_eq!(
            lowered.fields.get(&PropertyId::from("x")),
            Some(&FieldType::I32),
        );

        assert_eq!(
            lowered.fields.get(&PropertyId::from("y")),
            Some(&FieldType::I32),
        );
    }

    #[test]
    fn lowers_primitive_fields() {
        let registry = Registry::default();

        let fields = vec![ParsedField {
            ty: Spanned {
                value: "i32".into(),
                span: ("test.fg".into(), 0..3),
            },
            name: Spanned {
                value: "health".into(),
                span: ("test.fg".into(), 4..10),
            },
        }];

        let lowered = lower_fields(&registry, &fields);

        assert_eq!(lowered.len(), 1);
        assert_eq!(
            lowered.get(&PropertyId::from("health")),
            Some(&FieldType::I32),
        );
    }

    #[test]
    fn lowers_struct_and_entity_references() {
        let mut registry = Registry::default();

        registry
            .register(DefinitionKind::Struct, spanned("Vec2"))
            .unwrap();

        let fields = vec![field("Vec2", "position"), field("EntityId", "parent")];

        let lowered = lower_fields(&registry, &fields);

        assert_eq!(lowered.len(), 2);

        assert_eq!(
            lowered.get(&PropertyId::from("position")),
            Some(&FieldType::Struct(StructId::from("Vec2"))),
        );

        assert_eq!(
            lowered.get(&PropertyId::from("parent")),
            Some(&FieldType::EntityId),
        );
    }
}
