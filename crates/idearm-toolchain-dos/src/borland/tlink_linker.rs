//! Turbo Link, executed inside DOSBox through a response file.
//!
//! The planner only asks a provider for targets it declares, so the request is
//! always a DOS MZ program with at least one object.

use idearm_domain::build::{BuildPhase, LinkRequest, ToolInvocation};
use idearm_domain::model::HostKind;
use idearm_domain::port::{DiagnosticParser, LinkerAdapter};

use super::TlinkDiagnosticParser;
use crate::dos_arguments::path;

#[derive(Debug, Clone, Copy, Default)]
pub struct TlinkLinkerAdapter;

impl LinkerAdapter for TlinkLinkerAdapter {
    fn link(&self, request: &LinkRequest) -> ToolInvocation {
        let mut outputs = vec![request.executable.clone()];
        let mut switches = String::from(if request.debug_info { "/v " } else { "" });
        let objects: Vec<String> = request.object_files.iter().map(|object| path('C', object)).collect();
        let mut files = format!("{},{}", objects.join(" "), path('C', &request.executable));
        if let Some(map) = &request.map_file {
            switches.push_str("/m ");
            files.push(',');
            files.push_str(&path('C', map));
            outputs.push(map.clone());
        }
        ToolInvocation {
            tool_id: "tlink".into(),
            phase: BuildPhase::Link,
            host_kind: self.host(),
            arguments: vec!["@C:\\link.rsp".into()],
            response_file_name: Some("link.rsp".into()),
            response_file_contents: Some(format!("{switches}{files}")),
            outputs,
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &TlinkDiagnosticParser
    }

    fn host(&self) -> HostKind {
        HostKind::DosReal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idearm_domain::model::target_profiles;

    fn request(objects: &[&str], map: Option<&str>, debug_info: bool) -> LinkRequest {
        LinkRequest {
            object_files: objects.iter().map(|object| object.to_string()).collect(),
            executable: "bin/MAIN.exe".into(),
            map_file: map.map(String::from),
            debug_info,
            target: target_profiles::dos_exe_16(),
        }
    }

    #[test]
    fn links_release_through_a_response_file() {
        let invocation = TlinkLinkerAdapter.link(&request(&["obj/MAIN.obj", "obj/UTIL.obj"], None, false));
        assert_eq!(invocation.tool_id, "tlink");
        assert_eq!(invocation.phase, BuildPhase::Link);
        assert_eq!(invocation.host_kind, HostKind::DosReal);
        assert_eq!(invocation.arguments, ["@C:\\link.rsp"]);
        assert_eq!(invocation.response_file_name.as_deref(), Some("link.rsp"));
        assert_eq!(
            invocation.response_file_contents.as_deref(),
            Some("C:\\OBJ\\MAIN.OBJ C:\\OBJ\\UTIL.OBJ,C:\\BIN\\MAIN.EXE")
        );
        assert_eq!(invocation.outputs, ["bin/MAIN.exe"]);
    }

    #[test]
    fn links_debug_with_a_map() {
        let invocation = TlinkLinkerAdapter.link(&request(&["obj/MAIN.obj"], Some("map/MAIN.map"), true));
        assert_eq!(
            invocation.response_file_contents.as_deref(),
            Some("/v /m C:\\OBJ\\MAIN.OBJ,C:\\BIN\\MAIN.EXE,C:\\MAP\\MAIN.MAP")
        );
        assert_eq!(invocation.outputs, ["bin/MAIN.exe", "map/MAIN.map"]);
    }
}
