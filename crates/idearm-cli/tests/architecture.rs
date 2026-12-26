//! The layering of the workspace (ADR-007), read from the manifests and sources of its crates:
//! `Presentation -> Application -> Domain <- Infrastructure`.

use std::fs;
use std::path::{Path, PathBuf};

const DOMAIN: [&str; 2] = ["idearm-domain", "idearm-language"];
const APPLICATION: [&str; 1] = ["idearm-application"];
const INFRASTRUCTURE: [&str; 4] = [
    "idearm-infrastructure",
    "idearm-toolchain-dos",
    "idearm-toolchain-nasm",
    "idearm-emu8086",
];
const PRESENTATION: [&str; 2] = ["idearm-cli", "idearm-app"];

fn crates_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate lives under crates/")
        .to_path_buf()
}

/// What a crate depends on outside its tests, on any platform.
fn dependencies(crate_name: &str) -> Vec<String> {
    let manifest = crates_directory().join(crate_name).join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap_or_else(|failure| panic!("{}: {failure}", manifest.display()));
    let manifest: toml::Table = text.parse().unwrap_or_else(|failure| panic!("{crate_name}: {failure}"));
    let names = |table: &toml::Table| -> Vec<String> {
        let dependencies = table.get("dependencies").and_then(toml::Value::as_table);
        dependencies.into_iter().flat_map(toml::Table::keys).cloned().collect()
    };
    let mut found = names(&manifest);
    let per_target = manifest.get("target").and_then(toml::Value::as_table);
    for target in per_target
        .into_iter()
        .flat_map(toml::Table::values)
        .filter_map(toml::Value::as_table)
    {
        found.extend(names(target));
    }
    found
}

/// The dependencies of `crates` that are in `forbidden`, as `crate -> dependency`.
fn violations(crates: &[&str], forbidden: impl Fn(&str) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    for name in crates {
        let used = dependencies(name).into_iter().filter(|used| forbidden(used));
        found.extend(used.map(|used| format!("{name} -> {used}")));
    }
    found
}

/// The windowing toolkit of the workbench, which only the presentation may know.
fn is_user_interface(dependency: &str) -> bool {
    dependency.starts_with("tauri") || dependency == "idearm-contract"
}

fn rust_sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap_or_else(|failure| panic!("{}: {failure}", directory.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn domain_must_not_depend_on_application_infrastructure_or_presentation() {
    let outer = [&APPLICATION[..], &INFRASTRUCTURE, &PRESENTATION].concat();
    let found = violations(&DOMAIN, |used| outer.contains(&used));
    assert!(
        found.is_empty(),
        "Domain and Language must be independent of the other layers (ADR-007): {found:?}"
    );
}

#[test]
fn domain_must_not_depend_on_filesystem_or_process_or_the_user_interface() {
    let found = violations(&DOMAIN, is_user_interface);
    assert!(
        found.is_empty(),
        "Domain and Language must not depend on the user interface (ADR-007): {found:?}"
    );

    let mut offenders = Vec::new();
    for name in DOMAIN {
        let mut sources = Vec::new();
        rust_sources(&crates_directory().join(name).join("src"), &mut sources);
        assert!(!sources.is_empty(), "{name} has no sources to check");
        for source in sources {
            let text = fs::read_to_string(&source).unwrap();
            for module in ["std::fs", "std::process"] {
                if text.contains(module) {
                    offenders.push(format!("{} uses {module}", source.display()));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "Domain and Language must not do file or process I/O (ADR-007): {offenders:?}"
    );
}

#[test]
fn application_must_not_depend_on_infrastructure_or_presentation() {
    let outer = [&INFRASTRUCTURE[..], &PRESENTATION].concat();
    let found = violations(&APPLICATION, |used| outer.contains(&used));
    assert!(
        found.is_empty(),
        "Application only coordinates the domain and its ports (ADR-007): {found:?}"
    );

    let found = violations(&APPLICATION, is_user_interface);
    assert!(
        found.is_empty(),
        "Application must not depend on the user interface (ADR-007): {found:?}"
    );
}

#[test]
fn infrastructure_must_not_depend_on_presentation() {
    let found = violations(&INFRASTRUCTURE, |used| PRESENTATION.contains(&used));
    assert!(
        found.is_empty(),
        "Infrastructure implements ports and never calls the presentation (ADR-007): {found:?}"
    );

    let found = violations(&INFRASTRUCTURE, is_user_interface);
    assert!(
        found.is_empty(),
        "Infrastructure must not depend on the user interface (ADR-007): {found:?}"
    );
}

#[test]
fn the_command_line_stays_free_of_the_workbench() {
    let found = violations(&["idearm-cli"], is_user_interface);
    assert!(
        found.is_empty(),
        "The command line runs without the workbench: {found:?}"
    );
}

/// A crate added to the workspace must be given a layer here, or its dependencies go unchecked.
#[test]
fn every_crate_of_the_workspace_has_a_layer() {
    let known = [
        &DOMAIN[..],
        &APPLICATION,
        &INFRASTRUCTURE,
        &["idearm-cli", "idearm-contract"],
    ]
    .concat();
    let mut unknown = Vec::new();
    for entry in fs::read_dir(crates_directory()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if !known.contains(&name.as_str()) {
            unknown.push(name);
        }
    }
    assert!(unknown.is_empty(), "Crates without a layer in this test: {unknown:?}");
}
