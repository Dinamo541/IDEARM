//! Turns the source patterns of a project into the concrete files a build plan can use.
//!
//! `modules = ["src/*.ASM"]` is how the project format describes a multi-module
//! build, and `exclude` takes the same patterns; planning happens without touching
//! the file system, so the expansion belongs here. The result is sorted, which
//! keeps the link order, and therefore the executable, reproducible.
//!
//! A pattern gathers the modules of the main program, never other programs. A
//! folder of DOS sources often holds a test or an older exercise next to the real
//! program; when such a file declares its own start (`ProgramStart`) and the main
//! file declares one too, assembling it into the main program can only fail or
//! produce an executable that carries two programs. It is left out and reported
//! as a note instead. A file listed by name is always built, because the user
//! asked for exactly that file.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::diagnostic::{Diagnostic, Location, Severity};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{Project, Sources, target_profiles};

use crate::program_start::ProgramStart;
use crate::{glob, paths};

/// Folders that never hold sources; walking them would be slow and could match generated copies.
pub(crate) const SKIPPED: [&str; 6] = ["build", "dist", ".idearm", ".git", ".vscode", "target"];
pub(crate) const MAX_DEPTH: usize = 16;

pub(crate) struct Expansion {
    /// The project with its patterns replaced by files.
    pub project: Project,
    /// One note per file a pattern matched but that was left out as a program of its own.
    pub other_programs: Vec<Diagnostic>,
}

/// The project with every module pattern replaced by the files it matches.
pub(crate) fn expand(project: &Project, project_root: &Path) -> Result<Project, CodedError> {
    Ok(expansion(project, project_root)?.project)
}

/// `expand`, plus the notes that say which matched files were left out and why.
pub(crate) fn expansion(project: &Project, project_root: &Path) -> Result<Expansion, CodedError> {
    let sources = &project.sources;
    let has_patterns = sources.modules.iter().any(|module| is_pattern(module)) || !sources.exclude.is_empty();
    if !has_patterns {
        return Ok(Expansion {
            project: project.clone(),
            other_programs: Vec::new(),
        });
    }
    let root = absolute_normalized(project_root);
    let mut modules = BTreeSet::new();
    let mut named = HashSet::new();
    for module in &sources.modules {
        if is_pattern(module) {
            modules.extend(matching(&root, module)?);
        } else {
            modules.insert(normalize(module));
            named.insert(normalize(module));
        }
    }
    modules.remove(&normalize(&sources.entry));
    for pattern in &sources.exclude {
        if is_pattern(pattern) {
            for excluded in matching(&root, pattern)? {
                modules.remove(&excluded);
            }
        } else {
            modules.remove(&normalize(pattern));
        }
    }
    let other_programs = leave_out_other_programs(project, &root, &mut modules, &named);
    let expanded = Project {
        sources: Sources {
            entry: sources.entry.clone(),
            modules: modules.into_iter().collect(),
            include: sources.include.clone(),
            exclude: Vec::new(),
        },
        ..project.clone()
    };
    Ok(Expansion {
        project: expanded,
        other_programs,
    })
}

/// Removes from `modules` each matched file that starts a program of its own, with a note for each.
fn leave_out_other_programs(
    project: &Project,
    root: &Path,
    modules: &mut BTreeSet<String>,
    named: &HashSet<String>,
) -> Vec<Diagnostic> {
    if !uses_end_directive(project) {
        return Vec::new();
    }
    let entry = normalize(&project.sources.entry);
    if ProgramStart::in_file(&paths::resolve(root, &entry)).is_none() {
        // A main file without a start leaves the start to one of the modules, which is a legitimate layout.
        return Vec::new();
    }
    let mut notes = Vec::new();
    modules.retain(|module| {
        if named.contains(module) {
            return true;
        }
        let file = paths::resolve(root, module);
        let Some(start) = ProgramStart::in_file(&file) else {
            return true;
        };
        // Leaving a file out is a decision the IDE took, not a fault in the project, hence a note.
        notes.push(
            Diagnostic::new(
                Severity::Info,
                "build.module.other-program",
                format!(
                    "{module} was not built into {entry}: it declares its own start ({}), so it is a separate \
                     program. Make it the main file to build it.",
                    start.declaration
                ),
                Some(Location::new(
                    file.to_string_lossy(),
                    Some(start.line),
                    Some(start.column),
                )),
                "idearm",
                "",
            )
            .with_arguments(vec![module.clone(), entry.clone(), start.declaration]),
        );
        false
    });
    notes
}

/// Only MASM and TASM, the DOS toolchains, name the start in END; NASM has no such directive.
fn uses_end_directive(project: &Project) -> bool {
    // Planning reports an unknown target; leaving the modules alone keeps that the only complaint.
    target_profiles::require(&project.target.profile).is_ok_and(|profile| profile.is_dos())
}

/// A glob already covers whatever it matches, so the entry never has to be listed beside it.
pub(crate) fn is_pattern(value: &str) -> bool {
    value.contains(['*', '?', '['])
}

fn matching(root: &Path, pattern: &str) -> Result<Vec<String>, CodedError> {
    let glob = normalize(pattern);
    if glob.starts_with('/') || glob.contains("..") {
        return Err(CodedError::new(
            "source.pattern.unsafe",
            format!("Source patterns must stay inside the project: {pattern}"),
        )
        .with_arguments([pattern]));
    }
    let files = paths::walk_files(root, MAX_DEPTH).map_err(|unreadable| {
        CodedError::new(
            "source.pattern.unreadable",
            format!("Cannot read the project folder: {unreadable}"),
        )
        .with_arguments([unreadable.to_string()])
    })?;
    Ok(files
        .iter()
        .filter_map(|file| paths::relative_slashed(root, file))
        .filter(|relative| !is_skipped(relative) && glob::matches(&glob, relative))
        .collect())
}

fn is_skipped(relative_file: &str) -> bool {
    let mut segments: Vec<&str> = relative_file.split('/').collect();
    segments.pop();
    segments.iter().any(|folder| SKIPPED.contains(folder))
}

/// Project files always spell paths with forward slashes, whatever the host separator is.
fn normalize(path: &str) -> String {
    path.replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    /// Upper-case sources, a text file, and a stale copy under build/ that must never be assembled again.
    fn project_folder() -> TempDir {
        let root = TempDir::new("source-set");
        for name in ["MAIN.ASM", "UTILS.ASM", "VIDEO.ASM", "NOTES.TXT"] {
            root.write(&format!("src/{name}"), &format!("; {name}"));
        }
        root.write("build/release/SRC/UTILS.ASM", "; copy");
        root
    }

    fn project(modules: &[&str], exclude: &[&str]) -> Project {
        let strings = |values: &[&str]| values.iter().map(|value| value.to_string()).collect();
        Project {
            sources: Sources {
                entry: "src/MAIN.ASM".into(),
                modules: strings(modules),
                include: vec![],
                exclude: strings(exclude),
            },
            ..Project::hello("GLOB")
        }
    }

    #[test]
    fn expands_a_module_pattern_into_sorted_files() {
        let root = project_folder();
        let expanded = expand(&project(&["src/*.ASM"], &[]), root.path()).unwrap();
        assert_eq!(expanded.sources.modules, ["src/UTILS.ASM", "src/VIDEO.ASM"]);
    }

    #[test]
    fn applies_exclude_patterns() {
        let root = project_folder();
        let expanded = expand(&project(&["src/*.ASM"], &["src/VIDEO.ASM"]), root.path()).unwrap();
        assert_eq!(expanded.sources.modules, ["src/UTILS.ASM"]);
        assert!(expanded.sources.exclude.is_empty());
    }

    #[test]
    fn keeps_explicit_modules_untouched() {
        let root = project_folder();
        let project = project(&["src/UTILS.ASM"], &[]);
        assert_eq!(expand(&project, root.path()).unwrap(), project);
    }

    #[test]
    fn rejects_patterns_that_leave_the_project() {
        let root = project_folder();
        let failure = expand(&project(&["../*.ASM"], &[]), root.path()).unwrap_err();
        assert_eq!(failure.code, "source.pattern.unsafe");
    }

    #[test]
    fn leaves_out_a_matched_file_that_starts_a_program_of_its_own() {
        // The Mastermind layout: a sprite test with its own MAIN beside the real program. Assembled into main it
        // failed with "CS unreachable from current segment" in an include the main program uses correctly.
        let root = project_folder();
        root.write("src/MAIN.ASM", ".CODE\nmain PROC\nmain ENDP\nEND main\n");
        root.write("src/VIDEO.ASM", ".CODE\nMAIN PROC FAR\nMAIN ENDP\n\nEND MAIN\n");
        root.write("src/UTILS.ASM", ".CODE\nPUBLIC Beep\nBeep PROC\nBeep ENDP\nEND\n");

        let expansion = expansion(&project(&["src/*.ASM"], &[]), root.path()).unwrap();

        assert_eq!(expansion.project.sources.modules, ["src/UTILS.ASM"]);
        assert_eq!(expansion.other_programs.len(), 1);
        let note = &expansion.other_programs[0];
        assert_eq!(note.severity, Severity::Info);
        assert_eq!(note.code, "build.module.other-program");
        assert_eq!(note.arguments, ["src/VIDEO.ASM", "src/MAIN.ASM", "END MAIN"]);
        let location = note.location.as_ref().unwrap();
        assert_eq!(location.path, root.file("src/VIDEO.ASM").to_string_lossy());
        assert_eq!(location.line, Some(5));
    }

    #[test]
    fn builds_a_file_with_its_own_start_when_it_is_listed_by_name() {
        let root = project_folder();
        root.write("src/MAIN.ASM", "END main\n");
        root.write("src/VIDEO.ASM", "END start\n");

        let expansion = expansion(&project(&["src/*.ASM", "src/VIDEO.ASM"], &[]), root.path()).unwrap();

        assert_eq!(expansion.project.sources.modules, ["src/UTILS.ASM", "src/VIDEO.ASM"]);
        assert!(expansion.other_programs.is_empty());
    }

    #[test]
    fn keeps_the_module_that_starts_the_program_when_the_main_file_does_not() {
        let root = project_folder();
        root.write("src/MAIN.ASM", ".CODE\nEND\n");
        root.write("src/VIDEO.ASM", ".STARTUP\n.EXIT\nEND\n");

        let expansion = expansion(&project(&["src/*.ASM"], &[]), root.path()).unwrap();

        assert_eq!(expansion.project.sources.modules, ["src/UTILS.ASM", "src/VIDEO.ASM"]);
        assert!(expansion.other_programs.is_empty());
    }
}
