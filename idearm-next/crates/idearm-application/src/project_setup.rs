//! What the dialogs that create and set up a project show before anything is written (ADR-023): the
//! choices this machine offers for each target, and what a folder already holds.
//!
//! Which toolchain builds a target, which debugger reads its programs and whether their tools are here
//! is asked of the providers and of the tool registry, so a new toolchain needs no change here.

use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::execution::dosbox;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{DebugConfiguration, TargetProfile, target_profiles};
use idearm_domain::port::{ToolRegistry, ToolchainProvider};

use crate::classify::{SourceClassifier, draft, names_its_start};
use crate::create::{default_debugger, default_toolchain, run_configuration, scan_failed};
use crate::import::{declares_start, discover_sources, sanitized_name};
use crate::paths;

/// A debugger a project may name in `[debug] backend`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebuggerOption {
    /// `emu8086`, `external` or `gdb`.
    pub id: &'static str,
    /// How the user knows the DOS debugger of the toolchain, such as "Turbo Debugger"; nothing for the others.
    pub name: Option<&'static str>,
    /// Whether it can be used on this machine. The built-in emulator always can.
    pub installed: bool,
}

/// A toolchain that builds a target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainOption {
    pub id: String,
    /// Whether its tools are on this machine.
    pub installed: bool,
    /// The debuggers of a program it builds for the target, the default one first.
    pub debuggers: Vec<DebuggerOption>,
}

/// What a project for one target may choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetOptions {
    pub profile: TargetProfile,
    /// The CPUs a program for the target may be written for, the oldest first.
    pub cpus: Vec<String>,
    /// The toolchains that build the target, those whose tools are here first.
    pub toolchains: Vec<ToolchainOption>,
    /// The toolchain a new project starts with: the usual one of the target when its tools are here or
    /// none are, else the first whose tools are.
    pub default_toolchain: String,
    pub default_debugger: &'static str,
    /// The values of `[run] environment`, the default one first.
    pub run_environments: Vec<String>,
}

/// What a folder holds, as far as setting it up needs to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSurvey {
    pub has_description: bool,
    pub has_gitignore: bool,
    /// The project name the folder's own name gives.
    pub name: String,
    /// Its `.asm` files, relative to it, in path order.
    pub sources: Vec<String>,
    /// The main file to propose: the only source that names its start (`END label`, `.STARTUP`, a public
    /// `main` or `_start`), else the only one with a procedure of a usual name, else the only source.
    pub main_file: Option<String>,
    /// How the main file looks to be built: its target profile and its toolchain.
    pub proposal: Option<(String, String)>,
    /// The nearest folder above it that has an `idearm.toml`: the project it lies in.
    pub enclosing_project: Option<PathBuf>,
}

/// Answers the questions of the project dialogs with the toolchains and the tools of this machine.
pub struct ProjectSetup<'a> {
    tools: &'a dyn ToolRegistry,
    toolchains: Vec<&'a dyn ToolchainProvider>,
}

impl<'a> ProjectSetup<'a> {
    /// `toolchains` are in order of preference.
    pub fn new(tools: &'a dyn ToolRegistry, toolchains: Vec<&'a dyn ToolchainProvider>) -> Self {
        Self { tools, toolchains }
    }

    /// Every target profile with what a project for it may choose.
    pub fn options(&self) -> Vec<TargetOptions> {
        target_profiles::all()
            .into_iter()
            .map(|profile| self.target_options(profile))
            .collect()
    }

    fn target_options(&self, profile: TargetProfile) -> TargetOptions {
        let builds = |provider: &&dyn ToolchainProvider| provider.supports().contains(&profile.support());
        let mut toolchains: Vec<ToolchainOption> = self
            .toolchains
            .iter()
            .copied()
            .filter(builds)
            .map(|provider| ToolchainOption {
                id: provider.id().to_string(),
                installed: provider
                    .resolve(&draft(provider.id(), &provider.dialect(), &profile), self.tools)
                    .is_ok(),
                debuggers: self.debuggers(provider, &profile),
            })
            .collect();
        // A stable sort: among equals the order of the providers stays.
        toolchains.sort_by_key(|toolchain| !toolchain.installed);
        let usual = default_toolchain(&profile);
        let usual_fits = toolchains
            .iter()
            .any(|toolchain| toolchain.id == usual && toolchain.installed);
        let default_toolchain = match toolchains.first() {
            Some(first) if first.installed && !usual_fits => first.id.clone(),
            _ => usual.to_string(),
        };

        let mut run_environments = vec![run_configuration(&profile).environment];
        if profile.is_dos() {
            // "Any DOSBox" first, then the dialects a project may ask for by name.
            let here = dosbox::PREFERENCE
                .iter()
                .filter(|dialect| self.tools.find(dialect).is_some());
            run_environments.extend(here.map(|dialect| dialect.to_string()));
        }
        TargetOptions {
            cpus: cpus(&profile),
            toolchains,
            default_toolchain,
            default_debugger: default_debugger(&profile),
            run_environments,
            profile,
        }
    }

    /// A native program is debugged by GDB. A DOS one by the built-in emulator, or by the DOS debugger
    /// that reads what the toolchain writes, when the toolchain has one.
    fn debuggers(&self, provider: &dyn ToolchainProvider, profile: &TargetProfile) -> Vec<DebuggerOption> {
        if !profile.is_dos() {
            let installed = self.tools.find(DebugConfiguration::GDB).is_some();
            return vec![DebuggerOption {
                id: DebugConfiguration::GDB,
                name: None,
                installed,
            }];
        }
        let mut debuggers = vec![DebuggerOption {
            id: DebugConfiguration::EMULATOR,
            name: None,
            installed: true,
        }];
        if let Some(external) = provider.external_debugger() {
            debuggers.push(DebuggerOption {
                id: DebugConfiguration::EXTERNAL,
                name: Some(external.name),
                installed: external.tool_ids.iter().any(|tool| self.tools.find(tool).is_some()),
            });
        }
        debuggers
    }

    /// The project name the name of a folder gives.
    pub fn name_of(folder: &Path) -> String {
        sanitized_name(&absolute_normalized(folder))
    }

    /// Reads what `folder` holds. Nothing is written.
    pub fn survey(&self, folder: &Path) -> Result<FolderSurvey, CodedError> {
        let root = absolute_normalized(folder);
        if !paths::is_directory(&root) {
            let shown = root.to_string_lossy();
            return Err(
                CodedError::new("project.folder.invalid", format!("The folder does not exist: {shown}"))
                    .with_arguments([shown]),
            );
        }
        let found = discover_sources(&root).map_err(|failure| scan_failed(&root, &failure))?;
        // What the source itself says counts first; the name of a procedure is only a guess.
        let only = |starts: fn(&Path) -> bool| match found.iter().filter(|file| starts(file)).collect::<Vec<_>>()[..] {
            [only] => Some(only),
            _ => None,
        };
        let main = only(names_its_start)
            .or_else(|| only(declares_start))
            .or(match &found[..] {
                [only] => Some(only),
                _ => None,
            });
        let proposal = main.and_then(|main| {
            let classified = SourceClassifier::new(self.tools, self.toolchains.clone()).classify(main);
            classified
                .best()
                .map(|best| (best.target_profile.clone(), best.toolchain.clone()))
        });
        let relative = |file: &PathBuf| paths::relative_slashed(&root, file);
        Ok(FolderSurvey {
            has_description: paths::is_regular_file(&root.join("idearm.toml")),
            has_gitignore: root.join(".gitignore").exists(),
            name: Self::name_of(&root),
            main_file: main.and_then(relative),
            proposal,
            sources: found.iter().filter_map(relative).collect(),
            enclosing_project: root
                .ancestors()
                .skip(1)
                .find(|above| paths::is_regular_file(&above.join("idearm.toml")))
                .map(Path::to_path_buf),
        })
    }
}

/// The CPUs a program for the target may be written for: a 16-bit program up to the 80386, whose
/// instructions the DOS assemblers accept in 16-bit code; any other only for the CPU of its target.
fn cpus(profile: &TargetProfile) -> Vec<String> {
    let known: &[&str] = if profile.code_mode == 16 {
        &["8086", "80186", "80286", "80386"]
    } else {
        &[]
    };
    let from = known.iter().position(|cpu| *cpu == profile.cpu_baseline);
    match from {
        Some(from) => known[from..].iter().map(|cpu| cpu.to_string()).collect(),
        None => vec![profile.cpu_baseline.clone()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::tests::Offered;
    use crate::testing::{FakeRegistry, FakeToolchain, TempDir};
    use idearm_domain::model::{HostKind, ToolInstallation};

    fn found(ids: &'static [&'static str]) -> FakeRegistry {
        FakeRegistry::with(move |id| {
            ids.contains(&id)
                .then(|| ToolInstallation::registered(id, "1.0", format!("{id}.exe"), HostKind::Win64))
        })
    }

    fn of<'a>(options: &'a [TargetOptions], profile: &str) -> &'a TargetOptions {
        options
            .iter()
            .find(|target| target.profile.id == profile)
            .expect("every profile is listed")
    }

    #[test]
    fn every_target_lists_the_toolchains_that_build_it_with_the_installed_ones_first() {
        let (tasm, masm, nasm) = (Offered::tasm(false), Offered::masm(true), Offered::nasm(true));
        let registry = FakeRegistry::empty();
        let options = ProjectSetup::new(&registry, vec![&tasm, &masm, &nasm]).options();

        let profiles: Vec<&str> = options.iter().map(|target| target.profile.id.as_str()).collect();
        assert_eq!(
            profiles,
            ["dos-exe-16", "win-pe64-console", "win-pe32-console", "linux-elf64"]
        );
        let listed = |profile: &str| -> Vec<(String, bool)> {
            let toolchains = of(&options, profile).toolchains.iter();
            toolchains
                .map(|toolchain| (toolchain.id.clone(), toolchain.installed))
                .collect()
        };
        assert_eq!(
            listed("dos-exe-16"),
            [
                ("microsoft-masm".to_string(), true),
                ("borland-tasm".to_string(), false)
            ]
        );
        assert_eq!(listed("win-pe64-console"), [("nasm".to_string(), true)]);
        // The fake NASM has no linker for Linux, as on Windows.
        assert_eq!(listed("linux-elf64"), [("nasm".to_string(), false)]);
    }

    #[test]
    fn the_default_toolchain_is_the_usual_one_unless_only_another_is_installed() {
        let registry = FakeRegistry::empty();
        let default_for_dos = |tasm: bool, masm: bool| {
            let (tasm, masm) = (Offered::tasm(tasm), Offered::masm(masm));
            of(
                &ProjectSetup::new(&registry, vec![&tasm, &masm]).options(),
                "dos-exe-16",
            )
            .default_toolchain
            .clone()
        };
        assert_eq!(default_for_dos(true, true), "borland-tasm");
        assert_eq!(default_for_dos(false, false), "borland-tasm");
        assert_eq!(default_for_dos(false, true), "microsoft-masm");
    }

    #[test]
    fn the_debuggers_follow_the_target_the_toolchain_and_the_tools_of_this_machine() {
        let (tasm, masm, nasm) = (FakeToolchain::borland(), Offered::masm(true), Offered::nasm(true));
        let ids = |toolchain: &ToolchainOption| -> Vec<(&str, Option<&str>, bool)> {
            toolchain
                .debuggers
                .iter()
                .map(|debugger| (debugger.id, debugger.name, debugger.installed))
                .collect()
        };

        let registry = found(&["td", "gdb"]);
        let options = ProjectSetup::new(&registry, vec![&tasm, &masm, &nasm]).options();
        let dos = of(&options, "dos-exe-16");
        assert_eq!(dos.default_debugger, "emu8086");
        assert_eq!(
            ids(&dos.toolchains[0]),
            [("emu8086", None, true), ("external", Some("Turbo Debugger"), true)]
        );
        // A toolchain without a DOS debugger only has the emulator.
        assert_eq!(ids(&dos.toolchains[1]), [("emu8086", None, true)]);
        let native = of(&options, "win-pe64-console");
        assert_eq!(native.default_debugger, "gdb");
        assert_eq!(ids(native.toolchains.last().unwrap()), [("gdb", None, true)]);

        let registry = FakeRegistry::empty();
        let options = ProjectSetup::new(&registry, vec![&tasm, &nasm]).options();
        assert_eq!(
            ids(&of(&options, "dos-exe-16").toolchains[0])[1],
            ("external", Some("Turbo Debugger"), false)
        );
        assert_eq!(
            ids(of(&options, "win-pe32-console").toolchains.last().unwrap()),
            [("gdb", None, false)]
        );
    }

    #[test]
    fn the_cpus_and_the_run_environments_follow_the_target() {
        let registry = found(&["dosbox-x"]);
        let options = ProjectSetup::new(&registry, Vec::new()).options();

        let dos = of(&options, "dos-exe-16");
        assert_eq!(dos.cpus, ["8086", "80186", "80286", "80386"]);
        assert_eq!(dos.run_environments, ["dosbox", "dosbox-x"]);
        assert!(dos.toolchains.is_empty());
        assert_eq!(dos.default_toolchain, "borland-tasm");
        let native = of(&options, "win-pe32-console");
        assert_eq!(native.cpus, ["80386"]);
        assert_eq!(native.run_environments, ["host"]);
        assert_eq!(of(&options, "linux-elf64").cpus, ["x86-64"]);
    }

    fn survey(folder: &TempDir) -> FolderSurvey {
        let (tasm, nasm, registry) = (Offered::tasm(true), Offered::nasm(true), FakeRegistry::empty());
        ProjectSetup::new(&registry, vec![&tasm, &nasm])
            .survey(folder.path())
            .unwrap()
    }

    const PROGRAM: &str = ".model small\n.code\nmain proc\n    ret\nmain endp\nend main\n";

    #[test]
    fn an_empty_folder_has_nothing_to_propose() {
        let outer = TempDir::new("survey-empty");
        let folder = outer.create_dir("Mis tareas");
        let (tasm, registry) = (Offered::tasm(true), FakeRegistry::empty());
        let survey = ProjectSetup::new(&registry, vec![&tasm]).survey(&folder).unwrap();
        assert_eq!(
            survey,
            FolderSurvey {
                has_description: false,
                has_gitignore: false,
                name: "Mis_tareas".into(),
                sources: Vec::new(),
                main_file: None,
                proposal: None,
                enclosing_project: None,
            }
        );
    }

    /// The system's folder picker may complete a typed path to a subfolder of the project that was meant.
    #[test]
    fn a_folder_inside_a_project_names_the_project_it_lies_in() {
        let project = TempDir::new("survey-inside");
        project.write("idearm.toml", "schema = 1\n");
        project.write("src/lib/io.asm", PROGRAM);
        let root = absolute_normalized(project.path());

        let survey_of = |folder: &Path| {
            let (tasm, registry) = (Offered::tasm(true), FakeRegistry::empty());
            ProjectSetup::new(&registry, vec![&tasm]).survey(folder).unwrap()
        };

        let inside = survey_of(&root.join("src"));
        assert_eq!(
            (inside.has_description, inside.enclosing_project.as_ref()),
            (false, Some(&root))
        );
        assert_eq!(survey_of(&root.join("src/lib")).enclosing_project, Some(root.clone()));
        // The project itself lies in no other one.
        let itself = survey_of(&root);
        assert_eq!((itself.has_description, itself.enclosing_project), (true, None));
    }

    #[test]
    fn the_only_source_is_the_main_file_and_says_how_it_is_built() {
        let folder = TempDir::new("survey-one");
        folder.write(
            "lib/Rutinas.ASM",
            "section .text\nglobal main\nmain:\n    mov rax, 60\n    syscall\n",
        );
        folder.write(".gitignore", "*.bak\n");
        folder.write("idearm.toml", "schema = 1\n");
        folder.write("tools/tasm/DEMO.ASM", "; a sample shipped with the assembler\n");

        let survey = survey(&folder);

        assert!(survey.has_description && survey.has_gitignore);
        assert_eq!(survey.sources, ["lib/Rutinas.ASM"]);
        assert_eq!(survey.main_file.as_deref(), Some("lib/Rutinas.ASM"));
        assert_eq!(survey.proposal, Some(("linux-elf64".to_string(), "nasm".to_string())));
    }

    #[test]
    fn among_several_sources_the_only_one_that_declares_a_start_is_the_main_file() {
        let folder = TempDir::new("survey-start");
        folder.write("alpha.asm", "helper proc\nret\nhelper endp\nend\n");
        folder.write("juego.asm", PROGRAM);
        let before = fs_names(&folder);

        let survey = survey(&folder);

        assert_eq!(survey.sources, ["alpha.asm", "juego.asm"]);
        assert_eq!(survey.main_file.as_deref(), Some("juego.asm"));
        assert_eq!(
            survey.proposal,
            Some(("dos-exe-16".to_string(), "borland-tasm".to_string()))
        );
        assert_eq!(fs_names(&folder), before, "the survey writes nothing");
    }

    #[test]
    fn the_source_that_names_its_start_wins_over_one_with_a_usual_procedure_name() {
        let folder = TempDir::new("survey-end-label");
        folder.write(
            "ayuda.asm",
            ".model small\n.code\nstart proc\n    ret\nstart endp\nend\n",
        );
        folder.write(
            "juego.asm",
            ".model small\n.code\nbegin:\n    mov ax, 4C00h\n    int 21h\nend begin\n",
        );
        assert_eq!(survey(&folder).main_file.as_deref(), Some("juego.asm"));

        for start in ["_start", "main"] {
            let folder = TempDir::new("survey-global");
            folder.write("a_util.asm", "section .text\nglobal helper\nhelper:\n    ret\n");
            let program = format!("extern helper\nsection .text\nglobal {start}\n{start}:\n    call helper\n");
            folder.write("prog.asm", &program);
            assert_eq!(survey(&folder).main_file.as_deref(), Some("prog.asm"), "{start}");
        }
    }

    #[test]
    fn several_programs_or_none_leave_the_main_file_to_the_user() {
        let folder = TempDir::new("survey-many");
        folder.write("uno.asm", PROGRAM);
        folder.write("dos.asm", PROGRAM);
        assert_eq!((survey(&folder).main_file, survey(&folder).proposal), (None, None));

        let folder = TempDir::new("survey-none");
        folder.write("uno.asm", "; nothing yet\n");
        folder.write("dos.asm", "; nothing yet\n");
        assert_eq!(survey(&folder).main_file, None);
    }

    #[test]
    fn a_folder_that_does_not_exist_is_refused() {
        let folder = TempDir::new("survey-missing");
        let (tasm, registry) = (Offered::tasm(true), FakeRegistry::empty());
        let failure = ProjectSetup::new(&registry, vec![&tasm])
            .survey(&folder.file("nowhere"))
            .unwrap_err();
        assert_eq!(failure.code, "project.folder.invalid");
    }

    fn fs_names(folder: &TempDir) -> Vec<String> {
        let files = paths::walk_files(folder.path(), usize::MAX).unwrap();
        files
            .iter()
            .filter_map(|file| paths::relative_slashed(folder.path(), file))
            .collect()
    }
}
