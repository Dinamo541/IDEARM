use std::fs;
use std::io;
use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::build::file_name_rules::validate_relative_path;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::entry_names::{self, Kind};
use idearm_domain::model::{
    DebugConfiguration, DistConfiguration, Project, ProjectInfo, Resources, RunConfiguration, Sources, TargetProfile,
    TargetSelection, ToolchainSelection, default_build_configurations, target_profiles,
};
use idearm_domain::port::ProjectRepository;

use crate::classify::names_its_start;
use crate::import::discover_sources;
use crate::paths::{self, fold};

/// What `.gitignore` starts with in a project the IDE creates or imports.
pub(crate) const GITIGNORE: &str = "\
# IDEARM generated build outputs
build/
dist/
.idearm/
*.obj
*.exe
*.map
*.lst
";

/// The target profile of a project that names none.
pub const DEFAULT_TARGET_PROFILE: &str = "dos-exe-16";

/// The profile the project dialogs select at first on the system named `os`, as `std::env::consts::OS`
/// names it: on Linux the one whose programs run there, anywhere else the usual one.
pub fn dialog_target_profile(os: &str) -> &'static str {
    if os == "linux" {
        "linux-elf64"
    } else {
        DEFAULT_TARGET_PROFILE
    }
}

/// The choices of a new project. Whatever is left out, or blank, follows from the target.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectOptions {
    /// The target profile; `dos-exe-16` when absent.
    pub target_profile: Option<String>,
    pub cpu: Option<String>,
    pub toolchain_id: Option<String>,
    pub toolchain_version: Option<String>,
    /// The debugger to store in `[debug] backend`.
    pub debug_backend: Option<String>,
}

/// What setting up a folder writes. Whatever is there already is neither replaced nor moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderSetup {
    /// `idearm.toml`. Without it the folder stays a plain folder, and no project comes back.
    pub description: bool,
    pub gitignore: bool,
    /// The starter source, `src/main.asm`. A folder whose main file is named by `entry` gets none.
    pub starter: bool,
    /// The main file the folder already has, relative to it. The other `.asm` files of the folder are
    /// then the modules of the project; without it the project is laid out as a new one, around
    /// `src/main.asm`.
    pub entry: Option<String>,
}

impl FolderSetup {
    /// What a new project gets: the description, `.gitignore` and the starter source.
    pub fn everything() -> Self {
        Self {
            description: true,
            gitignore: true,
            starter: true,
            entry: None,
        }
    }
}

/// Scaffolds a new project: its folder, a starter source, a `.gitignore` and the project description.
pub struct CreateProject<'a> {
    repository: &'a dyn ProjectRepository,
}

impl<'a> CreateProject<'a> {
    pub fn new(repository: &'a dyn ProjectRepository) -> Self {
        Self { repository }
    }

    /// Creates the project in a new folder named after it, inside `parent_directory`.
    pub fn create_in_parent(
        &self,
        parent_directory: &Path,
        project_name: &str,
        options: &ProjectOptions,
    ) -> Result<Project, CodedError> {
        let name = require_valid_name(project_name)?;
        let parent = absolute_normalized(parent_directory);
        if !parent.is_dir() {
            let shown = parent.to_string_lossy();
            return Err(CodedError::new(
                "project.parent.invalid",
                format!("Parent directory does not exist or is not a directory: {shown}"),
            )
            .with_arguments([shown]));
        }
        let created = self.create_at(&parent.join(&name), &name, options, &FolderSetup::everything())?;
        Ok(created.expect("the description is among everything"))
    }

    /// Sets up `directory` itself, named after the folder unless a name is given, writing what `setup`
    /// asks for. Returns the project when its description was written.
    pub fn create_in_directory(
        &self,
        directory: &Path,
        project_name: Option<&str>,
        options: &ProjectOptions,
        setup: &FolderSetup,
    ) -> Result<Option<Project>, CodedError> {
        let root = absolute_normalized(directory);
        let folder_name = root
            .file_name()
            .map_or("unnamed".into(), |name| name.to_string_lossy().into_owned());
        let name = require_valid_name(
            project_name
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(&folder_name),
        )?;
        self.create_at(&root, &name, options, setup)
    }

    fn create_at(
        &self,
        project_root: &Path,
        name: &str,
        options: &ProjectOptions,
        setup: &FolderSetup,
    ) -> Result<Option<Project>, CodedError> {
        let shown = project_root.to_string_lossy();
        if setup.description && project_root.join("idearm.toml").exists() {
            return Err(
                CodedError::new("project.already.exists", format!("Project already exists at: {shown}"))
                    .with_arguments([shown]),
            );
        }
        let profile = chosen(&options.target_profile).unwrap_or(DEFAULT_TARGET_PROFILE);
        let target = target_profiles::require(profile)?;
        let cpu = chosen(&options.cpu).unwrap_or(&target.cpu_baseline);
        let toolchain = chosen(&options.toolchain_id).unwrap_or(default_toolchain(&target));
        let version = chosen(&options.toolchain_version).unwrap_or(default_version(toolchain));
        let debugger = chosen(&options.debug_backend).unwrap_or(default_debugger(&target));
        let entry = chosen(&setup.entry);
        let sources = sources_of(project_root, entry)?;

        // A folder that names its main file has its program already.
        let starter = (setup.starter && entry.is_none()).then(|| starter_assembly(name, profile, cpu));
        write_scaffold(project_root, starter.as_deref(), setup.gitignore).map_err(|failure| {
            CodedError::new(
                "project.create.io_error",
                format!("Failed to create project files at: {shown}: {failure}"),
            )
            .with_arguments([shown.clone()])
        })?;
        if !setup.description {
            return Ok(None);
        }

        let project = Project {
            schema: 1,
            info: ProjectInfo::new(name, "0.1.0"),
            target: TargetSelection::new(profile, cpu),
            toolchain: ToolchainSelection::new(toolchain, version),
            sources,
            resources: Resources::default(),
            build: default_build_configurations(),
            run: run_configuration(&target),
            debug: DebugConfiguration::new(debugger),
            dist: DistConfiguration {
                launcher: true,
                zip: false,
            },
        };
        self.repository.save(project_root, &project)?;
        Ok(Some(project))
    }
}

/// The toolchain a project for the target starts with.
pub(crate) fn default_toolchain(target: &TargetProfile) -> &'static str {
    if target.is_dos() { "borland-tasm" } else { "nasm" }
}

/// DOS programs debug in the built-in emulator, which needs no proprietary debugger and drives every panel
/// of the IDE; a native one is debugged by GDB.
pub(crate) fn default_debugger(target: &TargetProfile) -> &'static str {
    if target.is_dos() {
        DebugConfiguration::EMULATOR
    } else {
        DebugConfiguration::GDB
    }
}

/// A DOS program runs in DOSBox; a native one runs on the host.
pub(crate) fn run_configuration(target: &TargetProfile) -> RunConfiguration {
    if target.is_dos() {
        RunConfiguration::default()
    } else {
        RunConfiguration {
            environment: "host".into(),
            isolation: "native".into(),
            ..RunConfiguration::default()
        }
    }
}

/// A folder that cannot be searched for its sources.
pub(crate) fn scan_failed(folder: &Path, failure: &io::Error) -> CodedError {
    let shown = folder.to_string_lossy();
    CodedError::new(
        "project.folder.scan_failed",
        format!("Failed to look for assembly sources in: {shown}: {failure}"),
    )
    .with_arguments([shown.to_string(), failure.to_string()])
}

/// The sources of the project: around the main file the folder has, or laid out as a new project.
fn sources_of(project_root: &Path, entry: Option<&str>) -> Result<Sources, CodedError> {
    let Some(entry) = entry else {
        // Every .asm file added to src/ joins the build, the way an IDE source folder works.
        return Ok(Sources {
            modules: vec!["src/*.asm".into()],
            ..Sources::entry_only("src/main.asm")
        });
    };
    let entry = entry.replace('\\', "/");
    let inside = validate_relative_path(&entry, false).is_ok();
    if !inside || !paths::is_regular_file(&paths::resolve(project_root, &entry)) {
        return Err(CodedError::new(
            "project.entry.missing",
            format!("The main file is not in the folder: {entry}"),
        )
        .with_arguments([entry]));
    }
    let found = discover_sources(project_root).map_err(|failure| scan_failed(project_root, &failure))?;
    let mut modules: Vec<String> = found
        .iter()
        // A source that names its own start is another program of the folder, not a module of this one.
        .filter(|file| !names_its_start(file))
        .filter_map(|file| paths::relative_slashed(project_root, file))
        .filter(|module| fold(module) != fold(&entry))
        .collect();
    modules.sort();
    Ok(Sources {
        modules,
        ..Sources::entry_only(entry)
    })
}

/// Writes the starter source, when there is one, and `.gitignore` when asked to, leaving alone whatever
/// already exists.
fn write_scaffold(project_root: &Path, starter: Option<&str>, gitignore: bool) -> io::Result<()> {
    fs::create_dir_all(project_root)?;
    if let Some(starter) = starter {
        let sources = project_root.join("src");
        fs::create_dir_all(&sources)?;
        // The starter source; names the IDE writes never have an upper-case extension.
        let main = sources.join("main.asm");
        if !main.exists() {
            fs::write(main, starter)?;
        }
    }
    let ignored = project_root.join(".gitignore");
    if gitignore && !ignored.exists() {
        fs::write(ignored, GITIGNORE)?;
    }
    Ok(())
}

/// A project name becomes a folder. Besides the safe characters, it must be a
/// folder name of its own: ".." or "." would put the project in the parent
/// folder, and Windows refuses names such as "CON" or ones ending in a dot.
pub(crate) fn require_valid_name(project_name: &str) -> Result<String, CodedError> {
    let name = project_name.trim();
    let safe = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
    if !safe || entry_names::check(name, Kind::Folder, false).blocking() {
        return Err(CodedError::new(
            "project.name.invalid",
            format!("Project name contains invalid characters: {name}"),
        )
        .with_arguments([name]));
    }
    Ok(name.to_string())
}

/// The value the user chose, unless it was left out or blank.
pub(crate) fn chosen(option: &Option<String>) -> Option<&str> {
    option.as_deref().map(str::trim).filter(|value| !value.is_empty())
}

fn default_version(toolchain: &str) -> &'static str {
    match toolchain {
        "microsoft-masm" => ">=6.11",
        "nasm" => ">=2.14",
        _ => ">=3.2",
    }
}

/// A first program that prints a greeting and ends cleanly, in the calling convention of its target.
fn starter_assembly(name: &str, profile: &str, cpu: &str) -> String {
    let header = format!(
        "\
; ==============================================================================
; Project: {name}
; Target:  {profile} ({cpu})
; Generated by IDEARM
; ==============================================================================
"
    );
    let body = match profile {
        "win-pe64-console" => WIN_PE64_STARTER.to_string(),
        "linux-elf64" => LINUX_ELF64_STARTER.to_string(),
        "win-pe32-console" => WIN_PE32_STARTER.to_string(),
        _ => DOS_STARTER.replace("{name}", name),
    };
    format!("{header}\n{body}")
}

const WIN_PE64_STARTER: &str = "\
default rel

global main
extern GetStdHandle
extern WriteFile
extern ExitProcess

section .data
    message     db \"Hello from 64-bit Assembly!\", 13, 10
    message_len equ $ - message

section .bss
    written     resd 1

section .text
main:
    sub rsp, 40                 ; shadow space for the callee, keeps the stack aligned
    mov ecx, -11                ; STD_OUTPUT_HANDLE
    call GetStdHandle
    mov rcx, rax                ; handle
    lea rdx, [message]          ; text
    mov r8d, message_len        ; length
    lea r9, [written]           ; receives the number of bytes written
    mov qword [rsp + 32], 0     ; fifth argument: no overlapped structure
    call WriteFile
    xor ecx, ecx                ; exit code 0
    call ExitProcess
";

const LINUX_ELF64_STARTER: &str = "\
default rel

global main

section .data
    message     db \"Hello from 64-bit Linux Assembly!\", 10
    message_len equ $ - message

section .text
main:
    mov eax, 1                  ; sys_write
    mov edi, 1                  ; stdout
    lea rsi, [message]
    mov edx, message_len
    syscall
    mov eax, 60                 ; sys_exit
    xor edi, edi                ; status 0
    syscall
";

const WIN_PE32_STARTER: &str = "\
global _main
extern _GetStdHandle@4
extern _WriteFile@20
extern _ExitProcess@4

section .data
    message     db \"Hello from 32-bit Assembly!\", 13, 10
    message_len equ $ - message

section .bss
    written     resd 1

section .text
_main:
    push -11                    ; STD_OUTPUT_HANDLE
    call _GetStdHandle@4
    push 0                      ; no overlapped structure
    push written                ; receives the number of bytes written
    push message_len            ; length
    push message                ; text
    push eax                    ; handle
    call _WriteFile@20
    push 0                      ; exit code 0
    call _ExitProcess@4
";

const DOS_STARTER: &str = "\
.MODEL small
.STACK 100h

.DATA
    hello_msg DB 'Hello, {name}!', 13, 10, '$'

.CODE
MAIN PROC
    mov ax, @data
    mov ds, ax

    lea dx, hello_msg
    mov ah, 09h
    int 21h

    ; Terminate program cleanly to DOS
    mov ax, 4C00h
    int 21h
MAIN ENDP
END MAIN
";

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::testing::{FakeRepository, TempDir};

    #[test]
    fn the_dialogs_start_on_the_linux_profile_only_on_linux() {
        assert_eq!(dialog_target_profile("linux"), "linux-elf64");
        assert_eq!(dialog_target_profile("windows"), DEFAULT_TARGET_PROFILE);
        assert_eq!(dialog_target_profile("macos"), DEFAULT_TARGET_PROFILE);
    }

    fn options(profile: &str, cpu: &str, toolchain: &str, version: &str) -> ProjectOptions {
        ProjectOptions {
            target_profile: Some(profile.into()),
            cpu: Some(cpu.into()),
            toolchain_id: Some(toolchain.into()),
            toolchain_version: Some(version.into()),
            debug_backend: None,
        }
    }

    fn dos_options() -> ProjectOptions {
        options("dos-exe-16", "8086", "borland-tasm", ">=3.2")
    }

    fn for_target(profile: &str) -> ProjectOptions {
        ProjectOptions {
            target_profile: Some(profile.into()),
            ..ProjectOptions::default()
        }
    }

    #[test]
    fn creates_project_structure_and_persists_it() {
        let (parent, repository) = (TempDir::new("create"), FakeRepository::empty());
        let project = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "DemoApp", &dos_options())
            .unwrap();

        assert_eq!(project.info.name, "DemoApp");
        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("dos-exe-16", "8086")
        );
        assert_eq!(project.toolchain.id, "borland-tasm");
        assert_eq!(project.sources.entry, "src/main.asm");
        assert_eq!(project.sources.modules, ["src/*.asm"]);
        assert!(parent.file("DemoApp/src/main.asm").is_file());
        assert_eq!(
            fs::read_to_string(parent.file("DemoApp/.gitignore")).unwrap(),
            GITIGNORE
        );
        assert_eq!(repository.saved_roots(), [parent.file("DemoApp")]);
    }

    #[test]
    fn the_dos_starter_greets_with_the_project_name_and_ends_the_program() {
        let (parent, repository) = (TempDir::new("create-starter"), FakeRepository::empty());
        CreateProject::new(&repository)
            .create_in_parent(parent.path(), "DemoApp", &dos_options())
            .unwrap();
        let starter = fs::read_to_string(parent.file("DemoApp/src/main.asm")).unwrap();
        assert!(starter.starts_with("; ====="), "{starter}");
        assert!(
            starter.contains("; Project: DemoApp\n; Target:  dos-exe-16 (8086)\n"),
            "{starter}"
        );
        assert!(starter.contains("=====\n\n.MODEL small\n.STACK 100h\n"), "{starter}");
        assert!(
            starter.contains("    hello_msg DB 'Hello, DemoApp!', 13, 10, '$'\n"),
            "{starter}"
        );
        assert!(starter.ends_with("MAIN ENDP\nEND MAIN\n"), "{starter}");
    }

    #[test]
    fn rejects_invalid_project_names() {
        let (parent, repository) = (TempDir::new("create-names"), FakeRepository::empty());
        let create = CreateProject::new(&repository);
        assert!(
            create
                .create_in_parent(parent.path(), "Invalid/Name", &dos_options())
                .is_err()
        );
        assert!(create.create_in_parent(parent.path(), "   ", &dos_options()).is_err());
    }

    /// ".." used to pass the character check and created the project in the parent folder.
    #[test]
    fn rejects_names_that_are_not_a_folder_of_their_own() {
        for name in ["..", ".", "name.", "CON", "nul"] {
            let (outer, repository) = (TempDir::new("create-own-folder"), FakeRepository::empty());
            let parent = outer.create_dir("parent/child");
            let failure = CreateProject::new(&repository)
                .create_in_parent(&parent, name, &dos_options())
                .unwrap_err();
            assert_eq!(failure.code, "project.name.invalid", "{name}");
            assert!(!outer.file("parent/src").exists(), "nothing is written above");
            assert!(repository.saved_roots().is_empty(), "nothing may be saved");
        }
    }

    #[test]
    fn rejects_existing_project() {
        let (parent, repository) = (TempDir::new("create-existing"), FakeRepository::empty());
        parent.write("ExistingProj/idearm.toml", "# existing");
        let failure = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "ExistingProj", &dos_options())
            .unwrap_err();
        assert_eq!(failure.code, "project.already.exists");
    }

    #[test]
    fn a_missing_parent_folder_is_refused() {
        let (parent, repository) = (TempDir::new("create-parent"), FakeRepository::empty());
        let failure = CreateProject::new(&repository)
            .create_in_parent(&parent.file("missing"), "Demo", &dos_options())
            .unwrap_err();
        assert_eq!(failure.code, "project.parent.invalid");
    }

    /// A DOS project must be debuggable the moment it is created. Turbo Debugger and CodeView are proprietary tools
    /// most students do not have, and with them the IDE can neither step nor read registers, so the built-in
    /// emulator is the default (decision D1).
    #[test]
    fn a_new_dos_project_is_debugged_by_the_built_in_emulator() {
        let (parent, repository) = (TempDir::new("create-debugger"), FakeRepository::empty());
        let create = CreateProject::new(&repository);

        let dos = create
            .create_in_parent(parent.path(), "DosDefault", &dos_options())
            .unwrap();
        assert_eq!(dos.debug.backend, DebugConfiguration::EMULATOR);
        assert!(dos.debug.uses_emulator());

        // A native program is debugged by GDB, which is chosen by the target rather than by this setting.
        let native = options("win-pe64-console", "x86-64", "nasm", ">=2.14");
        let native = create
            .create_in_parent(parent.path(), "NativeDefault", &native)
            .unwrap();
        assert_eq!(native.debug.backend, DebugConfiguration::GDB);
    }

    #[test]
    fn a_chosen_debugger_is_saved_with_the_project() {
        let (parent, repository) = (TempDir::new("create-chosen-debugger"), FakeRepository::empty());
        let with_td = ProjectOptions {
            debug_backend: Some(DebugConfiguration::EXTERNAL.into()),
            ..dos_options()
        };
        let project = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "WithTd", &with_td)
            .unwrap();
        assert_eq!(project.debug.backend, DebugConfiguration::EXTERNAL);
        assert!(!project.debug.uses_emulator());
    }

    #[test]
    fn creates_win_pe64_project_with_nasm_starter() {
        let (parent, repository) = (TempDir::new("create-pe64"), FakeRepository::empty());
        let native = options("win-pe64-console", "x86-64", "nasm", ">=2.14");
        let project = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "Hello64", &native)
            .unwrap();

        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("win-pe64-console", "x86-64")
        );
        assert_eq!(project.toolchain.id, "nasm");
        assert_eq!(
            (project.run.environment.as_str(), project.run.isolation.as_str()),
            ("host", "native")
        );
        let starter = fs::read_to_string(parent.file("Hello64/src/main.asm")).unwrap();
        assert!(starter.contains("default rel"));
        assert!(starter.contains("ExitProcess"));
    }

    /// 32-bit Windows decorates its symbols: the linker is told to start at `_main`, and the API is called
    /// with stdcall, the arguments pushed from the last to the first.
    #[test]
    fn the_win_pe32_starter_starts_at_the_decorated_main_and_calls_the_api_with_stdcall() {
        let (parent, repository) = (TempDir::new("create-pe32"), FakeRepository::empty());
        let project = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "Hello32", &for_target("win-pe32-console"))
            .unwrap();

        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("win-pe32-console", "80386")
        );
        assert_eq!(
            (project.toolchain.id.as_str(), project.toolchain.version.as_str()),
            ("nasm", ">=2.14")
        );
        assert_eq!(
            (project.run.environment.as_str(), project.run.isolation.as_str()),
            ("host", "native")
        );
        let starter = fs::read_to_string(parent.file("Hello32/src/main.asm")).unwrap();
        assert!(
            starter.contains("; Project: Hello32\n; Target:  win-pe32-console (80386)\n"),
            "{starter}"
        );
        assert!(starter.contains("=====\n\nglobal _main\n"), "{starter}");
        assert!(starter.contains("section .text\n_main:\n"), "{starter}");
        for import in ["_GetStdHandle@4", "_WriteFile@20", "_ExitProcess@4"] {
            assert!(starter.contains(&format!("extern {import}\n")), "{import}: {starter}");
            assert!(starter.contains(&format!("    call {import}\n")), "{import}: {starter}");
        }
        assert!(
            starter.contains("    message     db \"Hello from 32-bit Assembly!\", 13, 10\n"),
            "{starter}"
        );
        // The five arguments of WriteFile, the handle last so that it is the first one on the stack.
        let pushed: Vec<&str> = starter
            .lines()
            .skip_while(|line| !line.contains("call _GetStdHandle@4"))
            .take_while(|line| !line.contains("call _WriteFile@20"))
            .filter_map(|line| line.trim().strip_prefix("push "))
            .filter_map(|operand| operand.split_whitespace().next())
            .collect();
        assert_eq!(pushed, ["0", "written", "message_len", "message", "eax"], "{starter}");
        assert!(
            starter.ends_with("    push 0                      ; exit code 0\n    call _ExitProcess@4\n"),
            "{starter}"
        );
        // Nothing of the 64-bit starter: no RIP-relative addressing and no 64-bit register.
        for wide in ["default rel", "rsp", "rcx", "rax"] {
            assert!(!starter.contains(wide), "{wide}: {starter}");
        }
    }

    /// Linux has no API to import: the program writes and ends through the kernel, with the numbers of the
    /// 64-bit system calls, and its lines end with a line feed alone.
    #[test]
    fn the_linux_starter_writes_and_exits_through_system_calls() {
        let (parent, repository) = (TempDir::new("create-elf64"), FakeRepository::empty());
        let project = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "HelloLinux", &for_target("linux-elf64"))
            .unwrap();

        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("linux-elf64", "x86-64")
        );
        assert_eq!(
            (project.toolchain.id.as_str(), project.toolchain.version.as_str()),
            ("nasm", ">=2.14")
        );
        assert_eq!(
            (project.run.environment.as_str(), project.run.isolation.as_str()),
            ("host", "native")
        );
        let starter = fs::read_to_string(parent.file("HelloLinux/src/main.asm")).unwrap();
        assert!(
            starter.contains("; Project: HelloLinux\n; Target:  linux-elf64 (x86-64)\n"),
            "{starter}"
        );
        assert!(starter.contains("=====\n\ndefault rel\n\nglobal main\n"), "{starter}");
        assert!(starter.contains("section .text\nmain:\n"), "{starter}");
        assert!(
            starter.contains("    message     db \"Hello from 64-bit Linux Assembly!\", 10\n"),
            "{starter}"
        );
        // sys_write(stdout, message, message_len), then sys_exit(0).
        let code: Vec<&str> = starter
            .lines()
            .skip_while(|line| *line != "main:")
            .skip(1)
            .map(|line| line.split(';').next().unwrap().trim())
            .collect();
        assert_eq!(
            code,
            [
                "mov eax, 1",
                "mov edi, 1",
                "lea rsi, [message]",
                "mov edx, message_len",
                "syscall",
                "mov eax, 60",
                "xor edi, edi",
                "syscall",
            ],
            "{starter}"
        );
        // Nothing of the Windows starters: no imported function and no carriage return.
        for foreign in ["extern", "ExitProcess", "13, 10", "\r"] {
            assert!(!starter.contains(foreign), "{foreign:?}: {starter}");
        }
    }

    #[test]
    fn derives_default_toolchain_and_cpu_from_target() {
        let (parent, repository) = (TempDir::new("create-defaults"), FakeRepository::empty());
        let create = CreateProject::new(&repository);
        let summary = |name: &str, profile: &str| {
            let project = create
                .create_in_parent(parent.path(), name, &for_target(profile))
                .unwrap();
            (
                project.toolchain.id,
                project.toolchain.version,
                project.target.cpu,
                project.debug.backend,
            )
        };
        let owned = |values: (&str, &str, &str, &str)| {
            (
                values.0.to_string(),
                values.1.to_string(),
                values.2.to_string(),
                values.3.to_string(),
            )
        };

        assert_eq!(
            summary("WinApp", "win-pe64-console"),
            owned(("nasm", ">=2.14", "x86-64", "gdb"))
        );
        assert_eq!(
            summary("LinuxApp", "linux-elf64"),
            owned(("nasm", ">=2.14", "x86-64", "gdb"))
        );
        assert_eq!(
            summary("DosApp", "dos-exe-16"),
            owned(("borland-tasm", ">=3.2", "8086", "emu8086"))
        );
    }

    #[test]
    fn creates_project_directly_in_directory() {
        let (parent, repository) = (TempDir::new("create-direct"), FakeRepository::empty());
        let target = parent.file("DirectFolder");
        let project = CreateProject::new(&repository)
            .create_in_directory(
                &target,
                None,
                &for_target("win-pe64-console"),
                &FolderSetup::everything(),
            )
            .unwrap()
            .expect("the description was asked for");

        assert_eq!(project.info.name, "DirectFolder");
        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("win-pe64-console", "x86-64")
        );
        assert_eq!(project.toolchain.id, "nasm");
        assert!(target.join("src").join("main.asm").is_file());
        assert!(target.join(".gitignore").is_file());
        assert_eq!(repository.saved_roots(), [target]);
    }

    /// Every file under the folder with what it holds, by its path.
    fn snapshot(folder: &TempDir) -> BTreeMap<String, Vec<u8>> {
        let files = paths::walk_files(folder.path(), usize::MAX).unwrap();
        let relative = |file: &std::path::PathBuf| paths::relative_slashed(folder.path(), file).unwrap();
        files
            .iter()
            .map(|file| (relative(file), fs::read(file).unwrap()))
            .collect()
    }

    fn set_up(
        folder: &TempDir,
        repository: &FakeRepository,
        setup: &FolderSetup,
    ) -> Result<Option<Project>, CodedError> {
        CreateProject::new(repository).create_in_directory(folder.path(), Some("Tarea"), &dos_options(), setup)
    }

    #[test]
    fn setting_up_a_folder_with_sources_leaves_every_file_as_it_was() {
        let (folder, repository) = (TempDir::new("setup-existing"), FakeRepository::empty());
        folder.write(
            "TAREA1.ASM",
            ".model small\r\n.code\r\nmain proc\r\nret\r\nmain endp\r\nend main\r\n",
        );
        folder.write("util.asm", "; helpers \u{f1}\n");
        folder.write("lib/io.asm", "; io\n");
        folder.write("tools/tasm/DEMO.ASM", "; a sample shipped with the assembler\n");
        folder.write(".gitignore", "*.bak\n");
        folder.write("notes.txt", "mine\n");
        let before = snapshot(&folder);
        let setup = FolderSetup {
            entry: Some("TAREA1.ASM".into()),
            ..FolderSetup::everything()
        };

        let project = set_up(&folder, &repository, &setup)
            .unwrap()
            .expect("the description was asked for");

        assert_eq!(
            snapshot(&folder),
            before,
            "nothing is replaced, moved or added beside the description"
        );
        assert_eq!(project.sources.entry, "TAREA1.ASM");
        assert_eq!(project.sources.modules, ["lib/io.asm", "util.asm"]);
        assert_eq!(project.info.name, "Tarea");
        assert_eq!(repository.saved_roots(), [folder.path()]);
    }

    /// Hand check N6: SECOND.ASM of the sample is a program of its own and was assembled as a module.
    #[test]
    fn another_program_of_the_folder_is_not_a_module() {
        let (folder, repository) = (TempDir::new("setup-two-programs"), FakeRepository::empty());
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/one-click/two-programs");
        for name in ["FIRST.ASM", "SECOND.ASM", "SHARED.ASM", "CODES.INC"] {
            folder.write(name, &fs::read_to_string(sample.join(name)).unwrap());
        }
        let setup = FolderSetup {
            entry: Some("FIRST.ASM".into()),
            ..FolderSetup::everything()
        };

        let project = set_up(&folder, &repository, &setup).unwrap().unwrap();

        assert_eq!(project.sources.entry, "FIRST.ASM");
        assert_eq!(project.sources.modules, ["SHARED.ASM"]);
    }

    #[test]
    fn a_folder_is_set_up_with_only_what_is_asked_for() {
        let nothing = FolderSetup::default();
        let files = |setup: &FolderSetup| {
            let (folder, repository) = (TempDir::new("setup-parts"), FakeRepository::empty());
            let project = set_up(&folder, &repository, setup).unwrap();
            assert_eq!(project.is_some(), setup.description);
            assert_eq!(repository.saved_roots().len(), usize::from(setup.description));
            snapshot(&folder).into_keys().collect::<Vec<_>>()
        };

        assert_eq!(files(&nothing), [] as [&str; 0]);
        assert_eq!(
            files(&FolderSetup {
                gitignore: true,
                ..nothing.clone()
            }),
            [".gitignore"]
        );
        assert_eq!(
            files(&FolderSetup {
                starter: true,
                ..nothing.clone()
            }),
            ["src/main.asm"]
        );
        assert_eq!(
            files(&FolderSetup {
                description: true,
                ..nothing.clone()
            }),
            [] as [&str; 0]
        );
        assert_eq!(files(&FolderSetup::everything()), [".gitignore", "src/main.asm"]);
    }

    #[test]
    fn without_the_description_no_project_is_written_or_returned() {
        let (folder, repository) = (TempDir::new("setup-plain"), FakeRepository::empty());
        folder.write("main.asm", "; mine\n");
        let setup = FolderSetup {
            description: false,
            entry: Some("main.asm".into()),
            ..FolderSetup::everything()
        };

        assert_eq!(set_up(&folder, &repository, &setup).unwrap(), None);

        assert!(repository.saved_roots().is_empty());
        assert!(!folder.file("idearm.toml").exists());
        assert_eq!(fs::read_to_string(folder.file(".gitignore")).unwrap(), GITIGNORE);
        assert!(
            !folder.file("src").exists(),
            "a folder with a main file gets no starter"
        );
    }

    #[test]
    fn without_a_main_file_the_project_is_laid_out_as_a_new_one() {
        let (folder, repository) = (TempDir::new("setup-layout"), FakeRepository::empty());
        let setup = FolderSetup {
            description: true,
            ..FolderSetup::default()
        };
        let project = set_up(&folder, &repository, &setup).unwrap().unwrap();
        assert_eq!(project.sources.entry, "src/main.asm");
        assert_eq!(project.sources.modules, ["src/*.asm"]);
    }

    #[test]
    fn a_main_file_that_is_not_in_the_folder_is_refused_before_anything_is_written() {
        let (folder, repository) = (TempDir::new("setup-entry"), FakeRepository::empty());
        folder.write("main.asm", "; mine\n");
        for entry in ["missing.asm", "../main.asm", "src"] {
            let setup = FolderSetup {
                entry: Some(entry.to_string()),
                ..FolderSetup::everything()
            };
            let failure = set_up(&folder, &repository, &setup).unwrap_err();
            assert_eq!(
                (failure.code.as_str(), failure.arguments),
                ("project.entry.missing", vec![entry.to_string()])
            );
        }
        assert_eq!(snapshot(&folder).into_keys().collect::<Vec<_>>(), ["main.asm"]);
        assert!(repository.saved_roots().is_empty());
    }

    #[test]
    fn a_main_file_written_with_backslashes_is_stored_with_slashes() {
        let (folder, repository) = (TempDir::new("setup-slashes"), FakeRepository::empty());
        folder.write("src/juego.asm", "; mine\n");
        let setup = FolderSetup {
            entry: Some("src\\juego.asm".into()),
            ..FolderSetup::everything()
        };
        let project = set_up(&folder, &repository, &setup).unwrap().unwrap();
        assert_eq!(
            (project.sources.entry.as_str(), project.sources.modules.len()),
            ("src/juego.asm", 0)
        );
    }

    #[test]
    fn a_folder_that_is_a_project_already_is_only_refused_its_description() {
        let (folder, repository) = (TempDir::new("setup-again"), FakeRepository::empty());
        folder.write("idearm.toml", "# existing");
        let again = set_up(&folder, &repository, &FolderSetup::everything()).unwrap_err();
        assert_eq!(again.code, "project.already.exists");
        let ignore_only = FolderSetup {
            gitignore: true,
            ..FolderSetup::default()
        };
        assert_eq!(set_up(&folder, &repository, &ignore_only).unwrap(), None);
        assert!(folder.file(".gitignore").is_file());
        assert_eq!(fs::read_to_string(folder.file("idearm.toml")).unwrap(), "# existing");
    }

    #[test]
    fn an_unknown_target_creates_nothing() {
        let (parent, repository) = (TempDir::new("create-unknown"), FakeRepository::empty());
        let failure = CreateProject::new(&repository)
            .create_in_parent(parent.path(), "Demo", &for_target("amiga-68k"))
            .unwrap_err();
        assert_eq!(failure.code, "target.profile.unsupported");
        assert!(!parent.file("Demo").exists());
    }
}
