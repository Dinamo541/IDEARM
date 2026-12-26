//! Turns a code example of the Academic Center into a project that runs, in a folder of its own so no existing
//! work is touched or overwritten.

use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::Project;
use idearm_domain::port::ProjectRepository;

use crate::create::{CreateProject, ProjectOptions};

/// The example and where its project goes. A blank profile, CPU or toolchain takes the default: a DOS program
/// for the 8086 built with TASM, or NASM for any other profile.
#[derive(Debug, Clone, Copy)]
pub struct ExampleRequest<'a> {
    pub parent_directory: &'a Path,
    pub base_project_name: &'a str,
    pub example_code: &'a str,
    pub target_profile: Option<&'a str>,
    pub cpu: Option<&'a str>,
    pub toolchain_id: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleProject {
    pub project: Project,
    pub project_directory: PathBuf,
    pub main_source_file: PathBuf,
}

pub struct InstantiateExampleProject<'a> {
    repository: &'a dyn ProjectRepository,
}

impl<'a> InstantiateExampleProject<'a> {
    pub fn new(repository: &'a dyn ProjectRepository) -> Self {
        Self { repository }
    }

    pub fn execute(&self, request: &ExampleRequest<'_>) -> Result<ExampleProject, CodedError> {
        let parent = absolute_normalized(request.parent_directory);
        let name = unique_project_name(&parent, &sanitize_project_name(request.base_project_name));
        let profile = chosen(request.target_profile).unwrap_or("dos-exe-16");
        let cpu = chosen(request.cpu).unwrap_or("8086");
        let toolchain = chosen(request.toolchain_id).unwrap_or(if profile == "dos-exe-16" {
            "borland-tasm"
        } else {
            "nasm"
        });

        let options = ProjectOptions {
            target_profile: Some(profile.to_owned()),
            cpu: Some(cpu.to_owned()),
            toolchain_id: Some(toolchain.to_owned()),
            ..ProjectOptions::default()
        };
        let project = CreateProject::new(self.repository).create_in_parent(&parent, &name, &options)?;

        // The scaffold wrote a starter source; the example, wrapped into a program if it is a fragment, replaces it.
        let project_directory = parent.join(&name);
        let main_source_file = project_directory.join("src").join("main.asm");
        let source = format_runnable_source(&name, profile, cpu, request.example_code);
        fs::write(&main_source_file, source).map_err(|_| {
            let shown = main_source_file.to_string_lossy();
            CodedError::new(
                "project.create.io_error",
                format!("Failed to write example assembly code to: {shown}"),
            )
            .with_arguments([shown])
        })?;
        Ok(ExampleProject {
            project,
            project_directory,
            main_source_file,
        })
    }
}

/// A choice of the request, or `None` when it is absent or blank.
fn chosen(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// The name with everything but ASCII letters, digits, `_`, `.` and `-` replaced, one `_` per UTF-16 code unit.
fn sanitize_project_name(input: &str) -> String {
    let mut clean = String::new();
    for character in input.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-') {
            clean.push(character);
        } else {
            clean.extend(std::iter::repeat_n('_', character.len_utf16()));
        }
    }
    if clean.is_empty() {
        clean = "Example_Project".to_owned();
    }
    if clean.starts_with('.') {
        clean.insert_str(0, "Project_");
    }
    clean
}

/// The base name, or the first of `name_1`, `name_2`... that nothing in the parent folder has yet.
fn unique_project_name(parent: &Path, base_name: &str) -> String {
    let mut name = base_name.to_owned();
    let mut counter = 1;
    while parent.join(&name).exists() {
        name = format!("{base_name}_{counter}");
        counter += 1;
    }
    name
}

/// The example as a complete source. A fragment is wrapped into the skeleton of a program for the profile; code
/// that already has the structure of a program is left as it is.
pub fn format_runnable_source(project_name: &str, profile: &str, cpu: &str, code: &str) -> String {
    let code = code.trim_matches(|c: char| c <= ' ');
    let has_structure = [".MODEL", ".model", "PROC", "proc", "section .text", "global "]
        .iter()
        .any(|mark| code.contains(mark));
    if has_structure {
        return format!("{code}\n");
    }
    let rule = "; ==============================================================================";
    let header = format!("{rule}\n; Academic Example Project: {project_name}\n; Target: {profile} ({cpu})\n{rule}\n\n");
    let code = format!("    {}", code.replace('\n', "\n    "));
    if matches!(profile, "win-pe64-console" | "linux-elf64") {
        return format!(
            "{header}default rel\nglobal main\n\nsection .text\nmain:\n    ; --- Example Code ---\n{code}\n\n    xor eax, eax\n    ret\n"
        );
    }
    format!(
        "{header}.MODEL small\n.STACK 100h\n\n.DATA\n\n.CODE\nMAIN PROC\n    mov ax, @data\n    mov ds, ax\n\n    ; --- Academic Example Code ---\n{code}\n\n    ; Return to DOS cleanly\n    mov ax, 4C00h\n    int 21h\nMAIN ENDP\nEND MAIN\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeRepository, TempDir};

    fn request<'a>(parent: &'a TempDir, name: &'a str, code: &'a str) -> ExampleRequest<'a> {
        ExampleRequest {
            parent_directory: parent.path(),
            base_project_name: name,
            example_code: code,
            target_profile: Some("dos-exe-16"),
            cpu: Some("8086"),
            toolchain_id: Some("borland-tasm"),
        }
    }

    /// What the Academic Center asks for. The Java product asked for `dos-com-16` on `internal-emu`, which
    /// neither product has in its catalog, so there the example never became a project.
    #[test]
    fn an_example_without_choices_is_a_dos_program_debugged_by_the_built_in_emulator() {
        use idearm_domain::model::DebugConfiguration;

        let parent = TempDir::new("example-default");
        let repository = FakeRepository::empty();
        let plain = ExampleRequest {
            target_profile: None,
            cpu: None,
            toolchain_id: None,
            ..request(&parent, "plain", "nop")
        };

        let project = InstantiateExampleProject::new(&repository)
            .execute(&plain)
            .unwrap()
            .project;
        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("dos-exe-16", "8086")
        );
        assert_eq!(project.debug.backend, DebugConfiguration::EMULATOR);

        let com = ExampleRequest {
            target_profile: Some("dos-com-16"),
            toolchain_id: Some("internal-emu"),
            ..plain
        };
        let refused = InstantiateExampleProject::new(&repository).execute(&com).unwrap_err();
        assert_eq!(refused.code, "target.profile.unsupported");
    }

    #[test]
    fn wraps_a_fragment_into_a_dos_program_that_exits_cleanly() {
        let parent = TempDir::new("example");
        let repository = FakeRepository::empty();

        let result = InstantiateExampleProject::new(&repository)
            .execute(&request(&parent, "Example_SHL", "mov ax, 5\nshl ax, 1\n"))
            .unwrap();

        assert!(result.project_directory.is_dir());
        let source = fs::read_to_string(&result.main_source_file).unwrap();
        assert!(source.contains(".MODEL small"), "the DOS memory model");
        assert!(source.contains("MAIN PROC"), "the main procedure");
        assert!(
            source.contains("    mov ax, 5\n    shl ax, 1\n"),
            "the example, indented: {source}"
        );
        assert!(source.contains("4C00h"), "a clean exit through INT 21h AH=4Ch");
        assert_eq!(
            repository.saved_roots(),
            std::slice::from_ref(&result.project_directory)
        );
        assert_eq!(result.project.info.name, "Example_SHL");
    }

    #[test]
    fn keeps_a_complete_program_as_it_is() {
        let parent = TempDir::new("example-full");
        let repository = FakeRepository::empty();
        let full_source = "\
.MODEL small
.STACK 200h
.DATA
    msg db 'Hello$'
.CODE
MAIN PROC
    mov ah, 09h
    int 21h
    mov ax, 4C00h
    int 21h
MAIN ENDP
END MAIN
";
        let request = ExampleRequest {
            toolchain_id: Some("microsoft-masm"),
            ..request(&parent, "FullProgram", full_source)
        };

        let result = InstantiateExampleProject::new(&repository).execute(&request).unwrap();

        assert_eq!(
            fs::read_to_string(&result.main_source_file).unwrap(),
            format!("{}\n", full_source.trim())
        );
    }

    #[test]
    fn takes_a_folder_name_of_its_own_instead_of_overwriting() {
        let parent = TempDir::new("example-unique");
        let repository = FakeRepository::empty();
        let use_case = InstantiateExampleProject::new(&repository);

        let first = use_case.execute(&request(&parent, "DemoProject", "nop")).unwrap();
        assert_eq!(first.project_directory.file_name().unwrap(), "DemoProject");
        // A file of the first project proves it is not overwritten.
        let canary = first.project_directory.join("canary.txt");
        fs::write(&canary, "untouched").unwrap();

        let second = use_case.execute(&request(&parent, "DemoProject", "nop")).unwrap();

        assert_eq!(second.project_directory.file_name().unwrap(), "DemoProject_1");
        assert_eq!(fs::read_to_string(&canary).unwrap(), "untouched");
    }

    #[test]
    fn wraps_a_fragment_for_a_64_bit_target_into_a_native_program() {
        let parent = TempDir::new("example-native");
        let repository = FakeRepository::empty();
        let request = ExampleRequest {
            target_profile: Some("win-pe64-console"),
            cpu: Some("x86-64"),
            toolchain_id: Some("nasm"),
            ..request(&parent, "NativeExample", "mov rax, 60")
        };

        let result = InstantiateExampleProject::new(&repository).execute(&request).unwrap();

        let source = fs::read_to_string(&result.main_source_file).unwrap();
        assert!(source.contains("default rel"));
        assert!(source.contains("global main"));
        assert!(source.contains("mov rax, 60"));
    }

    #[test]
    fn the_native_skeleton_is_written_line_by_line() {
        let expected = "\
; ==============================================================================
; Academic Example Project: Demo
; Target: linux-elf64 (x86-64)
; ==============================================================================

default rel
global main

section .text
main:
    ; --- Example Code ---
    mov rax, 60
    syscall

    xor eax, eax
    ret
";
        assert_eq!(
            format_runnable_source("Demo", "linux-elf64", "x86-64", "mov rax, 60\nsyscall\n"),
            expected
        );
    }

    #[test]
    fn makes_a_folder_name_out_of_any_title() {
        assert_eq!(sanitize_project_name("Hola, señor: 1"), "Hola__se_or__1");
        assert_eq!(sanitize_project_name(""), "Example_Project");
        assert_eq!(sanitize_project_name(".hidden"), "Project_.hidden");
    }
}
