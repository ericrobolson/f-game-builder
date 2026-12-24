//! Index declarations by the same typed IDs used by the ECS.

use super::{Diagnostic, Spanned};
use crate::dsl::{ComponentId, FieldType, StructId, SystemId};
use std::collections::{HashMap, hash_map::Entry};

/// Each kind has its own namespace, so a system and component may share a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionKind {
    System,
    Component,
    Struct,
}

/// A declared name and the source range covering just that name.
pub type Definition = Spanned<String>;

/// Project-wide declarations indexed by kind and the hash of the trimmed name.
#[derive(Default)]
pub struct Registry {
    systems: HashMap<SystemId, Definition>,
    components: HashMap<ComponentId, Definition>,
    structs: HashMap<StructId, Definition>,
}

impl Registry {
    /// Resolve a reference using the same name conversion as registration.
    pub fn get(&self, kind: DefinitionKind, name: &str) -> Option<&Definition> {
        match kind {
            DefinitionKind::System => self.systems.get(&SystemId::from(name)),
            DefinitionKind::Component => self.components.get(&ComponentId::from(name)),
            DefinitionKind::Struct => self.structs.get(&StructId::from(name)),
        }
    }

    /// Keep the first declaration so every subsequent error points to it.
    pub fn register(
        &mut self,
        kind: DefinitionKind,
        definition: Definition,
    ) -> Result<(), Diagnostic> {
        // Share duplicate handling while retaining the distinct key type of each map.
        fn insert<Id: Eq + std::hash::Hash + for<'a> From<&'a str>>(
            map: &mut HashMap<Id, Definition>,
            kind: DefinitionKind,
            definition: Definition,
        ) -> Result<(), Diagnostic> {
            match map.entry(Id::from(definition.value.as_str())) {
                Entry::Vacant(entry) => {
                    entry.insert(definition);
                    Ok(())
                }
                Entry::Occupied(entry) => Err(Diagnostic::DuplicateDefinition {
                    kind,
                    name: definition.value,
                    original: entry.get().span.clone(),
                    duplicate: definition.span,
                }),
            }
        }

        match kind {
            DefinitionKind::System => insert(&mut self.systems, kind, definition),
            DefinitionKind::Component => insert(&mut self.components, kind, definition),
            DefinitionKind::Struct => insert(&mut self.structs, kind, definition),
        }
    }

    /// Retrieve a registered system declaration by its compiled ID.
    pub fn system(&self, id: &SystemId) -> Option<&Definition> {
        self.systems.get(id)
    }

    /// Resolve a field type after registration so structs may reference later files.
    ///
    /// Built-in names take precedence over structs with the same spelling.
    /// Returns `None` for unknown names so the caller can report the field's span.
    pub fn resolve_type(&self, name: &str) -> Option<FieldType> {
        use FieldType::*;
        let ty = match name {
            "i8" => I8,
            "i32" => I32,
            "i64" => I64,
            "u8" => U8,
            "u32" => U32,
            "u64" => U64,
            "bool" => Bool,
            "string" => String,
            "EntityId" => EntityId,
            _ => {
                // Any name hashes to an ID. Only a registered struct makes it a type.
                let id = StructId::from(name);
                self.structs.get(&id)?;
                Struct(id)
            }
        };
        Some(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::Sources;

    fn definition(name: &str) -> Definition {
        Definition {
            value: name.into(),
            span: ("types.fg".into(), 0..name.len()),
        }
    }

    #[test]
    fn resolve_type_maps_each_builtin_without_registration() {
        use FieldType::*;
        let registry = Registry::default();
        for (name, expected) in [
            ("i8", I8),
            ("i32", I32),
            ("i64", I64),
            ("u8", U8),
            ("u32", U32),
            ("u64", U64),
            ("bool", Bool),
            ("string", String),
            ("EntityId", EntityId),
        ] {
            assert_eq!(registry.resolve_type(name), Some(expected), "{name}");
        }
    }

    #[test]
    fn resolve_type_returns_the_registered_struct_id() {
        let mut registry = Registry::default();
        assert_eq!(registry.resolve_type("Vec2"), None);
        registry
            .register(DefinitionKind::Struct, definition("Vec2"))
            .unwrap();

        assert_eq!(
            registry.resolve_type("Vec2"),
            Some(FieldType::Struct(StructId::from("Vec2")))
        );
        assert_eq!(registry.resolve_type("vec2"), None);
    }

    #[test]
    fn resolve_type_ignores_systems_and_components() {
        let mut registry = Registry::default();
        for kind in [DefinitionKind::System, DefinitionKind::Component] {
            registry.register(kind, definition("Move")).unwrap();
            assert_eq!(registry.resolve_type("Move"), None, "{kind:?}");
        }
    }

    #[test]
    fn resolve_type_prefers_builtins_over_same_named_structs() {
        let mut registry = Registry::default();
        registry
            .register(DefinitionKind::Struct, definition("bool"))
            .unwrap();
        assert_eq!(registry.resolve_type("bool"), Some(FieldType::Bool));
    }

    #[test]
    fn names_are_scoped_by_kind_and_duplicates_keep_the_first_location() {
        let mut registry = Registry::default();
        let first = Definition {
            value: "Move".into(),
            span: ("first.fg".into(), 0..4),
        };
        let mut sources = Sources::default();
        sources.insert("first.fg".into(), "Move".into());
        // The two-byte prefix character checks that byte offsets render as columns.
        sources.insert("second.fg".into(), "é Move".into());
        for kind in [
            DefinitionKind::System,
            DefinitionKind::Component,
            DefinitionKind::Struct,
        ] {
            registry.register(kind, first.clone()).unwrap();
            let error = registry
                .register(
                    kind,
                    Definition {
                        value: "Move".into(),
                        span: ("second.fg".into(), 3..7),
                    },
                )
                .unwrap_err();
            assert_eq!(registry.get(kind, "Move"), Some(&first));
            let mut output = Vec::new();
            error.write(&mut sources, &mut output, false).unwrap();
            let output = String::from_utf8(output).unwrap();
            for expected in [
                "E001",
                "first.fg:1:1",
                "second.fg:1:3",
                "First defined here",
                "Duplicate definition",
            ] {
                assert!(output.contains(expected), "{output}");
            }
        }
    }

    #[test]
    fn resolves_system_definition_by_id() {
        let mut registry = Registry::default();

        let id = SystemId::from("Movement");

        assert!(registry.system(&id).is_none());

        registry
            .register(DefinitionKind::System, definition("Movement"))
            .unwrap();

        let system = registry.system(&id).unwrap();

        assert_eq!(system.value, "Movement");
    }
}
