//! Wire contract between the Rust backend and the React frontend.
//!
//! Every type here crosses the Tauri bridge as JSON. `cargo test -p idearm-contract`
//! regenerates the matching TypeScript in `app/src/contract/generated/`.
//!
//! Rules:
//! - Field names are camelCase on the wire; enum variants are camelCase strings.
//! - Paths are strings. Project-relative paths use forward slashes.
//! - Lines and columns are 1-based, as the assemblers report them.
//! - Values wider than 32 bits travel as upper-case hex strings without a prefix,
//!   because a JSON number loses precision above 2^53.
//! - The domain crates do not depend on this crate. `app/src-tauri` maps between them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod commands;
pub mod events;

// ---------------------------------------------------------------- application

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

/// The error every command returns. `code` is a stable identifier the UI can
/// localize; `message` is the English fallback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommandError {
    pub code: String,
    pub message: String,
    pub arguments: Vec<String>,
}

// ---------------------------------------------------------------- diagnostics

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Severity {
    Info,
    Warning,
    Error,
    Fatal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Location {
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub length: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Stable code, used as the localization key.
    pub code: String,
    pub message: String,
    pub location: Option<Location>,
    /// The tool that reported it: an assembler, a linker or `idearm-linter`.
    pub tool: String,
    pub raw_line: String,
    pub arguments: Vec<String>,
}

// ---------------------------------------------------------------- project

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectSummary {
    /// Absolute path of the folder that holds `idearm.toml`.
    pub root: String,
    pub name: String,
    pub version: String,
    /// Target profile id, such as `dos-exe-16`.
    pub target_profile: String,
    pub cpu: String,
    /// The width of the code the target profile assembles: 16, 32 or 64; 0 for a profile IDEARM does not know.
    pub code_mode: u32,
    /// Toolchain id, such as `borland-tasm`.
    pub toolchain: String,
    /// Project-relative path of the entry source.
    pub entry: String,
    pub configurations: Vec<String>,
}

// ---------------------------------------------------------------- project set-up

/// Where the programs of a target profile run, which is how the New Project dialog groups the profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TargetFamily {
    /// 16-bit DOS programs, built by TASM or MASM and run in DOSBox.
    Dos,
    /// Programs of the operating system itself, Windows or Linux, built by NASM.
    Native,
}

/// A debugger a project may use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DebuggerOption {
    /// What `idearm.toml` stores: `emu8086` (the built-in emulator), `external` (the DOS debugger of the
    /// toolchain, in a DOSBox window) or `gdb`.
    pub id: String,
    /// The name of the DOS debugger, such as `Turbo Debugger`; null for the other two, which the UI names.
    pub name: Option<String>,
    /// Whether it can be used on this machine: always for the emulator, when its tool is registered or
    /// detected for the others.
    pub installed: bool,
}

/// A toolchain that builds a target profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolchainOption {
    /// Toolchain id, such as `borland-tasm`.
    pub id: String,
    /// Whether its tools are on this machine. One that is not installed can still be chosen: the project
    /// builds once its tools are registered in the Tool Doctor.
    pub installed: bool,
    /// The debuggers of a program this toolchain builds for the profile, the default one first.
    pub debuggers: Vec<DebuggerOption>,
}

/// A target profile and what a project for it may choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TargetOption {
    /// Target profile id, such as `dos-exe-16`.
    pub profile: String,
    pub family: TargetFamily,
    /// `DOS`, `Windows` or `Linux`.
    pub platform: String,
    /// The width of its code: 16, 32 or 64.
    pub bits: u32,
    pub default_cpu: String,
    /// The CPUs a program may be written for, the oldest first; `defaultCpu` is among them.
    pub cpus: Vec<String>,
    /// The toolchains that build the profile, those whose tools are on this machine first. Empty when
    /// IDEARM has no toolchain for it.
    pub toolchains: Vec<ToolchainOption>,
    /// The toolchain to select at first: the usual one of the profile when its tools are here or none
    /// are, else the first whose tools are.
    pub default_toolchain: String,
    /// The id of the debugger to select at first.
    pub default_debugger: String,
    /// The values of `[run] environment` a project may take, the default one first: `dosbox` (any
    /// DOSBox) and the DOSBox dialects on this machine for DOS, `host` for the others.
    pub run_environments: Vec<String>,
}

/// What the dialogs that create, set up and change a project offer on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectOptions {
    /// Every target profile IDEARM knows, in the order to show them.
    pub targets: Vec<TargetOption>,
    /// The profile to select at first.
    pub default_target: String,
}

/// What the user chose for a new project. Whatever is null or blank follows from the target profile,
/// as [`TargetOption`] says its defaults.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectChoices {
    /// `dos-exe-16` when null.
    pub target_profile: Option<String>,
    pub cpu: Option<String>,
    /// Toolchain id.
    pub toolchain: Option<String>,
    /// Debugger id, as in [`DebuggerOption`].
    pub debugger: Option<String>,
}

/// A project that was just created.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedProject {
    pub project: ProjectSummary,
    /// Project-relative path of its starter source, for the editor to open.
    pub starter: String,
}

/// What a folder holds, for the dialog that sets it up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderSurvey {
    /// Whether it has an `idearm.toml`, readable or not: such a folder is a project already.
    pub has_description: bool,
    pub has_gitignore: bool,
    /// The project name the folder's own name gives, with the characters a project name cannot have
    /// replaced by `_`.
    pub name: String,
    /// Its `.asm` files, relative to it, in path order. The folders of tools, outputs and editor state,
    /// such as `build`, `tools` or `.git`, are not searched.
    pub sources: Vec<String>,
    /// The main file to propose: the only source that declares where a program starts, else the only
    /// source; null when the user has to pick one, or when there is none.
    pub main_file: Option<String>,
    /// The target profile `mainFile` looks written for; null without a main file, or when no toolchain
    /// of IDEARM builds it.
    pub target_profile: Option<String>,
    /// The toolchain `mainFile` looks written for, among those that build `targetProfile`.
    pub toolchain: Option<String>,
    /// The root of the project the folder lies in: the nearest folder above it that has an `idearm.toml`;
    /// null when none has.
    pub enclosing_project: Option<String>,
}

/// What setting up a folder writes. A file that exists is never replaced.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderSetup {
    /// Write `idearm.toml`. Without it the folder stays a plain folder.
    pub description: bool,
    /// Write `.gitignore`, unless the folder has one.
    pub gitignore: bool,
    /// Write the starter source `src/main.asm`. It is not written when `entry` names a main file.
    pub starter: bool,
    /// The main file the folder already has, relative to it. The other `.asm` files of the folder become
    /// the modules of the project. When null the project is described as a new one: `src/main.asm` is
    /// its main file and every `.asm` in `src` belongs to it, whether `starter` wrote that file or not.
    pub entry: Option<String>,
}

/// The settings of a project that Project Properties edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProjectProperties {
    /// Target profile id. It must be one of [`ProjectOptions`].
    pub target_profile: String,
    /// Blank stands for the CPU of the profile.
    pub cpu: String,
    /// Toolchain id. When it or the profile changes, the toolchain must build the profile.
    pub toolchain: String,
    /// `[run] environment`: `dosbox`, a DOSBox dialect such as `dosbox-x`, or `host`.
    pub run_environment: String,
    /// Debugger id, as in [`DebuggerOption`].
    pub debugger: String,
    /// Project-relative path of the main file. When it changes it must exist, and in a DOS project every
    /// part of it must be an 8.3 name.
    pub entry: String,
    /// The folders an INCLUDE may name, relative to the project. A folder that is added must exist, and
    /// in a DOS project every part of it must be an 8.3 name.
    pub include: Vec<String>,
}

/// The properties of a project, and whether they still come from its file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoadedProjectProperties {
    pub properties: ProjectProperties,
    /// Whether `idearm.toml` cannot be read and these are the properties it had when it was last read in
    /// this session. Saving them writes a valid `idearm.toml` over the broken one.
    pub recovered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileEntry {
    pub name: String,
    /// Project-relative path.
    pub path: String,
    pub directory: bool,
}

/// What a name typed in the explorer creates or renames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EntryKind {
    File,
    Folder,
}

/// What is wrong or worth knowing about a name typed in the explorer. Only an error blocks the operation.
/// `code` is a key of the UI's bundles, such as `explorer.name.exists`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NameCheck {
    pub severity: Severity,
    pub code: String,
    pub arguments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RenamedEntry {
    pub entry: FileEntry,
    /// The project as `idearm.toml` describes it now, when the rename changed a path it names.
    pub project: Option<ProjectSummary>,
}

/// Where a deleted entry went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Deletion {
    MovedToTrash,
    DeletedPermanently,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileContent {
    pub path: String,
    pub text: String,
    /// Encoding the text was decoded from, such as `UTF-8` or `CP437`.
    pub encoding: String,
    /// How the lines of the file end: `LF`, `CRLF` or `CR`. Saving keeps it.
    pub line_ending: String,
}

// ---------------------------------------------------------------- editor

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextPosition {
    pub line: u32,
    pub column: u32,
}

/// An open document. `text` is the unsaved buffer, so queries see what the user sees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DocumentRef {
    /// Absolute project root, or `None` for a file opened outside a project.
    pub project_root: Option<String>,
    /// `None` for a new document that has not been saved yet.
    pub path: Option<String>,
    /// The name its tab shows, such as `untitled-1.asm`. It tells the language of a document
    /// without a path, and is the `path` of the locations reported for it.
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CompletionKind {
    Instruction,
    Register,
    Directive,
    Procedure,
    Label,
    Variable,
    Constant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub detail: Option<String>,
    pub documentation: Option<String>,
    pub kind: CompletionKind,
    /// Lowest CPU that has it, such as `8086` or `386`.
    pub min_cpu: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HoverKind {
    Instruction,
    NumberConversion,
    SymbolInfo,
    Diagnostic,
    Directive,
    Register,
    Operator,
    PredefinedSymbol,
    Keyword,
    InterruptService,
    Concept,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SymbolFacts {
    pub name: String,
    pub kind: String,
    pub file: String,
    pub line: u32,
    /// Hex value read from a paused debug session.
    pub live_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HoverInfo {
    pub title: String,
    pub syntax: Option<String>,
    pub description: Option<String>,
    pub flags_table: Option<String>,
    pub example: Option<String>,
    pub kind: HoverKind,
    /// Hex value of the number under the cursor.
    pub number: Option<String>,
    pub symbol: Option<SymbolFacts>,
    /// The Academic Center entry that documents it, for [`commands::KNOWLEDGE_ENTRY`].
    pub knowledge_id: Option<String>,
    pub secondary: Option<Box<HoverInfo>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OutlineItem {
    pub name: String,
    pub kind: String,
    pub line: u32,
    pub column: u32,
    /// The last line of the symbol: a procedure's `ENDP`, a classical segment's `ENDS`; otherwise its own line.
    pub end_line: u32,
    pub children: Vec<OutlineItem>,
}

// ---------------------------------------------------------------- build and run

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BuildStatus {
    Succeeded,
    Failed,
    Cancelled,
    TimedOut,
}

/// The distribution Package made of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackagedProject {
    /// The `dist` folder, as an absolute path.
    pub directory: String,
    /// The names of the program and of the script that starts it in its emulator, when one was written.
    pub executable: String,
    pub launcher: Option<String>,
    /// How many files the distribution holds.
    pub files: u32,
    /// What the user should know about the distribution, in English.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildResult {
    pub status: BuildStatus,
    pub configuration: String,
    pub diagnostics: Vec<Diagnostic>,
    pub artifacts: Vec<String>,
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExitInfo {
    pub exit_code: i32,
    pub duration_ms: u32,
    pub was_stopped: bool,
    /// The emulator's window was closed, or its process ended, before the program did: `exit_code` is the
    /// emulator's own.
    pub interrupted: bool,
    pub message: String,
}

/// Identifies a running build, run or debug task so it can be stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskId(pub u32);

// ---------------------------------------------------------------- one-click run

/// One way to build and run a source that belongs to no project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunCandidate {
    /// Toolchain id, such as `borland-tasm`.
    pub toolchain: String,
    /// Target profile id, such as `dos-exe-16`.
    pub target_profile: String,
    pub cpu: String,
    /// 16, 32 or 64.
    pub bits: u32,
    /// Whether the tools of the toolchain are on this machine.
    pub installed: bool,
}

/// How the user said to build a source, for one run: a pick that could not be remembered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunChoice {
    pub toolchain: String,
    pub target_profile: String,
}

/// Why a source was classified as it was. The UI words it from the key `run.reason.<code>`; a toolchain
/// or a target profile among the arguments is its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunReason {
    pub code: String,
    pub arguments: Vec<String>,
}

/// What Run, Debug and Build work on for a file that was opened on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "kind")]
#[ts(export)]
pub enum RunTarget {
    /// The file is inside a project, which is built and run as it describes itself.
    Project {
        root: String,
        name: String,
        toolchain: String,
        target_profile: String,
        entry: String,
    },
    /// The file is the program: IDEARM works out the rest and writes nothing into its folder.
    Implicit {
        /// Absolute path of the folder that holds the file.
        folder: String,
        /// The file, relative to the folder.
        entry: String,
        /// How it is built; null while the user has to pick one of `candidates`.
        chosen: Option<RunCandidate>,
        /// Whether `chosen` is an answer the user gave for this folder.
        remembered: bool,
        /// The ways to build it, the best first; empty when no toolchain here builds such a program.
        candidates: Vec<RunCandidate>,
        reasons: Vec<RunReason>,
        /// Whether the file says where a program starts. One that does not is a module of another
        /// program, and cannot be run by itself.
        starts: bool,
        /// The other sources of the folder that are built with it, relative to the folder.
        modules: Vec<String>,
        /// Sources left out because they start a program of their own.
        separate_programs: Vec<String>,
    },
}

// ---------------------------------------------------------------- debugging

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Breakpoint {
    /// Project-relative path with forward slashes.
    pub path: String,
    pub line: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DebugCapability {
    Step,
    Pause,
    Breakpoints,
    Registers,
    Memory,
    Watches,
    CallStack,
    ProgramInput,
    Disassembly,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RegisterState {
    pub ax: u16,
    pub bx: u16,
    pub cx: u16,
    pub dx: u16,
    pub si: u16,
    pub di: u16,
    pub bp: u16,
    pub sp: u16,
    pub ip: u16,
    pub cs: u16,
    pub ds: u16,
    pub es: u16,
    pub ss: u16,
    pub flags: u16,
    /// The registers of a 32/64-bit program, in the order its debugger reports them.
    pub extended: Vec<ExtendedRegister>,
}

/// A 32/64-bit register as its debugger names it, such as `RAX`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExtendedRegister {
    pub name: String,
    /// Its value as a hex string.
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryView {
    pub segment: u16,
    pub offset: u16,
    pub bytes: Vec<u8>,
    /// Flat address as hex for 32/64-bit targets; `None` when segmented.
    pub address: Option<String>,
}

/// Where to read memory: `segment:offset` on 16-bit targets; otherwise a flat hex address or the
/// name of a register that holds one, such as `rsp`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum MemoryAddress {
    Segmented { segment: u16, offset: u16 },
    Flat { address: String },
}

/// How a debug session addresses memory, so the memory view knows what to ask for and how to label it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MemoryAddressing {
    /// `segment:offset`, as a 16-bit DOS program does. Read with [`MemoryAddress::Segmented`].
    Segmented,
    /// One flat address, as a 32/64-bit program does. Read with [`MemoryAddress::Flat`].
    Flat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StackFrame {
    pub offset_from_sp: i32,
    pub segment: u16,
    pub offset: u16,
    pub value: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CallFrame {
    pub level: u32,
    pub address: String,
    pub function: String,
    pub file: String,
    /// 0 when the line is unknown.
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DisasmLine {
    pub location: String,
    pub bytes: String,
    pub text: String,
    pub current: bool,
}

// ---------------------------------------------------------------- knowledge

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeSearchResult {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    /// A code the UI titles after the subtitle, such as `vectorStatus.DOS_KERNEL`, `topic.MEMORY` or
    /// `level.BASIC`: what places the entry in its layer when the knowledge base has no text for it.
    pub subtitle_code: Option<String>,
    /// Entity kind: `instruction`, `register`, `syntax`, `service`, `exception`, `concept` or `path`.
    pub kind: String,
    pub summary: String,
    pub score: i32,
}

/// What narrows the lists of the Academic Center. The architecture, the CPU, the dialect and the backend apply
/// to every list. Each of the three filterable layers keeps a filter of its own, which narrows the list of that
/// layer and not the search. A text in the search box replaces the lists by the search results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeFilter {
    /// The text of the search box.
    pub query: String,
    /// 16, 32 or 64; 0 for every architecture.
    pub bitness: u32,
    /// The CPU the instructions listed must run on, such as `8086`, `80386` or `x86-64`; none for every CPU.
    pub cpu: Option<String>,
    /// `MASM`, `TASM` or `NASM`; `COMMON` for every dialect.
    pub dialect: String,
    /// The execution backend, such as `emu8086`: what the knowledge base says it cannot run is not listed.
    pub backend: Option<String>,
    /// The category of the instructions listed, such as `ARITHMETIC`.
    pub category: Option<String>,
    /// The group of the registers listed, such as `G3_SEGMENT`.
    pub register_group: Option<String>,
    /// The class of the syntax items listed, such as `DIRECTIVE`.
    pub syntax_class: Option<String>,
}

/// A value the filter of a layer can take, with its name in the language the command asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeFacet {
    pub value: String,
    pub label: String,
}

/// A layer of the knowledge base under a filter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeCatalog {
    pub items: Vec<KnowledgeSearchResult>,
    /// The values of the filter of the layer; empty for a layer that has none.
    pub facets: Vec<KnowledgeFacet>,
    /// How many entries the layer has without any filter.
    pub total: u32,
}

/// A piece of an Academic Center entry. `tag` says how to show it: `text`, `code`, `row`, `flag`, `form`,
/// `operand`, `implicit`, `exercise`, `solution` or `caveat`; for a badge of the entry it names the fact
/// instead, such as `category` or `bitness`. The texts come in the language the command asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeItem {
    pub tag: String,
    pub label: String,
    pub text: String,
    /// A code for the UI to read, never a text to show.
    pub value: String,
    /// The id of the entry the item opens.
    pub link: Option<String>,
    pub items: Vec<KnowledgeItem>,
}

/// A part of an Academic Center entry. The UI titles it by its kind, such as `syntax`, `flags` or `example`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeSection {
    pub kind: String,
    pub items: Vec<KnowledgeItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeLink {
    pub id: String,
    pub title: String,
}

/// A source an entry cites. Nothing here is made up: what the citation and the reference list do not say is
/// empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeSource {
    /// The citation as the corpus writes it.
    pub citation: String,
    /// The key of the work in the list of [`commands::KNOWLEDGE_SOURCES`].
    pub work_key: String,
    /// The author, title and edition of the work, when the reference list records them; empty otherwise.
    pub work: String,
    /// How far the reference list says the work was consulted, as in [`ReferenceWork`]; absent when it does not
    /// describe the work.
    pub status: Option<String>,
    /// Whether the link between the citation and the work is inferred from the identifier of the source,
    /// because the reference list does not state it. The UI says so.
    pub inferred: bool,
    pub section: Option<String>,
    /// The printed page, when the citation gives one.
    pub page: Option<String>,
    /// What the citation names inside the section when it is not a page, such as a mnemonic.
    pub detail: Option<String>,
}

/// An Academic Center entry, in the language the command asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeEntry {
    pub id: String,
    pub title: String,
    /// Entity kind, as in [`KnowledgeSearchResult`].
    pub kind: String,
    pub summary: String,
    /// Facts shown next to the title.
    pub badges: Vec<KnowledgeItem>,
    pub sections: Vec<KnowledgeSection>,
    pub related: Vec<KnowledgeLink>,
    pub sources: Vec<KnowledgeSource>,
    /// Whether the Academic Center shows this entry under the filter the command was given: in the list of its
    /// layer, or in the search results when the filter has a text. When it does not, the UI resets its filters
    /// so the entry is visible in its layer; true when no filter was given.
    pub shown_by_filter: bool,
}

/// A reference work of the knowledge base, for the Sources page. A work the reference list of the project
/// describes carries its data; a work only the corpus names carries the citations that name it. An empty field
/// is a datum neither of them gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReferenceWork {
    /// The identifier the corpus cites the work by, its title, or the text it is cited by.
    pub key: String,
    /// The section of annex G of the academic assistant documents that describes the work.
    pub annex_section: Option<String>,
    pub author: String,
    pub title: String,
    /// The title of the original work, for a translation.
    pub original_title: String,
    pub edition: String,
    /// The extent of the copy consulted and how its pages map to the printed ones.
    pub pages: String,
    pub url: String,
    pub revision: String,
    /// What the reference list says apart about this record, such as which copy it is.
    pub note: String,
    /// How far the work was consulted: `consulted`, `reserved`, `located`, `pending`, `unreadable` or
    /// `outside`. Absent for a work only the corpus names.
    pub status: Option<String>,
    /// Whether the citations listed are linked to this work by inference from the identifier of the source,
    /// because the reference list does not state the link. The UI says so.
    pub inferred: bool,
    /// The distinct citations of the corpus that belong to the work.
    pub citations: Vec<String>,
    /// How many times entries of the corpus cite the work.
    pub citation_count: u32,
}

// ---------------------------------------------------------------- recent items

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RecentKind {
    Project,
    File,
}

/// A project folder or a file the user opened. Lists hold the most recent first.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecentItem {
    pub kind: RecentKind,
    /// Absolute path.
    pub path: String,
    pub name: String,
}

/// What the workbench shows, kept between two runs of the app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionState {
    /// The project or plain folder that is open, as an absolute path.
    pub folder: Option<String>,
    /// The documents that have a file, in the order of their tabs.
    pub documents: Vec<SessionDocument>,
    /// The index in `documents` of the one that is showing.
    pub active: Option<u32>,
}

/// An open document of a [`SessionState`], named as for `read_file`, with its caret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionDocument {
    pub project_root: Option<String>,
    pub path: String,
    pub caret: TextPosition,
}

// ---------------------------------------------------------------- tools

/// A tool of this machine as the Tool Doctor lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolStatus {
    /// What the tool is used as, such as `tasm` or `dosbox`; the registry keeps one tool for each.
    pub role: String,
    pub tool_id: String,
    /// `unknown` when the tool did not say.
    pub version: String,
    /// Where the tool runs: `DOS_REAL`, `DOS_DPMI`, `WIN32_CONSOLE`, `WIN64` or `LINUX_ELF`.
    pub host_kind: String,
    /// Absolute path of its program.
    pub path: String,
    /// Whether its program and the files it needs beside it are still there.
    pub ready: bool,
}

// ---------------------------------------------------------------- terminal

/// Identifies a shell session of the terminal panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TerminalId(pub u32);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_uses_camel_case_on_the_wire() {
        let diagnostic = Diagnostic {
            severity: Severity::Error,
            code: "A2008".into(),
            message: "syntax error".into(),
            location: Some(Location {
                path: "src/main.asm".into(),
                line: Some(3),
                column: None,
                length: None,
            }),
            tool: "masm".into(),
            raw_line: "main.asm(3): error A2008: syntax error".into(),
            arguments: vec![],
        };
        let json = serde_json::to_value(&diagnostic).unwrap();
        assert_eq!(json["severity"], "error");
        assert_eq!(json["rawLine"], "main.asm(3): error A2008: syntax error");
        assert_eq!(json["location"]["line"], 3);
    }

    #[test]
    fn an_unsaved_document_has_a_name_and_no_path() {
        let document = DocumentRef {
            project_root: None,
            path: None,
            name: "untitled-1.asm".into(),
            text: String::new(),
        };
        let json = serde_json::to_value(&document).unwrap();
        assert!(json["path"].is_null());
        assert_eq!(json["name"], "untitled-1.asm");
    }

    #[test]
    fn terminal_events_are_tagged_by_type() {
        let message = events::TerminalMessage {
            terminal: TerminalId(2),
            event: events::TerminalEvent::Exited { exit_code: Some(0) },
        };
        let json = serde_json::to_value(&message).unwrap();
        assert_eq!(json["terminal"], 2);
        assert_eq!(json["event"]["type"], "exited");
        assert_eq!(json["event"]["exitCode"], 0);
    }

    #[test]
    fn extended_registers_keep_their_order_on_the_wire() {
        let register = |name: &str| ExtendedRegister {
            name: name.into(),
            value: "0".into(),
        };
        let extended = vec![register("RIP"), register("RAX"), register("EFLAGS")];
        let state = RegisterState {
            extended,
            ..Default::default()
        };
        let json = serde_json::to_string(&state).unwrap();
        let at = |name: &str| json.find(name).unwrap();
        assert!(at("RIP") < at("RAX") && at("RAX") < at("EFLAGS"), "{json}");
        assert_eq!(serde_json::from_str::<RegisterState>(&json).unwrap(), state);
    }

    #[test]
    fn a_session_that_never_started_reports_why() {
        let failed = events::RunEvent::Failed {
            diagnostics: Vec::new(),
            message: "No DOSBox was found.".into(),
        };
        let json = serde_json::to_value(&failed).unwrap();
        assert_eq!(json["type"], "failed");
        assert_eq!(json["message"], "No DOSBox was found.");
        let failed = events::DebugEvent::Failed {
            diagnostics: Vec::new(),
            message: String::new(),
        };
        assert_eq!(serde_json::to_value(&failed).unwrap()["type"], "failed");
    }

    #[test]
    fn memory_address_is_tagged_by_kind() {
        let json = serde_json::to_value(MemoryAddress::Segmented {
            segment: 0x1234,
            offset: 0x10,
        })
        .unwrap();
        assert_eq!(json["kind"], "segmented");
        assert_eq!(json["segment"], 0x1234);
    }
}
