//! Maps the domain types to the wire types of `idearm-contract`.

use std::path::Path;

use idearm_application as application;
use idearm_application::editor::{self, CompletionKind, HoverKind, OutlineKind};
use idearm_contract as wire;
use idearm_contract::events;
use idearm_domain::build::BuildStatus;
use idearm_domain::diagnostic::{Diagnostic, Location, Severity};
use idearm_domain::execution::ExitInfo;
use idearm_domain::files::entry_names;
use idearm_domain::model::{HostKind, RecentItem, RecentKind, ToolInstallation};
use idearm_domain::port::Deletion;
use idearm_domain::{CodedError, debug};
use idearm_language::index::SymbolKind;

pub fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A value as the contract carries the wide ones: upper-case hex without a prefix.
fn hex(value: u64) -> String {
    format!("{value:X}")
}

pub fn error(error: CodedError) -> wire::CommandError {
    wire::CommandError {
        code: error.code,
        message: error.message,
        arguments: error.arguments,
    }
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
        location: diagnostic.location.map(location),
        tool: diagnostic.tool,
        raw_line: diagnostic.raw_line,
        arguments: diagnostic.arguments,
    }
}

pub fn location(location: Location) -> wire::Location {
    wire::Location {
        path: location.path,
        line: location.line,
        column: location.column,
        length: location.length,
    }
}

pub fn diagnostics(diagnostics: Vec<Diagnostic>) -> Vec<wire::Diagnostic> {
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
        application::BuildEvent::Started { project, configuration } => events::BuildEvent::Started {
            project_root: path(&project),
            configuration,
        },
        application::BuildEvent::Output(text) => events::BuildEvent::Output { text },
        application::BuildEvent::DiagnosticsPublished(found) => events::BuildEvent::DiagnosticsPublished {
            diagnostics: diagnostics(found),
        },
        application::BuildEvent::Finished(result) => events::BuildEvent::Finished {
            result: build_result(result),
        },
    }
}

fn build_result(result: application::BuildResult) -> wire::BuildResult {
    wire::BuildResult {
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
    }
}

/// `None` for the event that only hands the session to the shell.
pub fn run_event(event: application::RunEvent) -> Option<events::RunEvent> {
    Some(match event {
        application::RunEvent::Started { project, environment } => events::RunEvent::Started {
            project_root: path(&project),
            environment,
        },
        application::RunEvent::Output(text) => events::RunEvent::Output { text },
        application::RunEvent::Built(result) => events::RunEvent::Built {
            result: build_result(result),
        },
        application::RunEvent::ProgramOutput(text) => events::RunEvent::ProgramOutput { text },
        application::RunEvent::Exited(exit) => events::RunEvent::Exited {
            exit_info: exit_info(exit),
        },
        application::RunEvent::SessionAttached(_) => return None,
    })
}

/// `None` for the event that only hands the session to the shell.
pub fn debug_event(event: debug::DebugEvent) -> Option<events::DebugEvent> {
    Some(match event {
        debug::DebugEvent::Started { project_root, debugger } => events::DebugEvent::Started {
            project_root: path(&project_root),
            debugger,
        },
        debug::DebugEvent::Paused {
            file,
            line,
            registers: state,
        } => events::DebugEvent::Paused {
            file,
            line,
            registers: registers(state),
        },
        debug::DebugEvent::Resumed => events::DebugEvent::Resumed,
        debug::DebugEvent::Output(text) => events::DebugEvent::Output { text },
        debug::DebugEvent::WaitingForInput => events::DebugEvent::WaitingForInput,
        debug::DebugEvent::Problem(problem) => events::DebugEvent::Problem {
            diagnostic: diagnostic(problem),
        },
        debug::DebugEvent::Stopped => events::DebugEvent::Stopped,
        debug::DebugEvent::Exited(exit) => events::DebugEvent::Exited {
            exit_info: exit_info(exit),
        },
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
        extended: state
            .extended
            .into_iter()
            .map(|(name, value)| wire::ExtendedRegister {
                name,
                value: hex(value),
            })
            .collect(),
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

pub fn memory_addressing(addressing: debug::MemoryAddressing) -> wire::MemoryAddressing {
    match addressing {
        debug::MemoryAddressing::Segmented => wire::MemoryAddressing::Segmented,
        debug::MemoryAddressing::Flat => wire::MemoryAddressing::Flat,
    }
}

pub fn memory(view: debug::MemoryView) -> wire::MemoryView {
    wire::MemoryView {
        segment: view.segment,
        offset: view.offset,
        address: view.address.map(hex),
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
    wire::DisasmLine {
        location: line.location,
        bytes: line.bytes,
        text: line.text,
        current: line.current,
    }
}

pub fn breakpoint(breakpoint: &debug::Breakpoint) -> wire::Breakpoint {
    wire::Breakpoint {
        path: breakpoint.path().to_string(),
        line: breakpoint.line(),
        enabled: breakpoint.enabled,
    }
}

// ---------------------------------------------------------------- editor

pub fn completion(item: editor::CompletionItem) -> wire::CompletionItem {
    let instruction = item.kind == CompletionKind::Instruction;
    wire::CompletionItem {
        label: item.label,
        insert_text: item.insert_text,
        detail: item.detail,
        documentation: item.documentation,
        kind: match item.kind {
            CompletionKind::Instruction => wire::CompletionKind::Instruction,
            CompletionKind::Register => wire::CompletionKind::Register,
            CompletionKind::Directive => wire::CompletionKind::Directive,
            CompletionKind::Procedure => wire::CompletionKind::Procedure,
            CompletionKind::Label => wire::CompletionKind::Label,
            CompletionKind::Variable => wire::CompletionKind::Variable,
            CompletionKind::Constant => wire::CompletionKind::Constant,
        },
        // Only an instruction has a CPU that introduced it.
        min_cpu: instruction.then(|| item.min_cpu.display_name().to_string()),
    }
}

pub fn hover(info: editor::HoverInfo) -> wire::HoverInfo {
    wire::HoverInfo {
        title: info.title,
        syntax: info.syntax,
        description: info.description,
        flags_table: info.flags_table,
        example: info.example,
        kind: match info.kind {
            HoverKind::Instruction => wire::HoverKind::Instruction,
            HoverKind::NumberConversion => wire::HoverKind::NumberConversion,
            HoverKind::SymbolInfo => wire::HoverKind::SymbolInfo,
            HoverKind::Diagnostic => wire::HoverKind::Diagnostic,
            HoverKind::Directive => wire::HoverKind::Directive,
            HoverKind::Register => wire::HoverKind::Register,
            HoverKind::Operator => wire::HoverKind::Operator,
            HoverKind::PredefinedSymbol => wire::HoverKind::PredefinedSymbol,
            HoverKind::Keyword => wire::HoverKind::Keyword,
            HoverKind::InterruptService => wire::HoverKind::InterruptService,
            HoverKind::Concept => wire::HoverKind::Concept,
        },
        // A literal is read as unsigned 64-bit, so a full mask is all Fs and not a negative number.
        number: info.number.map(|number| hex(number as u64)),
        symbol: info.symbol.map(|symbol| wire::SymbolFacts {
            name: symbol.name,
            kind: symbol_kind(symbol.kind).into(),
            file: symbol.file,
            line: symbol.line,
            live_value: symbol.live_value.map(|value| hex(value as u64)),
        }),
        knowledge_id: info.knowledge_id,
        secondary: info.secondary.map(|secondary| Box::new(hover(*secondary))),
    }
}

fn symbol_kind(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Procedure => "procedure",
        SymbolKind::Label => "label",
        SymbolKind::Variable => "variable",
        SymbolKind::Constant => "constant",
        SymbolKind::Segment => "segment",
        SymbolKind::Macro => "macro",
    }
}

pub fn outline_item(item: editor::OutlineItem) -> wire::OutlineItem {
    wire::OutlineItem {
        name: item.name,
        kind: match item.kind {
            OutlineKind::Segment => "segment",
            OutlineKind::Procedure => "procedure",
            OutlineKind::Label => "label",
        }
        .into(),
        line: item.line,
        column: item.column,
        end_line: item.end_line,
        children: item.children.into_iter().map(outline_item).collect(),
    }
}

// ---------------------------------------------------------------- recent items

pub fn recent_item(item: &RecentItem) -> wire::RecentItem {
    wire::RecentItem {
        kind: match item.kind() {
            RecentKind::Project => wire::RecentKind::Project,
            RecentKind::File => wire::RecentKind::File,
        },
        path: path(item.path()),
        name: item.name(),
    }
}

pub fn recent_kind(kind: wire::RecentKind) -> RecentKind {
    match kind {
        wire::RecentKind::Project => RecentKind::Project,
        wire::RecentKind::File => RecentKind::File,
    }
}

// ---------------------------------------------------------------- explorer

pub fn entry_kind(kind: wire::EntryKind) -> entry_names::Kind {
    match kind {
        wire::EntryKind::File => entry_names::Kind::File,
        wire::EntryKind::Folder => entry_names::Kind::Folder,
    }
}

/// Nothing for a name that is fine.
pub fn name_check(check: entry_names::Check) -> Option<wire::NameCheck> {
    let severity = match check.severity {
        entry_names::Severity::Ok => return None,
        entry_names::Severity::Info => wire::Severity::Info,
        entry_names::Severity::Warning => wire::Severity::Warning,
        entry_names::Severity::Error => wire::Severity::Error,
    };
    Some(wire::NameCheck {
        severity,
        code: check.code,
        arguments: check.arguments,
    })
}

pub fn deletion(deletion: Deletion) -> wire::Deletion {
    match deletion {
        Deletion::MovedToTrash => wire::Deletion::MovedToTrash,
        Deletion::DeletedPermanently => wire::Deletion::DeletedPermanently,
    }
}

// ---------------------------------------------------------------- tools

/// A tool under the role it fills. It is ready while its program and its companions are still there: a
/// registry entry can outlive the installation, and TLINK 7 does not start without the files beside it.
pub fn tool_status(role: &str, tool: &ToolInstallation) -> wire::ToolStatus {
    wire::ToolStatus {
        role: role.to_string(),
        tool_id: tool.tool_id.clone(),
        version: tool.version.clone(),
        host_kind: match tool.host_kind {
            HostKind::DosReal => "DOS_REAL",
            HostKind::DosDpmi => "DOS_DPMI",
            HostKind::Win32Console => "WIN32_CONSOLE",
            HostKind::Win64 => "WIN64",
            HostKind::LinuxElf => "LINUX_ELF",
        }
        .into(),
        path: path(&tool.executable),
        ready: tool.executable.is_file() && tool.companions.values().all(|companion| companion.exists()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_registers_keep_the_order_of_the_debugger() {
        let state = debug::RegisterState::from_extended([
            ("RIP".to_string(), 0x40_1000),
            ("RAX".to_string(), u64::MAX),
            ("EFLAGS".to_string(), 0x202),
        ]);

        let sent = registers(state);

        let names: Vec<&str> = sent.extended.iter().map(|register| register.name.as_str()).collect();
        assert_eq!(names, ["RIP", "RAX", "EFLAGS"]);
        assert_eq!(sent.extended[1].value, "FFFFFFFFFFFFFFFF");
        assert_eq!(sent.ax, 0xFFFF);
    }

    #[test]
    fn a_hover_carries_its_knowledge_entry_and_its_values_as_hex() {
        let number = editor::hover("0FFh", idearm_language::Language::English, None, None).unwrap();
        assert_eq!(hover(number).number.as_deref(), Some("FF"));

        let instruction = hover(editor::hover("mov", idearm_language::Language::English, None, None).unwrap());
        assert_eq!(instruction.kind, wire::HoverKind::Instruction);
        assert!(instruction.knowledge_id.is_some());
    }

    #[test]
    fn only_an_instruction_names_the_cpu_that_introduced_it() {
        let items = editor::complete_for_cpu("A", None, None);
        let sent: Vec<wire::CompletionItem> = items.into_iter().map(completion).collect();

        let of = |kind| sent.iter().find(|item| item.kind == kind).expect("offered");
        assert_eq!(of(wire::CompletionKind::Instruction).min_cpu.as_deref(), Some("8086"));
        assert_eq!(of(wire::CompletionKind::Register).min_cpu, None);
    }
}
