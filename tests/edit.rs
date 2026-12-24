//! Exercise project edits in isolated directories through the installed CLI interface.
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn init() -> Self {
        let project = Self::new();
        project.ok(&["init"]);
        project
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.join("_f-game-builder").join(file)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fgb"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn fails(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(!output.status.success(), "{args:?}");
        String::from_utf8(output.stderr).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn scaffolds_in_any_order_and_escapes_descriptions() {
    let p = Fixture::init();
    let description = "Move \"fast\"\nC:\\games";
    p.ok(&[
        "add",
        "system",
        "Move",
        "--reads",
        "Velocity,Time",
        "-w",
        "Position,Target",
        "--description",
        description,
    ]);
    p.ok(&[
        "add",
        "component",
        "Position",
        "--field",
        "Vec2 point",
        "-f",
        "EntityId parent",
    ]);
    p.ok(&["add", "struct", "Vec2", "-f", "i32 x", "-f", "i32 y"]);
    for name in ["Velocity", "Time", "Target"] {
        p.ok(&["add", "component", name]);
    }
    p.ok(&["check"]);
    assert_eq!(
        fs::read_to_string(p.path("components/Position.fg")).unwrap(),
        "component Position {\n    Vec2 point;\n    EntityId parent;\n};\n"
    );
    assert_eq!(
        fs::read_to_string(p.path("structs/Vec2.fg")).unwrap(),
        "struct Vec2 {\n    i32 x;\n    i32 y;\n};\n"
    );
    assert_eq!(
        fs::read_to_string(p.path("systems/Move.fg")).unwrap(),
        format!(
            "system Move {{\n    reads [Velocity, Time];\n    writes [Position, Target];\n    description {};\n}};\n",
            serde_json::to_string(description).unwrap()
        )
    );
    assert_eq!(fs::read_to_string(p.path("dispatch.json")).unwrap(), "[]");
}

#[test]
fn rejects_duplicates_even_in_other_files_and_preserves_existing_files() {
    let p = Fixture::init();
    for kind in ["struct", "component", "system"] {
        let folder = p.path(&format!("{kind}s"));
        fs::create_dir(folder.join("nested")).unwrap();
        let source = folder.join("nested/group.fg");
        let contents = format!("{kind} One {{}}; {kind} Taken {{}};");
        fs::write(&source, &contents).unwrap();
        assert!(p.fails(&["add", kind, "Taken"]).contains("already exists"));
        assert!(!folder.join("Taken.fg").exists());
        assert_eq!(fs::read_to_string(source).unwrap(), contents);
        let path = folder.join("Reserved.fg");
        fs::write(&path, "").unwrap();
        p.fails(&["add", kind, "Reserved"]);
        assert_eq!(fs::read_to_string(path).unwrap(), "");
        p.ok(&["add", kind, "Shared"]);
    }
    p.ok(&["check"]);
}

#[test]
fn rejects_invalid_inputs_without_writing_stubs() {
    let p = Fixture::init();
    for args in [
        &["add", "component", "../Escape"][..],
        &["add", "struct", "Bad", "-f", "i32 x; bool y"],
        &["add", "component", "Bad", "-f", "i32 x", "-f", "bool x"],
        &["add", "system", "Bad", "-r", "Health,Health"],
        &["add", "system", "Bad", "-r", "Health", "-w", "Health"],
        &["add", "system", "Bad", "--writes", "Invalid Name"],
    ] {
        p.fails(args);
    }
    assert!(!p.path("Escape.fg").exists());
    for folder in ["structs", "components", "systems"] {
        assert_eq!(fs::read_dir(p.path(folder)).unwrap().count(), 0);
    }
}

#[test]
fn schedule_appends_in_order_including_repeated_invocations() {
    let p = Fixture::init();
    p.ok(&["add", "system", "A"]);
    p.ok(&["add", "system", "B", "-d", "Second"]);
    for name in ["A", "B", "A"] {
        p.ok(&["schedule", name]);
    }
    let file = p.path("dispatch.json");
    let contents = fs::read_to_string(&file).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<String>>(&contents).unwrap(),
        ["A", "B", "A"]
    );
    p.fails(&["schedule", "Missing"]);
    assert_eq!(fs::read_to_string(&file).unwrap(), contents);
    fs::write(&file, "[broken").unwrap();
    p.fails(&["schedule", "A"]);
    assert_eq!(fs::read_to_string(file).unwrap(), "[broken");
}

#[test]
fn edits_require_an_initialized_project() {
    let p = Fixture::new();
    for args in [&["add", "system", "A"][..], &["schedule", "A"]] {
        assert!(p.fails(args).contains("fgb init"));
    }
    assert!(!p.path("").exists());
}
