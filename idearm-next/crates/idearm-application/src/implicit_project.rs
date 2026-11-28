//! A loose source, or a folder without a project description, built and run as a project nobody had to
//! write (ADR-019).
//!
//! The student's folder is only read. What the build needs to write (the project description, the lock,
//! the `build` folder) goes to a mirror of the program's sources under the settings of the user, and the
//! ordinary build, run and debug use cases work on that mirror. The one thing the IDE may have to ask,
//! how to build a source it cannot classify, is remembered by folder in the same place.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{
    DebugConfiguration, DistConfiguration, ImplicitChoice, Project, ProjectInfo, Resources, RunConfiguration, Sources,
    TargetSelection, ToolchainSelection, default_build_configurations, target_profiles,
};
use idearm_domain::port::{ImplicitChoiceStore, ProjectRepository};

use crate::classify::{Candidate, Classification, SourceClassifier};
use crate::import::sanitized_name;
use crate::paths::{self, fold};
use crate::source_set;

/// How many folders keep a remembered answer; the oldest ones are forgotten first.
const REMEMBERED_FOLDERS: usize = 200;

/// What IDEARM knows about a source that belongs to no project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplicitProject {
    /// The folder that holds the source.
    pub folder: PathBuf,
    /// The source, relative to the folder.
    pub entry: String,
    pub classification: Classification,
    /// How it is built: the classifier's answer when it is sure, else what the user answered for this
    /// folder. `None` until the user is asked.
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
    classifier: SourceClassifier<'a>,
    mirrors: PathBuf,
}

impl<'a> ImplicitProjects<'a> {
    /// `mirrors` is the folder, among the settings of the user, that holds one mirror per folder.
    pub fn new(
        choices: &'a dyn ImplicitChoiceStore,
        projects: &'a dyn ProjectRepository,
        classifier: SourceClassifier<'a>,
        mirrors: impl Into<PathBuf>,
    ) -> Self {
        Self { choices, projects, classifier, mirrors: mirrors.into() }
    }

    /// The project the source belongs to: the nearest folder above it that holds a project description.
    pub fn enclosing_project(&self, source: &Path) -> Option<PathBuf> {
        let source = absolute_normalized(source);
        source.ancestors().skip(1).find(|folder| self.projects.exists(folder)).map(Path::to_path_buf)
    }

    /// Classifies the source and applies the answer remembered for its folder. Nothing is written.
    pub fn describe(&self, source: &Path) -> Result<ImplicitProject, CodedError> {
        let source = absolute_normalized(source);
        let shown = source.to_string_lossy();
        let folder = source.parent().filter(|_| paths::is_regular_file(&source)).ok_or_else(|| {
            CodedError::new("run.file.missing", format!("The source does not exist: {shown}")).with_arguments([shown.as_ref()])
        })?;
        let classification = self.classifier.classify(&source);
        let remembered = || {
            // A history that cannot be read only means the question is asked again.
            let choices = self.choices.load().unwrap_or_default();
            let choice = choices.iter().find(|choice| same_folder(choice.folder(), folder))?;
            let fits = |candidate: &&Candidate| {
                candidate.toolchain == choice.toolchain && candidate.target_profile == choice.target_profile
            };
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
            entry: paths::relative_slashed(folder, &source).unwrap_or_default(),
            classification,
            chosen,
            remembered,
        })
    }

    /// Remembers how the sources of this source's folder are built, and returns the source as it now stands.
    pub fn remember(&self, source: &Path, toolchain: &str, target_profile: &str) -> Result<ImplicitProject, CodedError> {
        let described = self.describe(source)?;
        let offered = |candidate: &Candidate| candidate.toolchain == toolchain && candidate.target_profile == target_profile;
        if !described.classification.candidates.iter().any(offered) {
            return Err(CodedError::new(
                "run.choice.invalid",
                format!("{toolchain} for {target_profile} is not a way to build {}.", described.entry),
            )
            .with_arguments([toolchain, target_profile, &described.entry]));
        }
        let mut choices = vec![ImplicitChoice::new(&described.folder, toolchain, target_profile)];
        let earlier = self.choices.load().unwrap_or_default();
        choices.extend(earlier.into_iter().filter(|choice| !same_folder(choice.folder(), &described.folder)));
        choices.truncate(REMEMBERED_FOLDERS);
        self.choices.save(&choices).map_err(|failure| {
            CodedError::new("run.choice.save-failed", format!("The choice could not be remembered: {failure}"))
                .with_arguments([failure.to_string()])
        })?;
        self.describe(source)
    }

    /// Mirrors the program of the source, with its modules and includes, and describes it as a project
    /// there. Fails when the user still has to choose how to build it.
    pub fn prepare(&self, source: &Path) -> Result<PreparedProject, CodedError> {
        let described = self.describe(source)?;
        let Some(chosen) = &described.chosen else {
            let (code, message) = if described.needs_choice() {
                ("run.implicit.undecided", "Choose how to build")
            } else {
                ("run.implicit.unsupported", "No toolchain of this machine builds the kind of program in")
            };
            return Err(CodedError::new(code, format!("{message} {}.", described.entry))
                .with_arguments([&described.entry]));
        };
        let folder = &described.folder;
        let mirror = self.mirrors.join(mirror_name(folder));
        let classification = &described.classification;
        let mut files = vec![described.entry.clone()];
        files.extend(classification.modules.iter().chain(&classification.includes).cloned());
        let project = project_for(folder, &described.entry, &classification.modules, chosen)?;
        synchronize(folder, &mirror, &files).map_err(|failure| {
            let shown = mirror.to_string_lossy();
            CodedError::new("run.implicit.mirror-failed", format!("The sources could not be copied to {shown}: {failure}"))
                .with_arguments([shown.into_owned(), failure.to_string()])
        })?;
        // Saved only when it changed: a newer description makes every build start over.
        if self.projects.load(&mirror).ok().as_ref() != Some(&project) {
            self.projects.save(&mirror, &project)?;
        }
        Ok(PreparedProject { folder: folder.clone(), mirror, project })
    }
}

/// Windows names one folder under any letter case.
fn same_folder(first: &Path, second: &Path) -> bool {
    fold(&first.to_string_lossy()) == fold(&second.to_string_lossy())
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
        sources: Sources { modules: modules.to_vec(), ..Sources::entry_only(entry) },
        resources: Resources::default(),
        build: default_build_configurations(),
        // A DOS program runs in DOSBox and pauses before it closes; a native one runs on the host.
        run: if target.is_dos() {
            RunConfiguration::default()
        } else {
            RunConfiguration { environment: "host".into(), isolation: "native".into(), ..RunConfiguration::default() }
        },
        debug: DebugConfiguration::new(if target.is_dos() { DebugConfiguration::EMULATOR } else { DebugConfiguration::GDB }),
        dist: DistConfiguration { launcher: false, zip: false },
    })
}

/// Makes the mirror hold exactly `files`, copied from the folder. A file that did not change is left
/// alone, so the build can tell that nothing changed; what the build wrote is never touched.
fn synchronize(folder: &Path, mirror: &Path, files: &[String]) -> io::Result<()> {
    if absolute_normalized(mirror).starts_with(absolute_normalized(folder)) {
        return Err(io::Error::other("the mirror would be inside the folder it mirrors"));
    }
    fs::create_dir_all(mirror)?;
    let wanted: HashSet<String> = files.iter().map(|file| fold(file)).collect();
    for stale in paths::walk_files(mirror, source_set::MAX_DEPTH)? {
        let Some(relative) = paths::relative_slashed(mirror, &stale) else { continue };
        let generated = relative.split('/').next().is_some_and(|top| source_set::SKIPPED.contains(&top));
        if !generated && !relative.eq_ignore_ascii_case("idearm.toml") && !wanted.contains(&fold(&relative)) {
            fs::remove_file(stale)?;
        }
    }
    for file in files {
        let content = fs::read(paths::resolve(folder, file))?;
        let copy = paths::resolve(mirror, file);
        if fs::read(&copy).ok().as_ref() != Some(&content) {
            if let Some(parent) = copy.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(copy, content)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use super::*;
    use crate::classify::tests::{MASM_HELLO, Offered, PLAIN_DOS_HELLO};
    use crate::testing::{FakeRegistry, TempDir};
    use idearm_domain::port::ToolchainProvider;

    /// The remembered choices in memory, as another session would read them.
    #[derive(Default)]
    struct MemoryChoices(Mutex<Vec<ImplicitChoice>>);

    impl ImplicitChoiceStore for MemoryChoices {
        fn load(&self) -> io::Result<Vec<ImplicitChoice>> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn save(&self, choices: &[ImplicitChoice]) -> io::Result<()> {
            *self.0.lock().unwrap() = choices.to_vec();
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

    /// A student's folder, the settings of the user, and what outlives a session.
    struct Fixture {
        student: TempDir,
        settings: TempDir,
        choices: MemoryChoices,
        projects: MemoryProjects,
        toolchains: [Offered; 3],
        tools: FakeRegistry,
    }

    impl Fixture {
        fn new(tag: &str) -> Self {
            Self {
                student: TempDir::new(&format!("{tag}-student")),
                settings: TempDir::new(&format!("{tag}-settings")),
                choices: MemoryChoices::default(),
                projects: MemoryProjects::default(),
                toolchains: [Offered::tasm(true), Offered::masm(true), Offered::nasm(true)],
                tools: FakeRegistry::empty(),
            }
        }

        /// The use case as a new session builds it.
        fn session(&self) -> ImplicitProjects<'_> {
            let toolchains = self.toolchains.iter().map(|provider| provider as &dyn ToolchainProvider).collect();
            let classifier = SourceClassifier::new(&self.tools, toolchains);
            ImplicitProjects::new(&self.choices, &self.projects, classifier, self.settings.file("implicit"))
        }

        fn student_files(&self) -> Vec<(String, Vec<u8>)> {
            files_of(self.student.path())
        }
    }

    fn files_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
        paths::walk_files(folder, 16)
            .unwrap()
            .iter()
            .map(|file| (paths::relative_slashed(folder, file).unwrap(), fs::read(file).unwrap()))
            .collect()
    }

    fn names_of(folder: &Path) -> Vec<String> {
        files_of(folder).into_iter().map(|(name, _)| name).collect()
    }

    const AMBIGUOUS: &str = "start:\n    mov ax, 1\n    ret\n";

    #[test]
    fn a_loose_source_is_prepared_as_a_project_without_writing_into_its_folder() {
        let fixture = Fixture::new("implicit-clean");
        fixture.student.write("screen.asm", ".MODEL small\n.CODE\nPUBLIC clear\nclear PROC\nret\nclear ENDP\nEND\n");
        fixture.student.write("old.asm", ".MODEL small\n.CODE\nPUBLIC clear\nclear PROC\nret\nclear ENDP\nEND clear\n");
        fixture.student.write("macros.inc", "ESCAPE EQU 27\n");
        fixture.student.write("notes.txt", "homework\n");
        let game = MASM_HELLO.replace(".STACK", "INCLUDE macros.inc\nEXTRN clear:NEAR\n.STACK");
        fixture.student.write("GAME.ASM", &game);
        let before = fixture.student_files();

        let prepared = fixture.session().prepare(&fixture.student.file("GAME.ASM")).unwrap();

        assert_eq!(fixture.student_files(), before, "the student's folder is only read");
        assert!(prepared.mirror.starts_with(fixture.settings.path()), "{}", prepared.mirror.display());
        assert_eq!(names_of(&prepared.mirror), ["GAME.ASM", "macros.inc", "screen.asm"]);
        assert_eq!(fs::read_to_string(prepared.mirror.join("GAME.ASM")).unwrap(), game);
        let project = &prepared.project;
        assert_eq!(fixture.projects.load(&prepared.mirror).unwrap(), *project);
        assert_eq!((project.toolchain.id.as_str(), project.target.profile.as_str()), ("microsoft-masm", "dos-exe-16"));
        assert_eq!((project.sources.entry.as_str(), project.sources.modules.as_slice()), ("GAME.ASM", &["screen.asm".to_string()][..]));
        assert!(project.run.keep_open, "a DOS program pauses before DOSBox closes");
        assert_eq!(project.debug.backend, DebugConfiguration::EMULATOR);
    }

    #[test]
    fn an_answer_is_remembered_by_folder_and_survives_a_new_session() {
        let fixture = Fixture::new("implicit-remember");
        fixture.student.write("first.asm", AMBIGUOUS);
        fixture.student.write("second.asm", AMBIGUOUS);
        let other = TempDir::new("implicit-remember-other");
        other.write("first.asm", AMBIGUOUS);
        let before = fixture.student_files();
        let first = fixture.student.file("first.asm");

        let asked = fixture.session().describe(&first).unwrap();
        assert!(asked.needs_choice() && asked.chosen.is_none());
        assert_eq!(fixture.session().prepare(&first).unwrap_err().code, "run.implicit.undecided");

        let answered = fixture.session().remember(&first, "microsoft-masm", "dos-exe-16").unwrap();
        assert!(!answered.needs_choice() && answered.remembered);

        // A new session, and another source of the same folder: the question is not asked again.
        let later = fixture.session().describe(&fixture.student.file("second.asm")).unwrap();
        assert_eq!(later.chosen.as_ref().map(|chosen| chosen.toolchain.as_str()), Some("microsoft-masm"));
        assert!(later.remembered && !later.needs_choice());
        assert_eq!(fixture.session().prepare(&first).unwrap().project.toolchain.id, "microsoft-masm");
        // The same file name in another folder is another question.
        assert!(fixture.session().describe(&other.file("first.asm")).unwrap().needs_choice());

        assert_eq!(fixture.student_files(), before, "the answer is not kept in the student's folder");
        let kept = fixture.choices.load().unwrap();
        assert_eq!(kept, [ImplicitChoice::new(fixture.student.path(), "microsoft-masm", "dos-exe-16")]);

        // A second answer replaces the first one.
        fixture.session().remember(&first, "nasm", "win-pe64-console").unwrap();
        assert_eq!(fixture.choices.load().unwrap().len(), 1);
        assert_eq!(fixture.session().describe(&first).unwrap().chosen.unwrap().toolchain, "nasm");
    }

    #[test]
    fn an_answer_that_is_not_offered_is_refused_and_a_sure_classification_ignores_the_answer() {
        let fixture = Fixture::new("implicit-refuse");
        fixture.student.write("bare.asm", AMBIGUOUS);
        fixture.student.write("hello.asm", MASM_HELLO);
        let bare = fixture.student.file("bare.asm");

        assert_eq!(fixture.session().remember(&bare, "gas", "dos-exe-16").unwrap_err().code, "run.choice.invalid");
        assert!(fixture.choices.load().unwrap().is_empty());

        fixture.session().remember(&bare, "borland-tasm", "dos-exe-16").unwrap();
        let hello = fixture.session().describe(&fixture.student.file("hello.asm")).unwrap();
        assert_eq!(hello.chosen.unwrap().toolchain, "microsoft-masm", "the source itself says MASM");
        assert!(!hello.remembered);
    }

    #[test]
    fn preparing_again_rewrites_only_what_changed_and_drops_what_left_the_program() {
        let fixture = Fixture::new("implicit-again");
        fixture.student.write("one.asm", PLAIN_DOS_HELLO);
        fixture.student.write("two.asm", &PLAIN_DOS_HELLO.replace("Hello", "Adios"));
        let (one, two) = (fixture.student.file("one.asm"), fixture.student.file("two.asm"));

        let prepared = fixture.session().prepare(&one).unwrap();
        fs::create_dir_all(prepared.mirror.join("build/debug/bin")).unwrap();
        fs::write(prepared.mirror.join("build/debug/bin/one.exe"), "MZ").unwrap();
        let written = |file: &str| fs::metadata(prepared.mirror.join(file)).unwrap().modified().unwrap();
        let first_copy = written("one.asm");

        std::thread::sleep(std::time::Duration::from_millis(30));
        fixture.session().prepare(&one).unwrap();
        assert_eq!(written("one.asm"), first_copy, "an unchanged source keeps its time, so nothing is rebuilt");
        assert_eq!(fixture.projects.saves(&prepared.mirror), 1, "an unchanged description is not saved again");

        fixture.student.write("one.asm", &PLAIN_DOS_HELLO.replace("Hello", "Hola"));
        fixture.session().prepare(&one).unwrap();
        assert!(written("one.asm") > first_copy);
        assert!(fs::read_to_string(prepared.mirror.join("one.asm")).unwrap().contains("Hola"));

        // The other program of the folder takes the mirror over; what the build wrote stays for it to judge.
        let other = fixture.session().prepare(&two).unwrap();
        assert_eq!(other.mirror, prepared.mirror);
        assert_eq!(names_of(&other.mirror), ["build/debug/bin/one.exe", "two.asm"]);
        assert_eq!(other.project.sources.entry, "two.asm");
        assert_eq!(fixture.projects.saves(&prepared.mirror), 2);
    }

    #[test]
    fn a_source_inside_a_project_belongs_to_that_project() {
        let fixture = Fixture::new("implicit-enclosed");
        fixture.student.write("course/src/main.asm", PLAIN_DOS_HELLO);
        fixture.student.write("loose.asm", PLAIN_DOS_HELLO);
        let root = fixture.student.file("course");
        fixture.projects.save(&root, &Project::hello("course")).unwrap();
        let session = fixture.session();

        assert_eq!(session.enclosing_project(&fixture.student.file("course/src/main.asm")), Some(root));
        assert_eq!(session.enclosing_project(&fixture.student.file("loose.asm")), None);
    }

    #[test]
    fn a_program_nothing_here_builds_and_a_missing_source_say_so() {
        let fixture = Fixture::new("implicit-unsupported");
        fixture.student.write("boot.asm", "bits 16\nsection .text\n    times 510 db 0\n");
        let session = fixture.session();

        assert_eq!(session.prepare(&fixture.student.file("boot.asm")).unwrap_err().code, "run.implicit.unsupported");
        assert_eq!(session.describe(&fixture.student.file("gone.asm")).unwrap_err().code, "run.file.missing");
        assert!(names_of(fixture.settings.path()).is_empty(), "nothing is mirrored for a program that cannot be built");
    }
}
