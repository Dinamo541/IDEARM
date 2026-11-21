use std::fs;
use std::io;
use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::entry_names::{self, Kind};
use idearm_domain::model::{
    DebugConfiguration, DistConfiguration, Project, ProjectInfo, Resources, RunConfiguration, Sources,
    TargetSelection, ToolchainSelection, default_build_configurations, target_profiles,
};
use idearm_domain::port::ProjectRepository;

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
        self.create_at(&parent.join(&name), &name, options)
    }

    /// Turns `directory` itself into the project, named after the folder unless a name is given.
    pub fn create_in_directory(
        &self,
        directory: &Path,
        project_name: Option<&str>,
        options: &ProjectOptions,
    ) -> Result<Project, CodedError> {
        let root = absolute_normalized(directory);
        let folder_name = root.file_name().map_or("unnamed".into(), |name| name.to_string_lossy().into_owned());
        let name = require_valid_name(project_name.filter(|name| !name.trim().is_empty()).unwrap_or(&folder_name))?;
        self.create_at(&root, &name, options)
    }

    fn create_at(&self, project_root: &Path, name: &str, options: &ProjectOptions) -> Result<Project, CodedError> {
        let shown = project_root.to_string_lossy();
        if project_root.join("idearm.toml").exists() {
            return Err(CodedError::new("project.already.exists", format!("Project already exists at: {shown}"))
                .with_arguments([shown]));
        }
        let profile = chosen(&options.target_profile).unwrap_or("dos-exe-16");
        let target = target_profiles::require(profile)?;
        let cpu = chosen(&options.cpu).unwrap_or(&target.cpu_baseline);
        let toolchain = chosen(&options.toolchain_id).unwrap_or(if target.is_dos() { "borland-tasm" } else { "nasm" });
        let version = chosen(&options.toolchain_version).unwrap_or(default_version(toolchain));
        // DOS programs debug in the built-in emulator, which needs no proprietary debugger and drives
        // every panel of the IDE; a native one is debugged by GDB.
        let debugger = chosen(&options.debug_backend).unwrap_or(if target.is_dos() {
            DebugConfiguration::EMULATOR
        } else {
            DebugConfiguration::GDB
        });

        write_scaffold(project_root, &starter_assembly(name, profile, cpu)).map_err(|failure| {
            CodedError::new("project.create.io_error", format!("Failed to create project files at: {shown}: {failure}"))
                .with_arguments([shown.clone()])
        })?;

        let project = Project {
            schema: 1,
            info: ProjectInfo::new(name, "0.1.0"),
            target: TargetSelection::new(profile, cpu),
            toolchain: ToolchainSelection::new(toolchain, version),
            // Every .asm file added to src/ joins the build, the way an IDE source folder works.
            sources: Sources { modules: vec!["src/*.asm".into()], ..Sources::entry_only("src/main.asm") },
            resources: Resources::default(),
            build: default_build_configurations(),
            // A DOS program runs in DOSBox; a native one runs on the host.
            run: if target.is_dos() {
                RunConfiguration::default()
            } else {
                RunConfiguration { environment: "host".into(), isolation: "native".into(), ..RunConfiguration::default() }
            },
            debug: DebugConfiguration::new(debugger),
            dist: DistConfiguration { launcher: true, zip: false },
        };
        self.repository.save(project_root, &project)?;
        Ok(project)
    }
}

/// Writes the starter source and `.gitignore`, leaving alone whatever already exists.
fn write_scaffold(project_root: &Path, starter: &str) -> io::Result<()> {
    let sources = project_root.join("src");
    fs::create_dir_all(&sources)?;
    // The starter source; names the IDE writes never have an upper-case extension.
    let main = sources.join("main.asm");
    if !main.exists() {
        fs::write(main, starter)?;
    }
    let gitignore = project_root.join(".gitignore");
    if !gitignore.exists() {
        fs::write(gitignore, GITIGNORE)?;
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
        return Err(CodedError::new("project.name.invalid", format!("Project name contains invalid characters: {name}"))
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
    use super::*;
    use crate::testing::{FakeRepository, TempDir};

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
        ProjectOptions { target_profile: Some(profile.into()), ..ProjectOptions::default() }
    }

    #[test]
    fn creates_project_structure_and_persists_it() {
        let (parent, repository) = (TempDir::new("create"), FakeRepository::empty());
        let project = CreateProject::new(&repository).create_in_parent(parent.path(), "DemoApp", &dos_options()).unwrap();

        assert_eq!(project.info.name, "DemoApp");
        assert_eq!((project.target.profile.as_str(), project.target.cpu.as_str()), ("dos-exe-16", "8086"));
        assert_eq!(project.toolchain.id, "borland-tasm");
        assert_eq!(project.sources.entry, "src/main.asm");
        assert_eq!(project.sources.modules, ["src/*.asm"]);
        assert!(parent.file("DemoApp/src/main.asm").is_file());
        assert_eq!(fs::read_to_string(parent.file("DemoApp/.gitignore")).unwrap(), GITIGNORE);
        assert_eq!(repository.saved_roots(), [parent.file("DemoApp")]);
    }

    #[test]
    fn the_dos_starter_greets_with_the_project_name_and_ends_the_program() {
        let (parent, repository) = (TempDir::new("create-starter"), FakeRepository::empty());
        CreateProject::new(&repository).create_in_parent(parent.path(), "DemoApp", &dos_options()).unwrap();
        let starter = fs::read_to_string(parent.file("DemoApp/src/main.asm")).unwrap();
        assert!(starter.starts_with("; ====="), "{starter}");
        assert!(starter.contains("; Project: DemoApp\n; Target:  dos-exe-16 (8086)\n"), "{starter}");
        assert!(starter.contains("=====\n\n.MODEL small\n.STACK 100h\n"), "{starter}");
        assert!(starter.contains("    hello_msg DB 'Hello, DemoApp!', 13, 10, '$'\n"), "{starter}");
        assert!(starter.ends_with("MAIN ENDP\nEND MAIN\n"), "{starter}");
    }

    #[test]
    fn rejects_invalid_project_names() {
        let (parent, repository) = (TempDir::new("create-names"), FakeRepository::empty());
        let create = CreateProject::new(&repository);
        assert!(create.create_in_parent(parent.path(), "Invalid/Name", &dos_options()).is_err());
        assert!(create.create_in_parent(parent.path(), "   ", &dos_options()).is_err());
    }

    /// ".." used to pass the character check and created the project in the parent folder.
    #[test]
    fn rejects_names_that_are_not_a_folder_of_their_own() {
        for name in ["..", ".", "name.", "CON", "nul"] {
            let (outer, repository) = (TempDir::new("create-own-folder"), FakeRepository::empty());
            let parent = outer.create_dir("parent/child");
            let failure = CreateProject::new(&repository).create_in_parent(&parent, name, &dos_options()).unwrap_err();
            assert_eq!(failure.code, "project.name.invalid", "{name}");
            assert!(!outer.file("parent/src").exists(), "nothing is written above");
            assert!(repository.saved_roots().is_empty(), "nothing may be saved");
        }
    }

    #[test]
    fn rejects_existing_project() {
        let (parent, repository) = (TempDir::new("create-existing"), FakeRepository::empty());
        parent.write("ExistingProj/idearm.toml", "# existing");
        let failure =
            CreateProject::new(&repository).create_in_parent(parent.path(), "ExistingProj", &dos_options()).unwrap_err();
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

        let dos = create.create_in_parent(parent.path(), "DosDefault", &dos_options()).unwrap();
        assert_eq!(dos.debug.backend, DebugConfiguration::EMULATOR);
        assert!(dos.debug.uses_emulator());

        // A native program is debugged by GDB, which is chosen by the target rather than by this setting.
        let native = options("win-pe64-console", "x86-64", "nasm", ">=2.14");
        let native = create.create_in_parent(parent.path(), "NativeDefault", &native).unwrap();
        assert_eq!(native.debug.backend, DebugConfiguration::GDB);
    }

    #[test]
    fn a_chosen_debugger_is_saved_with_the_project() {
        let (parent, repository) = (TempDir::new("create-chosen-debugger"), FakeRepository::empty());
        let with_td = ProjectOptions { debug_backend: Some(DebugConfiguration::EXTERNAL.into()), ..dos_options() };
        let project = CreateProject::new(&repository).create_in_parent(parent.path(), "WithTd", &with_td).unwrap();
        assert_eq!(project.debug.backend, DebugConfiguration::EXTERNAL);
        assert!(!project.debug.uses_emulator());
    }

    #[test]
    fn creates_win_pe64_project_with_nasm_starter() {
        let (parent, repository) = (TempDir::new("create-pe64"), FakeRepository::empty());
        let native = options("win-pe64-console", "x86-64", "nasm", ">=2.14");
        let project = CreateProject::new(&repository).create_in_parent(parent.path(), "Hello64", &native).unwrap();

        assert_eq!((project.target.profile.as_str(), project.target.cpu.as_str()), ("win-pe64-console", "x86-64"));
        assert_eq!(project.toolchain.id, "nasm");
        assert_eq!((project.run.environment.as_str(), project.run.isolation.as_str()), ("host", "native"));
        let starter = fs::read_to_string(parent.file("Hello64/src/main.asm")).unwrap();
        assert!(starter.contains("default rel"));
        assert!(starter.contains("ExitProcess"));
    }

    #[test]
    fn derives_default_toolchain_and_cpu_from_target() {
        let (parent, repository) = (TempDir::new("create-defaults"), FakeRepository::empty());
        let create = CreateProject::new(&repository);
        let summary = |name: &str, profile: &str| {
            let project = create.create_in_parent(parent.path(), name, &for_target(profile)).unwrap();
            (project.toolchain.id, project.toolchain.version, project.target.cpu, project.debug.backend)
        };
        let owned = |values: (&str, &str, &str, &str)| {
            (values.0.to_string(), values.1.to_string(), values.2.to_string(), values.3.to_string())
        };

        assert_eq!(summary("WinApp", "win-pe64-console"), owned(("nasm", ">=2.14", "x86-64", "gdb")));
        assert_eq!(summary("LinuxApp", "linux-elf64"), owned(("nasm", ">=2.14", "x86-64", "gdb")));
        assert_eq!(summary("DosApp", "dos-exe-16"), owned(("borland-tasm", ">=3.2", "8086", "emu8086")));
    }

    #[test]
    fn creates_project_directly_in_directory() {
        let (parent, repository) = (TempDir::new("create-direct"), FakeRepository::empty());
        let target = parent.file("DirectFolder");
        let project = CreateProject::new(&repository)
            .create_in_directory(&target, None, &for_target("win-pe64-console"))
            .unwrap();

        assert_eq!(project.info.name, "DirectFolder");
        assert_eq!((project.target.profile.as_str(), project.target.cpu.as_str()), ("win-pe64-console", "x86-64"));
        assert_eq!(project.toolchain.id, "nasm");
        assert!(target.join("src").join("main.asm").is_file());
        assert!(target.join(".gitignore").is_file());
        assert_eq!(repository.saved_roots(), [target]);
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
