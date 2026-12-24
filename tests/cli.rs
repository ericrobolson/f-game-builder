use std::{fs, process::Command};

#[test]
fn displays_help() {
    let output = Command::new(env!("CARGO_BIN_EXE_fgb"))
        .arg("help")
        .output()
        .unwrap();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    for command in ["init", "check", "build", "inspect", "add", "schedule"] {
        assert!(
            stdout.contains(command),
            "Missing command `{command}` in help output:\n{stdout}",
        );
    }
}

#[test]
fn init_preserves_existing_project_files() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let init = || {
        Command::new(env!("CARGO_BIN_EXE_fgb"))
            .arg("init")
            .current_dir(&root)
            .output()
            .unwrap()
    };

    assert!(init().status.success());

    let project = root.join("_f-game-builder");
    let dispatch = project.join("dispatch.json");
    let component = project.join("components/health.fg");

    // Deliberately invalid project contents.
    fs::write(&dispatch, r#"["Missing"]"#).unwrap();
    fs::write(&component, "component Health {").unwrap();

    // Initialization must remain independent of validation.
    assert!(init().status.success());

    assert_eq!(fs::read_to_string(dispatch).unwrap(), r#"["Missing"]"#);
    assert_eq!(fs::read_to_string(component).unwrap(), "component Health {",);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_accepts_valid_project() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let run = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_fgb"))
            .arg(command)
            .current_dir(&root)
            .output()
            .unwrap()
    };

    assert!(run("init").status.success());

    let project = root.join("_f-game-builder");

    fs::write(
        project.join("components/health.fg"),
        "component Health { i32 value; };",
    )
    .unwrap();

    let output = run("check");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn init_creates_project_structure() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_fgb"))
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();

    assert!(output.status.success());

    let project = root.join("_f-game-builder");

    assert!(project.is_dir());
    assert!(project.join("systems").is_dir());
    assert!(project.join("components").is_dir());
    assert!(project.join("structs").is_dir());

    let dispatch = fs::read_to_string(project.join("dispatch.json")).unwrap();

    assert_eq!(dispatch, "[]");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn no_arguments_displays_help_without_creating_files() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_fgb"))
        .current_dir(&root)
        .output()
        .unwrap();

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("Commands:"));
    assert!(!root.join("_f-game-builder").exists());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn inspect_lists_definitions() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fgb"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };

    assert!(run(&["init"]).status.success());

    let project = root.join("_f-game-builder");

    fs::write(
        project.join("structs/vec2.fg"),
        "struct Vec2 { i32 x; i32 y; };",
    )
    .unwrap();

    fs::write(
        project.join("components/position.fg"),
        "component Position { Vec2 value; };",
    )
    .unwrap();

    fs::write(
        project.join("systems/movement.fg"),
        "system Movement { writes [Position]; };",
    )
    .unwrap();

    let output = run(&["inspect", "definitions"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    for expected in [
        "Structs (1)",
        "Vec2",
        "Components (1)",
        "Position",
        "Systems (1)",
        "Movement",
    ] {
        assert!(stdout.contains(expected), "{stdout}");
    }

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn inspect_displays_execution_schedule() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fgb"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };

    assert!(run(&["init"]).status.success());

    let project = root.join("_f-game-builder");

    fs::write(
        project.join("components/game.fg"),
        r#"
        component Position {};
        component Health {};
        "#,
    )
    .unwrap();

    fs::write(
        project.join("systems/game.fg"),
        r#"
        system Movement {
            writes [Position];
        };

        system Regeneration {
            writes [Health];
        };

        system Render {
            reads [Position];
        };
        "#,
    )
    .unwrap();

    fs::write(
        project.join("dispatch.json"),
        r#"["Movement", "Regeneration", "Render"]"#,
    )
    .unwrap();

    let output = run(&["inspect", "schedule"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).unwrap();

    assert_eq!(
        stdout.trim(),
        "Execution schedule (2 batches)\n  [ Movement Regeneration ]\n  [ Render ]"
    );

    fs::remove_dir_all(root).unwrap();
}
