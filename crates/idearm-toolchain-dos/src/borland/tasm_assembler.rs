//! Turbo Assembler 3.x/4.x, executed inside DOSBox. `/w2` enables every warning
//! (verified in Phase 0).

use idearm_domain::build::{AssembleRequest, BuildPhase, ToolInvocation};
use idearm_domain::model::HostKind;
use idearm_domain::port::{AssemblerAdapter, DiagnosticParser};

use super::TasmDiagnosticParser;
use crate::dos_arguments::{directory, path};

#[derive(Debug, Clone, Copy, Default)]
pub struct TasmAssemblerAdapter;

impl AssemblerAdapter for TasmAssemblerAdapter {
    fn assemble(&self, request: &AssembleRequest) -> ToolInvocation {
        let mut outputs = vec![request.object_file.clone()];
        let mut switches = String::from("/w2");
        if request.debug_info {
            switches.push_str(" /zi");
        }
        // TASM searches include directories given as /i<path>; staged sources and includes share drive S.
        for include in &request.include_dirs {
            switches.push_str(" /i");
            switches.push_str(&directory('S', include));
        }
        let mut files = format!("{},{}", path('S', &request.source), path('C', &request.object_file));
        if let Some(listing) = &request.listing_file {
            switches.push_str(" /l");
            files.push(',');
            files.push_str(&path('C', listing));
            outputs.push(listing.clone());
        }
        ToolInvocation {
            tool_id: "tasm".into(),
            phase: BuildPhase::Assemble,
            host_kind: self.host(),
            arguments: vec!["@C:\\asm.rsp".into()],
            response_file_name: Some("asm.rsp".into()),
            response_file_contents: Some(format!("{switches} {files}")),
            outputs,
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &TasmDiagnosticParser
    }

    fn host(&self) -> HostKind {
        HostKind::DosReal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::identity;
    use idearm_domain::model::target_profiles;

    fn request(source: &str, listing: Option<&str>, debug_info: bool, include_dirs: &[&str]) -> AssembleRequest {
        AssembleRequest {
            source: source.into(),
            object_file: "OBJ/MAIN.OBJ".into(),
            listing_file: listing.map(String::from),
            debug_info,
            cpu: "8086".into(),
            include_dirs: include_dirs.iter().map(|folder| folder.to_string()).collect(),
            target: target_profiles::dos_exe_16(),
        }
    }

    fn response(request: &AssembleRequest) -> String {
        TasmAssemblerAdapter.assemble(request).response_file_contents.unwrap()
    }

    #[test]
    fn assembles_release_through_a_response_file() {
        let invocation = TasmAssemblerAdapter.assemble(&request("src/MAIN.ASM", None, false, &[]));
        assert_eq!(invocation.tool_id, "tasm");
        assert_eq!(invocation.phase, BuildPhase::Assemble);
        assert_eq!(invocation.host_kind, HostKind::DosReal);
        assert_eq!(invocation.arguments, ["@C:\\asm.rsp"]);
        assert_eq!(invocation.response_file_name.as_deref(), Some("asm.rsp"));
        assert_eq!(
            invocation.response_file_contents.as_deref(),
            Some("/w2 S:\\SRC\\MAIN.ASM,C:\\OBJ\\MAIN.OBJ")
        );
        assert_eq!(invocation.outputs, ["OBJ/MAIN.OBJ"]);
    }

    #[test]
    fn assembles_debug_with_listing() {
        let invocation = TasmAssemblerAdapter.assemble(&request("src/MAIN.ASM", Some("LST/MAIN.LST"), true, &[]));
        assert_eq!(
            invocation.response_file_contents.as_deref(),
            Some("/w2 /zi /l S:\\SRC\\MAIN.ASM,C:\\OBJ\\MAIN.OBJ,C:\\LST\\MAIN.LST")
        );
        assert_eq!(invocation.outputs, ["OBJ/MAIN.OBJ", "LST/MAIN.LST"]);
    }

    #[test]
    fn searches_every_include_folder_on_the_staged_drive() {
        let response = response(&request("src/MAIN.ASM", None, false, &["src", "sprite"]));
        // TASM looks in the current directory, which is the output drive, so every folder must be named with /i.
        assert!(response.contains(" /iS:\\SRC "));
        assert!(response.contains(" /iS:\\SPRITE "));
    }

    #[test]
    fn the_project_root_is_searched_as_the_staged_drive_root() {
        let response = response(&request("MAIN.ASM", None, false, &["."]));
        assert_eq!(response, "/w2 /iS:\\ S:\\MAIN.ASM,C:\\OBJ\\MAIN.OBJ");
    }

    #[test]
    fn searches_nothing_when_no_folder_is_given() {
        assert!(!response(&request("src/MAIN.ASM", None, false, &[])).contains("/i"));
    }

    #[test]
    fn provides_tasm_diagnostic_parser() {
        let diagnostics = TasmAssemblerAdapter
            .diagnostics()
            .parse("**Error** S:\\A.ASM(3) Illegal instruction", &identity);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].tool, "tasm");
    }
}
