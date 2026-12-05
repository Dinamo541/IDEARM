//! Links NASM objects into a program with GNU ld.
//!
//! ld is told everything a hand-written Assembly program needs and a C compiler
//! would normally supply: the output format (`-m`), the entry label the project
//! templates use (`main`, or `_main` for 32-bit Windows, whose symbols carry an
//! underscore), and for Windows a console program that imports `kernel32`.
//! 32-bit programs link against the 32-bit system DLLs, so a 64-bit MSYS2
//! installation builds both widths.

use idearm_domain::build::{BuildPhase, LinkRequest, ToolInvocation};
use idearm_domain::model::HostKind;
use idearm_domain::port::{DiagnosticParser, LinkerAdapter};

use crate::linker_diagnostics::GnuLinkerDiagnosticParser;
use crate::native_host;

#[derive(Debug, Clone, Copy, Default)]
pub struct GnuLinkerAdapter;

impl LinkerAdapter for GnuLinkerAdapter {
    fn link(&self, request: &LinkRequest) -> ToolInvocation {
        let windows = request.target.platform.eq_ignore_ascii_case("Windows");
        let wide = request.target.code_mode == 64;
        let emulation = match (windows, wide) {
            (true, true) => "i386pep",
            (true, false) => "i386pe",
            (false, true) => "elf_x86_64",
            (false, false) => "elf_i386",
        };
        let entry = if windows && !wide { "_main" } else { "main" };
        let mut arguments: Vec<String> = ["-m", emulation, "-e", entry].map(String::from).to_vec();
        if windows {
            arguments.extend(["--subsystem", "console"].map(String::from));
            if !wide {
                // Linking straight to a DLL maps _ExitProcess@4 to ExitProcess; saying so silences ld's warning.
                arguments.push("--enable-stdcall-fixup".into());
            }
        }
        arguments.extend(["-o".to_string(), request.executable.clone()]);
        if let Some(map) = &request.map_file {
            arguments.push(format!("-Map={map}"));
        }
        arguments.extend(request.object_files.iter().cloned());
        if windows {
            if native_host::windows() {
                arguments.push(format!("-L{}", native_host::system_libraries(wide).display()));
            }
            arguments.push("-lkernel32".into());
        }
        let mut outputs = vec![request.executable.clone()];
        outputs.extend(request.map_file.clone());
        ToolInvocation {
            tool_id: "ld".into(),
            phase: BuildPhase::Link,
            host_kind: self.host(),
            arguments,
            response_file_name: None,
            response_file_contents: None,
            outputs,
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &GnuLinkerDiagnosticParser
    }

    fn host(&self) -> HostKind {
        native_host::kind()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idearm_domain::model::{TargetProfile, target_profiles};

    fn request(objects: &[&str], executable: &str, map: Option<&str>, target: TargetProfile) -> LinkRequest {
        LinkRequest {
            object_files: objects.iter().map(|object| object.to_string()).collect(),
            executable: executable.into(),
            map_file: map.map(String::from),
            debug_info: map.is_some(),
            target,
        }
    }

    fn has(arguments: &[String], argument: &str) -> bool {
        arguments.iter().any(|candidate| candidate == argument)
    }

    #[test]
    fn generates_gnu_linker_invocation() {
        let invocation = GnuLinkerAdapter.link(&request(
            &["obj/main.obj", "obj/utils.obj"],
            "bin/main.exe",
            Some("map/main.map"),
            target_profiles::win_pe64_console(),
        ));
        assert_eq!(invocation.tool_id, "ld");
        assert_eq!(invocation.phase, BuildPhase::Link);
        assert_eq!(invocation.outputs, ["bin/main.exe", "map/main.map"]);
        let arguments = invocation.arguments;
        assert_eq!(
            arguments[..6],
            ["-m", "i386pep", "-e", "main", "--subsystem", "console"]
        );
        assert_eq!(
            arguments[6..11],
            [
                "-o",
                "bin/main.exe",
                "-Map=map/main.map",
                "obj/main.obj",
                "obj/utils.obj"
            ]
        );
        // kernel32 is the only library a program is linked against.
        assert_eq!(arguments.last().unwrap(), "-lkernel32");
        assert_eq!(
            arguments.iter().filter(|argument| argument.starts_with("-l")).count(),
            1
        );
        assert_eq!(
            arguments.iter().any(|argument| argument.starts_with("-L")),
            cfg!(windows)
        );
    }

    #[test]
    fn thirty_two_bit_windows_programs_link_as_pe32_with_the_underscored_entry() {
        let arguments = GnuLinkerAdapter
            .link(&request(
                &["obj/main.obj"],
                "bin/main.exe",
                None,
                target_profiles::win_pe32_console(),
            ))
            .arguments;
        assert_eq!(arguments[..4], ["-m", "i386pe", "-e", "_main"]);
        assert!(has(&arguments, "--enable-stdcall-fixup"));
        assert!(has(&arguments, "-lkernel32"));
        if cfg!(windows) {
            let libraries = arguments.iter().find(|argument| argument.starts_with("-L")).unwrap();
            assert!(libraries.ends_with("SysWOW64"), "{libraries}");
        }
    }

    #[test]
    fn linux_programs_link_as_elf_without_windows_libraries() {
        let arguments = GnuLinkerAdapter
            .link(&request(
                &["obj/main.o"],
                "bin/main",
                None,
                target_profiles::linux_elf64(),
            ))
            .arguments;
        assert_eq!(
            arguments,
            ["-m", "elf_x86_64", "-e", "main", "-o", "bin/main", "obj/main.o"]
        );
    }
}
