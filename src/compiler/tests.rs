//! Project loading and rendered diagnostics across compiler passes.
use super::*;

/// Load an isolated project, then remove the files before rendering diagnostics.
/// This also checks that source snapshots survive changes on disk.
fn load(structs: &[(&str, &str)], dispatch: &str) -> Project {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    for dir in [SYSTEMS_DIR, COMPONENTS_DIR, STRUCTS_DIR] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for (name, text) in structs {
        fs::write(root.join(STRUCTS_DIR).join(name), text).unwrap();
    }
    fs::write(root.join(DISPATCH_FILE), dispatch).unwrap();
    let project = Project::load(&root);
    fs::remove_dir_all(root).unwrap();
    project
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
