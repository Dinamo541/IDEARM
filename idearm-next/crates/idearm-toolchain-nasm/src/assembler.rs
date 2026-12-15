//! Invokes the Netwide Assembler (NASM), which writes the object format the
//! target needs: `win64` or `win32` (COFF) for Windows, `elf64` or `elf32` for
//! Linux.
//!
//! A debug build for Windows is the exception: NASM can only attach CodeView to
//! COFF objects, and GDB does not read CodeView. The object is written as ELF
//! with DWARF instead; GNU ld reads ELF objects and links them into the same PE
//! program, whose DWARF lets GDB stop on source lines (verified with NASM 3.01,
//! ld 2.46, GDB 17.2).

use idearm_domain::build::{AssembleRequest, BuildPhase, ToolInvocation};
use idearm_domain::model::{HostKind, TargetProfile};
use idearm_domain::port::{AssemblerAdapter, DiagnosticParser};

use crate::diagnostics::NasmDiagnosticParser;
use crate::native_host;

#[derive(Debug, Clone, Copy, Default)]
pub struct NasmAssemblerAdapter;

impl AssemblerAdapter for NasmAssemblerAdapter {
    fn assemble(&self, request: &AssembleRequest) -> ToolInvocation {
        let format = format(&request.target, request.debug_info);
        let mut arguments = vec!["-f".to_string(), format.to_string()];
        if request.debug_info {
            arguments.extend(["-g", "-F", if format.starts_with("win") { "cv8" } else { "dwarf" }].map(String::from));
        }
        for include in &request.include_dirs {
            arguments.push(if include.ends_with('/') {
                format!("-I{include}")
            } else {
                format!("-I{include}/")
            });
        }
        if let Some(listing) = &request.listing_file {
            arguments.extend(["-l".to_string(), listing.clone()]);
        }
        arguments.extend(["-o".to_string(), request.object_file.clone(), request.source.clone()]);
        let mut outputs = vec![request.object_file.clone()];
        outputs.extend(request.listing_file.clone());
        ToolInvocation {
            tool_id: "nasm".into(),
            phase: BuildPhase::Assemble,
            host_kind: self.host(),
            arguments,
            response_file_name: None,
            response_file_contents: None,
            outputs,
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &NasmDiagnosticParser
    }

    fn host(&self) -> HostKind {
        native_host::kind()
    }
}

/// The NASM output format for a target.
fn format(target: &TargetProfile, debug_info: bool) -> &'static str {
    let linux = target.platform.eq_ignore_ascii_case("Linux");
    let wide = target.code_mode == 64;
    match (linux || debug_info, wide) {
        (true, true) => "elf64",
        (true, false) => "elf32",
        (false, true) => "win64",
        (false, false) => "win32",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idearm_domain::model::target_profiles;

    fn request(
        source: &str,
        object: &str,
        listing: Option<&str>,
        debug_info: bool,
        includes: &[&str],
        target: TargetProfile,
    ) -> AssembleRequest {
        AssembleRequest {
            source: source.into(),
            object_file: object.into(),
            listing_file: listing.map(String::from),
            debug_info,
            cpu: target.cpu_baseline.clone(),
            include_dirs: includes.iter().map(|folder| folder.to_string()).collect(),
            target,
        }
    }

    fn release_format(target: TargetProfile) -> String {
        let arguments = NasmAssemblerAdapter
            .assemble(&request("src/main.asm", "obj/main.obj", None, false, &[], target))
            .arguments;
        assert!(
            !arguments.contains(&"-g".to_string()),
            "A release build carries no debug information"
        );
        let flag = arguments.iter().position(|argument| argument == "-f").unwrap();
        arguments[flag + 1].clone()
    }

    /// The plan spells the project root `"."`, and the native runner works from the project folder.
    #[test]
    fn searches_the_project_root_and_every_other_folder_on_the_search_path() {
        let request = request(
            "main.asm",
            "obj/main.obj",
            None,
            false,
            &[".", "src", "inc/mac"],
            target_profiles::win_pe64_console(),
        );
        let arguments = NasmAssemblerAdapter.assemble(&request).arguments;
        assert_eq!(
            arguments,
            [
                "-f",
                "win64",
                "-I./",
                "-Isrc/",
                "-Iinc/mac/",
                "-o",
                "obj/main.obj",
                "main.asm"
            ]
        );
    }

    #[test]
    fn generates_nasm_win64_assemble_invocation() {
        let request = request(
            "src/main.asm",
            "obj/main.obj",
            Some("lst/main.lst"),
            true,
            &["include"],
            target_profiles::win_pe64_console(),
        );
        let invocation = NasmAssemblerAdapter.assemble(&request);
        assert_eq!(invocation.tool_id, "nasm");
        assert_eq!(invocation.phase, BuildPhase::Assemble);
        assert_eq!(
            invocation.host_kind,
            if cfg!(windows) {
                HostKind::Win64
            } else {
                HostKind::LinuxElf
            }
        );
        // A debug build for Windows is assembled as ELF/DWARF, the only debug format GDB reads.
        assert_eq!(
            invocation.arguments,
            [
                "-f",
                "elf64",
                "-g",
                "-F",
                "dwarf",
                "-Iinclude/",
                "-l",
                "lst/main.lst",
                "-o",
                "obj/main.obj",
                "src/main.asm"
            ]
        );
        assert_eq!(invocation.outputs, ["obj/main.obj", "lst/main.lst"]);
    }

    #[test]
    fn generates_nasm_elf64_assemble_invocation() {
        let request = request(
            "src/main.asm",
            "obj/main.o",
            None,
            true,
            &[],
            target_profiles::linux_elf64(),
        );
        let arguments = NasmAssemblerAdapter.assemble(&request).arguments;
        assert_eq!(arguments[..5], ["-f", "elf64", "-g", "-F", "dwarf"]);
    }

    #[test]
    fn the_object_format_follows_the_target_not_the_cpu() {
        // A Linux program must never be assembled as a Windows object, whatever its CPU baseline.
        assert_eq!(release_format(target_profiles::linux_elf64()), "elf64");
        assert_eq!(release_format(target_profiles::win_pe64_console()), "win64");
        assert_eq!(release_format(target_profiles::win_pe32_console()), "win32");
    }

    #[test]
    fn a_32_bit_debug_build_is_assembled_as_elf32() {
        let request = request(
            "src/main.asm",
            "obj/main.obj",
            None,
            true,
            &[],
            target_profiles::win_pe32_console(),
        );
        assert_eq!(NasmAssemblerAdapter.assemble(&request).arguments[..2], ["-f", "elf32"]);
    }
}
