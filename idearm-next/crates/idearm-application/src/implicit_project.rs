//! A loose source, or a folder without a project description, built and run as a project nobody had to
//! write (ADR-019).
//!
//! The student's folder is only read. What the build needs to write (the project description, the lock,
//! the `build` folder) goes to a mirror of the program's sources under the settings of the user, and the
//! ordinary build, run and debug use cases work on that mirror. The one thing the IDE may have to ask,
//! how to build a source it cannot classify, is remembered in the same place: by folder, one answer per
//! file.

use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{
    DebugConfiguration, DistConfiguration, ImplicitChoice, Project, ProjectInfo, Resources, RunConfiguration, Sources,
    TargetSelection, ToolchainSelection, default_build_configurations, target_profiles,
};
use idearm_domain::port::{ImplicitChoiceStore, ProjectRepository, SourceMirror};

use crate::classify::{Candidate, Classification, SourceClassifier};
use crate::import::sanitized_name;
use crate::paths::{self, fold};

/// How many answers are kept; the oldest ones are forgotten first.
const REMEMBERED_ANSWERS: usize = 500;

/// What IDEARM knows about a source that belongs to no project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplicitProject {
    /// The folder that holds the source.
    pub folder: PathBuf,
    /// The source, relative to the folder.
    pub entry: String,
    pub classification: Classification,
    /// How it is built: the classifier's answer when it is sure, else what the user answered for this
    /// file. `None` until the user is asked.
    pub chosen: Option<Candidate>,
    /// Whether `chosen` is an answer of the user.
    pub remembered: bool,
}

impl ImplicitProject {
    /// Whether the user has to pick among the candidates before anything can be built.
    pub fn needs_choice(&self) -> bool {
        self.chosen.is_none() && !self.classification.candidates.is_empty()
    }
}

/// An implicit project whose sources are mirrored and ready for the build, run and debug use cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedProject {
    /// The student's folder.
    pub folder: PathBuf,
    /// The project root the use cases work on; never inside `folder`.
    pub mirror: PathBuf,
    pub project: Project,
}

pub struct ImplicitProjects<'a> {
    choices: &'a dyn ImplicitChoiceStore,
    projects: &'a dyn ProjectRepository,
    mirror: &'a dyn SourceMirror,
    classifier: SourceClassifier<'a>,
    mirrors: PathBuf,
}

impl<'a> ImplicitProjects<'a> {
    /// `mirrors` is the folder, among the settings of the user, that holds one mirror per folder.
    pub fn new(
        choices: &'a dyn ImplicitChoiceStore,
        projects: &'a dyn ProjectRepository,
        mirror: &'a dyn SourceMirror,
        classifier: SourceClassifier<'a>,
        mirrors: impl Into<PathBuf>,
    ) -> Self {
        Self {
            choices,
            projects,
            mirror,
            classifier,
            mirrors: mirrors.into(),
        }
    }

    /// The project the source belongs to: the nearest folder above it that holds a project description.
    pub fn enclosing_project(&self, source: &Path) -> Option<PathBuf> {
        let source = absolute_normalized(source);
        source
            .ancestors()
            .skip(1)
            .find(|folder| self.projects.exists(folder))
            .map(Path::to_path_buf)
    }

    /// Classifies the source and applies the answer remembered for it. Nothing is written.
    pub fn describe(&self, source: &Path) -> Result<ImplicitProject, CodedError> {
        let source = absolute_normalized(source);
        let shown = source.to_string_lossy();
        let folder = source
            .parent()
            .filter(|_| paths::is_regular_file(&source))
            .ok_or_else(|| {
                CodedError::new("run.file.missing", format!("The source does not exist: {shown}"))
                    .with_arguments([shown.as_ref()])
            })?;
        let entry = paths::relative_slashed(folder, &source).unwrap_or_default();
        let classification = self.classifier.classify(&source);
        let remembered = || {
            // Answers that cannot be read only mean the question is asked again; `remember` says why.
            let choices = self.choices.load().unwrap_or_default();
            let choice = choices.iter().find(|choice| answers(choice, folder, &entry))?;
            // An answer whose tools are gone is no answer: the user is asked again.
            let fits = |candidate: &&Candidate| candidate.installed && same_way(candidate, choice);
            classification.candidates.iter().find(fits).cloned()
        };
        let (chosen, remembered) = match classification.best().filter(|_| classification.confident()) {
            Some(best) => (Some(best.clone()), false),
            None => {
                let answer = remembered();
                let answered = answer.is_some();
                (answer, answered)
            }
        };
        Ok(ImplicitProject {
            folder: folder.to_path_buf(),
            entry,
            classification,
            chosen,
            remembered,
        })
    }

    /// Remembers how this source is built, and returns it as it now stands. An answer already kept for
    /// it is replaced. When what is stored cannot be read, nothing is saved over it and the error says so.
    pub fn remember(
        &self,
        source: &Path,
        toolchain: &str,
        target_profile: &str,
    ) -> Result<ImplicitProject, CodedError> {
        let described = self.describe(source)?;
        offered(&described, toolchain, target_profile)?;
        let earlier = self.choices.load().map_err(|failure| {
            CodedError::new(
                "run.choice.unreadable",
                format!("The remembered choices cannot be read, so this one is not kept: {failure}"),
            )
            .with_arguments([failure.to_string()])
        })?;
        let mut choices = vec![ImplicitChoice::new(
            &described.folder,
            &described.entry,
            toolchain,
            target_profile,
        )];
        choices.extend(
            earlier
                .into_iter()
                .filter(|choice| !answers(choice, &described.folder, &described.entry)),
        );
        choices.truncate(REMEMBERED_ANSWERS);
        self.choices.save(&choices).map_err(|failure| {
            CodedError::new(
                "run.choice.save-failed",
                format!("The choice could not be remembered: {failure}"),
            )
            .with_arguments([failure.to_string()])
        })?;
        self.describe(source)
    }

    /// Mirrors the program of the source, with its modules and includes, and describes it as a project
    /// there. `choice` is a toolchain and a target profile the user picked for this run only; without
    /// one the remembered answer is used, and the call fails when the user still has to choose.
    pub fn prepare(&self, source: &Path, choice: Option<(&str, &str)>) -> Result<PreparedProject, CodedError> {
        let described = self.describe(source)?;
        let chosen = match choice {
            Some((toolchain, target_profile)) => Some(offered(&described, toolchain, target_profile)?),
            None => described.chosen.as_ref(),
        };
        let Some(chosen) = chosen else {
            let (code, message) = if described.needs_choice() {
                ("run.implicit.undecided", "Choose how to build")
            } else {
                (
                    "run.implicit.unsupported",
                    "No toolchain of this machine builds the kind of program in",
                )
            };
            return Err(
                CodedError::new(code, format!("{message} {}.", described.entry)).with_arguments([&described.entry])
            );
        };
        let classification = &described.classification;
        if let Some(outside) = classification.outside_includes.first() {
            // Said here: the assembler would report it against a path of the mirror the user never saw.
            return Err(CodedError::new(
                "run.implicit.include-outside",
                format!(
                    "{} includes {outside}, which is outside its folder. A program without a project only \
                     reaches the files beside it.",
                    described.entry
                ),
            )
            .with_arguments([outside, &described.entry]));
        }
        let folder = &described.folder;
        let mirror = self.mirrors.join(mirror_name(folder));
        let mut files = vec![described.entry.clone()];
        files.extend(classification.modules.iter().chain(&classification.includes).cloned());
        let project = project_for(folder, &described.entry, &classification.modules, chosen)?;
        self.mirror.synchronize(folder, &mirror, &files).map_err(|failure| {
            let shown = mirror.to_string_lossy();
            CodedError::new(
                "run.implicit.mirror-failed",
                format!("The sources could not be copied to {shown}: {failure}"),
            )
            .with_arguments([shown.into_owned(), failure.to_string()])
        })?;
        // Saved only when it changed: a newer description makes every build start over.
        if self.projects.load(&mirror).ok().as_ref() != Some(&project) {
            self.projects.save(&mirror, &project)?;
        }
        Ok(PreparedProject {
            folder: folder.clone(),
            mirror,
            project,
        })
    }
}

/// The candidate of the source that builds it with that toolchain for that target.
fn offered<'p>(
    project: &'p ImplicitProject,
    toolchain: &str,
    target_profile: &str,
) -> Result<&'p Candidate, CodedError> {
    let fits = |candidate: &&Candidate| candidate.toolchain == toolchain && candidate.target_profile == target_profile;
    project.classification.candidates.iter().find(fits).ok_or_else(|| {
        CodedError::new(
            "run.choice.invalid",
            format!(
                "{toolchain} for {target_profile} is not a way to build {}.",
                project.entry
            ),
        )
        .with_arguments([toolchain, target_profile, &project.entry])
    })
}

fn same_way(candidate: &Candidate, choice: &ImplicitChoice) -> bool {
    candidate.toolchain == choice.toolchain && candidate.target_profile == choice.target_profile
}

/// Whether the choice is the answer for that file of that folder. Windows names both under any letter case.
fn answers(choice: &ImplicitChoice, folder: &Path, file: &str) -> bool {
    fold(&choice.folder().to_string_lossy()) == fold(&folder.to_string_lossy()) && fold(&choice.file) == fold(file)
}

/// The name of the mirror of a folder: readable, and different for two folders of the same name.
fn mirror_name(folder: &Path) -> String {
    // FNV-1a, so the name of a mirror never changes with the version of the compiler.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in fold(&folder.to_string_lossy()).bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{}-{hash:016x}", sanitized_name(folder))
}

/// The project a new project of that target would be, with the source as its entry.
fn project_for(folder: &Path, entry: &str, modules: &[String], chosen: &Candidate) -> Result<Project, CodedError> {
    let target = target_profiles::require(&chosen.target_profile)?;
    Ok(Project {
        schema: 1,
        info: ProjectInfo::new(sanitized_name(folder), "0.1.0"),
        target: TargetSelection::new(&chosen.target_profile, &chosen.cpu),
        toolchain: ToolchainSelection::new(&chosen.toolchain, &chosen.toolchain_version),
        sources: Sources {
            modules: modules.to_vec(),
            ..Sources::entry_only(entry)
        },
        resources: Resources::default(),
        build: default_build_configurations(),
        // A DOS program runs in DOSBox and pauses before it closes; a native one runs on the host.
        run: if target.is_dos() {
            RunConfiguration::default()
        } else {
            RunConfiguration {
                environment: "host".into(),
                isolation: "native".into(),
                ..RunConfiguration::default()
            }
        },
        debug: DebugConfiguration::new(if target.is_dos() {
            DebugConfiguration::EMULATOR
        } else {
            DebugConfiguration::GDB
        }),
        dist: DistConfiguration {
            launcher: false,
            zip: false,
        },
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io;
    use std::sync::Mutex;

    use super::*;
    use crate::classify::tests::{MASM_HELLO, Offered, PLAIN_DOS_HELLO};
    use crate::testing::{FakeRegistry, TempDir};
    use idearm_domain::port::ToolchainProvider;

    /// The remembered choices in memory, as another session would read them; `None` stands for a file
    /// that cannot be read.
    struct MemoryChoices(Mutex<Option<Vec<ImplicitChoice>>>);

    impl ImplicitChoiceStore for MemoryChoices {
        fn load(&self) -> io::Result<Vec<ImplicitChoice>> {
            self.0
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| io::Error::other("damaged"))
        }

        fn save(&self, choices: &[ImplicitChoice]) -> io::Result<()> {
            *self.0.lock().unwrap() = Some(choices.to_vec());
            Ok(())
        }
    }

    /// Projects in memory by folder, counting how often each one is saved.
    #[derive(Default)]
    struct MemoryProjects(Mutex<BTreeMap<PathBuf, (Project, usize)>>);

    impl MemoryProjects {
        fn saves(&self, root: &Path) -> usize {
            self.0.lock().unwrap().get(root).map_or(0, |(_, saves)| *saves)
        }
    }

    impl ProjectRepository for MemoryProjects {
        fn load(&self, project_root: &Path) -> Result<Project, CodedError> {
            let projects = self.0.lock().unwrap();
            let found = projects.get(project_root).map(|(project, _)| project.clone());
            found.ok_or_else(|| CodedError::new("project.not-found", "Not found"))
        }

        fn save(&self, project_root: &Path, project: &Project) -> Result<(), CodedError> {
            let mut projects = self.0.lock().unwrap();
            let saves = projects.get(project_root).map_or(0, |(_, saves)| *saves);
            projects.insert(project_root.to_path_buf(), (project.clone(), saves + 1));
            Ok(())
        }
    }

    /// A mirror that only records what it was asked to hold.
    #[derive(Default)]
    struct RecordingMirror(Mutex<Vec<(PathBuf, PathBuf, Vec<String>)>>);

    impl RecordingMirror {
        fn calls(&self) -> Vec<(PathBuf, PathBuf, Vec<String>)> {
            self.0.lock().unwrap().clone()
        }
    }

    impl SourceMirror for RecordingMirror {
        fn synchronize(&self, folder: &Path, mirror: &Path, files: &[String]) -> io::Result<()> {
            self.0
                .lock()
                .unwrap()
                .push((folder.to_path_buf(), mirror.to_path_buf(), files.to_vec()));
            Ok(())
        }
    }

    /// A student's folder, the settings of the user, and what outlives a session.
    struct Fixture {
        student: TempDir,
        settings: TempDir,
        choices: MemoryChoices,
        projects: MemoryProjects,
        mirror: RecordingMirror,
        toolchains: [Offered; 3],
        tools: FakeRegistry,
    }

    impl Fixture {
        fn new(tag: &str) -> Self {
            Self {
                student: TempDir::new(&format!("{tag}-student")),
                settings: TempDir::new(&format!("{tag}-settings")),
                choices: MemoryChoices(Mutex::new(Some(Vec::new()))),
                projects: MemoryProjects::default(),
                mirror: RecordingMirror::default(),
                toolchains: [Offered::tasm(true), Offered::masm(true), Offered::nasm(true)],
                tools: FakeRegistry::empty(),
            }
        }

        /// The use case as a new session builds it.
        fn session(&self) -> ImplicitProjects<'_> {
            let toolchains = self
                .toolchains
                .iter()
                .map(|provider| provider as &dyn ToolchainProvider)
                .collect();
            let classifier = SourceClassifier::new(&self.tools, toolchains);
            ImplicitProjects::new(
                &self.choices,
                &self.projects,
                &self.mirror,
                classifier,
                self.settings.file("implicit"),
            )
        }

        fn student_files(&self) -> Vec<(String, Vec<u8>)> {
            let folder = self.student.path();
            paths::walk_files(folder, 16)
                .unwrap()
                .iter()
                .map(|file| {
                    (
                        paths::relative_slashed(folder, file).unwrap(),
                        std::fs::read(file).unwrap(),
                    )
                })
                .collect()
        }

        fn kept(&self) -> Vec<(String, String)> {
            let choices = self.choices.load().unwrap();
            choices
                .into_iter()
                .map(|choice| (choice.file, choice.target_profile))
                .collect()
        }
    }

    const AMBIGUOUS: &str = "start:\n    mov ax, 1\n    ret\n";
    /// NASM for Windows, of a size nothing in it tells.
    const UNSURE_NASM: &str = "global main\nsection .text\nmain:\n    ret\n";

    #[test]
    fn a_loose_source_is_prepared_as_a_project_without_writing_into_its_folder() {
        let fixture = Fixture::new("implicit-clean");
        fixture.student.write(
            "screen.asm",
            ".MODEL small\n.CODE\nPUBLIC clear\nclear PROC\nret\nclear ENDP\nEND\n",
        );
        fixture.student.write(
            "old.asm",
            ".MODEL small\n.CODE\nPUBLIC clear\nclear PROC\nret\nclear ENDP\nEND clear\n",
        );
        fixture.student.write("macros.inc", "ESCAPE EQU 27\n");
        fixture.student.write("notes.txt", "homework\n");
        fixture.student.write(
            "GAME.ASM",
            &MASM_HELLO.replace(".STACK", "INCLUDE macros.inc\nEXTRN clear:NEAR\n.STACK"),
        );
        let before = fixture.student_files();

        let prepared = fixture
            .session()
            .prepare(&fixture.student.file("GAME.ASM"), None)
            .unwrap();

        assert_eq!(fixture.student_files(), before, "the student's folder is only read");
        assert!(
            prepared.mirror.starts_with(fixture.settings.path()),
            "{}",
            prepared.mirror.display()
        );
        // The program, its module and its include are mirrored; the other program and the notes are not.
        let files = ["GAME.ASM", "screen.asm", "macros.inc"].map(String::from).to_vec();
        assert_eq!(
            fixture.mirror.calls(),
            [(fixture.student.path().to_path_buf(), prepared.mirror.clone(), files)]
        );
        let project = &prepared.project;
        assert_eq!(fixture.projects.load(&prepared.mirror).unwrap(), *project);
        assert_eq!(
            (project.toolchain.id.as_str(), project.target.profile.as_str()),
            ("microsoft-masm", "dos-exe-16")
        );
        assert_eq!(
            (project.sources.entry.as_str(), project.sources.modules.as_slice()),
            ("GAME.ASM", &["screen.asm".to_string()][..])
        );
        assert!(project.run.keep_open, "a DOS program pauses before DOSBox closes");
        assert_eq!(project.debug.backend, DebugConfiguration::EMULATOR);
    }

    #[test]
    fn an_answer_is_remembered_for_its_file_and_survives_a_new_session() {
        let fixture = Fixture::new("implicit-remember");
        fixture.student.write("first.asm", AMBIGUOUS);
        let other = TempDir::new("implicit-remember-other");
        other.write("first.asm", AMBIGUOUS);
        let before = fixture.student_files();
        let first = fixture.student.file("first.asm");

        let asked = fixture.session().describe(&first).unwrap();
        assert!(asked.needs_choice() && asked.chosen.is_none());
        assert_eq!(
            fixture.session().prepare(&first, None).unwrap_err().code,
            "run.implicit.undecided"
        );
        assert!(
            fixture.mirror.calls().is_empty(),
            "nothing is mirrored while the question is open"
        );

        let answered = fixture
            .session()
            .remember(&first, "microsoft-masm", "dos-exe-16")
            .unwrap();
        assert!(!answered.needs_choice() && answered.remembered);

        // A new session: the question is not asked again.
        let later = fixture.session().describe(&first).unwrap();
        assert_eq!(
            later.chosen.as_ref().map(|chosen| chosen.toolchain.as_str()),
            Some("microsoft-masm")
        );
        assert!(later.remembered && !later.needs_choice());
        assert_eq!(
            fixture.session().prepare(&first, None).unwrap().project.toolchain.id,
            "microsoft-masm"
        );
        // The same file name in another folder is another question.
        assert!(
            fixture
                .session()
                .describe(&other.file("first.asm"))
                .unwrap()
                .needs_choice()
        );

        assert_eq!(
            fixture.student_files(),
            before,
            "the answer is not kept in the student's folder"
        );
        let kept = fixture.choices.load().unwrap();
        assert_eq!(
            kept,
            [ImplicitChoice::new(
                fixture.student.path(),
                "first.asm",
                "microsoft-masm",
                "dos-exe-16"
            )]
        );
    }

    #[test]
    fn two_unsure_files_of_one_folder_keep_an_answer_each_and_an_answer_can_be_changed() {
        let fixture = Fixture::new("implicit-per-file");
        fixture.student.write("a.asm", UNSURE_NASM);
        fixture.student.write("b.asm", UNSURE_NASM);
        let (a, b) = (fixture.student.file("a.asm"), fixture.student.file("b.asm"));
        let profile = |source: &Path| {
            let described = fixture.session().describe(source).unwrap();
            described.chosen.map(|chosen| chosen.target_profile)
        };

        fixture.session().remember(&a, "nasm", "win-pe64-console").unwrap();
        assert_eq!(profile(&b), None, "the answer for a.asm says nothing about b.asm");
        fixture.session().remember(&b, "nasm", "win-pe32-console").unwrap();
        assert_eq!(
            profile(&a).as_deref(),
            Some("win-pe64-console"),
            "answering for b.asm does not re-target a.asm"
        );
        assert_eq!(profile(&b).as_deref(), Some("win-pe32-console"));

        // Changing the answer of a.asm replaces it and leaves the one of b.asm.
        fixture.session().remember(&a, "nasm", "win-pe32-console").unwrap();
        assert_eq!(profile(&a).as_deref(), Some("win-pe32-console"));
        let mut kept = fixture.kept();
        kept.sort();
        assert_eq!(
            kept,
            [
                ("a.asm".to_string(), "win-pe32-console".to_string()),
                ("b.asm".to_string(), "win-pe32-console".to_string())
            ]
        );
    }

    #[test]
    fn answers_that_cannot_be_read_are_never_saved_over_and_the_program_still_runs_by_asking() {
        let fixture = Fixture::new("implicit-damaged");
        fixture.student.write("a.asm", UNSURE_NASM);
        let a = fixture.student.file("a.asm");
        *fixture.choices.0.lock().unwrap() = None;

        // The source is described as if nothing had been answered, so the user is asked.
        assert!(fixture.session().describe(&a).unwrap().needs_choice());
        let refused = fixture.session().remember(&a, "nasm", "win-pe64-console").unwrap_err();
        assert_eq!(refused.code, "run.choice.unreadable");
        assert!(
            fixture.choices.0.lock().unwrap().is_none(),
            "what could not be read was not written over"
        );

        // The answer still builds the program, for this run.
        let prepared = fixture
            .session()
            .prepare(&a, Some(("nasm", "win-pe32-console")))
            .unwrap();
        assert_eq!(prepared.project.target.profile, "win-pe32-console");
        assert!(fixture.choices.0.lock().unwrap().is_none());
        assert_eq!(
            fixture
                .session()
                .prepare(&a, Some(("nasm", "dos-exe-16")))
                .unwrap_err()
                .code,
            "run.choice.invalid"
        );
    }

    #[test]
    fn an_answer_whose_tools_are_gone_is_asked_again() {
        let mut fixture = Fixture::new("implicit-uninstalled");
        fixture.student.write("bare.asm", AMBIGUOUS);
        let bare = fixture.student.file("bare.asm");
        fixture
            .session()
            .remember(&bare, "microsoft-masm", "dos-exe-16")
            .unwrap();
        assert!(fixture.session().describe(&bare).unwrap().remembered);

        fixture.toolchains[1].installed = false;

        let described = fixture.session().describe(&bare).unwrap();
        assert!(described.needs_choice() && !described.remembered);
        assert_eq!(
            fixture.kept().len(),
            1,
            "the answer is kept in case the tools come back"
        );
    }

    #[test]
    fn an_answer_that_is_not_offered_is_refused_and_a_sure_classification_ignores_the_answer() {
        let fixture = Fixture::new("implicit-refuse");
        fixture.student.write("bare.asm", AMBIGUOUS);
        fixture.student.write("hello.asm", MASM_HELLO);
        let (bare, hello) = (fixture.student.file("bare.asm"), fixture.student.file("hello.asm"));

        assert_eq!(
            fixture.session().remember(&bare, "gas", "dos-exe-16").unwrap_err().code,
            "run.choice.invalid"
        );
        assert!(fixture.choices.load().unwrap().is_empty());

        assert_eq!(
            fixture
                .session()
                .remember(&hello, "borland-tasm", "dos-exe-16")
                .unwrap_err()
                .code,
            "run.choice.invalid"
        );
        let described = fixture.session().describe(&hello).unwrap();
        assert_eq!(
            described.chosen.unwrap().toolchain,
            "microsoft-masm",
            "the source itself says MASM"
        );
        assert!(!described.remembered);
    }

    #[test]
    fn the_description_is_saved_only_when_it_changes_and_the_folder_shares_one_mirror() {
        let fixture = Fixture::new("implicit-again");
        fixture.student.write("one.asm", PLAIN_DOS_HELLO);
        fixture.student.write("two.asm", PLAIN_DOS_HELLO);
        let (one, two) = (fixture.student.file("one.asm"), fixture.student.file("two.asm"));

        let prepared = fixture.session().prepare(&one, None).unwrap();
        fixture.session().prepare(&one, None).unwrap();
        assert_eq!(
            fixture.projects.saves(&prepared.mirror),
            1,
            "an unchanged description is not saved again"
        );
        assert_eq!(fixture.mirror.calls().len(), 2, "the sources are compared on every run");

        let other = fixture.session().prepare(&two, None).unwrap();
        assert_eq!(other.mirror, prepared.mirror);
        assert_eq!(other.project.sources.entry, "two.asm");
        assert_eq!(fixture.projects.saves(&prepared.mirror), 2);
        assert_eq!(fixture.mirror.calls()[2].2, ["two.asm"]);
    }

    #[test]
    fn an_include_outside_the_folder_is_reported_by_name_before_anything_is_built() {
        let fixture = Fixture::new("implicit-outside");
        fixture.student.write(
            "main.asm",
            &PLAIN_DOS_HELLO.replace(".STACK", "INCLUDE ..\\shared\\io.inc\n.STACK"),
        );

        let refused = fixture
            .session()
            .prepare(&fixture.student.file("main.asm"), None)
            .unwrap_err();

        assert_eq!(refused.code, "run.implicit.include-outside");
        assert_eq!(refused.arguments, ["..\\shared\\io.inc", "main.asm"]);
        assert!(fixture.mirror.calls().is_empty());
    }

    #[test]
    fn a_source_inside_a_project_belongs_to_that_project() {
        let fixture = Fixture::new("implicit-enclosed");
        fixture.student.write("course/src/main.asm", PLAIN_DOS_HELLO);
        fixture.student.write("loose.asm", PLAIN_DOS_HELLO);
        let root = fixture.student.file("course");
        fixture.projects.save(&root, &Project::hello("course")).unwrap();
        let session = fixture.session();

        assert_eq!(
            session.enclosing_project(&fixture.student.file("course/src/main.asm")),
            Some(root)
        );
        assert_eq!(session.enclosing_project(&fixture.student.file("loose.asm")), None);
    }

    #[test]
    fn a_program_nothing_here_builds_and_a_missing_source_say_so() {
        let fixture = Fixture::new("implicit-unsupported");
        fixture
            .student
            .write("boot.asm", "bits 16\nsection .text\n    times 510 db 0\n");
        let session = fixture.session();

        assert_eq!(
            session
                .prepare(&fixture.student.file("boot.asm"), None)
                .unwrap_err()
                .code,
            "run.implicit.unsupported"
        );
        assert_eq!(
            session.describe(&fixture.student.file("gone.asm")).unwrap_err().code,
            "run.file.missing"
        );
        assert!(
            fixture.mirror.calls().is_empty(),
            "nothing is mirrored for a program that cannot be built"
        );
    }
}
