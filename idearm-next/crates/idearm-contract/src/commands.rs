//! Names of the Tauri commands the frontend may invoke.
//!
//! `app/src/contract/api.ts` holds each command's arguments and return type.
//! Every command fails with [`crate::CommandError`].

// Application
pub const APP_INFO: &str = "app_info";

// Project and files
/// Reads the project of the folder `root`. A description that cannot be read fails with
/// `project.toml.invalid`, whose arguments are what is wrong (the parser's words, or the name of the
/// field), the absolute path of `idearm.toml`, and the 1-based line it is on, empty when not known.
pub const OPEN_PROJECT: &str = "open_project";
pub const LIST_DIRECTORY: &str = "list_directory";
pub const READ_FILE: &str = "read_file";
pub const WRITE_FILE: &str = "write_file";

// Creating, setting up and changing a project (ADR-023). Folders are absolute paths.
/// What the project dialogs offer on this machine, as a [`crate::ProjectOptions`]; takes no argument and
/// writes nothing.
pub const PROJECT_OPTIONS: &str = "project_options";
/// Creates a project in a new folder `name` inside the folder `parent`, with the [`crate::ProjectChoices`]
/// `choices`: its description, a starter source and `.gitignore`. Returns a [`crate::CreatedProject`].
/// Fails with `project.name.invalid`, `project.parent.invalid`, `project.already.exists`,
/// `target.profile.unsupported`, `project.create.io_error` or `project.save.failed`.
pub const CREATE_PROJECT: &str = "create_project";
/// Reads what `folder` holds and returns a [`crate::FolderSurvey`]; writes nothing. It answers for a
/// folder that is a project too, whose sources Project Properties lists. Fails with
/// `project.folder.invalid` or `project.folder.scan_failed`.
pub const SURVEY_FOLDER: &str = "survey_folder";
/// Writes into `folder` what the [`crate::FolderSetup`] `setup` asks for, with the
/// [`crate::ProjectChoices`] `choices`; `name` is the project name, the folder's own when absent. Nothing
/// that exists is replaced or moved. Returns the [`crate::ProjectSummary`] when `idearm.toml` was
/// written, nothing otherwise. Fails as [`CREATE_PROJECT`] does, and with `project.entry.missing` or
/// `project.folder.scan_failed`.
pub const SET_UP_FOLDER: &str = "set_up_folder";
/// Returns the [`crate::LoadedProjectProperties`] of the project at `projectRoot`. When its
/// `idearm.toml` cannot be read, they are the ones last read in this session, marked as recovered;
/// without any, it fails as [`OPEN_PROJECT`] does.
pub const GET_PROJECT_PROPERTIES: &str = "get_project_properties";
/// Checks the [`crate::ProjectProperties`] `properties` that changed and writes them to the
/// `idearm.toml` of `projectRoot`; a description that could not be read is written again from the one
/// last read in this session. Returns the new [`crate::ProjectSummary`]. A check that fails writes
/// nothing and names its field: `properties.profile.unknown`, `properties.toolchain.unknown`,
/// `properties.toolchain.unsupported`, `properties.entry.invalid`, `properties.entry.missing`,
/// `properties.entry.dos-name`, `properties.include.invalid`, `properties.include.missing` or
/// `properties.include.dos-name`.
pub const SAVE_PROJECT_PROPERTIES: &str = "save_project_properties";

// Explorer: creating, renaming and deleting the entries of the open project. Paths are relative to it.
/// Checks a name while it is typed; returns a [`crate::NameCheck`], or nothing when the name is fine.
pub const CHECK_ENTRY_NAME: &str = "check_entry_name";
/// Creates a file or a folder and returns its [`crate::FileEntry`].
pub const CREATE_ENTRY: &str = "create_entry";
/// Renames an entry in place, and keeps the breakpoints and `idearm.toml` pointing at it.
pub const RENAME_ENTRY: &str = "rename_entry";
/// Whether this system has a recycle bin for [`DELETE_ENTRY`] to use.
pub const TRASH_AVAILABLE: &str = "trash_available";
pub const DELETE_ENTRY: &str = "delete_entry";
/// Follows the changes on disk of one project at a time, reported on
/// [`crate::events::PROJECT_FILES_CHANGED`]; without a project it stops.
pub const WATCH_PROJECT: &str = "watch_project";

// Editor queries
pub const LINT_DOCUMENT: &str = "lint_document";
pub const COMPLETE: &str = "complete";
pub const HOVER: &str = "hover";
pub const OUTLINE: &str = "outline";
pub const DEFINITION: &str = "definition";
pub const REFERENCES: &str = "references";

// Build and run
pub const BUILD_PROJECT: &str = "build_project";
pub const RUN_PROJECT: &str = "run_project";
pub const CLEAN_PROJECT: &str = "clean_project";
/// Makes the distribution of a project in its `dist/` folder, building its release configuration first when
/// that is not current. Answers with a [`crate::PackagedProject`] when it is done.
pub const PACKAGE_PROJECT: &str = "package_project";
pub const STOP_TASK: &str = "stop_task";
pub const SEND_PROGRAM_INPUT: &str = "send_program_input";

// One-click Run of a file opened on its own (ADR-019). `path` is absolute. The three tasks report on
// the channels of the project commands, with the paths of the file's folder.
/// Returns the [`crate::RunTarget`] of the file; writes nothing.
pub const DESCRIBE_RUN_TARGET: &str = "describe_run_target";
/// Remembers how the file is built, and returns the target after it. It fails, keeping what is stored,
/// when the remembered choices cannot be read.
pub const REMEMBER_RUN_CHOICE: &str = "remember_run_choice";
// The tasks take an optional [`crate::RunChoice`]: a pick of the user for this run only. A run or a debug
// session is refused with `task.program-running` while another one is alive, as the project ones are.
pub const BUILD_FILE: &str = "build_file";
pub const RUN_FILE: &str = "run_file";
pub const DEBUG_FILE: &str = "debug_file";

// Debugging
pub const DEBUG_START: &str = "debug_start";
pub const DEBUG_CONTINUE: &str = "debug_continue";
pub const DEBUG_STEP_INTO: &str = "debug_step_into";
pub const DEBUG_STEP_OVER: &str = "debug_step_over";
pub const DEBUG_STEP_OUT: &str = "debug_step_out";
pub const DEBUG_PAUSE: &str = "debug_pause";
pub const DEBUG_CAPABILITIES: &str = "debug_capabilities";
pub const DEBUG_MEMORY_ADDRESSING: &str = "debug_memory_addressing";
pub const DEBUG_REGISTERS: &str = "debug_registers";
pub const DEBUG_READ_MEMORY: &str = "debug_read_memory";
pub const DEBUG_STACK: &str = "debug_stack";
pub const DEBUG_CALL_STACK: &str = "debug_call_stack";
pub const DEBUG_DISASSEMBLE: &str = "debug_disassemble";
pub const LIST_BREAKPOINTS: &str = "list_breakpoints";
pub const TOGGLE_BREAKPOINT: &str = "toggle_breakpoint";
/// Keeps a breakpoint on its line without the program stopping there. Returns the project's breakpoints.
pub const SET_BREAKPOINT_ENABLED: &str = "set_breakpoint_enabled";
pub const CLEAR_BREAKPOINTS: &str = "clear_breakpoints";
/// The value of a watch expression at the current stop, or nothing when the debugger cannot read it there.
pub const DEBUG_EVALUATE: &str = "debug_evaluate";

// Knowledge base
pub const SEARCH_KNOWLEDGE: &str = "search_knowledge";
/// Returns an Academic Center entry by its id, or by a word from the editor or a diagnostic.
pub const KNOWLEDGE_ENTRY: &str = "knowledge_entry";
/// Lists one layer of the knowledge base under a filter.
pub const BROWSE_KNOWLEDGE: &str = "browse_knowledge";
/// Lists the reference works behind the knowledge base.
pub const KNOWLEDGE_SOURCES: &str = "knowledge_sources";
/// Makes a project of its own out of the code of an example, in a new folder next to the project `beside`
/// or, without one, in `IDEARM_Projects` under the home of the user. A fragment is wrapped into a program.
/// Answers with a [`crate::CreatedProject`].
pub const OPEN_EXAMPLE: &str = "open_example";

// Recent items
pub const LIST_RECENT_ITEMS: &str = "list_recent_items";
pub const ADD_RECENT_ITEM: &str = "add_recent_item";
/// Remembers a file the user opened in the editor, named as for [`READ_FILE`].
pub const REMEMBER_OPENED_FILE: &str = "remember_opened_file";
/// Forgets one recent item, named by its kind and path. Answers with the list after it.
pub const REMOVE_RECENT_ITEM: &str = "remove_recent_item";
pub const CLEAR_RECENT_ITEMS: &str = "clear_recent_items";

// The last session
/// What the workbench showed when it was last closed, as a [`crate::SessionState`]: an empty one the
/// first time, and when what was saved cannot be read.
pub const LOAD_SESSION: &str = "load_session";
/// Remembers what the workbench shows, for the next start.
pub const SAVE_SESSION: &str = "save_session";

// Tool Doctor: the tools this machine offers, as the build will use them.
/// Lists every registered or detected tool as a [`crate::ToolStatus`], by role.
pub const LIST_TOOLS: &str = "list_tools";
/// Detects again, reloads the registered tools and returns the list after it.
pub const RESCAN_TOOLS: &str = "rescan_tools";
/// Registers the tools found in a folder and its subfolders, remembers them on this machine and returns
/// them; an empty list when the folder holds no known tool.
pub const ADD_TOOLS_FOLDER: &str = "add_tools_folder";

// Terminal: what the shell writes arrives on [`crate::events::TERMINAL_EVENT`].
pub const TERMINAL_START: &str = "terminal_start";
pub const TERMINAL_WRITE: &str = "terminal_write";
pub const TERMINAL_RESIZE: &str = "terminal_resize";
pub const TERMINAL_CLOSE: &str = "terminal_close";

// Window: what the frameless window needs from the system (ADR-020).
/// Tells where the page draws its maximize button, so Windows 11 can offer its Snap Layouts there.
pub const SET_MAXIMIZE_BUTTON_BOUNDS: &str = "set_maximize_button_bounds";
/// The colour behind the page in the theme in use, as `#rrggbb`: the window takes it, now and at the next start.
pub const SET_WINDOW_BACKGROUND: &str = "set_window_background";

// Start: the window is created hidden and shown once the page has something to show.
/// The first content of the page is laid out: the shell shows the window. Sent by `startup-shown.js`,
/// before the app's script has loaded. `pageMs` is the page's own clock.
pub const STARTUP_PAINTED: &str = "startup_painted";
/// The workbench has its last session back: the shell writes to the session log how long the start took.
pub const STARTUP_READY: &str = "startup_ready";
/// The first frame and the first text of the page reached the screen, `firstFrameMs` and `firstTextMs`
/// after it began to load: the shell writes them to the session log.
pub const STARTUP_PRESENTED: &str = "startup_presented";
