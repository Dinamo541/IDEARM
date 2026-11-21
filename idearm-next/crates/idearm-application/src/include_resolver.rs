//! Follows the INCLUDE graph of the planned sources, so a build can stage the
//! included files and point the assembler at the folders that hold them.
//!
//! Neither MASM nor TASM looks beside the file that includes: they search the
//! current directory, which is the output drive inside the emulator, and then the
//! folders given with /I or /i. Without this pass an `INCLUDE macros.inc` sitting
//! right next to `main.asm` fails, because the file is neither copied into the
//! emulated drive nor searched for. Resolution therefore happens here, once,
//! against a single flat search path that the adapters hand to the tool
//! unchanged, so the IDE and the assembler always agree on which file wins.
//!
//! The search path is the folder of every planned source, then every declared
//! include folder, first match wins. Planning never touches the file system, so
//! this lives in the application layer next to `source_set`.

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::fs;
use std::path::Path;

use idearm_domain::build::file_name_rules;
use idearm_domain::diagnostic::{Diagnostic, Location, Severity};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::Project;

use crate::paths::{self, fold};
use crate::source_set;

/// How many files one project may pull in before the walk is treated as runaway.
const MAX_FILES: usize = 512;

#[derive(Debug)]
pub(crate) struct Resolution {
    /// Included files as project-relative paths, sorted so a plan stays reproducible.
    pub dependencies: Vec<String>,
    /// Folders to search, in order; the project root is spelled `"."`.
    pub search_path: Vec<String>,
    /// Includes that cannot be found, or whose names DOS tools cannot open.
    pub problems: Vec<Diagnostic>,
}

impl Resolution {
    pub(crate) fn has_errors(&self) -> bool {
        self.problems.iter().any(Diagnostic::is_error)
    }
}

/// One INCLUDE line: the name as written, and where the directive is.
struct Include {
    path: String,
    line: u32,
    column: u32,
}

/// Resolves every INCLUDE reachable from the planned sources.
///
/// `project` must have its module patterns already expanded by `source_set`;
/// `dos_names` says whether the target runs tools that only open 8.3 names.
pub(crate) fn resolve(project: &Project, project_root: &Path, dos_names: bool) -> Resolution {
    let root = absolute_normalized(project_root);
    let mut sources = vec![project.sources.entry.clone()];
    sources.extend(project.sources.modules.iter().cloned());
    let search_path = search_path(&sources, &project.sources.include);

    let mut dependencies = BTreeSet::new();
    let mut problems = Vec::new();
    let planned: HashSet<String> = sources.iter().map(|source| fold(source)).collect();
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    for source in sources {
        if visited.insert(fold(&source)) {
            queue.push_back(source);
        }
    }

    let mut seen = 0;
    while seen < MAX_FILES
        && let Some(current) = queue.pop_front()
    {
        seen += 1;
        let including_file = paths::resolve(&root, &current);
        for include in includes_of(&including_file) {
            if is_absolute(&include.path) {
                // INCLUDE \MASM\INCLUDE\DOS.INC names a file of the tool's installation, never one of the
                // project: there is nothing to stage, and the assembler finds it or reports it itself.
                continue;
            }
            let at = Location::new(including_file.to_string_lossy(), Some(include.line), Some(include.column));
            let Some(resolved) = locate(&root, &search_path, &include.path) else {
                problems.push(missing(&root, &include, at, &search_path));
                continue;
            };
            if dos_names && let Err(invalid) = file_name_rules::validate_relative_path(&resolved, true) {
                // DOS tools cannot open a name outside 8.3, and staging would refuse to copy it, so it is said
                // here first.
                problems.push(
                    Diagnostic::new(Severity::Error, invalid.code, invalid.message, Some(at), "idearm", "")
                        .with_arguments(vec![resolved.clone()]),
                );
            }
            if !visited.insert(fold(&resolved)) {
                continue;
            }
            if !planned.contains(&fold(&resolved)) {
                dependencies.insert(resolved.clone());
            }
            queue.push_back(resolved);
        }
    }
    if !queue.is_empty() {
        // Said out loud: files past the limit are neither staged nor checked, which would otherwise look like
        // a missing include to the assembler.
        problems.push(
            Diagnostic::new(
                Severity::Warning,
                "build.include.too-many",
                format!("The project includes more than {MAX_FILES} files; the rest are not staged."),
                None,
                "idearm",
                "",
            )
            .with_arguments(vec![MAX_FILES.to_string()]),
        );
    }
    Resolution { dependencies: dependencies.into_iter().collect(), search_path, problems }
}

/// A path from the root of a drive: `\MASM\DOS.INC`, `/usr/include/x.inc` or `C:\X.INC`.
fn is_absolute(included: &str) -> bool {
    let path = included.trim();
    path.starts_with(['\\', '/']) || matches!(path.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
}

/// The folder of every source, then the declared include folders; a repeat keeps its first spelling.
fn search_path(sources: &[String], declared: &[String]) -> Vec<String> {
    let mut folders: Vec<String> = Vec::new();
    let candidates = sources.iter().map(|source| folder_of(source)).chain(declared.iter().map(|folder| normalize(folder)));
    for folder in candidates {
        if !folders.iter().any(|known| fold(known) == fold(&folder)) {
            folders.push(folder);
        }
    }
    folders
}

/// The INCLUDE lines of a source; none when it cannot be read, which the
/// workspace check and the assembler report.
fn includes_of(file: &Path) -> Vec<Include> {
    paths::read_source(file).map(|source| scan_includes(&source)).unwrap_or_default()
}

// TODO(wave-2): needs idearm-language. The Java use case takes these from the
// parser's syntax tree (`AssemblyParser.parse(text).includes()`); until that
// crate exists this reads the same thing straight from the lines: an optional
// `label:`, the word INCLUDE, then one name, optionally quoted, before any
// comment. Replace `scan_includes` with the parser's include nodes.
fn scan_includes(source: &str) -> Vec<Include> {
    let mut includes = Vec::new();
    for (index, line) in paths::lines(source).enumerate() {
        let code = line.split(';').next().unwrap_or(line);
        let mut rest = code.trim_start();
        if let Some((label, after)) = rest.split_once(':')
            && !label.is_empty()
            && !label.contains(char::is_whitespace)
        {
            rest = after.trim_start();
        }
        let word_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (directive, argument) = rest.split_at(word_end);
        if !directive.eq_ignore_ascii_case("INCLUDE") {
            continue;
        }
        let argument = argument.trim();
        let name = match argument.chars().next() {
            None => continue,
            Some(quote @ ('"' | '\'')) => argument[1..].split(quote).next().unwrap_or_default(),
            Some(_) => argument.split_whitespace().next().unwrap_or_default(),
        };
        let column = code.len() - rest.len();
        includes.push(Include {
            path: name.replace(['"', '\''], ""),
            line: index as u32 + 1,
            column: code[..column].chars().count() as u32 + 1,
        });
    }
    includes
}

/// The first folder on the search path that holds the included name, as a project-relative path.
fn locate(root: &Path, search_path: &[String], included: &str) -> Option<String> {
    let name = normalize(included);
    if name.is_empty() {
        return None;
    }
    search_path.iter().find_map(|folder| {
        let candidate = if folder == "." { name.clone() } else { format!("{folder}/{name}") };
        let file = absolute_normalized(&paths::resolve(root, &candidate));
        (file.starts_with(root) && paths::is_regular_file(&file)).then(|| as_stored(root, &file).unwrap_or(candidate))
    })
}

/// The path as the file system spells it, so the Problems panel and staging name
/// the real file even when the INCLUDE line writes it in another case, which
/// Windows and DOS both accept.
fn as_stored(root: &Path, file: &Path) -> Option<String> {
    paths::relative_slashed(&fs::canonicalize(root).ok()?, &fs::canonicalize(file).ok()?)
}

fn missing(root: &Path, include: &Include, at: Location, search_path: &[String]) -> Diagnostic {
    let searched = search_path.join(", ");
    let (code, message, mut arguments) = match find_elsewhere(root, &include.path, search_path) {
        Some(elsewhere) => (
            "build.include.elsewhere",
            format!(
                "Cannot find {} in {searched}; it is in {elsewhere}. Add that folder to the include folders of \
                 the project.",
                include.path
            ),
            vec![elsewhere],
        ),
        None => (
            "build.include.missing",
            format!("Cannot find included file {}. Searched: {searched}.", include.path),
            Vec::new(),
        ),
    };
    arguments.splice(0..0, [include.path.clone(), searched]);
    Diagnostic::new(Severity::Error, code, message, Some(at), "idearm", "").with_arguments(arguments)
}

/// Where the file actually sits, so the message can name the folder the user has to declare.
fn find_elsewhere(root: &Path, included: &str, search_path: &[String]) -> Option<String> {
    let included = normalize(included);
    let wanted = fold(included.rsplit('/').next().unwrap_or(&included));
    // Folded names are compared instead of resolving the folded one: on Linux the file system is case-sensitive.
    paths::walk_files(root, source_set::MAX_DEPTH)
        .ok()?
        .iter()
        .filter(|file| file.file_name().is_some_and(|name| fold(&name.to_string_lossy()) == wanted))
        .filter_map(|file| paths::relative_slashed(root, file))
        .map(|relative| folder_of(&relative))
        .find(|folder| {
            !search_path.iter().any(|searched| fold(searched) == fold(folder))
                && !folder.split('/').any(|segment| source_set::SKIPPED.contains(&segment))
        })
}

fn folder_of(relative_file: &str) -> String {
    let path = normalize(relative_file);
    match path.rfind('/') {
        Some(slash) => path[..slash].to_string(),
        None => ".".to_string(),
    }
}

fn normalize(path: &str) -> String {
    path.replace('\\', "/").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use idearm_domain::model::Sources;

    struct Fixture {
        root: TempDir,
        sources: Sources,
    }

    impl Fixture {
        fn new(entry: &str) -> Self {
            Self { root: TempDir::new("includes"), sources: Sources::entry_only(entry) }
        }

        fn write(&self, relative: &str, lines: &[&str]) -> &Self {
            self.root.write(relative, &format!("{}\n", lines.join("\n")));
            self
        }

        fn with_include(mut self, folder: &str) -> Self {
            self.sources.include.push(folder.to_string());
            self
        }

        fn with_modules(mut self, modules: &[&str]) -> Self {
            self.sources.modules = modules.iter().map(|module| module.to_string()).collect();
            self
        }

        fn resolve(&self, dos_names: bool) -> Resolution {
            let project = Project { sources: self.sources.clone(), ..Project::hello("HELLO") };
            resolve(&project, self.root.path(), dos_names)
        }
    }

    fn codes(resolution: &Resolution) -> Vec<&str> {
        resolution.problems.iter().map(|problem| problem.code.as_str()).collect()
    }

    #[test]
    fn finds_an_include_beside_the_source_that_includes_it() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &[".DATA", "    INCLUDE manzana.inc", ".CODE"]);
        project.write("src/manzana.inc", &["MANZANA DB 'x'"]);
        let resolution = project.resolve(true);
        assert_eq!(resolution.dependencies, ["src/manzana.inc"]);
        assert_eq!(resolution.search_path, ["src"]);
        assert!(resolution.problems.is_empty(), "{:?}", resolution.problems);
    }

    #[test]
    fn finds_an_include_in_a_declared_folder() {
        let project = Fixture::new("src/main.asm").with_include("sprite");
        project.write("src/main.asm", &["    INCLUDE manzana.inc"]);
        project.write("sprite/manzana.inc", &["MANZANA DB 'x'"]);
        let resolution = project.resolve(true);
        assert_eq!(resolution.dependencies, ["sprite/manzana.inc"]);
        assert_eq!(resolution.search_path, ["src", "sprite"]);
        assert!(!resolution.has_errors());
    }

    #[test]
    fn searches_the_source_folder_before_a_declared_one() {
        let project = Fixture::new("src/main.asm").with_include("sprite");
        project.write("src/main.asm", &["    INCLUDE manzana.inc"]);
        project.write("src/manzana.inc", &["NEAR DB 1"]);
        project.write("sprite/manzana.inc", &["FAR DB 1"]);
        assert_eq!(project.resolve(true).dependencies, ["src/manzana.inc"]);
    }

    #[test]
    fn follows_includes_inside_included_files() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE first.inc"]);
        project.write("src/first.inc", &["    INCLUDE second.inc"]);
        project.write("src/second.inc", &["VALUE EQU 1"]);
        assert_eq!(project.resolve(true).dependencies, ["src/first.inc", "src/second.inc"]);
    }

    #[test]
    fn stops_on_a_cycle_instead_of_looping_forever() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE a.inc"]);
        project.write("src/a.inc", &["    INCLUDE b.inc"]);
        project.write("src/b.inc", &["    INCLUDE a.inc"]);
        let resolution = project.resolve(true);
        assert_eq!(resolution.dependencies, ["src/a.inc", "src/b.inc"]);
        assert!(!resolution.has_errors());
    }

    #[test]
    fn the_project_root_is_spelled_as_a_dot() {
        let project = Fixture::new("main.asm");
        project.write("main.asm", &["    INCLUDE manzana.inc"]);
        project.write("manzana.inc", &["MANZANA DB 1"]);
        let resolution = project.resolve(true);
        assert_eq!(resolution.search_path, ["."]);
        assert_eq!(resolution.dependencies, ["manzana.inc"]);
    }

    #[test]
    fn an_included_source_that_is_already_a_module_is_not_also_a_dependency() {
        let project = Fixture::new("src/main.asm").with_modules(&["src/video.asm"]);
        project.write("src/main.asm", &["    INCLUDE video.asm"]);
        project.write("src/video.asm", &["VIDEO PROC"]);
        let resolution = project.resolve(true);
        assert!(resolution.dependencies.is_empty());
        assert!(!resolution.has_errors());
    }

    #[test]
    fn each_source_folder_joins_the_search_path_once() {
        let project = Fixture::new("src/main.asm").with_modules(&["src/video.asm", "audio/sound.asm"]);
        for source in ["src/main.asm", "src/video.asm", "audio/sound.asm"] {
            project.write(source, &["NOP"]);
        }
        assert_eq!(project.resolve(true).search_path, ["src", "audio"]);
    }

    #[test]
    fn reports_a_missing_include_at_its_own_line() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &[".DATA", "", "    INCLUDE manzana.inc", ".CODE"]);
        let resolution = project.resolve(true);
        assert!(resolution.has_errors());
        assert_eq!(codes(&resolution), ["build.include.missing"]);
        let problem = &resolution.problems[0];
        let location = problem.location.as_ref().unwrap();
        assert_eq!((location.line, location.column), (Some(3), Some(5)));
        assert_eq!(location.path, project.root.file("src/main.asm").to_string_lossy());
        assert_eq!(problem.arguments[0], "manzana.inc");
    }

    #[test]
    fn names_the_folder_the_file_is_actually_in() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE manzana.inc"]);
        project.write("sprite/manzana.inc", &["MANZANA DB 1"]);
        let resolution = project.resolve(true);
        assert_eq!(codes(&resolution), ["build.include.elsewhere"]);
        assert_eq!(resolution.problems[0].arguments, ["manzana.inc", "src", "sprite"]);
    }

    #[test]
    fn ignores_build_outputs_when_looking_for_the_file_elsewhere() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE manzana.inc"]);
        project.write("build/debug/manzana.inc", &["stale copy"]);
        assert_eq!(codes(&project.resolve(true)), ["build.include.missing"]);
    }

    #[test]
    fn reports_a_name_dos_tools_cannot_open() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE manzanas-grandes.inc"]);
        project.write("src/manzanas-grandes.inc", &["MANZANA DB 1"]);
        let resolution = project.resolve(true);
        assert!(resolution.has_errors());
        assert_eq!(codes(&resolution), ["path.dos.invalid"]);
        assert_eq!(resolution.problems[0].location.as_ref().unwrap().line, Some(1));
        // The file is still staged, so the tool reports whatever else is wrong with it.
        assert_eq!(resolution.dependencies, ["src/manzanas-grandes.inc"]);
    }

    #[test]
    fn a_native_target_accepts_a_long_name() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE manzanas-grandes.inc"]);
        project.write("src/manzanas-grandes.inc", &["MANZANA DB 1"]);
        let resolution = project.resolve(false);
        assert!(!resolution.has_errors());
        assert_eq!(resolution.dependencies, ["src/manzanas-grandes.inc"]);
    }

    #[test]
    fn an_include_reaching_outside_the_project_is_not_resolved() {
        let outer = TempDir::new("includes-outer");
        outer.write("secrets.inc", "PASSWORD DB 1");
        outer.write("project/src/main.asm", "    INCLUDE ../../secrets.inc\n");
        let project = Project { sources: Sources::entry_only("src/main.asm"), ..Project::hello("HELLO") };
        let resolution = resolve(&project, &outer.file("project"), true);
        assert!(resolution.has_errors());
        assert!(resolution.dependencies.is_empty());
    }

    /// An include from the tool's own folders stopped the build before the assembler, which would have found it.
    #[test]
    fn an_absolute_include_is_left_to_the_assembler() {
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    INCLUDE \\MASM\\INCLUDE\\DOS.INC", "    INCLUDE C:\\TASM\\MACROS.INC"]);
        let resolution = project.resolve(true);
        assert!(!resolution.has_errors(), "{:?}", resolution.problems);
        assert!(resolution.dependencies.is_empty());
    }

    #[test]
    fn an_include_written_in_another_case_is_staged_as_the_file_system_spells_it() {
        if !cfg!(windows) {
            return;
        }
        let project = Fixture::new("src/main.asm");
        project.write("src/main.asm", &["    include MANZANA.INC"]);
        project.write("src/manzana.inc", &["MANZANA DB 1"]);
        assert_eq!(project.resolve(true).dependencies, ["src/manzana.inc"]);
    }

    #[test]
    fn reads_the_name_an_include_line_writes() {
        let found = |line: &str| scan_includes(line).into_iter().map(|include| include.path).collect::<Vec<_>>();
        assert_eq!(found("include macros.inc ; helpers"), ["macros.inc"]);
        assert_eq!(found("  INCLUDE \"my macros.inc\""), ["my macros.inc"]);
        assert_eq!(found("Include 'lib\\io.inc' extra"), ["lib\\io.inc"]);
        assert_eq!(found("setup: INCLUDE setup.inc"), ["setup.inc"]);
        assert!(found("; INCLUDE old.inc").is_empty());
        assert!(found("INCLUDELIB kernel32.lib").is_empty());
        assert!(found("msg DB 'INCLUDE x.inc'").is_empty());
        assert!(found("INCLUDE").is_empty());
    }
}
