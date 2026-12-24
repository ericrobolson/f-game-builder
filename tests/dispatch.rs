//! Exercise project initialization and dispatch validation through the CLI.

use std::{fs, process::Command};

#[test]
fn checks_existing_dispatch_without_overwriting_it() {
    // Give both runs the same isolated working directory.
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();
    let run = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_fgb"))
            .arg(command)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let init = run("init");

    let file = root.join("_f-game-builder/dispatch.json");
    let initial = fs::read_to_string(&file).unwrap();
    // Simulate a user editing the generated file between runs.
    let dispatch = r#"["Missing"]"#;
    fs::write(&file, dispatch).unwrap();
    let check = run("check");
    let after = fs::read_to_string(file).unwrap();
    fs::remove_dir_all(root).unwrap();

    assert!(init.status.success());
    assert_eq!(initial, "[]");
    assert_eq!(after, dispatch);
    assert_eq!(check.status.code(), Some(1));
    let stderr = String::from_utf8(check.stderr).unwrap();
    assert!(stderr.contains("Unknown system `Missing`"), "{stderr}");
    // The diagnostic should point to the first letter inside the JSON quotes.
    assert!(stderr.contains("dispatch.json:1:3"), "{stderr}");
}

#[test]
fn check_rejects_missing_project_without_creating_files() {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&root).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_fgb"))
        .arg("check")
        .current_dir(&root)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));

    let stderr = String::from_utf8(output.stderr).unwrap();

    assert!(stderr.contains("No fgb project found"));
    assert!(stderr.contains("fgb init"));

    assert!(!root.join("_f-game-builder").exists());

    fs::remove_dir_all(root).unwrap();
}
