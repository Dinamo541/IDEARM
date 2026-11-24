//! Building, running and debugging. Each task works on its own thread and
//! reports through the event channels of `idearm-contract`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use idearm_application::{ManageBreakpoints, RunEvent, RunEventSink};
use idearm_contract::events::{self, TaskEvent};
use idearm_contract::{
    Breakpoint, CallFrame, CommandError, DebugCapability, DisasmLine, MemoryAddress, MemoryAddressing, MemoryView,
    RegisterState, StackFrame, TaskId,
};
use idearm_domain::build::CancellationToken;
use idearm_domain::debug::DebugEvent;
use idearm_domain::execution::{ExecutionSession, ExitInfo};
use idearm_domain::port::{DebugEventSink, DebugSession};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::{Backend, Shared, wire};

/// Bounds one whole build, as the command line does by default.
const BUILD_TIMEOUT: Duration = Duration::from_secs(60);

/// A running build, run or debug session.
#[derive(Clone)]
pub struct Task {
    project_root: String,
    cancellation: CancellationToken,
    run: Option<Arc<dyn ExecutionSession>>,
    debug: Option<Arc<dyn DebugSession>>,
}

impl Backend {
    /// Runs `work` on a new thread as a task that `stop_task` can cancel.
    fn spawn(
        self: &Arc<Self>,
        project_root: &str,
        work: impl FnOnce(&Arc<Backend>, u32, &CancellationToken) + Send + 'static,
    ) -> TaskId {
        let id = self.next_task.fetch_add(1, Ordering::Relaxed);
        let cancellation = CancellationToken::new();
        let task = Task { project_root: project_root.into(), cancellation: cancellation.clone(), run: None, debug: None };
        self.tasks().insert(id, task);
        let backend = Arc::clone(self);
        thread::spawn(move || {
            work(&backend, id, &cancellation);
            backend.tasks().remove(&id);
        });
        TaskId(id)
    }

    fn tasks(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<u32, Task>> {
        self.tasks.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn task(&self, task: TaskId) -> Result<Task, CommandError> {
        self.tasks().get(&task.0).cloned().ok_or_else(|| CommandError {
            code: "task.unknown".into(),
            message: format!("Task {} is not running.", task.0),
            arguments: vec![task.0.to_string()],
        })
    }

    fn debug_session(&self, task: TaskId) -> Result<Arc<dyn DebugSession>, CommandError> {
        self.task(task)?.debug.ok_or_else(|| CommandError {
            code: "task.not-debugging".into(),
            message: format!("Task {} has no debug session.", task.0),
            arguments: vec![task.0.to_string()],
        })
    }
}

fn emit<E: Serialize + Clone>(app: &AppHandle, channel: &str, task: u32, event: E) {
    // A window that is closing cannot receive it, and nothing is left to tell.
    let _ = app.emit(channel, TaskEvent { task: TaskId(task), event });
}

// ---------------------------------------------------------------- build and run

#[tauri::command]
pub fn build_project(app: AppHandle, backend: Shared<'_>, project_root: String, configuration: String) -> TaskId {
    let root = project_root.clone();
    backend.spawn(&project_root, move |backend, task, cancellation| {
        let builder = backend.services.build_project(BUILD_TIMEOUT).expect("the build timeout is positive");
        builder.execute(Path::new(&root), &configuration, cancellation, &|event| {
            emit(&app, events::BUILD_EVENT, task, wire::build_event(event));
        });
    })
}

#[tauri::command]
pub fn run_project(app: AppHandle, backend: Shared<'_>, project_root: String, configuration: String) -> TaskId {
    let root = project_root.clone();
    backend.spawn(&project_root, move |backend, task, cancellation| {
        let builder = backend.services.build_project(BUILD_TIMEOUT).expect("the build timeout is positive");
        let runner = backend.services.run_project(&builder);
        let exited = Arc::new(AtomicBool::new(false));
        let sink: RunEventSink = {
            let (app, backend, exited) = (app.clone(), Arc::clone(backend), Arc::clone(&exited));
            Arc::new(move |event| {
                if let RunEvent::SessionAttached(session) = &event
                    && let Some(running) = backend.tasks().get_mut(&task)
                {
                    running.run = Some(Arc::clone(session));
                }
                exited.fetch_or(matches!(event, RunEvent::Exited(_)), Ordering::SeqCst);
                if let Some(event) = wire::run_event(event) {
                    emit(&app, events::RUN_EVENT, task, event);
                }
            })
        };
        let result = runner.execute(Path::new(&root), &configuration, None, cancellation, &sink);
        // The contract has no event for a run that never started, so its problems go to the log
        // and the run ends with a failure code. TODO(wave-3): give the contract a failure event.
        if !exited.load(Ordering::SeqCst) {
            for diagnostic in result.diagnostics {
                emit(&app, events::RUN_EVENT, task, events::RunEvent::Output { text: format!("{}\n", diagnostic.message) });
            }
            let exit = result.exit_info.unwrap_or(ExitInfo {
                exit_code: 1,
                duration: Duration::ZERO,
                was_stopped: false,
                message: result.output,
            });
            emit(&app, events::RUN_EVENT, task, events::RunEvent::Exited { exit_info: wire::exit_info(exit) });
        }
    })
}

#[tauri::command]
pub fn stop_task(backend: Shared<'_>, task: TaskId) -> Result<(), CommandError> {
    backend.task(task)?.cancellation.cancel();
    Ok(())
}

#[tauri::command]
pub fn send_program_input(backend: Shared<'_>, task: TaskId, text: String) -> Result<(), CommandError> {
    let task = backend.task(task)?;
    if let Some(session) = task.debug {
        session.send_input(&text);
    } else if let Some(session) = task.run {
        session.send_input(&text);
    }
    Ok(())
}

// ---------------------------------------------------------------- debugging

/// The use case always debugs the `debug` configuration, so the one asked for is not used.
#[tauri::command]
pub fn debug_start(app: AppHandle, backend: Shared<'_>, project_root: String, configuration: String) -> TaskId {
    let _ = configuration;
    let root = project_root.clone();
    backend.spawn(&project_root, move |backend, task, cancellation| {
        let builder = backend.services.build_project(BUILD_TIMEOUT).expect("the build timeout is positive");
        let debugger = backend.services.debug_project(&builder);
        let ended = Arc::new(AtomicBool::new(false));
        let sink: DebugEventSink = {
            let (app, backend, ended) = (app.clone(), Arc::clone(backend), Arc::clone(&ended));
            Arc::new(move |event| {
                if let DebugEvent::SessionAttached(session) = &event
                    && let Some(running) = backend.tasks().get_mut(&task)
                {
                    running.debug = Some(Arc::clone(session));
                }
                ended.fetch_or(event.is_terminal(), Ordering::SeqCst);
                if let Some(event) = wire::debug_event(event) {
                    emit(&app, events::DEBUG_EVENT, task, event);
                }
            })
        };
        let result = debugger.execute(Path::new(&root), cancellation, &sink);
        // A session that never started sent no terminal event; its problems explain why.
        if !ended.load(Ordering::SeqCst) {
            for diagnostic in result.diagnostics {
                let event = events::DebugEvent::Problem { diagnostic: wire::diagnostic(diagnostic) };
                emit(&app, events::DEBUG_EVENT, task, event);
            }
            emit(&app, events::DEBUG_EVENT, task, events::DebugEvent::Stopped);
        }
    })
}

#[tauri::command]
pub fn debug_continue(backend: Shared<'_>, task: TaskId) -> Result<(), CommandError> {
    backend.debug_session(task).map(|session| session.resume())
}

#[tauri::command]
pub fn debug_step_into(backend: Shared<'_>, task: TaskId) -> Result<(), CommandError> {
    backend.debug_session(task).map(|session| session.step_into())
}

#[tauri::command]
pub fn debug_step_over(backend: Shared<'_>, task: TaskId) -> Result<(), CommandError> {
    backend.debug_session(task).map(|session| session.step_over())
}

#[tauri::command]
pub fn debug_step_out(backend: Shared<'_>, task: TaskId) -> Result<(), CommandError> {
    backend.debug_session(task).map(|session| session.step_out())
}

#[tauri::command]
pub fn debug_pause(backend: Shared<'_>, task: TaskId) -> Result<(), CommandError> {
    backend.debug_session(task).map(|session| session.pause())
}

#[tauri::command]
pub fn debug_capabilities(backend: Shared<'_>, task: TaskId) -> Result<Vec<DebugCapability>, CommandError> {
    Ok(backend.debug_session(task)?.capabilities().into_iter().map(wire::capability).collect())
}

/// A session whose registers have 32/64-bit names addresses memory flat, as the Java workbench decides it.
#[tauri::command]
pub fn debug_memory_addressing(backend: Shared<'_>, task: TaskId) -> Result<MemoryAddressing, CommandError> {
    let flat = !backend.debug_session(task)?.registers().extended.is_empty();
    Ok(if flat { MemoryAddressing::Flat } else { MemoryAddressing::Segmented })
}

#[tauri::command]
pub fn debug_registers(backend: Shared<'_>, task: TaskId) -> Result<RegisterState, CommandError> {
    Ok(wire::registers(backend.debug_session(task)?.registers()))
}

#[tauri::command]
pub fn debug_read_memory(
    backend: Shared<'_>,
    task: TaskId,
    address: MemoryAddress,
    length: usize,
) -> Result<MemoryView, CommandError> {
    let session = backend.debug_session(task)?;
    let view = match address {
        MemoryAddress::Segmented { segment, offset } => session.read_memory(segment, offset, length),
        MemoryAddress::Flat { address } => {
            let named = session.registers().extended_value(&address);
            let flat = named.or_else(|| u64::from_str_radix(&address, 16).ok()).ok_or_else(|| CommandError {
                code: "debug.memory.address.invalid".into(),
                message: format!("{address} is not an address or a register."),
                arguments: vec![address],
            })?;
            session.read_flat_memory(flat, length)
        }
    };
    Ok(wire::memory(view))
}

#[tauri::command]
pub fn debug_stack(backend: Shared<'_>, task: TaskId, depth: usize) -> Result<Vec<StackFrame>, CommandError> {
    Ok(backend.debug_session(task)?.stack(depth).into_iter().map(wire::stack_frame).collect())
}

#[tauri::command]
pub fn debug_call_stack(backend: Shared<'_>, task: TaskId) -> Result<Vec<CallFrame>, CommandError> {
    const DEPTH: usize = 64;
    Ok(backend.debug_session(task)?.call_stack(DEPTH).into_iter().map(wire::call_frame).collect())
}

#[tauri::command]
pub fn debug_disassemble(backend: Shared<'_>, task: TaskId, count: usize) -> Result<Vec<DisasmLine>, CommandError> {
    Ok(backend.debug_session(task)?.disassemble(count).into_iter().map(wire::disasm_line).collect())
}

#[tauri::command]
pub fn list_breakpoints(backend: Shared<'_>, project_root: String) -> Result<Vec<Breakpoint>, CommandError> {
    let breakpoints = ManageBreakpoints::new(&backend.services.breakpoints)
        .breakpoints(Path::new(&project_root))
        .map_err(wire::error)?;
    Ok(breakpoints.iter().map(wire::breakpoint).collect())
}

/// Returns the project's breakpoints after the change, and hands them to its running debug sessions.
#[tauri::command]
pub fn toggle_breakpoint(
    backend: Shared<'_>,
    project_root: String,
    path: String,
    line: u32,
) -> Result<Vec<Breakpoint>, CommandError> {
    let manager = ManageBreakpoints::new(&backend.services.breakpoints);
    let root = Path::new(&project_root);
    manager.toggle_breakpoint(root, &path, line).map_err(wire::error)?;
    let breakpoints = manager.breakpoints(root).map_err(wire::error)?;
    let sessions: Vec<_> =
        backend.tasks().values().filter(|task| task.project_root == project_root).filter_map(|task| task.debug.clone()).collect();
    for session in sessions {
        session.set_breakpoints(&breakpoints);
    }
    Ok(breakpoints.iter().map(wire::breakpoint).collect())
}
