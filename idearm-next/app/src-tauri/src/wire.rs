//! Maps the domain types to the wire types of `idearm-contract`.

use std::path::Path;

use idearm_application as application;
use idearm_contract as wire;
use idearm_contract::events;
use idearm_domain::build::BuildStatus;
use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_domain::execution::ExitInfo;
use idearm_domain::{CodedError, debug};

pub fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn error(error: CodedError) -> wire::CommandError {
    wire::CommandError { code: error.code, message: error.message, arguments: error.arguments }
}

pub fn diagnostic(diagnostic: Diagnostic) -> wire::Diagnostic {
    wire::Diagnostic {
        severity: match diagnostic.severity {
            Severity::Info => wire::Severity::Info,
            Severity::Warning => wire::Severity::Warning,
            Severity::Error => wire::Severity::Error,
            Severity::Fatal => wire::Severity::Fatal,
        },
        code: diagnostic.code,
        message: diagnostic.message,
        location: diagnostic.location.map(|location| wire::Location {
            path: location.path,
            line: location.line,
            column: location.column,
            length: location.length,
        }),
        tool: diagnostic.tool,
        raw_line: diagnostic.raw_line,
        arguments: diagnostic.arguments,
    }
}

fn diagnostics(diagnostics: Vec<Diagnostic>) -> Vec<wire::Diagnostic> {
    diagnostics.into_iter().map(diagnostic).collect()
}

pub fn exit_info(exit: ExitInfo) -> wire::ExitInfo {
    wire::ExitInfo {
        exit_code: exit.exit_code,
        duration_ms: u32::try_from(exit.duration.as_millis()).unwrap_or(u32::MAX),
        was_stopped: exit.was_stopped,
        message: exit.message,
    }
}

pub fn build_event(event: application::BuildEvent) -> events::BuildEvent {
    match event {
        application::BuildEvent::Started { project, configuration } => {
            events::BuildEvent::Started { project_root: path(&project), configuration }
        }
        application::BuildEvent::Output(text) => events::BuildEvent::Output { text },
        application::BuildEvent::DiagnosticsPublished(found) => {
            events::BuildEvent::DiagnosticsPublished { diagnostics: diagnostics(found) }
        }
        application::BuildEvent::Finished(result) => events::BuildEvent::Finished {
            result: wire::BuildResult {
                status: match result.status {
                    BuildStatus::Succeeded => wire::BuildStatus::Succeeded,
                    BuildStatus::Failed => wire::BuildStatus::Failed,
                    BuildStatus::Cancelled => wire::BuildStatus::Cancelled,
                    BuildStatus::TimedOut => wire::BuildStatus::TimedOut,
                },
                configuration: result.configuration,
                diagnostics: diagnostics(result.diagnostics),
                artifacts: result.artifacts.iter().map(|artifact| path(artifact)).collect(),
                output: result.output,
            },
        },
    }
}

/// `None` for the event that only hands the session to the shell.
pub fn run_event(event: application::RunEvent) -> Option<events::RunEvent> {
    Some(match event {
        application::RunEvent::Started { project, environment } => {
            events::RunEvent::Started { project_root: path(&project), environment }
        }
        application::RunEvent::Output(text) => events::RunEvent::Output { text },
        application::RunEvent::ProgramOutput(text) => events::RunEvent::ProgramOutput { text },
        application::RunEvent::Exited(exit) => events::RunEvent::Exited { exit_info: exit_info(exit) },
        application::RunEvent::SessionAttached(_) => return None,
    })
}

/// `None` for the event that only hands the session to the shell.
pub fn debug_event(event: debug::DebugEvent) -> Option<events::DebugEvent> {
    Some(match event {
        debug::DebugEvent::Started { project_root, debugger } => {
            events::DebugEvent::Started { project_root: path(&project_root), debugger }
        }
        debug::DebugEvent::Paused { file, line, registers: state } => {
            events::DebugEvent::Paused { file, line, registers: registers(state) }
        }
        debug::DebugEvent::Resumed => events::DebugEvent::Resumed,
        debug::DebugEvent::Output(text) => events::DebugEvent::Output { text },
        debug::DebugEvent::WaitingForInput => events::DebugEvent::WaitingForInput,
        debug::DebugEvent::Problem(problem) => events::DebugEvent::Problem { diagnostic: diagnostic(problem) },
        debug::DebugEvent::Stopped => events::DebugEvent::Stopped,
        debug::DebugEvent::Exited(exit) => events::DebugEvent::Exited { exit_info: exit_info(exit) },
        debug::DebugEvent::SessionAttached(_) => return None,
    })
}

pub fn registers(state: debug::RegisterState) -> wire::RegisterState {
    wire::RegisterState {
        ax: state.ax,
        bx: state.bx,
        cx: state.cx,
        dx: state.dx,
        si: state.si,
        di: state.di,
        bp: state.bp,
        sp: state.sp,
        ip: state.ip,
        cs: state.cs,
        ds: state.ds,
        es: state.es,
        ss: state.ss,
        flags: state.flags,
        extended: state.extended.into_iter().map(|(name, value)| (name, format!("{value:X}"))).collect(),
    }
}

pub fn capability(capability: debug::DebugCapability) -> wire::DebugCapability {
    match capability {
        debug::DebugCapability::Step => wire::DebugCapability::Step,
        debug::DebugCapability::Pause => wire::DebugCapability::Pause,
        debug::DebugCapability::Breakpoints => wire::DebugCapability::Breakpoints,
        debug::DebugCapability::Registers => wire::DebugCapability::Registers,
        debug::DebugCapability::Memory => wire::DebugCapability::Memory,
        debug::DebugCapability::Watches => wire::DebugCapability::Watches,
        debug::DebugCapability::CallStack => wire::DebugCapability::CallStack,
        debug::DebugCapability::ProgramInput => wire::DebugCapability::ProgramInput,
        debug::DebugCapability::Disassembly => wire::DebugCapability::Disassembly,
    }
}

pub fn memory(view: debug::MemoryView) -> wire::MemoryView {
    wire::MemoryView {
        segment: view.segment,
        offset: view.offset,
        address: view.address.map(|address| format!("{address:X}")),
        bytes: view.bytes,
    }
}

pub fn stack_frame(frame: debug::StackFrame) -> wire::StackFrame {
    wire::StackFrame {
        offset_from_sp: frame.offset_from_sp,
        segment: frame.segment,
        offset: frame.offset,
        value: frame.value,
    }
}

pub fn call_frame(frame: debug::CallFrame) -> wire::CallFrame {
    wire::CallFrame {
        level: frame.level,
        address: frame.address,
        function: frame.function,
        file: frame.file,
        line: frame.line,
    }
}

pub fn disasm_line(line: debug::DisasmLine) -> wire::DisasmLine {
    wire::DisasmLine { location: line.location, bytes: line.bytes, text: line.text, current: line.current }
}

pub fn breakpoint(breakpoint: &debug::Breakpoint) -> wire::Breakpoint {
    wire::Breakpoint { path: breakpoint.path().to_string(), line: breakpoint.line(), enabled: breakpoint.enabled }
}
