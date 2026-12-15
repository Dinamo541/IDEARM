//! One-click Run of a file opened on its own (ADR-019): what it would run, the answer the user gives
//! when IDEARM cannot tell, and the build, run and debug tasks of the file.
//!
//! A file inside a project runs that project. Any other file is an implicit project: its sources are
//! mirrored among the settings of the user, the ordinary tasks work on the mirror, and what they report
//! is told with the paths of the file's own folder, so the window never sees the mirror.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use idearm_application::{Candidate, ImplicitProject};
use idearm_contract::events::{self, TaskEvent};
use idearm_contract::{CommandError, Diagnostic, RunCandidate, RunChoice, RunReason, RunTarget, TaskId};
use idearm_domain::port::ProjectRepository;

use super::{Backend, locked, wire};

/// Where the tasks of a file work.
enum Place {
    /// The project that holds the file.
    Project(String),
    Mirror(Mirror),
}

/// The mirror of an implicit project and the folder it mirrors. Every path of the mirror that leaves the
/// backend goes through here, so the window only ever sees the user's folder.
#[derive(Clone, PartialEq, Eq)]
struct Mirror {
    mirror: String,
    folder: String,
}

/// The mirror each task of an implicit project works on, for what is asked about a task after it
/// started, such as its call stack.
#[derive(Default)]
pub(super) struct Mirrors(Mutex<HashMap<u32, Mirror>>);

impl Mirror {
    /// A path of the mirror as the path of the same file in the folder. A relative path is relative to
    /// the project, so it is told from the folder too; any other absolute path stays.
    fn path(&self, path: &str) -> String {
        match self.inside(path) {
            Some(shown) => shown,
            None if absolute(path) => path.to_string(),
            None => wire::path(&Path::new(&self.folder).join(path)),
        }
    }

    /// The path of the folder for a path inside the mirror, under either slash and any letter case.
    fn inside(&self, path: &str) -> Option<String> {
        let plain = |text: &str| text.replace('\\', "/").to_ascii_lowercase();
        let (given, mirror) = (plain(path), plain(&self.mirror));
        let rest = given.strip_prefix(&mirror)?;
        (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{}", self.folder, &path[self.mirror.len()..]))
    }

    /// A text a tool printed, such as the build log, with the mirror named as the folder.
    fn text(&self, text: &str) -> String {
        let slashed = self.mirror.replace('\\', "/");
        text.replace(&self.mirror, &self.folder).replace(&slashed, &self.folder)
    }

    fn diagnostics(&self, diagnostics: &mut [Diagnostic]) {
        for location in diagnostics
            .iter_mut()
            .filter_map(|diagnostic| diagnostic.location.as_mut())
        {
            location.path = self.path(&location.path);
        }
    }
}

/// Whether a path a tool reported is absolute. The DOS and Windows tools name `C:\...` or `C:/...` under
/// every host, where the host's own rule would take such a path for a relative one.
fn absolute(path: &str) -> bool {
    let drive = matches!(path.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic());
    drive || Path::new(path).is_absolute()
}

/// An event whose paths can be told from the folder instead of the mirror.
trait Relocate {
    fn relocate(&mut self, mirror: &Mirror);
}

impl Relocate for events::BuildEvent {
    fn relocate(&mut self, mirror: &Mirror) {
        match self {
            Self::Started { project_root, .. } => *project_root = mirror.folder.clone(),
            Self::DiagnosticsPublished { diagnostics } => mirror.diagnostics(diagnostics),
            // The artifacts stay where they are: that is where the program really is, and the window
            // only shows them.
            Self::Finished { result } => {
                mirror.diagnostics(&mut result.diagnostics);
                result.output = mirror.text(&result.output);
            }
            Self::Output { text } => *text = mirror.text(text),
        }
    }
}

impl Relocate for events::RunEvent {
    fn relocate(&mut self, mirror: &Mirror) {
        match self {
            Self::Started { project_root, .. } => *project_root = mirror.folder.clone(),
            Self::Failed { diagnostics, .. } => mirror.diagnostics(diagnostics),
            // The log of the build a run starts.
            Self::Output { text } => *text = mirror.text(text),
            Self::Built { result } => {
                mirror.diagnostics(&mut result.diagnostics);
                result.output = mirror.text(&result.output);
            }
            Self::ProgramOutput { .. } | Self::Exited { .. } => {}
        }
    }
}

impl Relocate for events::DebugEvent {
    fn relocate(&mut self, mirror: &Mirror) {
        match self {
            Self::Started { project_root, .. } => *project_root = mirror.folder.clone(),
            Self::Paused { file, .. } => *file = mirror.path(file),
            Self::Problem { diagnostic } => mirror.diagnostics(std::slice::from_mut(diagnostic)),
            Self::Failed { diagnostics, .. } => mirror.diagnostics(diagnostics),
            Self::Attached
            | Self::Resumed
            | Self::Output { .. }
            | Self::WaitingForInput
            | Self::Stopped
            | Self::Exited { .. } => {}
        }
    }
}

/// `emit`, telling each event from the folder when the task works on a mirror.
fn relocated<E: Relocate>(
    place: &Place,
    emit: impl Fn(TaskEvent<E>) + Send + Sync + 'static,
) -> impl Fn(TaskEvent<E>) + Send + Sync + 'static {
    let mirror = match place {
        Place::Mirror(mirror) => Some(mirror.clone()),
        Place::Project(_) => None,
    };
    move |mut event| {
        if let Some(mirror) = &mirror {
            event.event.relocate(mirror);
        }
        emit(event);
    }
}

fn candidate(candidate: &Candidate) -> RunCandidate {
    RunCandidate {
        toolchain: candidate.toolchain.clone(),
        target_profile: candidate.target_profile.clone(),
        cpu: candidate.cpu.clone(),
        bits: candidate.bits,
        installed: candidate.installed,
    }
}

fn implicit_target(project: ImplicitProject) -> RunTarget {
    let classification = project.classification;
    RunTarget::Implicit {
        folder: wire::path(&project.folder),
        entry: project.entry,
        chosen: project.chosen.as_ref().map(candidate),
        remembered: project.remembered,
        candidates: classification.candidates.iter().map(candidate).collect(),
        starts: classification.starts,
        reasons: classification
            .reasons
            .into_iter()
            .map(|reason| RunReason {
                code: reason.code.into(),
                arguments: reason.arguments,
            })
            .collect(),
        modules: classification.modules,
        separate_programs: classification.separate_programs,
    }
}

impl Backend {
    /// What Run, Debug and Build would work on for the file. Nothing is written.
    pub fn describe_run_target(&self, path: &str) -> Result<RunTarget, CommandError> {
        let implicit = self.services.implicit_projects();
        let Some(root) = implicit.enclosing_project(Path::new(path)) else {
            return implicit
                .describe(Path::new(path))
                .map(implicit_target)
                .map_err(wire::error);
        };
        let project = self.services.projects.load(&root).map_err(wire::error)?;
        Ok(RunTarget::Project {
            root: wire::path(&root),
            name: project.info.name,
            toolchain: project.toolchain.id,
            target_profile: project.target.profile,
            entry: project.sources.entry,
        })
    }

    /// Remembers the user's answer for the folder of the file, among the settings of the user.
    pub fn remember_run_choice(
        &self,
        path: &str,
        toolchain: &str,
        target_profile: &str,
    ) -> Result<RunTarget, CommandError> {
        let implicit = self.services.implicit_projects();
        implicit
            .remember(Path::new(path), toolchain, target_profile)
            .map(implicit_target)
            .map_err(wire::error)
    }

    /// Where the tasks of the file work, with its sources as they are on disk now. `choice` is what the
    /// user picked for this run when it could not be remembered.
    fn place(&self, path: &str, choice: Option<&RunChoice>) -> Result<Place, CommandError> {
        let implicit = self.services.implicit_projects();
        if let Some(root) = implicit.enclosing_project(Path::new(path)) {
            return Ok(Place::Project(wire::path(&root)));
        }
        let choice = choice.map(|choice| (choice.toolchain.as_str(), choice.target_profile.as_str()));
        let prepared = implicit.prepare(Path::new(path), choice).map_err(wire::error)?;
        Ok(Place::Mirror(Mirror {
            mirror: wire::path(&prepared.mirror),
            folder: wire::path(&prepared.folder),
        }))
    }

    /// Remembers where a task that just started works.
    fn started(&self, place: Place, task: TaskId) -> TaskId {
        if let Place::Mirror(mirror) = place {
            locked(&self.mirrors.0).insert(task.0, mirror);
        }
        task
    }

    /// A path a task reports when asked, as the user knows it: for a task of an implicit project, the
    /// path in the folder of the file; for any other task, the path as it is.
    pub(super) fn shown_path(&self, task: TaskId, path: &str) -> String {
        match locked(&self.mirrors.0).get(&task.0) {
            Some(mirror) if !path.is_empty() => mirror.path(path),
            _ => path.to_string(),
        }
    }

    /// Builds the program of the file in the background. Fails, starting nothing, when the file cannot
    /// be prepared: the user still has to choose how to build it, or nothing here builds it.
    pub fn build_file(
        self: &Arc<Self>,
        path: &str,
        configuration: String,
        choice: Option<&RunChoice>,
        emit: impl Fn(TaskEvent<events::BuildEvent>) + Send + Sync + 'static,
    ) -> Result<TaskId, CommandError> {
        let place = self.place(path, choice)?;
        let emit = relocated(&place, emit);
        let task = self.build_project(place.root(), configuration, emit);
        Ok(self.started(place, task))
    }

    /// Builds the program of the file if needed and runs it in the background.
    pub fn run_file(
        self: &Arc<Self>,
        path: &str,
        configuration: String,
        choice: Option<&RunChoice>,
        emit: impl Fn(TaskEvent<events::RunEvent>) + Send + Sync + 'static,
    ) -> Result<TaskId, CommandError> {
        let place = self.place(path, choice)?;
        let emit = relocated(&place, emit);
        let task = self.run_project(place.root(), configuration, emit)?;
        Ok(self.started(place, task))
    }

    /// Builds the program of the file if needed and debugs it in the background.
    pub fn debug_file(
        self: &Arc<Self>,
        path: &str,
        configuration: String,
        choice: Option<&RunChoice>,
        emit: impl Fn(TaskEvent<events::DebugEvent>) + Send + Sync + 'static,
    ) -> Result<TaskId, CommandError> {
        let place = self.place(path, choice)?;
        let emit = relocated(&place, emit);
        let task = self.debug_start(place.root(), configuration, emit)?;
        Ok(self.started(place, task))
    }
}

impl Place {
    /// The project root the tasks are given.
    fn root(&self) -> String {
        match self {
            Place::Project(root) => root.clone(),
            Place::Mirror(mirror) => mirror.mirror.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use idearm_application::{RunEvent, RunEventSink};
    use idearm_domain::build::CancellationToken;
    use idearm_domain::execution::{LaunchSpec, SessionState, dosbox};
    use idearm_domain::model::{HostKind, ToolInstallation};
    use idearm_domain::port::{ExecutionEnvironmentProvider, ToolRegistry};
    use idearm_infrastructure::process::JobProcessLauncher;
    use idearm_infrastructure::tools::DefaultToolRegistry;
    use idearm_infrastructure::workspace::staging_location::{self, SystemStagingLocation};
    use idearm_toolchain_dos::execution::DosBoxExecutionEnvironmentProvider;

    use super::*;
    use crate::backend::composition::Composition;

    /// The original sample sources of the hand checks, `examples/one-click` of the repository.
    fn samples() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/one-click")
    }

    /// A student's folder and the settings of a user, under the system temporary folder.
    struct Desk(PathBuf);

    impl Desk {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "idearm-run-file-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            );
            let desk = std::env::temp_dir().join(name);
            fs::create_dir_all(desk.join("student")).unwrap();
            Self(desk)
        }

        /// Copies files into the student's folder: `(source, name there)`.
        fn with(self, files: &[(PathBuf, &str)]) -> Self {
            for (source, name) in files {
                fs::copy(source, self.0.join("student").join(name)).unwrap_or_else(|failure| {
                    panic!("{}: {failure}", source.display());
                });
            }
            self
        }

        /// Writes a file of the student's folder and returns its path.
        fn write(&self, name: &str, text: &str) -> String {
            fs::write(self.0.join("student").join(name), text).unwrap();
            self.file(name)
        }

        fn file(&self, name: &str) -> String {
            wire::path(&self.0.join("student").join(name))
        }

        fn student_files(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.0.join("student"))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }

        /// A new session of the IDE over the same settings.
        fn backend(&self) -> Arc<Backend> {
            Arc::new(Backend::new(Composition::with(
                &self.0.join("settings"),
                Duration::from_secs(120),
            )))
        }

        /// A new session over the same settings on a machine whose only tools are stand-ins for NASM and
        /// GNU ld, so what is installed does not depend on the machine the test runs on.
        fn backend_with_nasm(&self) -> Arc<Backend> {
            let tools = DefaultToolRegistry::empty();
            for tool in ["nasm", "ld"] {
                let executable = self.0.join(tool);
                fs::write(&executable, "").unwrap();
                tools.register(ToolInstallation::registered(tool, "1", executable, HostKind::Win64));
            }
            Arc::new(Backend::new(Composition::with_tools(
                &self.0.join("settings"),
                Duration::from_secs(120),
                tools,
                &SystemStagingLocation,
            )))
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mirror() -> Mirror {
        Mirror {
            mirror: r"C:\Users\ana\AppData\IDEARM\implicit\tareas-1f".into(),
            folder: r"D:\Tareas".into(),
        }
    }

    #[test]
    fn what_a_task_reports_about_the_mirror_is_told_from_the_folder() {
        let mirror = mirror();

        assert_eq!(
            mirror.path(r"C:\Users\ana\AppData\IDEARM\implicit\tareas-1f\HELLO.ASM"),
            r"D:\Tareas\HELLO.ASM"
        );
        assert_eq!(
            mirror.path("c:/users/ana/appdata/idearm/implicit/tareas-1f/lib/io.inc"),
            r"D:\Tareas/lib/io.inc"
        );
        assert_eq!(
            mirror.path(r"C:\Users\ana\AppData\IDEARM\implicit\tareas-1f"),
            r"D:\Tareas"
        );
        // Another folder whose name only starts the same way, and a path of the emulated drive, stay.
        let sibling = r"C:\Users\ana\AppData\IDEARM\implicit\tareas-1fx\HELLO.ASM";
        assert_eq!(mirror.path(sibling), sibling);
        for stays in [
            "c:/users/ana/appdata/idearm/implicit/tareas-1fx/io.inc",
            r"C:\HELLO.ASM",
        ] {
            assert_eq!(mirror.path(stays), stays);
        }
        assert_eq!(
            Path::new(&mirror.path("HELLO.ASM")),
            Path::new(r"D:\Tareas").join("HELLO.ASM")
        );
    }

    #[test]
    fn the_events_of_a_mirrored_task_name_the_folder() {
        let mirror = mirror();
        let problem = |path: &str| Diagnostic {
            severity: idearm_contract::Severity::Error,
            code: "A2008".into(),
            message: "syntax error".into(),
            location: Some(idearm_contract::Location {
                path: path.into(),
                line: Some(3),
                column: None,
                length: None,
            }),
            tool: "masm".into(),
            raw_line: String::new(),
            arguments: Vec::new(),
        };
        let inside = format!(r"{}\HELLO.ASM", mirror.mirror);
        let path_of = |diagnostic: &Diagnostic| diagnostic.location.as_ref().unwrap().path.clone();

        let mut failed = events::RunEvent::Failed {
            diagnostics: vec![problem(&inside)],
            message: String::new(),
        };
        failed.relocate(&mirror);
        let events::RunEvent::Failed { diagnostics, .. } = failed else {
            unreachable!()
        };
        assert_eq!(path_of(&diagnostics[0]), r"D:\Tareas\HELLO.ASM");

        let mut started = events::RunEvent::Started {
            project_root: mirror.mirror.clone(),
            environment: "dosbox".into(),
        };
        started.relocate(&mirror);
        assert_eq!(
            started,
            events::RunEvent::Started {
                project_root: r"D:\Tareas".into(),
                environment: "dosbox".into()
            }
        );

        let mut published = events::BuildEvent::DiagnosticsPublished {
            diagnostics: vec![problem(&inside)],
        };
        published.relocate(&mirror);
        let events::BuildEvent::DiagnosticsPublished { diagnostics } = published else {
            unreachable!()
        };
        assert_eq!(path_of(&diagnostics[0]), r"D:\Tareas\HELLO.ASM");

        let registers = idearm_contract::RegisterState::default();
        let mut paused = events::DebugEvent::Paused {
            file: inside,
            line: 9,
            registers,
        };
        paused.relocate(&mirror);
        let events::DebugEvent::Paused { file, .. } = paused else {
            unreachable!()
        };
        assert_eq!(file, r"D:\Tareas\HELLO.ASM");
    }

    #[test]
    fn a_lone_file_is_an_implicit_project_and_a_file_of_a_project_runs_the_project() {
        let desk = Desk::new().with(&[(samples().join("tasm-alone/HELLO.ASM"), "HELLO.ASM")]);
        let backend = desk.backend();

        let RunTarget::Implicit {
            folder,
            entry,
            candidates,
            reasons,
            ..
        } = backend.describe_run_target(&desk.file("HELLO.ASM")).unwrap()
        else {
            panic!("a file outside every project is an implicit project");
        };
        assert_eq!(
            (Path::new(&folder), entry.as_str()),
            (desk.0.join("student").as_path(), "HELLO.ASM")
        );
        assert_eq!(reasons[0].code, "directives");
        assert_eq!(
            (candidates[0].toolchain.as_str(), candidates[0].bits),
            ("borland-tasm", 16)
        );
        assert_eq!(desk.student_files(), ["HELLO.ASM"], "describing writes nothing");

        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hello/src/main.asm");
        let RunTarget::Project { name, entry, .. } = backend.describe_run_target(&wire::path(&example)).unwrap() else {
            panic!("a file of examples/hello belongs to that project");
        };
        assert_eq!((name.as_str(), entry.as_str()), ("HELLO", "src/main.asm"));
    }

    #[test]
    fn an_answer_is_kept_in_the_settings_and_the_mirror_is_only_rewritten_when_something_changed() {
        let desk = Desk::new().with(&[(samples().join("nasm-ambiguous/UNSURE.ASM"), "UNSURE.ASM")]);
        let file = desk.file("UNSURE.ASM");

        let RunTarget::Implicit { chosen, candidates, .. } =
            desk.backend_with_nasm().describe_run_target(&file).unwrap()
        else {
            panic!("an implicit project");
        };
        assert!(chosen.is_none() && candidates.len() > 1, "{chosen:?} {candidates:?}");
        // Nothing starts while the question is open.
        let refused = desk
            .backend_with_nasm()
            .run_file(&file, "debug".into(), None, |_| {})
            .unwrap_err();
        assert_eq!(refused.code, "run.implicit.undecided");

        let answer = &candidates[1];
        desk.backend_with_nasm()
            .remember_run_choice(&file, &answer.toolchain, &answer.target_profile)
            .unwrap();

        // Another session reads the answer.
        let later = desk.backend_with_nasm();
        let RunTarget::Implicit { chosen, remembered, .. } = later.describe_run_target(&file).unwrap() else {
            panic!("an implicit project");
        };
        assert_eq!((chosen.as_ref(), remembered), (Some(answer), true));
        assert!(desk.0.join("settings/implicit-projects.json").is_file());
        assert_eq!(
            desk.student_files(),
            ["UNSURE.ASM"],
            "the answer is not kept in the student's folder"
        );

        let Place::Mirror(first) = later.place(&file, None).unwrap() else {
            panic!("a mirror")
        };
        assert!(
            Path::new(&first.mirror).starts_with(desk.0.join("settings")),
            "{}",
            first.mirror
        );
        let description = Path::new(&first.mirror).join("idearm.toml");
        let written = fs::metadata(&description).unwrap().modified().unwrap();
        std::thread::sleep(Duration::from_millis(30));
        later.place(&file, None).unwrap();
        assert_eq!(
            fs::metadata(&description).unwrap().modified().unwrap(),
            written,
            "or every run would rebuild"
        );
        assert_eq!(
            desk.student_files(),
            ["UNSURE.ASM"],
            "preparing writes nothing there either"
        );
    }

    /// What the real providers declare, on the sources a reviewer broke the first table with.
    #[test]
    fn a_dos_exercise_with_symbols_named_like_nasm_directives_is_offered_to_the_dos_assemblers() {
        let desk = Desk::new();
        let exercise = "\
COMMENT ! section .text in a comment block !
.MODEL small
.STACK 100h
.DATA
bits    DB 8
times   DW ?
.CODE
main PROC
    mov al, bits        ; default rel
    mov cx, times
    mov ax, 4C00h
    int 21h
main ENDP
END main
";
        let backend = desk.backend();

        let RunTarget::Implicit {
            candidates,
            reasons,
            starts,
            ..
        } = backend
            .describe_run_target(&desk.write("EXERCISE.ASM", exercise))
            .unwrap()
        else {
            panic!("an implicit project");
        };
        let toolchains: Vec<&str> = candidates
            .iter()
            .map(|candidate| candidate.toolchain.as_str())
            .collect();
        assert_eq!(reasons[0].code, "common-syntax");
        assert_eq!(reasons[0].arguments, ["borland-tasm, microsoft-masm"]);
        assert!(
            toolchains.contains(&"borland-tasm") && toolchains.contains(&"microsoft-masm"),
            "{toolchains:?}"
        );
        assert!(!toolchains.contains(&"nasm") && starts, "{toolchains:?}");

        // NASM also says `segment` and `.data`, the other way round.
        let nasm = "segment .data\nmessage db 'hi', 0\nsegment .text\nglobal main\nextern printf\nmain:\n    ret\n";
        let RunTarget::Implicit {
            candidates,
            reasons,
            chosen,
            ..
        } = backend.describe_run_target(&desk.write("hello.asm", nasm)).unwrap()
        else {
            panic!("an implicit project");
        };
        assert_eq!(
            (reasons[0].code.as_str(), reasons[0].arguments[0].as_str()),
            ("directives", "nasm")
        );
        assert!(
            candidates.iter().all(|candidate| candidate.toolchain == "nasm"),
            "{candidates:?}"
        );
        assert!(
            chosen.is_none(),
            "nothing says for which processor it is, so the user is asked"
        );

        // A module says where no program starts, so it cannot be run by itself.
        let module = samples().join("two-programs/SHARED.ASM");
        let RunTarget::Implicit { starts, .. } = backend.describe_run_target(&wire::path(&module)).unwrap() else {
            panic!("an implicit project");
        };
        assert!(!starts);
    }

    #[test]
    fn remembered_choices_that_cannot_be_read_are_kept_as_they_are_and_the_pick_still_builds() {
        let desk = Desk::new().with(&[(samples().join("nasm-ambiguous/UNSURE.ASM"), "UNSURE.ASM")]);
        let file = desk.file("UNSURE.ASM");
        let stored = desk.0.join("settings/implicit-projects.json");
        fs::create_dir_all(stored.parent().unwrap()).unwrap();
        for damaged in [
            "{ not json",
            "{\"version\":7,\"folders\":[],\"added\":\"by a newer IDEARM\"}",
        ] {
            fs::write(&stored, damaged).unwrap();
            let backend = desk.backend();

            let RunTarget::Implicit { chosen, .. } = backend.describe_run_target(&file).unwrap() else {
                panic!("an implicit project");
            };
            assert!(chosen.is_none(), "the user is asked");
            let refused = backend
                .remember_run_choice(&file, "nasm", "win-pe32-console")
                .unwrap_err();
            assert_eq!(refused.code, "run.choice.unreadable");
            assert_eq!(fs::read_to_string(&stored).unwrap(), damaged, "the file is left alone");

            // The pick is used for this run all the same.
            let choice = RunChoice {
                toolchain: "nasm".into(),
                target_profile: "win-pe32-console".into(),
            };
            let Place::Mirror(mirror) = backend.place(&file, Some(&choice)).unwrap() else {
                panic!("a mirror")
            };
            let description = fs::read_to_string(Path::new(&mirror.mirror).join("idearm.toml")).unwrap();
            assert!(description.contains("win-pe32-console"), "{description}");
            assert_eq!(fs::read_to_string(&stored).unwrap(), damaged);
        }
    }

    #[test]
    fn a_path_a_session_reports_from_a_mirror_is_shown_in_the_users_folder() {
        let desk = Desk::new().with(&[(samples().join("tasm-alone/HELLO.ASM"), "HELLO.ASM")]);
        let backend = desk.backend();
        let Place::Mirror(mirror) = backend.place(&desk.file("HELLO.ASM"), None).unwrap() else {
            panic!("a mirror")
        };

        // What a call stack frame names: a path of the mirror, or one relative to the project.
        let frame = wire::path(&Path::new(&mirror.mirror).join("HELLO.ASM"));
        let task = backend.started(Place::Mirror(mirror.clone()), TaskId(7));
        for reported in [frame.as_str(), "HELLO.ASM"] {
            assert_eq!(
                Path::new(&backend.shown_path(task, reported)),
                Path::new(&desk.file("HELLO.ASM"))
            );
        }
        assert_eq!(
            backend.shown_path(task, ""),
            "",
            "a frame without a source stays without one"
        );
        // A task of a project reports its paths as they are.
        let project = backend.started(Place::Project("C:/hello".into()), TaskId(8));
        assert_eq!(backend.shown_path(project, "src/main.asm"), "src/main.asm");
        let log = format!("Assembling file: {frame}\nError messages: None\n");
        assert_eq!(
            mirror.text(&log),
            format!("Assembling file: {}\nError messages: None\n", mirror.path(&frame))
        );
        let mut built = events::BuildEvent::Output { text: log };
        built.relocate(&mirror);
        let events::BuildEvent::Output { text } = built else {
            unreachable!()
        };
        assert!(
            !text.contains(&mirror.mirror) && text.contains(&mirror.folder),
            "{text}"
        );
    }

    // ---- With the tools of this machine: `cargo test -p idearm-app --test backend -- --ignored --test-threads=1`

    /// Builds the file if needed and runs it without the pause at the end. Returns the mirror, what the
    /// run reported and how it ended.
    fn run_to_the_end(backend: &Arc<Backend>, file: &str) -> (Mirror, Vec<String>, i32) {
        let Place::Mirror(mirror) = backend.place(file, None).unwrap() else {
            panic!("{file} is in a project")
        };
        let builder = backend.services.build_project();
        let runner = backend.services.run_project(&builder);
        let (sender, received) = mpsc::channel();
        let sender = Mutex::new(sender);
        let sink: RunEventSink = Arc::new(move |event| {
            let told = match event {
                RunEvent::Started { environment, .. } => format!("started in {environment}"),
                RunEvent::Exited(exit) => format!("exited with {}", exit.exit_code),
                RunEvent::Output(text) => format!("log: {text}"),
                _ => return,
            };
            drop(sender.lock().unwrap().send(told));
        });
        let result = runner.execute(
            Path::new(&mirror.mirror),
            "debug",
            Some(false),
            &CancellationToken::new(),
            &sink,
        );
        let told: Vec<String> = received.try_iter().collect();
        assert_eq!(
            result.state,
            SessionState::Exited,
            "{} {:?} {told:?}",
            result.output,
            result.diagnostics
        );
        (mirror, told, result.exit_info.unwrap().exit_code)
    }

    #[test]
    #[ignore = "needs TASM, TLINK and DOSBox on this machine; it opens the emulator window"]
    fn a_copy_of_the_hello_example_alone_in_a_folder_runs_and_prints_its_message() {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hello/src/main.asm");
        let desk = Desk::new().with(&[(example, "HELLO.ASM")]);
        let backend = desk.backend();

        // The session is reported from its start to its end, with the exit code of the program.
        let (mirror, told, exit_code) = run_to_the_end(&backend, &desk.file("HELLO.ASM"));
        assert_eq!(exit_code, 0);
        assert!(
            told.iter().any(|line| line.starts_with("started in dosbox")),
            "{told:?}"
        );
        assert_eq!(told.last().map(String::as_str), Some("exited with 0"), "{told:?}");
        assert_eq!(
            desk.student_files(),
            ["HELLO.ASM"],
            "nothing is written into the student's folder"
        );

        // What the program printed, read back from inside DOSBox: its output is redirected to a file of
        // the emulated drive, which the IDE's own Run never does.
        let program = Path::new(&mirror.mirror).join("build/debug/bin/hello.exe");
        assert!(program.is_file(), "{}", program.display());
        let emulator = DefaultToolRegistry::system()
            .find(dosbox::AUTO)
            .expect("No DOSBox is installed or registered.");
        let spec = LaunchSpec {
            executable: program,
            project_root: PathBuf::from(&mirror.mirror),
            resources: Vec::new(),
            args: vec!["> OUT.TXT".into()],
            keep_open: false,
            cycles: "auto".into(),
            memsize: 16,
            staging_directory: staging_location::resolve(),
            environment_installation: emulator,
        };
        let session = DosBoxExecutionEnvironmentProvider::new(Arc::new(JobProcessLauncher::new()))
            .launch(spec)
            .unwrap();
        let exit = session
            .wait_exit(Duration::from_secs(60))
            .expect("the program ends within a minute");
        let printed = fs::read(session.staging_directory().join("OUT.TXT"))
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        session.close();
        assert_eq!(exit.exit_code, 0, "{}", exit.message);
        assert_eq!(printed.unwrap().trim_end(), "Hello from IDEARM!");
    }

    #[test]
    #[ignore = "needs TASM, TLINK, MASM, LINK and DOSBox on this machine; it opens the emulator window"]
    fn the_dos_samples_run_with_the_assembler_each_one_is_written_for() {
        // A TASM program alone in its folder, and a MASM one.
        for (sample, name, toolchain) in [
            ("tasm-alone/HELLO.ASM", "HELLO.ASM", "borland-tasm"),
            ("masm/HELLOM.ASM", "HELLOM.ASM", "microsoft-masm"),
        ] {
            let desk = Desk::new().with(&[(samples().join(sample), name)]);
            let backend = desk.backend();
            let RunTarget::Implicit { chosen, .. } = backend.describe_run_target(&desk.file(name)).unwrap() else {
                panic!("an implicit project");
            };
            assert_eq!(chosen.map(|chosen| chosen.toolchain).as_deref(), Some(toolchain));
            let (_, told, exit_code) = run_to_the_end(&backend, &desk.file(name));
            assert_eq!(exit_code, 0, "{name}: {told:?}");
            assert_eq!(desk.student_files(), [name]);
        }
    }

    #[test]
    #[ignore = "needs TASM, TLINK and DOSBox on this machine; it opens the emulator window"]
    fn in_a_folder_with_two_programs_the_selected_one_runs_with_its_module_and_include() {
        let folder = samples().join("two-programs");
        let names = ["FIRST.ASM", "SECOND.ASM", "SHARED.ASM", "CODES.INC"];
        let desk = Desk::new().with(&names.map(|name| (folder.join(name), name)));
        let backend = desk.backend();

        // Each program ends with a code of its own, which the module they share returns.
        assert_eq!(run_to_the_end(&backend, &desk.file("FIRST.ASM")).2, 1);
        assert_eq!(run_to_the_end(&backend, &desk.file("SECOND.ASM")).2, 2);
        let (mirror, _, again) = run_to_the_end(&backend, &desk.file("FIRST.ASM"));
        assert_eq!(again, 1);

        let RunTarget::Implicit {
            modules,
            separate_programs,
            ..
        } = backend.describe_run_target(&desk.file("FIRST.ASM")).unwrap()
        else {
            panic!("an implicit project");
        };
        assert_eq!(
            (modules.as_slice(), separate_programs.as_slice()),
            (&["SHARED.ASM".to_string()][..], &["SECOND.ASM".to_string()][..])
        );
        assert!(
            !Path::new(&mirror.mirror).join("SECOND.ASM").exists(),
            "the other program is not built into this one"
        );
        let mut expected = names.to_vec();
        expected.sort();
        assert_eq!(desk.student_files(), expected);
    }

    /// What the window receives from a task of a file, until the task ends.
    fn events_of<E: Send + 'static>(
        start: impl FnOnce(Box<dyn Fn(TaskEvent<E>) + Send + Sync>) -> Result<TaskId, CommandError>,
        ended: impl Fn(&E) -> bool,
    ) -> (TaskId, Vec<E>) {
        let (sender, received) = mpsc::channel();
        let sender = Mutex::new(sender);
        let task = start(Box::new(move |event: TaskEvent<E>| {
            drop(sender.lock().unwrap().send(event.event))
        }))
        .unwrap();
        let mut events = Vec::new();
        loop {
            let event = received.recv_timeout(Duration::from_secs(120)).expect("the task ends");
            let last = ended(&event);
            events.push(event);
            if last {
                return (task, events);
            }
        }
    }

    /// Save, build, run: an edit that does not assemble must never run the program built before it.
    #[test]
    #[ignore = "needs TASM, TLINK and DOSBox on this machine"]
    fn a_broken_edit_never_runs_the_program_that_was_built_before_it() {
        let desk = Desk::new().with(&[(samples().join("tasm-alone/HELLO.ASM"), "HELLO.ASM")]);
        let backend = desk.backend();
        let file = desk.file("HELLO.ASM");
        let (mirror, _, exit_code) = run_to_the_end(&backend, &file);
        assert_eq!(exit_code, 0);
        let program = Path::new(&mirror.mirror).join("build/debug/bin/hello.exe");
        assert!(program.is_file());

        let good = fs::read_to_string(&file).unwrap();
        desk.write(
            "HELLO.ASM",
            &good.replace("mov     ah, 09h", "mov     ah, undefined_name"),
        );
        let ended = |event: &events::RunEvent| {
            matches!(event, events::RunEvent::Failed { .. } | events::RunEvent::Exited { .. })
        };
        let (_, events) = events_of(|emit| backend.run_file(&file, "debug".into(), None, emit), ended);

        assert!(
            !events
                .iter()
                .any(|event| matches!(event, events::RunEvent::Started { .. })),
            "{events:?}"
        );
        let Some(events::RunEvent::Failed { diagnostics, .. }) = events.last() else {
            panic!("{events:?}")
        };
        // The problem is told at the user's file, not at its mirror.
        let located = diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic.location.as_ref())
            .next()
            .expect("a location");
        assert_eq!(Path::new(&located.path), Path::new(&file), "{diagnostics:?}");
    }

    /// The emulator debugs a loose file, and every path it reports is one of the user's folder.
    #[test]
    #[ignore = "needs TASM, TLINK and DOSBox on this machine"]
    fn debugging_a_loose_file_reports_the_users_file_also_in_the_call_stack() {
        let desk = Desk::new().with(&[(samples().join("tasm-alone/HELLO.ASM"), "HELLO.ASM")]);
        let backend = desk.backend();
        let file = desk.file("HELLO.ASM");
        let stops = |event: &events::DebugEvent| {
            use events::DebugEvent::{Exited, Failed, Paused, Stopped};
            matches!(event, Paused { .. } | Failed { .. } | Exited { .. } | Stopped)
        };

        let (task, events) = events_of(|emit| backend.debug_file(&file, "debug".into(), None, emit), stops);
        let Some(events::DebugEvent::Paused { file: paused, .. }) = events.last() else {
            panic!("{events:?}")
        };
        assert_eq!(Path::new(paused), Path::new(&file));

        // One session at a time: a second one is refused while this one is paused.
        let second = backend.run_file(&file, "debug".into(), None, |_| {}).unwrap_err();
        assert_eq!(second.code, "task.program-running");

        let frames = backend.debug_call_stack(task).unwrap();
        assert!(!frames.is_empty());
        for frame in &frames {
            assert!(!frame.file.contains("implicit"), "{frames:?}");
            assert!(
                frame.file.is_empty() || Path::new(&frame.file) == Path::new(&file),
                "{frames:?}"
            );
        }
        backend.stop_task(task).unwrap();
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs NASM and GNU ld on this machine; the programs open a console window"]
    fn the_nasm_samples_run_as_windows_programs() {
        let desk = Desk::new().with(&[
            (samples().join("nasm64/hello64.asm"), "hello64.asm"),
            (samples().join("nasm-ambiguous/UNSURE.ASM"), "UNSURE.ASM"),
        ]);
        let backend = desk.backend();

        let RunTarget::Implicit { chosen, .. } = backend.describe_run_target(&desk.file("hello64.asm")).unwrap() else {
            panic!("an implicit project");
        };
        let chosen = chosen.expect("the source says what it is");
        assert_eq!(
            (chosen.toolchain.as_str(), chosen.target_profile.as_str()),
            ("nasm", "win-pe64-console")
        );
        assert_eq!(run_to_the_end(&backend, &desk.file("hello64.asm")).2, 0);

        // The ambiguous sample runs either way once the user answered.
        for profile in ["win-pe64-console", "win-pe32-console"] {
            backend
                .remember_run_choice(&desk.file("UNSURE.ASM"), "nasm", profile)
                .unwrap();
            assert_eq!(run_to_the_end(&backend, &desk.file("UNSURE.ASM")).2, 0, "{profile}");
        }
        assert_eq!(desk.student_files(), ["UNSURE.ASM", "hello64.asm"]);
    }
}
