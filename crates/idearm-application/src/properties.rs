//! The settings of a project the user edits in Project Properties (ADR-023): reading them from the
//! description, and writing back the ones that changed once they are checked.
//!
//! A check that fails names its field in the code of the failure, `properties.<field>.<what>`, and
//! nothing is written.

use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::build::file_name_rules::validate_relative_path;
use idearm_domain::execution::dosbox;
use idearm_domain::model::{Project, target_profiles};
use idearm_domain::port::{ProjectRepository, ToolchainProvider};

use crate::entry_selection::{builds_only_the_entry, choose_entry};
use crate::paths::{self, fold};

/// What Project Properties edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectProperties {
    pub target_profile: String,
    pub cpu: String,
    /// Toolchain id.
    pub toolchain: String,
    /// `[run] environment`: `dosbox` for any DOSBox, one of its dialects, or `host`.
    pub run_environment: String,
    /// `[debug] backend`.
    pub debugger: String,
    /// The main file, relative to the project.
    pub entry: String,
    /// The folders an INCLUDE may name, relative to the project.
    pub include: Vec<String>,
}

impl ProjectProperties {
    pub fn of(project: &Project) -> Self {
        Self {
            target_profile: project.target.profile.clone(),
            cpu: project.target.cpu.clone(),
            toolchain: project.toolchain.id.clone(),
            run_environment: project.run.environment.clone(),
            debugger: project.debug.backend.clone(),
            entry: project.sources.entry.clone(),
            include: project.sources.include.clone(),
        }
    }
}

/// Changes the settings of a project.
pub struct EditProjectProperties<'a> {
    repository: &'a dyn ProjectRepository,
    toolchains: Vec<&'a dyn ToolchainProvider>,
}

impl<'a> EditProjectProperties<'a> {
    pub fn new(repository: &'a dyn ProjectRepository, toolchains: Vec<&'a dyn ToolchainProvider>) -> Self {
        Self { repository, toolchains }
    }

    /// Checks what changed, writes the description and returns the project after it.
    ///
    /// `last_read` is the project as it was last read in this session. When the description on disk
    /// cannot be read any more, the changes are made to it and a valid description is written over the
    /// broken one; without it the failure of reading is returned.
    pub fn save(
        &self,
        project_root: &Path,
        properties: &ProjectProperties,
        last_read: Option<&Project>,
    ) -> Result<Project, CodedError> {
        let (current, readable) = match (self.repository.load(project_root), last_read) {
            (Ok(project), _) => (project, true),
            (Err(_), Some(project)) => (project.clone(), false),
            (Err(failure), None) => return Err(failure),
        };
        let changed = self.changed(project_root, &current, properties)?;
        if readable {
            self.repository.save(project_root, &changed)?;
        } else {
            self.repository.replace(project_root, &changed)?;
        }
        Ok(changed)
    }

    /// `current` with the properties that differ from its own, each one checked first.
    fn changed(&self, root: &Path, current: &Project, properties: &ProjectProperties) -> Result<Project, CodedError> {
        let fail = |code: &str, message: String, arguments: &[&str]| {
            CodedError::new(code, message).with_arguments(arguments.iter().copied())
        };
        let mut project = current.clone();

        let profile = properties.target_profile.trim();
        let Ok(target) = target_profiles::require(profile) else {
            return Err(fail(
                "properties.profile.unknown",
                format!("Unknown target profile: {profile}"),
                &[profile],
            ));
        };
        let toolchain = properties.toolchain.trim();
        if profile != current.target.profile || toolchain != current.toolchain.id {
            let Some(provider) = self.toolchains.iter().find(|provider| provider.id() == toolchain) else {
                let message = format!("Unknown toolchain: {toolchain}");
                return Err(fail("properties.toolchain.unknown", message, &[toolchain]));
            };
            if !provider.supports().contains(&target.support()) {
                let message = format!("The {toolchain} toolchain does not build {profile} programs.");
                return Err(fail("properties.toolchain.unsupported", message, &[toolchain, profile]));
            }
            if toolchain != current.toolchain.id {
                project.toolchain.id = toolchain.to_string();
                // A constraint written for another assembler says nothing about this one.
                project.toolchain.version = provider.dialect().default_version.to_string();
            }
        }
        project.target.profile = profile.to_string();
        let cpu = properties.cpu.trim();
        project.target.cpu = if cpu.is_empty() {
            target.cpu_baseline.clone()
        } else {
            cpu.to_string()
        };

        // A path of the project, as the description spells it; DOS tools only open 8.3 names.
        let checked = |field: &str, path: &str, exists: fn(&Path) -> bool| -> Result<String, CodedError> {
            let path = path.trim().replace('\\', "/").trim_end_matches('/').to_string();
            if validate_relative_path(&path, false).is_err() {
                let message = format!("Not a path inside the project: {path}");
                return Err(fail(&format!("properties.{field}.invalid"), message, &[&path]));
            }
            if !exists(&paths::resolve(root, &path)) {
                let message = format!("Not found in the project: {path}");
                return Err(fail(&format!("properties.{field}.missing"), message, &[&path]));
            }
            if validate_relative_path(&path, target.is_dos()).is_err() {
                let message = format!("DOS tools cannot open it, every part of the path must be an 8.3 name: {path}");
                return Err(fail(&format!("properties.{field}.dos-name"), message, &[&path]));
            }
            Ok(path)
        };
        if fold(&properties.entry) != fold(&current.sources.entry) {
            let entry = checked("entry", &properties.entry, paths::is_regular_file)?;
            project.sources = choose_entry(&current.sources, &entry, builds_only_the_entry(&current.sources));
        }
        if properties.include != current.sources.include {
            let known = |folder: &str| current.sources.include.iter().any(|kept| kept == folder);
            let mut include: Vec<String> = Vec::new();
            for folder in properties.include.iter().filter(|folder| !folder.trim().is_empty()) {
                // A folder the description already named is kept as it is, even when it is gone.
                let folder = if known(folder) {
                    folder.clone()
                } else {
                    checked("include", folder, paths::is_directory)?
                };
                if !include.iter().any(|listed| fold(listed) == fold(&folder)) {
                    include.push(folder);
                }
            }
            project.sources.include = include;
        }

        let environment = properties.run_environment.trim();
        if !environment.is_empty() && environment != current.run.environment {
            project.run.environment = environment.to_string();
            project.run.isolation = if dosbox::is_dosbox(environment) {
                "required"
            } else {
                "native"
            }
            .into();
        }
        let debugger = properties.debugger.trim();
        if !debugger.is_empty() {
            project.debug.backend = debugger.to_string();
        }
        Ok(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::tests::Offered;
    use crate::testing::{FakeRepository, TempDir};
    use idearm_domain::model::Sources;

    /// A DOS project whose entry and one more source exist on disk.
    fn project_on_disk(folder: &TempDir) -> Project {
        folder.write("src/main.asm", "; entry\n");
        folder.write("src/other.asm", "; another\n");
        folder.create_dir("inc");
        folder.create_dir("macros_largos");
        let sources = Sources {
            modules: vec!["src/*.asm".into()],
            ..Sources::entry_only("src/main.asm")
        };
        Project {
            sources,
            ..Project::hello("demo")
        }
    }

    fn save(
        folder: &TempDir,
        repository: &FakeRepository,
        properties: &ProjectProperties,
    ) -> Result<Project, CodedError> {
        let (tasm, masm, nasm) = (Offered::tasm(true), Offered::masm(false), Offered::nasm(true));
        EditProjectProperties::new(repository, vec![&tasm, &masm, &nasm]).save(folder.path(), properties, None)
    }

    /// Saves `change` made to the properties of the project, which must be refused without writing.
    fn refused(change: impl FnOnce(&mut ProjectProperties)) -> CodedError {
        let folder = TempDir::new("properties-refused");
        let repository = FakeRepository::holding(project_on_disk(&folder));
        let mut properties = ProjectProperties::of(&project_on_disk(&folder));
        change(&mut properties);
        let failure = save(&folder, &repository, &properties).unwrap_err();
        assert!(
            repository.saved_roots().is_empty(),
            "nothing is written when a check fails"
        );
        failure
    }

    #[test]
    fn the_properties_are_read_from_the_project() {
        let project = Project::hello("demo");
        assert_eq!(
            ProjectProperties::of(&project),
            ProjectProperties {
                target_profile: "dos-exe-16".into(),
                cpu: "8086".into(),
                toolchain: "borland-tasm".into(),
                run_environment: "dosbox".into(),
                debugger: "emu8086".into(),
                entry: "src/main.asm".into(),
                include: Vec::new(),
            }
        );
    }

    #[test]
    fn saving_what_was_read_changes_nothing() {
        let folder = TempDir::new("properties-same");
        let project = project_on_disk(&folder);
        let repository = FakeRepository::holding(project.clone());
        assert_eq!(
            save(&folder, &repository, &ProjectProperties::of(&project)).unwrap(),
            project
        );
    }

    #[test]
    fn every_changed_field_is_written() {
        let folder = TempDir::new("properties-all");
        let project = project_on_disk(&folder);
        let repository = FakeRepository::holding(project.clone());
        let mut properties = ProjectProperties {
            target_profile: "dos-exe-16".into(),
            cpu: "80286".into(),
            toolchain: "microsoft-masm".into(),
            run_environment: "dosbox-x".into(),
            debugger: "external".into(),
            entry: "src\\other.asm".into(),
            include: vec!["inc/".into(), "inc\\".into()],
        };
        // Another letter case names the same folder only where the file system says so.
        if cfg!(windows) {
            properties.include.push("INC".into());
        }

        let saved = save(&folder, &repository, &properties).unwrap();

        assert_eq!(
            (saved.target.profile.as_str(), saved.target.cpu.as_str()),
            ("dos-exe-16", "80286")
        );
        assert_eq!(
            (saved.toolchain.id.as_str(), saved.toolchain.version.as_str()),
            ("microsoft-masm", ">=6.11")
        );
        assert_eq!(
            (saved.run.environment.as_str(), saved.run.isolation.as_str()),
            ("dosbox-x", "required")
        );
        assert_eq!(saved.debug.backend, "external");
        // The pattern already covers the file that was the entry.
        assert_eq!(
            (saved.sources.entry.as_str(), saved.sources.modules),
            ("src/other.asm", vec!["src/*.asm".into()])
        );
        assert_eq!(saved.sources.include, ["inc"]);
        assert_eq!(
            (saved.info, saved.build, saved.dist),
            (project.info, project.build, project.dist)
        );
        assert_eq!(repository.saved_roots(), [folder.path()]);
    }

    #[test]
    fn a_project_moves_to_a_native_target_with_a_toolchain_that_builds_it() {
        let folder = TempDir::new("properties-native");
        let project = project_on_disk(&folder);
        folder.write("src/programa_largo.asm", "; a long name\n");
        let repository = FakeRepository::holding(project.clone());
        let properties = ProjectProperties {
            target_profile: "win-pe64-console".into(),
            cpu: " ".into(),
            toolchain: "nasm".into(),
            run_environment: "host".into(),
            debugger: "gdb".into(),
            entry: "src/programa_largo.asm".into(),
            include: vec!["macros_largos".into()],
        };

        let saved = save(&folder, &repository, &properties).unwrap();

        assert_eq!(
            (saved.target.profile.as_str(), saved.target.cpu.as_str()),
            ("win-pe64-console", "x86-64")
        );
        assert_eq!(
            (saved.toolchain.id.as_str(), saved.toolchain.version.as_str()),
            ("nasm", ">=2.14")
        );
        assert_eq!(
            (saved.run.environment.as_str(), saved.run.isolation.as_str()),
            ("host", "native")
        );
        assert_eq!(saved.sources.entry, "src/programa_largo.asm");
        assert_eq!(saved.sources.include, ["macros_largos"]);
    }

    #[test]
    fn an_unknown_profile_is_refused() {
        let failure = refused(|properties| properties.target_profile = "amiga-68k".into());
        assert_eq!(failure.code, "properties.profile.unknown");
        assert_eq!(failure.arguments, ["amiga-68k"]);
    }

    #[test]
    fn a_toolchain_that_does_not_build_the_profile_is_refused() {
        let failure = refused(|properties| properties.toolchain = "nasm".into());
        assert_eq!(failure.code, "properties.toolchain.unsupported");
        assert_eq!(failure.arguments, ["nasm", "dos-exe-16"]);
        // Changing only the profile leaves the toolchain behind as well.
        let failure = refused(|properties| properties.target_profile = "win-pe32-console".into());
        assert_eq!(failure.code, "properties.toolchain.unsupported");
        assert_eq!(failure.arguments, ["borland-tasm", "win-pe32-console"]);

        let failure = refused(|properties| properties.toolchain = "gas".into());
        assert_eq!(
            (failure.code.as_str(), failure.arguments),
            ("properties.toolchain.unknown", vec!["gas".into()])
        );
    }

    #[test]
    fn a_main_file_that_does_not_exist_is_refused() {
        let failure = refused(|properties| properties.entry = "src/gone.asm".into());
        assert_eq!(failure.code, "properties.entry.missing");
        assert_eq!(failure.arguments, ["src/gone.asm"]);
        // A folder is not a main file, and a path that leaves the project is not one of its files.
        assert_eq!(
            refused(|properties| properties.entry = "src".into()).code,
            "properties.entry.missing"
        );
        assert_eq!(
            refused(|properties| properties.entry = "../main.asm".into()).code,
            "properties.entry.invalid"
        );
        assert_eq!(
            refused(|properties| properties.entry = String::new()).code,
            "properties.entry.invalid"
        );
    }

    #[test]
    fn an_include_folder_that_does_not_exist_is_refused() {
        let failure = refused(|properties| properties.include = vec!["inc".into(), "gone".into()]);
        assert_eq!(
            (failure.code.as_str(), failure.arguments),
            ("properties.include.missing", vec!["gone".into()])
        );
        // A file is not a folder.
        let failure = refused(|properties| properties.include = vec!["src/main.asm".into()]);
        assert_eq!(failure.code, "properties.include.missing");
        assert_eq!(
            refused(|properties| properties.include = vec!["C:/inc".into()]).code,
            "properties.include.invalid"
        );
    }

    #[test]
    fn a_dos_project_refuses_names_its_tools_cannot_open() {
        let failure = refused(|properties| properties.include = vec!["macros_largos".into()]);
        assert_eq!(failure.code, "properties.include.dos-name");
        assert_eq!(failure.arguments, ["macros_largos"]);
    }

    #[test]
    fn what_did_not_change_is_not_checked() {
        let folder = TempDir::new("properties-unchanged");
        let mut project = project_on_disk(&folder);
        // As after the main file and an include folder were deleted outside the IDE.
        project.sources.entry = "src/gone.asm".into();
        project.sources.include = vec!["gone".into()];
        let repository = FakeRepository::holding(project.clone());
        let properties = ProjectProperties {
            debugger: "external".into(),
            ..ProjectProperties::of(&project)
        };

        let saved = save(&folder, &repository, &properties).unwrap();

        assert_eq!(saved.debug.backend, "external");
        assert_eq!(saved.sources, project.sources);
        // Another folder is added beside the one that is gone.
        let more = ProjectProperties {
            include: vec!["gone".into(), "inc".into()],
            ..ProjectProperties::of(&project)
        };
        assert_eq!(
            save(&folder, &repository, &more).unwrap().sources.include,
            ["gone", "inc"]
        );
    }

    #[test]
    fn a_project_that_cannot_be_read_is_written_again_from_the_one_last_read() {
        let folder = TempDir::new("properties-recovered");
        let last_read = project_on_disk(&folder);
        let repository = FakeRepository::empty();
        let tasm = Offered::tasm(true);
        let edit = EditProjectProperties::new(&repository, vec![&tasm]);
        let properties = ProjectProperties {
            cpu: "80186".into(),
            ..ProjectProperties::of(&last_read)
        };

        assert_eq!(
            edit.save(folder.path(), &properties, None).unwrap_err().code,
            "project.not-found"
        );
        assert!(repository.saved_roots().is_empty());

        let saved = edit.save(folder.path(), &properties, Some(&last_read)).unwrap();
        assert_eq!(saved.target.cpu, "80186");
        assert_eq!(saved.sources, last_read.sources);
        assert_eq!(repository.saved_roots(), [folder.path()]);
    }
}
