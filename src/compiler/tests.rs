//! Project loading and rendered diagnostics across compiler passes.
use super::*;

/// Load an isolated project, then remove the files before rendering diagnostics.
/// This also checks that source snapshots survive changes on disk.
fn load_project(
    structs: &[(&str, &str)],
    components: &[(&str, &str)],
    systems: &[(&str, &str)],
    dispatch: &str,
) -> Project {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for (name, text) in structs {
        fs::write(root.join(STRUCTS_DIR).join(name), text).unwrap();
    }
    for (name, text) in components {
        fs::write(root.join(COMPONENTS_DIR).join(name), text).unwrap();
    }
    for (name, text) in systems {
        fs::write(root.join(SYSTEMS_DIR).join(name), text).unwrap();
    }
    fs::write(root.join(DISPATCH_FILE), dispatch).unwrap();
    let project = Project::load(&root);
    fs::remove_dir_all(root).unwrap();
    project
}

fn load_with_components(
    structs: &[(&str, &str)],
    components: &[(&str, &str)],
    dispatch: &str,
) -> Project {
    load_project(structs, components, &[], dispatch)
}

fn load(structs: &[(&str, &str)], dispatch: &str) -> Project {
    load_with_components(structs, &[], dispatch)
}

fn assert_reports(mut project: Project, expected: &[&[&str]]) {
    assert_eq!(
        project.diagnostics.len(),
        expected.len(),
        "{:?}",
        project.diagnostics
    );
    for (error, fragments) in project.diagnostics.iter().zip(expected) {
        let mut buf = Vec::new();
        error.write(&mut project.sources, &mut buf, false).unwrap();
        let output = String::from_utf8(buf).unwrap();
        for &fragment in *fragments {
            assert!(
                output.contains(fragment),
                "missing {fragment:?} in {output}"
            );
        }
    }
}

#[test]
fn rejects_duplicate_system_reads() {
    let project = load_project(
        &[],
        &[("health.fg", "component Health {};")],
        &[("combat.fg", "system Combat { reads [Health, Health]; };")],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E013",
            "Duplicate component access `Health`",
            "First referenced here",
            "Repeated reference",
            "combat.fg",
        ]],
    );
}

#[test]
fn rejects_conflicting_component_access() {
    let project = load_project(
        &[],
        &[(
            "components.fg",
            r#"
            component Health {};
            component Mana {};
            component Strength {};
            "#,
        )],
        &[(
            "combat.fg",
            r#"
            system Combat {
                reads [Health, Strength];
                writes [Health, Mana];
            };
            "#,
        )],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E014",
            "Conflicting component access `Health`",
            "Read access declared here",
            "Write access declared here",
            "combat.fg",
        ]],
    );
}

#[test]
fn rejects_duplicate_reads_clauses() {
    let project = load_project(
        &[],
        &[("components.fg", "component Health {}; component Mana {};")],
        &[(
            "combat.fg",
            "system Combat { reads [Health]; reads [Mana]; };",
        )],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E015",
            "Duplicate system clause `reads`",
            "First declared here",
            "Repeated declaration",
        ]],
    );
}

#[test]
fn parallelizes_independent_compiled_systems() {
    use crate::dsl::SystemId;

    let project = load_project(
        &[],
        &[(
            "components.fg",
            r#"
            component Position {};
            component Velocity {};
            component Health {};
            "#,
        )],
        &[(
            "game.fg",
            r#"
            system Movement {
                reads [Velocity];
                writes [Position];
            };

            system Regeneration {
                writes [Health];
            };

            system Render {
                reads [Position];
            };
            "#,
        )],
        r#"["Movement", "Regeneration", "Render"]"#,
    );

    let world = project.lower().unwrap();
    let batches = world.parallelized_dispatches();

    assert_eq!(batches.len(), 2);

    assert_eq!(
        batches[0].systems(),
        &[SystemId::from("Movement"), SystemId::from("Regeneration"),],
    );

    assert_eq!(batches[1].systems(), &[SystemId::from("Render")],);
}

#[test]
fn schedules_repeated_writes_in_separate_batches() {
    let project = load_project(
        &[],
        &[("health.fg", "component Health { i32 value; };")],
        &[("combat.fg", "system Damage { writes [Health]; };")],
        r#"["Damage", "Damage"]"#,
    );

    let world = project.lower().unwrap();

    assert_eq!(world.system_dispatches.len(), 2);
    assert_eq!(world.parallelized_dispatches().len(), 2);
}

#[test]
fn lowers_systems_and_preserves_dispatch_order() {
    use crate::dsl::SystemId;

    let project = load_project(
        &[],
        &[],
        &[(
            "game.fg",
            r#"
            system Input {};
            system Movement {};
            system Render {};
            "#,
        )],
        r#"["Input", "Movement", "Render", "Movement"]"#,
    );

    let world = project.lower().unwrap();

    assert_eq!(world.systems.len(), 3);

    assert_eq!(
        world.system_dispatches,
        vec![
            SystemId::from("Input"),
            SystemId::from("Movement"),
            SystemId::from("Render"),
            SystemId::from("Movement"),
        ],
    );
}

#[test]
fn rejects_duplicate_description_clauses() {
    let project = load_project(
        &[],
        &[],
        &[(
            "combat.fg",
            r#"
            system Combat {
                description "First description.";
                description "Second description.";
            };
            "#,
        )],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E015",
            "Duplicate system clause `description`",
            "First declared here",
            "Repeated declaration",
        ]],
    );
}

#[test]
fn rejects_duplicate_writes_clauses() {
    let project = load_project(
        &[],
        &[("components.fg", "component Health {}; component Mana {};")],
        &[(
            "combat.fg",
            "system Combat { writes [Health]; writes [Mana]; };",
        )],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E015",
            "Duplicate system clause `writes`",
            "First declared here",
            "Repeated declaration",
        ]],
    );
}

#[test]
fn permits_component_access_across_systems() {
    let project = load_project(
        &[],
        &[("health.fg", "component Health {};")],
        &[(
            "combat.fg",
            r#"
            system Combat {
                writes [Health];
            };

            system Render {
                reads [Health];
            };
            "#,
        )],
        "[]",
    );

    assert!(project.diagnostics.is_empty());
}

#[test]
fn rejects_duplicate_system_writes() {
    let project = load_project(
        &[],
        &[("health.fg", "component Health {};")],
        &[("combat.fg", "system Combat { writes [Health, Health]; };")],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E013",
            "Duplicate component access `Health`",
            "First referenced here",
            "Repeated reference",
            "combat.fg",
        ]],
    );
}

#[test]
fn rejects_unknown_system_component_references() {
    let project = load_project(
        &[],
        &[("health.fg", "component Health { i32 value; };")],
        &[(
            "combat.fg",
            r#"
            system Combat {
                reads [Health, Strength];
                writes [Mana];
            };
            "#,
        )],
        r#"["Combat"]"#,
    );

    assert_reports(
        project,
        &[
            &["E012", "Unknown component `Strength`", "combat.fg"],
            &["E012", "Unknown component `Mana`", "combat.fg"],
        ],
    );
}

#[test]
fn project_loads_system_from_fg_file() {
    let project = load_project(
        &[],
        &[],
        &[("initialize.fg", "system Initialize {};")],
        r#"["Initialize"]"#,
    );

    assert!(project.diagnostics.is_empty());

    assert!(
        project
            .registry
            .get(DefinitionKind::System, "Initialize")
            .is_some()
    );
}

#[test]
fn lowers_project_into_world() {
    use crate::dsl::{ComponentId, FieldType, PropertyId, StructId};

    let project = load_with_components(
        &[("vec2.fg", "struct Vec2 { i32 x; i32 y; };")],
        &[(
            "transform.fg",
            "component Transform { Vec2 position; EntityId parent; };",
        )],
        "[]",
    );

    let world = project.lower().unwrap();

    assert_eq!(world.structs.len(), 1);
    assert_eq!(world.components.len(), 1);

    let vec2 = &world.structs[&StructId::from("Vec2")];
    assert_eq!(vec2.fields.len(), 2);

    let transform = &world.components[&ComponentId::from("Transform")];

    assert_eq!(
        transform.fields[&PropertyId::from("position")],
        FieldType::Struct(StructId::from("Vec2")),
    );

    assert_eq!(
        transform.fields[&PropertyId::from("parent")],
        FieldType::EntityId,
    );
}

#[test]
fn refuses_to_lower_invalid_project() {
    let project = load_with_components(
        &[("vec2.fg", "struct Vec2 { i32 x; i32 y; };")],
        &[("transform.fg", "component Transform { Missing position; };")],
        "[]",
    );

    assert!(!project.diagnostics.is_empty());
    assert!(project.lower().is_none());
}

#[test]
fn rejects_unknown_component_field_types() {
    let project = load_with_components(
        &[],
        &[("health.fg", "component Health { Missing value; };")],
        "[]",
    );

    assert_reports(project, &[&["E004", "Unknown type `Missing`", "health.fg"]]);
}

#[test]
fn rejects_components_inside_structs() {
    let project = load_with_components(
        &[("player.fg", "struct Player { Health health; };")],
        &[("health.fg", "component Health { i32 value; };")],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E011",
            "Component `Health` cannot be used as a field type",
            "player.fg",
            "health.fg",
            "EntityId",
        ]],
    );
}

#[test]
fn rejects_component_methods() {
    let project = load_with_components(
        &[],
        &[(
            "health.fg",
            r#"
            component Health {
                i32 value;
                i32 heal();
            };
            "#,
        )],
        "[]",
    );

    assert_reports(project, &[&["E009", "Syntax error", "health.fg"]]);
}

#[test]
fn rejects_struct_methods() {
    let project = load_with_components(
        &[(
            "health.fg",
            r#"
            struct Health {
                i32 value;
                i32 heal();
            };
            "#,
        )],
        &[],
        "[]",
    );

    assert_reports(project, &[&["E009", "Syntax error", "health.fg"]]);
}

#[test]
fn duplicate_fields_are_local_to_each_component() {
    let project = load_with_components(
        &[],
        &[(
            "components.fg",
            r#"
            component Health {
                i32 value;
                bool value;
            };

            component Mana {
                i32 value;
            };
            "#,
        )],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E005",
            "Duplicate field `value`",
            "First declared here",
            "Repeated in this declaration",
            "components.fg",
        ]],
    );
}

#[test]
fn rejects_duplicate_component_declarations() {
    let project = load_with_components(
        &[],
        &[
            ("a.fg", "component Health { i32 value; };"),
            ("b.fg", "component Health { i32 current; };"),
        ],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E001",
            "Duplicate component `Health`",
            "First defined here",
            "Duplicate definition",
            "a.fg",
            "b.fg",
        ]],
    );
}

#[test]
fn rejects_nested_components() {
    let project = load_with_components(
        &[],
        &[(
            "components.fg",
            "component Health { i32 value; }; component Player { Health health; };",
        )],
        "[]",
    );

    assert_reports(
        project,
        &[&[
            "E011",
            "Component `Health` cannot be used as a field type",
            "components.fg",
            "EntityId",
        ]],
    );
}

#[test]
fn project_loads_component_from_fg_file() {
    let project = load_with_components(
        &[("vec2.fg", "struct Vec2 { i32 x; i32 y; };")],
        &[(
            "transform.fg",
            r#"
            component Transform {
                Vec2 position;
                i32 rotation;
                EntityId parent;
            };
            "#,
        )],
        "[]",
    );

    assert!(project.diagnostics.is_empty());
    assert!(
        project
            .registry
            .get(DefinitionKind::Component, "Transform")
            .is_some()
    );
}

#[test]
fn rejects_direct_recursive_struct() {
    let project = load(&[("recursive.fg", "struct A { A value; };")], "[]");
    assert_reports(project, &[&["E007", "Recursive", "recursive.fg"]]);
}

#[test]
fn checks_field_types_across_files() {
    let project = load(
        &[
            (
                "transform.fg",
                "struct Transform { Vec2 pos; FakeType scale; };",
            ),
            ("vec2.fg", "struct Vec2 { i32 x; i64 y; };"),
        ],
        "[]",
    );
    assert_reports(
        project,
        &[&["E004", "Unknown type `FakeType`", "transform.fg:1:30"]],
    );
}

#[test]
fn duplicate_fields_are_local_to_each_struct() {
    let project = load(
        &[(
            "math.fg",
            "struct A { i32 x; bool x; }; struct B { i32 x; };",
        )],
        "[]",
    );
    assert_reports(project, &[&["E005", "First declared here", "math.fg:1:24"]]);
}

#[test]
fn highlights_missing_semicolon() {
    let project = load(&[("vec2.fg", "struct Vec2 { i32 x };")], "[]");
    assert_reports(project, &[&["E009", "vec2.fg:1:21", "expected"]]);
}

#[test]
fn dispatch_reports_missing_systems_at_their_names() {
    let project = load(&[], r#"["Move", "Render"]"#);
    assert_reports(
        project,
        &[
            &["E003", "Unknown system `Move`", "dispatch.json:1:3"],
            &["E003", "Unknown system `Render`", "dispatch.json:1:11"],
        ],
    );
}

#[test]
fn malformed_dispatch_does_not_validate_partial_entries_or_skip_structs() {
    let project = load(&[("bad.fg", "struct A { Missing x; };")], r#"["Move", 1]"#);
    assert_reports(project, &[&["E010", "dispatch.json"], &["E004", "Missing"]]);
}

#[test]
fn project_loads_struct_from_fg_file() {
    let project = load(&[("vec2.fg", "struct Vec2 { i32 x; i32 y; };")], "[]");
    assert!(project.diagnostics.is_empty());
    assert!(
        project
            .registry
            .get(DefinitionKind::Struct, "Vec2")
            .is_some()
    );
    assert_eq!(project.parsed_structs.len(), 1);
    let s = &project.parsed_structs[0];
    assert_eq!(s.name.value, "Vec2");
    assert_eq!(s.fields.len(), 2);
    assert_eq!(s.fields[0].ty.value, "i32");
    assert_eq!(s.fields[0].name.value, "x");
    assert_eq!(s.fields[1].name.value, "y");
}
