//! Translates an assemble request into Microsoft ML 6.11 command arguments.
//!
//! ML 6.11 is a Win32 console program that also carries the DOSXNT DOS extender.
//! On Windows it runs natively (20-60 ms per file). Where the host cannot run
//! Win32 programs (Linux), it runs inside DOSBox like LINK, with its paths
//! written as DOS drive paths; spike S7 verified that mode with DOSBox 0.74-3.

use idearm_domain::build::{AssembleRequest, BuildPhase, ToolInvocation};
use idearm_domain::model::HostKind;
use idearm_domain::port::{AssemblerAdapter, DiagnosticParser};

use super::MasmDiagnosticParser;
use crate::dos_arguments::{directory, path};

#[derive(Debug, Clone, Copy, Default)]
pub struct MasmAssemblerAdapter {
    inside_dos: bool,
}

impl MasmAssemblerAdapter {
    /// The native Windows mode.
    pub fn native() -> Self {
        Self { inside_dos: false }
    }

    /// ML run by DOSBox, as on a host that cannot run Win32 programs.
    pub fn inside_dos() -> Self {
        Self { inside_dos: true }
    }
}

impl AssemblerAdapter for MasmAssemblerAdapter {
    fn assemble(&self, request: &AssembleRequest) -> ToolInvocation {
        let native = |logical: &str| logical.replace('/', "\\");
        let output = |logical: &str| {
            if self.inside_dos {
                path('C', logical)
            } else {
                native(logical)
            }
        };
        let mut outputs = vec![request.object_file.clone()];
        let mut arguments: Vec<String> = ["/c", "/nologo", "/W2"].map(String::from).to_vec();
        if request.debug_info {
            arguments.push("/Zi".into());
        }
        for include in &request.include_dirs {
            let folder = if self.inside_dos {
                directory('S', include)
            } else {
                native(include)
            };
            arguments.push(format!("/I{folder}"));
        }
        arguments.push(format!("/Fo{}", output(&request.object_file)));
        if let Some(listing) = &request.listing_file {
            arguments.push(format!("/Fl{}", output(listing)));
            outputs.push(listing.clone());
        }
        arguments.push(if self.inside_dos {
            path('S', &request.source)
        } else {
            native(&request.source)
        });
        ToolInvocation {
            tool_id: "ml".into(),
            phase: BuildPhase::Assemble,
            host_kind: self.host(),
            arguments,
            response_file_name: None,
            response_file_contents: None,
            outputs,
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &MasmDiagnosticParser
    }

    fn host(&self) -> HostKind {
        if self.inside_dos {
            HostKind::DosDpmi
        } else {
            HostKind::Win32Console
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::identity;
    use idearm_domain::model::target_profiles;

    fn request(
        source: &str,
        object: &str,
        listing: Option<&str>,
        debug_info: bool,
        includes: &[&str],
    ) -> AssembleRequest {
        AssembleRequest {
            source: source.into(),
            object_file: object.into(),
            listing_file: listing.map(String::from),
            debug_info,
            cpu: "8086".into(),
            include_dirs: includes.iter().map(|folder| folder.to_string()).collect(),
            target: target_profiles::dos_exe_16(),
        }
    }

    fn has(arguments: &[String], argument: &str) -> bool {
        arguments.iter().any(|candidate| candidate == argument)
    }

    #[test]
    fn assembles_release_without_debug_or_listing() {
        let invocation =
            MasmAssemblerAdapter::native().assemble(&request("src/MAIN.ASM", "OBJ/MAIN.OBJ", None, false, &[]));
        assert_eq!(invocation.tool_id, "ml");
        assert_eq!(invocation.host_kind, HostKind::Win32Console);
        assert_eq!(invocation.outputs, ["OBJ/MAIN.OBJ"]);
        assert_eq!(invocation.response_file_name, None);
        assert_eq!(
            invocation.arguments,
            ["/c", "/nologo", "/W2", "/FoOBJ\\MAIN.OBJ", "src\\MAIN.ASM"]
        );
    }

    #[test]
    fn assembles_debug_with_listing() {
        let invocation = MasmAssemblerAdapter::native().assemble(&request(
            "src/ENTRY.ASM",
            "OBJ/ENTRY.OBJ",
            Some("LST/ENTRY.LST"),
            true,
            &[],
        ));
        assert_eq!(invocation.host_kind, HostKind::Win32Console);
        assert_eq!(invocation.outputs, ["OBJ/ENTRY.OBJ", "LST/ENTRY.LST"]);
        for argument in ["/Zi", "/FoOBJ\\ENTRY.OBJ", "/FlLST\\ENTRY.LST", "src\\ENTRY.ASM"] {
            assert!(has(&invocation.arguments, argument), "{argument}");
        }
    }

    #[test]
    fn searches_every_include_folder_natively() {
        let arguments = MasmAssemblerAdapter::native()
            .assemble(&request(
                "src/MAIN.ASM",
                "OBJ/MAIN.OBJ",
                None,
                false,
                &["src", ".", "inc/mac"],
            ))
            .arguments;
        // Folders are spelled like the object and the source are, so the hybrid runner rewrites them the same way.
        for argument in ["/Isrc", "/I.", "/Iinc\\mac"] {
            assert!(has(&arguments, argument), "{argument}");
        }
    }

    #[test]
    fn searches_every_include_folder_on_the_staged_drive_inside_dosbox() {
        let adapter = MasmAssemblerAdapter::inside_dos();
        let invocation = adapter.assemble(&request("src/MAIN.ASM", "OBJ/MAIN.OBJ", None, false, &["src", "."]));
        assert_eq!(invocation.host_kind, HostKind::DosDpmi);
        for argument in ["/IS:\\SRC", "/IS:\\", "/FoC:\\OBJ\\MAIN.OBJ", "S:\\SRC\\MAIN.ASM"] {
            assert!(has(&invocation.arguments, argument), "{argument}");
        }
    }

    #[test]
    fn provides_masm_diagnostic_parser() {
        let diagnostics = MasmAssemblerAdapter::native()
            .diagnostics()
            .parse("MAIN.ASM(3): error A2008: syntax error : mov", &identity);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].tool, "ml");
    }
}
