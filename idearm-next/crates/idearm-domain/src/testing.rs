//! Fakes shared by the unit tests of this crate.

use std::sync::Mutex;

use crate::CodedError;
use crate::build::{AssembleRequest, BuildPhase, LinkRequest, ToolInvocation};
use crate::diagnostic::Diagnostic;
use crate::model::{HostKind, Project, ResolvedToolchain, TargetSupport};
use crate::port::{AssemblerAdapter, DiagnosticParser, LinkerAdapter, ToolRegistry, ToolchainProvider};

/// A toolchain whose steps name their inputs, and which records what each assemble step was told to search.
pub struct FakeToolchain {
    id: String,
    supports: Vec<TargetSupport>,
    searched: Mutex<Vec<Vec<String>>>,
}

impl FakeToolchain {
    pub fn new(id: &str, supports: Vec<TargetSupport>) -> Self {
        Self {
            id: id.into(),
            supports,
            searched: Mutex::new(Vec::new()),
        }
    }

    pub fn borland() -> Self {
        Self::new("borland-tasm", vec![TargetSupport::new(16, "OMF", "MZ", "DOS")])
    }

    /// The include folders of every assemble request, in plan order.
    pub fn searched(&self) -> Vec<Vec<String>> {
        self.searched.lock().unwrap().clone()
    }
}

impl ToolchainProvider for FakeToolchain {
    fn id(&self) -> &str {
        &self.id
    }

    fn supports(&self) -> Vec<TargetSupport> {
        self.supports.clone()
    }

    fn assembler(&self) -> &dyn AssemblerAdapter {
        self
    }

    fn linker(&self) -> &dyn LinkerAdapter {
        self
    }

    fn resolve(&self, _project: &Project, _registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError> {
        Err(CodedError::new(
            "test.unused",
            "The planner never resolves installations.",
        ))
    }

    fn external_debugger(&self) -> Option<crate::debug::ExternalDebugger> {
        None
    }
}

impl AssemblerAdapter for FakeToolchain {
    fn assemble(&self, request: &AssembleRequest) -> ToolInvocation {
        self.searched.lock().unwrap().push(request.include_dirs.clone());
        ToolInvocation {
            tool_id: "tasm".into(),
            phase: BuildPhase::Assemble,
            host_kind: HostKind::DosReal,
            arguments: vec![request.source.clone()],
            response_file_name: None,
            response_file_contents: None,
            outputs: vec![request.object_file.clone()],
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        self
    }

    fn host(&self) -> HostKind {
        HostKind::DosReal
    }
}

impl LinkerAdapter for FakeToolchain {
    fn link(&self, request: &LinkRequest) -> ToolInvocation {
        ToolInvocation {
            tool_id: "tlink".into(),
            phase: BuildPhase::Link,
            host_kind: HostKind::DosReal,
            arguments: request.object_files.clone(),
            response_file_name: None,
            response_file_contents: None,
            outputs: vec![request.executable.clone()],
        }
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        self
    }

    fn host(&self) -> HostKind {
        HostKind::DosReal
    }
}

impl DiagnosticParser for FakeToolchain {
    fn parse(&self, _output: &str, _source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        Vec::new()
    }
}
