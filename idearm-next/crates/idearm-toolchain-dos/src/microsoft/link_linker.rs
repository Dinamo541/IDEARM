//! Translates a link request into a Microsoft LINK 5.31 response file for 16-bit
//! DOS MZ executables. LINK 5.31 is a 16-bit DOS binary executed inside DOSBox.
//!
//! The response file must end with a semicolon, or LINK prompts for the missing
//! answers and hangs. The planner only asks a provider for targets it declares,
//! so the request is always a DOS MZ program with at least one object.

use idearm_domain::build::{BuildPhase, LinkRequest, ToolInvocation};
use idearm_domain::model::HostKind;
use idearm_domain::port::{DiagnosticParser, LinkerAdapter};

use super::MasmLinkerDiagnosticParser;
use crate::dos_arguments::path;

#[derive(Debug, Clone, Copy, Default)]
pub struct MasmLinkerAdapter;

impl LinkerAdapter for MasmLinkerAdapter {
    fn link(&self, request: &LinkRequest) -> ToolInvocation {
        let mut outputs = vec![request.executable.clone()];
        let switches = format!(
            "/NOLOGO /ONERROR:NOEXE /BATCH{}",
            if request.debug_info { " /CO" } else { "" }
        );
        let objects: Vec<String> = request.object_files.iter().map(|object| path('C', object)).collect();
        let mut files = format!("{},{}", objects.join("+"), path('C', &request.executable));
        if let Some(map) = &request.map_file {
            files.push(',');
            files.push_str(&path('C', map));
            outputs.push(map.clone());
        }
        ToolInvocation {
            tool_id: "link".into(),
            phase: BuildPhase::Link,
            host_kind: self.host(),
            arguments: vec!["@C:\\link.rsp".into()],
            response_file_name: Some("link.rsp".into()),
            // The trailing semicolon accepts LINK's defaults and ends its prompts.
            response_file_contents: Some(format!("{switches} {files};")),
            outputs,
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &MasmLinkerDiagnosticParser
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

    fn request(objects: &[&str], executable: &str, map: Option<&str>, debug_info: bool) -> LinkRequest {
        LinkRequest {
            object_files: objects.iter().map(|object| object.to_string()).collect(),
            executable: executable.into(),
            map_file: map.map(String::from),
            debug_info,
            target: target_profiles::dos_exe_16(),
        }
    }

    #[test]
    fn links_single_object_file_ending_with_semicolon() {
        let invocation = MasmLinkerAdapter.link(&request(&["OBJ/MAIN.OBJ"], "BIN/MAIN.EXE", None, false));
        assert_eq!(invocation.tool_id, "link");
        assert_eq!(invocation.host_kind, HostKind::DosReal);
        assert_eq!(invocation.response_file_name.as_deref(), Some("link.rsp"));
        assert_eq!(invocation.arguments, ["@C:\\link.rsp"]);
        assert_eq!(invocation.outputs, ["BIN/MAIN.EXE"]);
        // The response file must end with a semicolon to prevent LINK from prompting.
        assert_eq!(
            invocation.response_file_contents.as_deref(),
            Some("/NOLOGO /ONERROR:NOEXE /BATCH C:\\OBJ\\MAIN.OBJ,C:\\BIN\\MAIN.EXE;")
        );
    }

    #[test]
    fn links_multiple_object_files_with_plus_separator() {
        let invocation = MasmLinkerAdapter.link(&request(
            &["OBJ/MAIN.OBJ", "OBJ/EXTRAS.OBJ", "OBJ/UTILS.OBJ"],
            "BIN/APP.EXE",
            Some("MAP/APP.MAP"),
            true,
        ));
        assert_eq!(invocation.outputs, ["BIN/APP.EXE", "MAP/APP.MAP"]);
        assert_eq!(
            invocation.response_file_contents.as_deref(),
            Some(
                "/NOLOGO /ONERROR:NOEXE /BATCH /CO \
                 C:\\OBJ\\MAIN.OBJ+C:\\OBJ\\EXTRAS.OBJ+C:\\OBJ\\UTILS.OBJ,C:\\BIN\\APP.EXE,C:\\MAP\\APP.MAP;"
            )
        );
    }

    #[test]
    fn provides_masm_linker_diagnostic_parser() {
        let diagnostics = MasmLinkerAdapter
            .diagnostics()
            .parse("LINK : warning L4021: no stack segment", &identity);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].tool, "link");
    }
}
