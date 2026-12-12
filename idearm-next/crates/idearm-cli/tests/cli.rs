//! The commands as a user types them: what they print and the exit code they end with.

mod common;

use std::fs;

use common::run;
use serde_json::Value;

fn json(text: &str) -> Value {
    serde_json::from_str(text.trim()).unwrap_or_else(|failure| panic!("not JSON ({failure}): {text}"))
}

#[test]
fn prints_help_when_no_args_or_help_flag() {
    let bare = run(&[]);
    assert_eq!(bare.code, 0);
    assert!(bare.out.contains("Usage:"));

    let help = run(&["--help"]);
    assert_eq!(help.code, 0);
    assert!(help.out.contains("Usage:"));
    assert_eq!(run(&["-h"]).out, help.out);
}

#[test]
fn prints_version() {
    let version = run(&["--version"]);
    assert_eq!(version.code, 0);
    assert_eq!(version.out, format!("IDEARM v{}\n", env!("CARGO_PKG_VERSION")));
    assert_eq!(run(&["-v"]).out, version.out);
}

#[test]
fn rejects_unknown_command() {
    let outcome = run(&["Invalid-Cmd"]);
    assert_eq!(outcome.code, 2);
    assert!(
        outcome.err.starts_with("Unknown command: invalid-cmd\n"),
        "{}",
        outcome.err
    );
    assert!(outcome.err.contains("Usage:"));
    assert!(outcome.out.is_empty());
}

#[test]
fn rejects_build_when_project_file_missing() {
    let outcome = run(&["build", "non-existent-folder-12345"]);
    assert_eq!(outcome.code, 2);
    assert!(
        outcome.err.starts_with("Error: No idearm.toml found at "),
        "{}",
        outcome.err
    );
}

#[test]
fn rejects_run_when_project_file_missing() {
    let outcome = run(&["run", "non-existent-folder-12345"]);
    assert_eq!(outcome.code, 2);
    assert!(outcome.err.contains("No idearm.toml found"));

    let as_json = run(&["run", "non-existent-folder-12345", "--json"]);
    assert_eq!(as_json.code, 2);
    assert_eq!(json(&as_json.out)["status"], "FAILED");
    assert!(
        json(&as_json.out)["error"]
            .as_str()
            .unwrap()
            .starts_with("No idearm.toml found at ")
    );
}

#[test]
fn rejects_dist_when_project_file_missing() {
    for command in ["dist", "package"] {
        let outcome = run(&[command, "non-existent-folder-12345"]);
        assert_eq!(outcome.code, 2);
        assert!(outcome.err.contains("No idearm.toml found"));
    }
}

#[test]
fn runs_doctor_command_successfully() {
    for arguments in [&["doctor"][..], &["tools"], &["tools", "add"]] {
        let outcome = run(arguments);
        assert!(outcome.code == 0 || outcome.code == 1);
        assert!(
            outcome.out.starts_with("IDEARM Tool Doctor\n====================\n"),
            "{}",
            outcome.out
        );
    }
}

#[test]
fn imports_existing_project_directory() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("MyImportApp");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("MAIN.ASM"),
        ".model small\n.code\nmain proc\nret\nmain endp\nend main\n",
    )
    .unwrap();

    let outcome = run(&["import", project.to_str().unwrap()]);
    assert_eq!(outcome.code, 0, "{}", outcome.err);
    assert!(outcome.out.contains("Successfully imported project"));
    assert!(project.join("idearm.toml").exists());
}

#[test]
fn creates_new_project_with_defaults() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("DefaultApp");

    let outcome = run(&["new", project.to_str().unwrap()]);
    assert_eq!(outcome.code, 0, "{}", outcome.err);
    assert!(outcome.out.contains("Successfully created project: DefaultApp"));
    assert!(project.join("idearm.toml").exists());
    assert!(project.join("src").join("main.asm").exists());
    assert!(project.join(".gitignore").exists());

    let toml = fs::read_to_string(project.join("idearm.toml")).unwrap();
    assert!(toml.contains("dos-exe-16"));
    assert!(toml.contains("8086"));
    assert!(toml.contains("borland-tasm"));
}

#[test]
fn creates_new_project_with_target_derived_defaults_and_custom_name() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("win64-folder");

    let outcome = run(&[
        "new",
        project.to_str().unwrap(),
        "--name",
        "CustomWinApp",
        "--target",
        "win-pe64-console",
    ]);
    assert_eq!(outcome.code, 0, "{}", outcome.err);
    assert!(outcome.out.contains("Successfully created project: CustomWinApp"));
    assert!(project.join("idearm.toml").exists());

    let toml = fs::read_to_string(project.join("idearm.toml")).unwrap();
    assert!(toml.contains("CustomWinApp"));
    assert!(toml.contains("win-pe64-console"));
    assert!(toml.contains("x86-64"));
    assert!(toml.contains("nasm"));

    let source = fs::read_to_string(project.join("src").join("main.asm")).unwrap();
    assert!(source.contains("default rel"));
}

#[test]
fn creates_new_project_with_explicit_toolchain_and_cpu() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("MasmApp");

    let outcome = run(&[
        "new",
        project.to_str().unwrap(),
        "--target",
        "dos-exe-16",
        "--cpu",
        "80286",
        "--toolchain",
        "microsoft-masm",
    ]);
    assert_eq!(outcome.code, 0, "{}", outcome.err);
    let toml = fs::read_to_string(project.join("idearm.toml")).unwrap();
    assert!(toml.contains("80286"));
    assert!(toml.contains("microsoft-masm"));
}

#[test]
fn creates_new_project_with_json_output() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("JsonNativeApp");

    let outcome = run(&[
        "new",
        project.to_str().unwrap(),
        "--target",
        "win-pe64-console",
        "--json",
    ]);
    assert_eq!(outcome.code, 0, "{}", outcome.err);
    let root = json(&outcome.out);
    assert_eq!(root["status"], "CREATED");
    assert_eq!(root["project"], "JsonNativeApp");
    assert_eq!(root["target"], "win-pe64-console");
    assert_eq!(root["cpu"], "x86-64");
    assert_eq!(root["toolchain"], "nasm");
    assert_eq!(root["debugBackend"], "gdb");
    // The fields come in a fixed order, which a script may rely on.
    let start = r#"{"status":"CREATED","project":"JsonNativeApp","directory":"#;
    assert!(outcome.out.starts_with(start), "{}", outcome.out);
}

#[test]
fn rejects_new_project_when_folder_missing() {
    let outcome = run(&["new"]);
    assert_eq!(outcome.code, 2);
    assert!(outcome.err.contains("Project folder must be specified"));

    let as_json = run(&["new", "--json"]);
    assert_eq!(as_json.code, 2);
    assert!(as_json.out.contains(r#""status":"FAILED""#));
}

#[test]
fn rejects_new_project_when_already_exists() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("ExistingApp");
    let project = project.to_str().unwrap();

    assert_eq!(run(&["new", project]).code, 0);

    let again = run(&["new", project]);
    assert_eq!(again.code, 1);
    assert!(again.err.contains("Project already exists"), "{}", again.err);

    let as_json = run(&["new", project, "--json"]);
    assert_eq!(as_json.code, 1);
    assert!(as_json.out.contains(r#""status":"FAILED""#));
}

#[test]
fn build_rejects_missing_project_with_valid_json_output() {
    let outcome = run(&["build", "non-existent-dir-9999", "--json"]);
    assert_eq!(outcome.code, 2);

    let root = json(&outcome.out);
    assert_eq!(root["status"], "FAILED");
    assert!(root["diagnostics"].is_array());
    assert_eq!(root["diagnostics"][0]["severity"], "ERROR");
}

#[test]
fn build_defaults_to_debug_configuration_and_accepts_release_flag() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("BuildApp");
    let project = project.to_str().unwrap();
    run(&["new", project]);

    assert_eq!(json(&run(&["build", project, "--json"]).out)["configuration"], "debug");
    assert_eq!(
        json(&run(&["build", project, "--release", "--json"]).out)["configuration"],
        "release"
    );
}

#[test]
fn cleans_a_project_and_reports_it() {
    let parent = tempfile::tempdir().unwrap();
    let project = parent.path().join("CleanApp");
    let project = project.to_str().unwrap();
    run(&["new", project]);

    let outcome = run(&["clean", project]);
    assert_eq!(outcome.code, 0, "{}", outcome.err);
    assert!(
        outcome.out.starts_with("Successfully cleaned project at: "),
        "{}",
        outcome.out
    );

    let as_json = run(&["clean", project, "--json"]);
    assert_eq!(as_json.code, 0);
    assert_eq!(
        json(&as_json.out),
        serde_json::json!({"status": "CLEANED", "project": project})
    );
}

/// A new project whose only source is not Assembly: its build fails with the tools and without them.
fn broken_project(parent: &std::path::Path) -> String {
    let project = parent.join("BrokenApp");
    run(&["new", project.to_str().unwrap()]);
    fs::write(project.join("src").join("main.asm"), "this is not assembly\n").unwrap();
    project.to_str().unwrap().to_string()
}

#[test]
fn a_failed_build_says_so_on_stderr_and_ends_with_one() {
    let parent = tempfile::tempdir().unwrap();
    let project = broken_project(parent.path());

    let outcome = run(&["build", &project]);
    assert_eq!(outcome.code, 1, "{}", outcome.out);
    assert!(outcome.err.contains("BUILD FAILED [debug]"), "{}", outcome.err);
    assert!(!outcome.out.contains("BUILD SUCCEEDED"), "{}", outcome.out);
}

#[test]
fn a_run_that_cannot_start_tells_why_and_ends_with_one() {
    let parent = tempfile::tempdir().unwrap();
    let project = broken_project(parent.path());

    let outcome = run(&["run", &project]);
    assert_eq!(outcome.code, 1, "{}", outcome.out);
    assert!(outcome.err.contains("[RUN] Execution failed"), "{}", outcome.err);
    assert!(!outcome.out.contains("Program finished"), "{}", outcome.out);

    let as_json = run(&["run", &project, "--json"]);
    assert_eq!(as_json.code, 1);
    let status = json(&as_json.out);
    assert_ne!(status["status"], "EXITED");
    assert_eq!(status["exitCode"], -1);
}

#[test]
fn tools_add_refuses_a_folder_without_tools_and_a_folder_that_is_missing() {
    let empty = tempfile::tempdir().unwrap();
    let outcome = run(&["tools", "add", empty.path().to_str().unwrap()]);
    assert_eq!(outcome.code, 1);
    assert!(
        outcome.err.starts_with("No known tools were found in "),
        "{}",
        outcome.err
    );

    let missing = empty.path().join("nowhere");
    let outcome = run(&["tools", "add", missing.to_str().unwrap()]);
    assert_eq!(outcome.code, 1);
    assert!(outcome.err.starts_with("Error: "), "{}", outcome.err);
}
