//! The commands as Tauri calls them, in the order of `idearm-contract/src/commands.rs`. Each one hands its
//! arguments to the backend; a task or a terminal reports through the window's event channels.
//!
//! A command marked `async` reads files or waits, so it answers off the window's thread.

use std::sync::Arc;

use idearm_contract::events::{self, TaskEvent};
use idearm_contract::{
    AppInfo, Breakpoint, CallFrame, CommandError, CompletionItem, CreatedProject, DebugCapability, Deletion,
    Diagnostic, DisasmLine, DocumentRef, EntryKind, FileContent, FileEntry, FolderSetup, FolderSurvey, HoverInfo,
    KnowledgeCatalog, KnowledgeEntry, KnowledgeFilter, KnowledgeSearchResult, LoadedProjectProperties, Location,
    MemoryAddress, MemoryAddressing, MemoryView, NameCheck, OutlineItem, PackagedProject, ProjectChoices,
    ProjectOptions, ProjectProperties, ProjectSummary, RecentItem, RecentKind, ReferenceWork, RegisterState,
    RenamedEntry, RunChoice, RunTarget, SessionState, StackFrame, TaskId, TerminalId, TextPosition, ToolStatus,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::backend::Backend;

type Shared<'a> = tauri::State<'a, Arc<Backend>>;
type Answer<T> = Result<T, CommandError>;

/// Sends the events of a task to the window on its channel.
fn task_events<E: Serialize + Clone>(app: AppHandle, channel: &'static str) -> impl Fn(TaskEvent<E>) + Send + Sync {
    // A window that is closing cannot receive it, and nothing is left to tell.
    move |event| drop(app.emit(channel, event))
}

// ---------------------------------------------------------------- application

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "IDEARM".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

// ---------------------------------------------------------------- project and files

#[tauri::command]
pub fn open_project(backend: Shared<'_>, root: String) -> Answer<ProjectSummary> {
    backend.open_project(root)
}

#[tauri::command]
pub fn list_directory(backend: Shared<'_>, project_root: String, path: String) -> Answer<Vec<FileEntry>> {
    backend.list_directory(&project_root, &path)
}

#[tauri::command(async)]
pub fn read_file(
    backend: Shared<'_>,
    project_root: Option<String>,
    path: String,
    encoding: Option<String>,
) -> Answer<FileContent> {
    backend.read_file(project_root.as_deref(), path, encoding.as_deref())
}

#[tauri::command(async)]
pub fn write_file(
    backend: Shared<'_>,
    project_root: Option<String>,
    path: String,
    text: String,
    encoding: String,
) -> Answer<()> {
    backend.write_file(project_root.as_deref(), &path, &text, &encoding)
}

// ---------------------------------------------------------------- creating, setting up and changing a project

#[tauri::command(async)]
pub fn project_options(backend: Shared<'_>) -> ProjectOptions {
    backend.project_options()
}

#[tauri::command(async)]
pub fn create_project(
    backend: Shared<'_>,
    parent: String,
    name: String,
    choices: ProjectChoices,
) -> Answer<CreatedProject> {
    backend.create_project(&parent, &name, &choices)
}

#[tauri::command(async)]
pub fn open_example(backend: Shared<'_>, beside: Option<String>, name: String, code: String) -> Answer<CreatedProject> {
    backend.open_example(beside.as_deref(), &name, &code)
}

#[tauri::command(async)]
pub fn survey_folder(backend: Shared<'_>, folder: String) -> Answer<FolderSurvey> {
    backend.survey_folder(&folder)
}

#[tauri::command(async)]
pub fn set_up_folder(
    backend: Shared<'_>,
    folder: String,
    name: Option<String>,
    setup: FolderSetup,
    choices: ProjectChoices,
) -> Answer<Option<ProjectSummary>> {
    backend.set_up_folder(&folder, name.as_deref(), &setup, &choices)
}

#[tauri::command(async)]
pub fn get_project_properties(backend: Shared<'_>, project_root: String) -> Answer<LoadedProjectProperties> {
    backend.get_project_properties(&project_root)
}

#[tauri::command(async)]
pub fn save_project_properties(
    backend: Shared<'_>,
    project_root: String,
    properties: ProjectProperties,
) -> Answer<ProjectSummary> {
    backend.save_project_properties(&project_root, &properties)
}

// ---------------------------------------------------------------- explorer

#[tauri::command(async)]
pub fn check_entry_name(
    backend: Shared<'_>,
    project_root: String,
    parent: String,
    name: String,
    kind: EntryKind,
    renamed: Option<String>,
) -> Answer<Option<NameCheck>> {
    backend.check_entry_name(&project_root, &parent, &name, kind, renamed.as_deref())
}

#[tauri::command(async)]
pub fn create_entry(
    backend: Shared<'_>,
    project_root: String,
    parent: String,
    name: String,
    kind: EntryKind,
) -> Answer<FileEntry> {
    backend.create_entry(&project_root, &parent, &name, kind)
}

#[tauri::command(async)]
pub fn rename_entry(backend: Shared<'_>, project_root: String, path: String, name: String) -> Answer<RenamedEntry> {
    backend.rename_entry(&project_root, &path, &name)
}

#[tauri::command]
pub fn trash_available(backend: Shared<'_>) -> bool {
    backend.trash_available()
}

#[tauri::command(async)]
pub fn delete_entry(backend: Shared<'_>, project_root: String, path: String, permanently: bool) -> Answer<Deletion> {
    backend.delete_entry(&project_root, &path, permanently)
}

#[tauri::command(async)]
pub fn watch_project(app: AppHandle, backend: Shared<'_>, project_root: Option<String>) -> Answer<()> {
    let watched = project_root.clone();
    // A window that is closing cannot receive it, and nothing is left to tell.
    let changed = move || drop(app.emit(events::PROJECT_FILES_CHANGED, watched.clone()));
    backend.watch_project(project_root.as_deref(), Box::new(changed))
}

// ---------------------------------------------------------------- editor queries

#[tauri::command(async)]
pub fn lint_document(backend: Shared<'_>, document: DocumentRef, encoding: Option<String>) -> Vec<Diagnostic> {
    backend.lint_document(&document, encoding.as_deref())
}

#[tauri::command(async)]
pub fn complete(
    backend: Shared<'_>,
    document: DocumentRef,
    position: TextPosition,
    locale: String,
) -> Vec<CompletionItem> {
    backend.complete(&document, position, &locale)
}

#[tauri::command(async)]
pub fn hover(backend: Shared<'_>, document: DocumentRef, position: TextPosition, locale: String) -> Option<HoverInfo> {
    backend.hover(&document, position, &locale)
}

#[tauri::command(async)]
pub fn outline(backend: Shared<'_>, document: DocumentRef) -> Vec<OutlineItem> {
    backend.outline(&document)
}

#[tauri::command(async)]
pub fn definition(backend: Shared<'_>, document: DocumentRef, position: TextPosition) -> Option<Location> {
    backend.definition(&document, position)
}

#[tauri::command(async)]
pub fn references(backend: Shared<'_>, document: DocumentRef, position: TextPosition) -> Vec<Location> {
    backend.references(&document, position)
}

// ---------------------------------------------------------------- build and run

#[tauri::command]
pub fn build_project(app: AppHandle, backend: Shared<'_>, project_root: String, configuration: String) -> TaskId {
    backend.build_project(project_root, configuration, task_events(app, events::BUILD_EVENT))
}

#[tauri::command]
pub fn run_project(app: AppHandle, backend: Shared<'_>, project_root: String, configuration: String) -> Answer<TaskId> {
    backend.run_project(project_root, configuration, task_events(app, events::RUN_EVENT))
}

#[tauri::command(async)]
pub fn clean_project(backend: Shared<'_>, project_root: String) -> Answer<()> {
    backend.clean_project(&project_root)
}

#[tauri::command(async)]
pub fn package_project(backend: Shared<'_>, project_root: String) -> Answer<PackagedProject> {
    backend.package_project(&project_root)
}

#[tauri::command]
pub fn stop_task(backend: Shared<'_>, task: TaskId) -> Answer<()> {
    backend.stop_task(task)
}

#[tauri::command]
pub fn send_program_input(backend: Shared<'_>, task: TaskId, text: String) -> Answer<()> {
    backend.send_program_input(task, &text)
}

// ---------------------------------------------------------------- one-click run of a file

#[tauri::command(async)]
pub fn describe_run_target(backend: Shared<'_>, path: String) -> Answer<RunTarget> {
    backend.describe_run_target(&path)
}

#[tauri::command(async)]
pub fn remember_run_choice(
    backend: Shared<'_>,
    path: String,
    toolchain: String,
    target_profile: String,
) -> Answer<RunTarget> {
    backend.remember_run_choice(&path, &toolchain, &target_profile)
}

#[tauri::command(async)]
pub fn build_file(
    app: AppHandle,
    backend: Shared<'_>,
    path: String,
    configuration: String,
    choice: Option<RunChoice>,
) -> Answer<TaskId> {
    backend.build_file(
        &path,
        configuration,
        choice.as_ref(),
        task_events(app, events::BUILD_EVENT),
    )
}

#[tauri::command(async)]
pub fn run_file(
    app: AppHandle,
    backend: Shared<'_>,
    path: String,
    configuration: String,
    choice: Option<RunChoice>,
) -> Answer<TaskId> {
    backend.run_file(
        &path,
        configuration,
        choice.as_ref(),
        task_events(app, events::RUN_EVENT),
    )
}

#[tauri::command(async)]
pub fn debug_file(
    app: AppHandle,
    backend: Shared<'_>,
    path: String,
    configuration: String,
    choice: Option<RunChoice>,
) -> Answer<TaskId> {
    backend.debug_file(
        &path,
        configuration,
        choice.as_ref(),
        task_events(app, events::DEBUG_EVENT),
    )
}

// ---------------------------------------------------------------- debugging

#[tauri::command]
pub fn debug_start(app: AppHandle, backend: Shared<'_>, project_root: String, configuration: String) -> Answer<TaskId> {
    backend.debug_start(project_root, configuration, task_events(app, events::DEBUG_EVENT))
}

#[tauri::command]
pub fn debug_continue(backend: Shared<'_>, task: TaskId) -> Answer<()> {
    backend.debug_continue(task)
}

#[tauri::command]
pub fn debug_step_into(backend: Shared<'_>, task: TaskId) -> Answer<()> {
    backend.debug_step_into(task)
}

#[tauri::command]
pub fn debug_step_over(backend: Shared<'_>, task: TaskId) -> Answer<()> {
    backend.debug_step_over(task)
}

#[tauri::command]
pub fn debug_step_out(backend: Shared<'_>, task: TaskId) -> Answer<()> {
    backend.debug_step_out(task)
}

#[tauri::command]
pub fn debug_pause(backend: Shared<'_>, task: TaskId) -> Answer<()> {
    backend.debug_pause(task)
}

#[tauri::command]
pub fn debug_capabilities(backend: Shared<'_>, task: TaskId) -> Answer<Vec<DebugCapability>> {
    backend.debug_capabilities(task)
}

#[tauri::command]
pub fn debug_memory_addressing(backend: Shared<'_>, task: TaskId) -> Answer<MemoryAddressing> {
    backend.debug_memory_addressing(task)
}

#[tauri::command]
pub fn debug_registers(backend: Shared<'_>, task: TaskId) -> Answer<RegisterState> {
    backend.debug_registers(task)
}

#[tauri::command]
pub fn debug_read_memory(
    backend: Shared<'_>,
    task: TaskId,
    address: MemoryAddress,
    length: usize,
) -> Answer<MemoryView> {
    backend.debug_read_memory(task, address, length)
}

#[tauri::command]
pub fn debug_stack(backend: Shared<'_>, task: TaskId, depth: usize) -> Answer<Vec<StackFrame>> {
    backend.debug_stack(task, depth)
}

#[tauri::command]
pub fn debug_call_stack(backend: Shared<'_>, task: TaskId) -> Answer<Vec<CallFrame>> {
    backend.debug_call_stack(task)
}

#[tauri::command]
pub fn debug_disassemble(backend: Shared<'_>, task: TaskId, count: usize) -> Answer<Vec<DisasmLine>> {
    backend.debug_disassemble(task, count)
}

#[tauri::command]
pub fn list_breakpoints(backend: Shared<'_>, project_root: String) -> Answer<Vec<Breakpoint>> {
    backend.list_breakpoints(&project_root)
}

#[tauri::command]
pub fn toggle_breakpoint(
    backend: Shared<'_>,
    project_root: String,
    path: String,
    line: u32,
) -> Answer<Vec<Breakpoint>> {
    backend.toggle_breakpoint(&project_root, &path, line)
}

#[tauri::command]
pub fn set_breakpoint_enabled(
    backend: Shared<'_>,
    project_root: String,
    path: String,
    line: u32,
    enabled: bool,
) -> Answer<Vec<Breakpoint>> {
    backend.set_breakpoint_enabled(&project_root, &path, line, enabled)
}

#[tauri::command]
pub fn clear_breakpoints(backend: Shared<'_>, project_root: String) -> Answer<Vec<Breakpoint>> {
    backend.clear_breakpoints(&project_root)
}

#[tauri::command]
pub fn debug_evaluate(backend: Shared<'_>, task: TaskId, expression: String) -> Answer<Option<String>> {
    backend.debug_evaluate(task, &expression)
}

// ---------------------------------------------------------------- knowledge base

#[tauri::command(async)]
pub fn search_knowledge(
    backend: Shared<'_>,
    query: String,
    limit: usize,
    locale: String,
    filter: Option<KnowledgeFilter>,
) -> Vec<KnowledgeSearchResult> {
    backend.search_knowledge(&query, limit, &locale, filter.as_ref())
}

#[tauri::command(async)]
pub fn knowledge_entry(
    backend: Shared<'_>,
    reference: String,
    locale: String,
    filter: Option<KnowledgeFilter>,
) -> Option<KnowledgeEntry> {
    backend.knowledge_entry(&reference, &locale, filter.as_ref())
}

#[tauri::command(async)]
pub fn browse_knowledge(
    backend: Shared<'_>,
    kind: String,
    filter: KnowledgeFilter,
    locale: String,
) -> KnowledgeCatalog {
    backend.browse_knowledge(&kind, &filter, &locale)
}

#[tauri::command(async)]
pub fn knowledge_sources(backend: Shared<'_>) -> Vec<ReferenceWork> {
    backend.knowledge_sources()
}

// ---------------------------------------------------------------- recent items

#[tauri::command]
pub fn list_recent_items(backend: Shared<'_>) -> Answer<Vec<RecentItem>> {
    backend.list_recent_items()
}

#[tauri::command]
pub fn add_recent_item(backend: Shared<'_>, kind: RecentKind, path: String) -> Answer<Vec<RecentItem>> {
    backend.add_recent_item(kind, &path)
}

#[tauri::command]
pub fn remember_opened_file(
    backend: Shared<'_>,
    project_root: Option<String>,
    path: String,
) -> Answer<Vec<RecentItem>> {
    backend.remember_opened_file(project_root.as_deref(), &path)
}

#[tauri::command]
pub fn remove_recent_item(backend: Shared<'_>, kind: RecentKind, path: String) -> Answer<Vec<RecentItem>> {
    backend.remove_recent_item(kind, &path)
}

#[tauri::command]
pub fn clear_recent_items(backend: Shared<'_>) -> Answer<()> {
    backend.clear_recent_items()
}

// ---------------------------------------------------------------- the last session

#[tauri::command(async)]
pub fn load_session(backend: Shared<'_>) -> SessionState {
    backend.load_session()
}

#[tauri::command(async)]
pub fn save_session(backend: Shared<'_>, session: SessionState) -> Answer<()> {
    backend.save_session(session)
}

// ---------------------------------------------------------------- tools

#[tauri::command(async)]
pub fn list_tools(backend: Shared<'_>) -> Vec<ToolStatus> {
    backend.list_tools()
}

#[tauri::command(async)]
pub fn rescan_tools(backend: Shared<'_>) -> Vec<ToolStatus> {
    backend.rescan_tools()
}

#[tauri::command(async)]
pub fn add_tools_folder(backend: Shared<'_>, folder: String) -> Answer<Vec<ToolStatus>> {
    backend.add_tools_folder(&folder)
}

// ---------------------------------------------------------------- terminal

/// `columns` and `rows` are the size of the panel's terminal, which the shell's pseudo-terminal starts with.
#[tauri::command(async)]
pub fn terminal_start(
    app: AppHandle,
    backend: Shared<'_>,
    working_directory: Option<String>,
    columns: u16,
    rows: u16,
) -> Answer<TerminalId> {
    // A window that is closing cannot receive it, and nothing is left to tell.
    let emit = Arc::new(move |message| drop(app.emit(events::TERMINAL_EVENT, message)));
    backend.terminal_start(working_directory, columns, rows, emit)
}

#[tauri::command]
pub fn terminal_write(backend: Shared<'_>, terminal: TerminalId, text: String) -> Answer<()> {
    backend.terminal_write(terminal, &text)
}

#[tauri::command]
pub fn terminal_resize(backend: Shared<'_>, terminal: TerminalId, columns: u16, rows: u16) -> Answer<()> {
    backend.terminal_resize(terminal, columns, rows)
}

#[tauri::command(async)]
pub fn terminal_close(backend: Shared<'_>, terminal: TerminalId) {
    backend.terminal_close(terminal);
}

// ---------------------------------------------------------------- window

/// Where the page draws its maximize button: its rectangle inside the window, in physical pixels.
#[tauri::command]
pub fn set_maximize_button_bounds(x: i32, y: i32, width: i32, height: i32) {
    crate::window_chrome::place_maximize_button(x, y, width, height);
}

/// The colour behind the page in the theme in use, as `#rrggbb`.
#[tauri::command]
pub fn set_window_background(window: tauri::WebviewWindow, backend: Shared<'_>, color: String) {
    crate::startup::set_background(&window, &backend, &color);
}

// ---------------------------------------------------------------- start

/// The page has laid out its first content, `page_ms` after it began to load: the window is shown.
#[tauri::command]
pub fn startup_painted(window: tauri::WebviewWindow, page_ms: f64) {
    crate::startup::painted(&window, page_ms);
}

/// The workbench has its last session back.
#[tauri::command]
pub fn startup_ready(backend: Shared<'_>, page_ms: f64) {
    crate::startup::ready(&backend, page_ms);
}

/// The page's first frame and first text reached the screen, so long after it began to load.
#[tauri::command]
pub fn startup_presented(backend: Shared<'_>, first_frame_ms: f64, first_text_ms: f64) {
    crate::startup::presented(&backend, first_frame_ms, first_text_ms);
}
