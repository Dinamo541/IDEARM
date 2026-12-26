//! Creating a project, setting up a folder and changing the properties of a project (ADR-023).

use std::path::{Path, PathBuf};
use std::{env, fs};

use idearm_application as application;
use idearm_application::knowledge::{ExampleRequest, InstantiateExampleProject};
use idearm_application::{CreateProject, ProjectSetup};
use idearm_contract::{
    CommandError, CreatedProject, DebuggerOption, FolderSetup, FolderSurvey, LoadedProjectProperties, ProjectChoices,
    ProjectOptions, ProjectProperties, ProjectSummary, TargetFamily, TargetOption, ToolchainOption,
};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model;

use super::project::summary;
use super::{Backend, wire};

/// Where the examples go when no project is open: `IDEARM_Projects` in the home of the user, as in the Java
/// product.
fn examples_folder() -> PathBuf {
    env::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("IDEARM_Projects")
}

fn choices(choices: &ProjectChoices) -> application::ProjectOptions {
    application::ProjectOptions {
        target_profile: choices.target_profile.clone(),
        cpu: choices.cpu.clone(),
        toolchain_id: choices.toolchain.clone(),
        // The version constraint follows from the toolchain.
        toolchain_version: None,
        debug_backend: choices.debugger.clone(),
    }
}

fn target_option(target: application::TargetOptions) -> TargetOption {
    let toolchain = |toolchain: application::ToolchainOption| ToolchainOption {
        id: toolchain.id,
        installed: toolchain.installed,
        debuggers: toolchain
            .debuggers
            .into_iter()
            .map(|debugger| DebuggerOption {
                id: debugger.id.into(),
                name: debugger.name.map(str::to_string),
                installed: debugger.installed,
            })
            .collect(),
    };
    TargetOption {
        family: if target.profile.is_dos() {
            TargetFamily::Dos
        } else {
            TargetFamily::Native
        },
        bits: target.profile.code_mode,
        default_cpu: target.profile.cpu_baseline,
        platform: target.profile.platform,
        profile: target.profile.id,
        cpus: target.cpus,
        toolchains: target.toolchains.into_iter().map(toolchain).collect(),
        default_toolchain: target.default_toolchain,
        default_debugger: target.default_debugger.into(),
        run_environments: target.run_environments,
    }
}

fn properties(project: &model::Project, recovered: bool) -> LoadedProjectProperties {
    let read = application::ProjectProperties::of(project);
    LoadedProjectProperties {
        properties: ProjectProperties {
            target_profile: read.target_profile,
            cpu: read.cpu,
            toolchain: read.toolchain,
            run_environment: read.run_environment,
            debugger: read.debugger,
            entry: read.entry,
            include: read.include,
        },
        recovered,
    }
}

impl Backend {
    /// What the project dialogs offer on this machine. Nothing is written.
    pub fn project_options(&self) -> ProjectOptions {
        ProjectOptions {
            targets: self
                .services
                .project_setup()
                .options()
                .into_iter()
                .map(target_option)
                .collect(),
            default_target: application::dialog_target_profile(std::env::consts::OS).into(),
        }
    }

    /// Creates a project in a new folder named after it, inside `parent`.
    pub fn create_project(
        &self,
        parent: &str,
        name: &str,
        chosen: &ProjectChoices,
    ) -> Result<CreatedProject, CommandError> {
        let project = CreateProject::new(&self.services.projects)
            .create_in_parent(Path::new(parent), name, &choices(chosen))
            .map_err(wire::error)?;
        let root = absolute_normalized(Path::new(parent)).join(&project.info.name);
        self.remember_project(&root, &project);
        Ok(CreatedProject {
            starter: project.sources.entry.clone(),
            project: summary(wire::path(&root), project),
        })
    }

    /// Makes a project out of the code of an example of the Academic Center, in a folder of its own next
    /// to the project `beside`, or in [`examples_folder`] when no project is open. Nothing that exists is
    /// written over: the folder takes a name nobody has.
    pub fn open_example(&self, beside: Option<&str>, name: &str, code: &str) -> Result<CreatedProject, CommandError> {
        let parent = beside
            .and_then(|root| absolute_normalized(Path::new(root)).parent().map(Path::to_path_buf))
            .unwrap_or_else(examples_folder);
        // A parent that cannot be made is reported by the creation itself.
        let _ = fs::create_dir_all(&parent);
        let request = ExampleRequest {
            parent_directory: &parent,
            base_project_name: name,
            example_code: code,
            target_profile: None,
            cpu: None,
            toolchain_id: None,
        };
        let example = InstantiateExampleProject::new(&self.services.projects)
            .execute(&request)
            .map_err(wire::error)?;
        self.remember_project(&example.project_directory, &example.project);
        Ok(CreatedProject {
            starter: example.project.sources.entry.clone(),
            project: summary(wire::path(&example.project_directory), example.project),
        })
    }

    /// What a folder holds, for the dialog that sets it up. Nothing is written.
    pub fn survey_folder(&self, folder: &str) -> Result<FolderSurvey, CommandError> {
        let survey = self
            .services
            .project_setup()
            .survey(Path::new(folder))
            .map_err(wire::error)?;
        let (target_profile, toolchain) = survey.proposal.unzip();
        Ok(FolderSurvey {
            has_description: survey.has_description,
            has_gitignore: survey.has_gitignore,
            name: survey.name,
            sources: survey.sources,
            main_file: survey.main_file,
            target_profile,
            toolchain,
            enclosing_project: survey.enclosing_project.as_deref().map(wire::path),
        })
    }

    /// Writes into a folder what `setup` asks for. Returns the project when its description was written.
    pub fn set_up_folder(
        &self,
        folder: &str,
        name: Option<&str>,
        setup: &FolderSetup,
        chosen: &ProjectChoices,
    ) -> Result<Option<ProjectSummary>, CommandError> {
        let root = Path::new(folder);
        // A folder may be named in ways a project cannot, such as with spaces.
        let given = name.filter(|name| !name.trim().is_empty());
        let name = given.map_or_else(|| ProjectSetup::name_of(root), str::to_string);
        let setup = application::FolderSetup {
            description: setup.description,
            gitignore: setup.gitignore,
            starter: setup.starter,
            entry: setup.entry.clone(),
        };
        let project = CreateProject::new(&self.services.projects)
            .create_in_directory(root, Some(&name), &choices(chosen), &setup)
            .map_err(wire::error)?;
        // Its sources are read again by the next editor query: which of them belong to it may have changed.
        self.forget_symbols(folder);
        Ok(project.map(|project| {
            self.remember_project(root, &project);
            summary(folder.into(), project)
        }))
    }

    /// The properties of a project: the ones of its description, or the ones last read in this session
    /// when the description cannot be read any more.
    pub fn get_project_properties(&self, project_root: &str) -> Result<LoadedProjectProperties, CommandError> {
        let root = Path::new(project_root);
        match self.load_project(root) {
            Ok(project) => Ok(properties(&project, false)),
            Err(failure) => self
                .last_read(root)
                .map(|project| properties(&project, true))
                .ok_or_else(|| wire::error(failure)),
        }
    }

    /// Checks and writes the properties that changed. Returns the project after it.
    pub fn save_project_properties(
        &self,
        project_root: &str,
        changed: &ProjectProperties,
    ) -> Result<ProjectSummary, CommandError> {
        let root = Path::new(project_root);
        let wanted = application::ProjectProperties {
            target_profile: changed.target_profile.clone(),
            cpu: changed.cpu.clone(),
            toolchain: changed.toolchain.clone(),
            run_environment: changed.run_environment.clone(),
            debugger: changed.debugger.clone(),
            entry: changed.entry.clone(),
            include: changed.include.clone(),
        };
        let project = self
            .services
            .edit_properties()
            .save(root, &wanted, self.last_read(root).as_ref())
            .map_err(wire::error)?;
        self.remember_project(root, &project);
        // Its sources are read again by the next editor query, as the new settings say to read them.
        self.forget_symbols(project_root);
        Ok(summary(project_root.into(), project))
    }
}
