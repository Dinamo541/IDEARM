//! What the domain and the use cases need from the outside world. The
//! infrastructure crates implement these traits; nothing here touches a file or
//! starts a process.

use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::CodedError;
use crate::build::{
    AssembleRequest, BuildPlan, CancellationToken, LinkRequest, ProcessRequest, ProcessResult, ToolInvocation,
    ToolRunResult,
};
use crate::debug::{
    Breakpoint, CallFrame, DebugCapability, DebugEvent, DebugLaunchSpec, DisasmLine, ExternalDebugger,
    MemoryAddressing, MemoryView, RegisterState, StackFrame,
};
use crate::diagnostic::Diagnostic;
use crate::dist::DistResult;
use crate::execution::{EnvCapability, ExecutionSession, ExitInfo, IsolationLevel, LaunchSpec, SessionState};
use crate::model::{
    DistConfiguration, HostKind, ImplicitChoice, Project, RecentItem, ResolvedToolchain, SourceDialect, TargetProfile,
    TargetSupport, ToolInstallation,
};

pub trait AssemblerAdapter: Send + Sync {
    fn assemble(&self, request: &AssembleRequest) -> ToolInvocation;
    fn diagnostics(&self) -> &dyn DiagnosticParser;
    fn host(&self) -> HostKind;
}

pub trait LinkerAdapter: Send + Sync {
    fn link(&self, request: &LinkRequest) -> ToolInvocation;
    fn diagnostics(&self) -> &dyn DiagnosticParser;
    fn host(&self) -> HostKind;
}

/// Reads the problems out of what a tool printed. `source_paths` turns a path as
/// the tool printed it back into the project file it stands for.
pub trait DiagnosticParser: Send + Sync {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic>;
}

pub trait ToolchainProvider: Send + Sync {
    fn id(&self) -> &str;
    fn supports(&self) -> Vec<TargetSupport>;
    fn assembler(&self) -> &dyn AssemblerAdapter;
    fn linker(&self) -> &dyn LinkerAdapter;
    fn resolve(&self, project: &Project, registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError>;

    /// The DOS debugger that understands this toolchain's debug information (Turbo
    /// Debugger for TASM, CodeView for MASM); `None` when it has none, as NASM.
    fn external_debugger(&self) -> Option<ExternalDebugger>;

    /// How sources written for this toolchain are recognized, and the version a project for it starts
    /// with. The default declares nothing: such a toolchain is never guessed, only offered.
    fn dialect(&self) -> SourceDialect {
        SourceDialect::default()
    }
}

/// The installations found for each role. The preferred installation of a role comes first.
pub type DetectedRoles = Vec<(String, Vec<ToolInstallation>)>;

/// Looks for the tools installed on this machine. A registry asks it instead of searching itself, so a test
/// says what is found without a tool on the disk.
pub trait ToolDetector: Send + Sync {
    /// Every tool found on this machine, under each role it can fill.
    fn detect_all(&self) -> DetectedRoles;

    /// The tools in a folder the user picked, and in its subfolders.
    fn detect_under(&self, folder: &Path) -> DetectedRoles;
}

/// Where builds and runs keep their temporary folders on this machine.
pub trait StagingLocation: Send + Sync {
    fn root(&self) -> PathBuf;
}

/// A folder already chosen is a location: tests and callers that resolved it once pass it as it is.
impl StagingLocation for PathBuf {
    fn root(&self) -> PathBuf {
        self.clone()
    }
}

/// The tool installations known on this machine.
pub trait ToolRegistry: Send + Sync {
    fn find(&self, tool_id: &str) -> Option<ToolInstallation>;

    /// Every registered installation, keyed by the role it fills.
    ///
    /// A doctor screen reports what the IDE will actually use, so it must read the
    /// same registry the build reads instead of detecting tools a second time.
    /// Registries that only resolve on demand report nothing.
    fn all(&self) -> BTreeMap<String, ToolInstallation> {
        BTreeMap::new()
    }

    /// Registers the tools found in a folder the user picked (and its subfolders)
    /// and remembers them on this machine, so a copy of TASM or MASM in any folder
    /// can be used. Returns what was registered.
    fn register_folder(&self, _folder: &Path) -> Result<Vec<ToolInstallation>, CodedError> {
        Err(CodedError::new(
            "tools.register.unsupported",
            "This tool registry cannot register folders.",
        ))
    }

    /// Clears cached detection results and rescans for available tools.
    fn refresh(&self) {}

    /// Warms up tool detection in the background if supported by the registry.
    fn warm_up(&self) {}
}

pub trait ToolRunner: Send + Sync {
    fn run(
        &self,
        plan: &BuildPlan,
        project_root: &Path,
        toolchain: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, CodedError>;

    /// Release only the staging owned by this result, after publication or failure.
    fn release(&self, _result: &ToolRunResult) {}
}

/// Runs a tool to completion and returns what it printed.
pub trait ProcessExecutor: Send + Sync {
    fn run(&self, request: &ProcessRequest, cancellation: &CancellationToken) -> Result<ProcessResult, CodedError>;
}

/// Starts a long-lived process that outlives the call, which is what running the
/// user's program needs.
///
/// `ProcessExecutor` runs a tool to completion and returns its output; this port
/// instead hands back a live handle. Implementations own the process tree: when
/// the handle is dropped, or when the owning application dies, every process
/// started through it must terminate. Phase 0 proved that without such ownership
/// DOSBox survives an IDE crash (ADR-002).
pub trait ProcessLauncher: Send + Sync {
    fn start(&self, request: &ProcessRequest) -> Result<Box<dyn LaunchedProcess>, CodedError>;
}

/// A running process whose whole tree dies with it.
pub trait LaunchedProcess: Send {
    fn pid(&self) -> u32;
    fn alive(&self) -> bool;

    /// The exit code, waiting up to `timeout` for the process to end.
    fn wait(&self, timeout: Duration) -> Option<i32>;

    /// Terminates the process and everything it started.
    fn stop(&self);

    /// The program's standard output and error, merged, for an interactive
    /// request; `None` otherwise or once taken.
    fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }

    /// The program's standard input for an interactive request; `None` otherwise or once taken.
    fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
}

/// Held while a build, run or clean works on a project; dropping it releases the project.
pub trait WorkspaceLock {}

/// Boundary checks, locking and generated-file ownership are enforced by the implementation.
pub trait BuildWorkspace: Send + Sync {
    fn lock(&self, project_root: &Path) -> Result<Box<dyn WorkspaceLock + '_>, CodedError>;
    fn validate_sources(&self, project_root: &Path, project: &Project) -> Result<(), CodedError>;
    fn invalidate(&self, project_root: &Path, configuration: &str) -> Result<(), CodedError>;
    fn publish(
        &self,
        project_root: &Path,
        configuration: &str,
        staged_output: Option<&Path>,
        outputs: &[String],
    ) -> Result<(), CodedError>;
    fn clean(&self, project_root: &Path) -> Result<(), CodedError>;
}

/// The file that marks a folder as written by the IDE, and therefore safe to clean.
pub const GENERATED_MARKER: &str = ".idearm-generated";
pub const GENERATED_MARKER_CONTENT: &str = "IDEARM generated directory\nschema=1\n";

/// Reads and writes the project description. How it is stored is an infrastructure decision.
pub trait ProjectRepository: Send + Sync {
    fn load(&self, project_root: &Path) -> Result<Project, CodedError>;
    fn save(&self, project_root: &Path, project: &Project) -> Result<(), CodedError>;

    /// Writes the description over one that cannot be read, which `save` may refuse to do. Only for a
    /// user who asked to write a valid description again. The unreadable one is kept beside it as
    /// `idearm.toml.bak`.
    fn replace(&self, project_root: &Path, project: &Project) -> Result<(), CodedError> {
        self.save(project_root, project)
    }

    /// Whether this folder holds a project this repository can read.
    ///
    /// It lets a caller tell "this is not a project yet" from "this project is
    /// broken" without knowing which file holds the description. The default
    /// answer costs a full load; adapters that can check cheaply override it.
    fn exists(&self, project_root: &Path) -> bool {
        self.load(project_root).is_ok()
    }
}

/// Persists and retrieves project breakpoints.
pub trait BreakpointStore: Send + Sync {
    fn load_breakpoints(&self, project_root: &Path) -> Result<Vec<Breakpoint>, CodedError>;
    fn save_breakpoints(&self, project_root: &Path, breakpoints: &[Breakpoint]) -> Result<(), CodedError>;
}

/// Persistence of local navigation history, independent of any project.
pub trait RecentItemsStore: Send + Sync {
    fn load(&self) -> io::Result<Vec<RecentItem>>;
    fn save(&self, items: &[RecentItem]) -> io::Result<()>;
}

/// Persistence of the choices remembered for folders that hold no project description. They live with the
/// settings of the user, never in the folder they describe.
pub trait ImplicitChoiceStore: Send + Sync {
    /// Fails when what is stored cannot be read or was written by a newer version; a caller must then
    /// leave it alone instead of saving over it.
    fn load(&self) -> io::Result<Vec<ImplicitChoice>>;
    fn save(&self, choices: &[ImplicitChoice]) -> io::Result<()>;
}

/// Keeps the copy of a program's sources that an implicit project is built from (ADR-019).
pub trait SourceMirror: Send + Sync {
    /// Makes `mirror` hold exactly `files` (relative paths) as they are in `folder`. A file that did not
    /// change is left alone, so a build can tell that nothing changed; the project description and what a
    /// build wrote are never touched. `folder` is only read.
    fn synchronize(&self, folder: &Path, mirror: &Path, files: &[String]) -> io::Result<()>;
}

/// Creates standalone, portable distributions of assembled projects.
pub trait DistPackager: Send + Sync {
    fn supports(&self, profile: &TargetProfile) -> bool;
    fn package(
        &self,
        project: &Project,
        release_executable: &Path,
        dist_directory: &Path,
        resources: &[PathBuf],
        config: &DistConfiguration,
    ) -> Result<DistResult, CodedError>;
}

/// An execution environment (DOSBox, an emulator, the host) where the user's program runs.
pub trait ExecutionEnvironmentProvider: Send + Sync {
    fn id(&self) -> &str;
    fn isolation(&self) -> IsolationLevel;
    fn capabilities(&self) -> HashSet<EnvCapability>;
    fn supports(&self, profile: &TargetProfile) -> bool;
    fn launch(&self, spec: LaunchSpec) -> Result<Arc<dyn ExecutionSession>, CodedError>;
}

/// Where a debug session reports what happens. A backend may call it from its own
/// threads, and after the launch returned.
pub type DebugEventSink = Arc<dyn Fn(DebugEvent) + Send + Sync>;

/// An execution environment capable of hosting debugging sessions.
pub trait DebugEnvironmentProvider: Send + Sync {
    fn id(&self) -> &str;
    fn supports(&self, profile: &TargetProfile) -> bool;

    /// Starts a session. A backend that only launches an external debugger never calls `events`.
    fn launch_debug(&self, spec: DebugLaunchSpec, events: DebugEventSink) -> Result<Arc<dyn DebugSession>, CodedError>;
}

/// An active debugging session (external in DOSBox or emulated).
pub trait DebugSession: Send + Sync {
    /// How the program ended, waiting up to `timeout` for it; `None` while it
    /// still runs. An `Err` means the backend itself broke.
    fn wait_exit(&self, timeout: Duration) -> Option<Result<ExitInfo, CodedError>>;
    fn state(&self) -> SessionState;
    fn stop(&self);

    /// Stops the session if needed and frees what it holds. The events reported before are delivered when
    /// it returns, unless the sink itself closes the session or does not return in a bounded time.
    fn close(&self) -> Result<(), CodedError>;

    /// What this session supports. Everything below has a default that does
    /// nothing, so a session that declares nothing is a launch-only one: the
    /// workbench then offers no stepping and no panels instead of buttons that
    /// would silently do nothing.
    fn capabilities(&self) -> HashSet<DebugCapability> {
        HashSet::new()
    }

    fn resume(&self) {}
    fn step_over(&self) {}
    fn step_into(&self) {}
    fn step_out(&self) {}

    /// Interrupts a freely running program, so an endless loop can be inspected instead of only killed.
    fn pause(&self) {}

    /// Replaces the breakpoints of a running session, so one set or cleared during
    /// a pause takes effect on the next resume instead of only on the next launch.
    fn set_breakpoints(&self, _breakpoints: &[Breakpoint]) {}

    /// Types into the debugged program's keyboard: each character is one key, `\r`
    /// is Enter. Sessions whose program reads its keyboard elsewhere (a DOSBox
    /// window, a console) ignore it.
    fn send_input(&self, _text: &str) {}

    fn instructions_executed(&self) -> u64 {
        0
    }

    fn registers(&self) -> RegisterState {
        RegisterState::default()
    }

    /// How the program's memory is addressed: which of [`Self::read_memory`] and
    /// [`Self::read_flat_memory`] reads it, and how the memory view labels an address.
    fn memory_addressing(&self) -> MemoryAddressing {
        MemoryAddressing::Segmented
    }

    fn read_memory(&self, segment: u16, offset: u16, length: usize) -> MemoryView {
        MemoryView::segmented(segment, offset, vec![0; length])
    }

    /// Memory of a 32/64-bit program at a flat address.
    fn read_flat_memory(&self, address: u64, length: usize) -> MemoryView {
        MemoryView::flat(address, vec![0; length])
    }

    /// The next `count` machine instructions from where the program currently
    /// stands, the first one marked as current. The session knows how its target
    /// addresses memory, so no address is passed in.
    fn disassemble(&self, _count: usize) -> Vec<DisasmLine> {
        Vec::new()
    }

    fn stack(&self, _depth: usize) -> Vec<StackFrame> {
        Vec::new()
    }

    fn call_stack(&self, _depth: usize) -> Vec<CallFrame> {
        Vec::new()
    }

    /// The value of the variable defined at a source line, read as `byte_size` bytes.
    fn evaluate_variable(&self, _file_path: &str, _line: u32, _byte_size: usize) -> Option<u64> {
        None
    }

    fn evaluate_expression(&self, _expression: &str) -> Option<String> {
        None
    }
}

/// One entry of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
}

impl Entry {
    pub fn name(&self) -> String {
        match self.path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => self.path.to_string_lossy().into_owned(),
        }
    }
}

/// What a deletion did, so the user can be told whether it can be undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deletion {
    MovedToTrash,
    DeletedPermanently,
}

/// A running watch; dropping it stops watching.
pub trait FileWatch: Send {}

/// The project tree as the explorer sees it: listing, creating, renaming and
/// deleting entries, and noticing when something changes on disk.
///
/// Implementations never follow links out of a folder and never overwrite an
/// existing entry; validation of names and project boundaries happens in the
/// application layer before a call reaches this port.
pub trait ProjectFiles: Send + Sync {
    /// The direct children of a folder, unsorted.
    fn list(&self, directory: &Path) -> Result<Vec<Entry>, CodedError>;
    fn exists(&self, path: &Path) -> bool;
    fn is_directory(&self, path: &Path) -> bool;

    /// Whether two paths name the same entry, which is how a case-only rename is recognised.
    fn is_same_entry(&self, first: &Path, second: &Path) -> bool;

    /// Creates an empty file, and any missing parent folder; fails if the file already exists.
    fn create_file(&self, file: &Path) -> Result<PathBuf, CodedError>;

    /// Creates a folder and any missing parent; fails if it already exists.
    fn create_directory(&self, directory: &Path) -> Result<PathBuf, CodedError>;

    /// Renames or moves an entry; a change of letter case only is supported.
    fn rename(&self, source: &Path, target: &Path) -> Result<PathBuf, CodedError>;

    /// Whether deletions can go to the system trash on this machine.
    fn trash_available(&self) -> bool;

    /// Deletes an entry and everything under it. With `permanently` false it moves
    /// to the trash, which fails instead of silently destroying it.
    fn delete(&self, target: &Path, permanently: bool) -> Result<Deletion, CodedError>;

    /// Calls `on_change` after files change anywhere under `root`, coalescing
    /// bursts such as a build.
    fn watch(&self, root: &Path, on_change: Box<dyn Fn() + Send + Sync>) -> Result<Box<dyn FileWatch>, CodedError>;
}

/// The documents the editor opens and saves, as whole files.
///
/// Which paths may be read or written is decided in the application layer before a
/// call reaches this port, on the paths `resolve` gives.
pub trait DocumentFiles: Send + Sync {
    /// The path a file really has: links and junctions followed, and names spelled
    /// as the file system has them, so two spellings of one place resolve to the
    /// same path. What does not exist yet keeps the name it was given, under the
    /// real path of the nearest folder that exists.
    fn resolve(&self, file: &Path) -> Result<PathBuf, CodedError>;

    /// Whether something is at the path, even something that cannot be read.
    fn exists(&self, file: &Path) -> bool;

    fn read(&self, file: &Path) -> Result<Vec<u8>, CodedError>;

    /// Replaces what the file holds, creating the file when it is missing.
    fn write(&self, file: &Path, bytes: &[u8]) -> Result<(), CodedError>;
}

/// How many character cells a terminal shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSize {
    pub columns: u16,
    pub rows: u16,
}

impl TerminalSize {
    pub fn new(columns: u16, rows: u16) -> Self {
        // A terminal without cells cannot be drawn; a panel that is still hidden may report one.
        Self {
            columns: columns.max(1),
            rows: rows.max(1),
        }
    }
}

/// Launches interactive host terminal sessions.
pub trait TerminalRunner: Send + Sync {
    /// The name of the shell a session runs, such as `powershell` or `bash`.
    fn shell_name(&self) -> String;

    /// Starts a shell in `working_directory`, in a pseudo-terminal of `size`; `output` receives what the
    /// shell writes as it is written, escape sequences included.
    fn start_session(
        &self,
        working_directory: &Path,
        size: TerminalSize,
        output: Box<dyn Fn(String) + Send + Sync>,
    ) -> Result<Box<dyn TerminalSession>, CodedError>;
}

/// An interactive host terminal session (PowerShell, CMD or bash). Dropping it
/// terminates the shell.
pub trait TerminalSession: Send {
    /// Types the text into the terminal exactly as given: keystrokes and control characters, with no line
    /// end added.
    fn send_input(&self, input: &str);

    /// Tells the pseudo-terminal how many cells the terminal shows now.
    fn resize(&self, size: TerminalSize);

    /// Adds a listener for the terminal's output.
    fn on_output(&self, listener: Box<dyn Fn(String) + Send + Sync>);

    fn is_alive(&self) -> bool;

    /// Terminates the terminal process and all its descendants.
    fn terminate(&self);

    /// The exit code, waiting up to `timeout` for the shell to end.
    fn wait_exit(&self, timeout: Duration) -> Option<i32>;
}
