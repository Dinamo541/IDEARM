//! Works out the sources of a project after the user picks a different main file.
//!
//! The main file is `[sources] entry`: the module assembled first, the one that
//! names the executable, and the one the program starts in. Changing it is not
//! only a matter of writing the new path, because `modules` has to keep making
//! sense next to it:
//!
//! - A literal module list that also names the new entry would make the planner
//!   see the same file twice and refuse the project with `path.collision`.
//! - A literal module list names every file that is built, so dropping the
//!   previous main from it would quietly stop compiling a file the user never
//!   asked to remove; the two are swapped instead.
//! - A pattern such as `src/*.asm` already covers both files, and `source_set`
//!   takes the entry back out when it expands, so it is left exactly as it is.
//!
//! "Build only this file" is the same setting seen from the other side: an empty
//! `modules` means the entry and whatever it INCLUDEs are the whole program,
//! which is what a folder of one-file exercises needs. Linked together instead,
//! each executable carries the code of every other exercise, the program starts
//! in whichever module came first, and the link fails outright as soon as two of
//! them export the same name (verified with TLINK 3.01: `Error: MAIN defined in
//! module EJERCIC2.ASM is duplicated in module EJERCIC1.ASM`).

use idearm_domain::model::Sources;

use crate::paths::fold;
use crate::source_set::is_pattern;

/// The sources after choosing `entry` (a project-relative path) as the main file.
/// `only_this_file` says whether the entry alone is the program, rather than one
/// module among several.
pub fn choose_entry(current: &Sources, entry: &str, only_this_file: bool) -> Sources {
    let chosen = entry.replace('\\', "/").trim().to_string();
    let modules = if only_this_file {
        Vec::new()
    } else if current.modules.is_empty() {
        // Leaving "build only this file" behind: every .asm beside the main file joins in, the way a project
        // created by the IDE is set up.
        vec![match chosen.rfind('/') {
            Some(slash) => format!("{}/*.asm", &chosen[..slash]),
            None => "*.asm".to_string(),
        }]
    } else {
        let same_file = |module: &String, path: &str| fold(module) == fold(path);
        let mut modules: Vec<String> = current
            .modules
            .iter()
            .filter(|module| is_pattern(module) || !same_file(module, &chosen))
            .cloned()
            .collect();
        let patterns = modules.iter().any(|module| is_pattern(module));
        let old_entry_listed = modules.iter().any(|module| same_file(module, &current.entry));
        if !patterns && !same_file(&current.entry, &chosen) && !old_entry_listed {
            modules.push(current.entry.clone());
            modules.sort();
        }
        modules
    };
    Sources {
        entry: chosen,
        modules,
        include: current.include.clone(),
        exclude: current.exclude.clone(),
    }
}

/// Whether the project builds the main file on its own, which is how the IDE shows the choice as a switch.
pub fn builds_only_the_entry(sources: &Sources) -> bool {
    sources.modules.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(entry: &str, modules: &[&str]) -> Sources {
        Sources {
            modules: modules.iter().map(|module| module.to_string()).collect(),
            ..Sources::entry_only(entry)
        }
    }

    #[test]
    fn a_pattern_already_covers_both_files_so_it_is_left_alone() {
        let chosen = choose_entry(&sources("src/main.asm", &["src/*.asm"]), "src/video.asm", false);
        assert_eq!(chosen.entry, "src/video.asm");
        assert_eq!(chosen.modules, ["src/*.asm"]);
    }

    /// The planner sees the same file twice and refuses the project, so a literal copy of the entry must go.
    #[test]
    fn a_literal_copy_of_the_new_main_file_is_taken_out_of_the_modules() {
        let current = sources("src/main.asm", &["src/video.asm", "src/*.inc.asm"]);
        assert_eq!(
            choose_entry(&current, "src/video.asm", false).modules,
            ["src/*.inc.asm"]
        );
    }

    /// An imported project names every file it builds, so the two simply swap places.
    #[test]
    fn a_literal_list_swaps_the_old_main_file_for_the_new_one() {
        let current = sources("src/main.asm", &["src/teclado.asm", "src/video.asm"]);
        let chosen = choose_entry(&current, "src/video.asm", false);
        assert_eq!(chosen.entry, "src/video.asm");
        assert_eq!(chosen.modules, ["src/main.asm", "src/teclado.asm"]);
    }

    #[test]
    fn the_old_main_file_is_not_added_twice() {
        let current = sources("src/main.asm", &["src/main.asm", "src/video.asm"]);
        assert_eq!(choose_entry(&current, "src/video.asm", false).modules, ["src/main.asm"]);
    }

    /// Windows and DOS match names without regard to case, so MAIN.ASM and main.asm are the same file.
    #[test]
    fn a_module_that_only_differs_in_case_is_still_the_same_file() {
        let current = sources("src/main.asm", &["SRC/VIDEO.ASM"]);
        assert_eq!(choose_entry(&current, "src/video.asm", false).modules, ["src/main.asm"]);
    }

    #[test]
    fn building_only_the_main_file_empties_the_modules() {
        let chosen = choose_entry(&sources("src/main.asm", &["src/*.asm"]), "src/ejercicio2.asm", true);
        assert_eq!(chosen.entry, "src/ejercicio2.asm");
        assert!(chosen.modules.is_empty());
        assert!(builds_only_the_entry(&chosen));
    }

    #[test]
    fn leaving_that_behind_brings_back_the_folder_of_the_main_file() {
        let chosen = choose_entry(&sources("src/ejercicio2.asm", &[]), "src/ejercicio2.asm", false);
        assert_eq!(chosen.modules, ["src/*.asm"]);
        assert!(!builds_only_the_entry(&chosen));
    }

    #[test]
    fn a_main_file_at_the_project_root_gets_the_pattern_of_the_root() {
        assert_eq!(
            choose_entry(&sources("main.asm", &[]), "main.asm", false).modules,
            ["*.asm"]
        );
    }

    #[test]
    fn the_include_folders_and_exclusions_are_untouched() {
        let mut current = sources("src/main.asm", &["src/*.asm"]);
        current.include = vec!["sprite".into()];
        current.exclude = vec!["src/old.asm".into()];
        let chosen = choose_entry(&current, "src/video.asm", false);
        assert_eq!(chosen.include, ["sprite"]);
        assert_eq!(chosen.exclude, ["src/old.asm"]);
    }

    #[test]
    fn a_backslash_path_is_stored_the_way_the_project_file_spells_paths() {
        let chosen = choose_entry(&sources("src/main.asm", &["src/*.asm"]), "src\\video.asm", false);
        assert_eq!(chosen.entry, "src/video.asm");
    }
}
