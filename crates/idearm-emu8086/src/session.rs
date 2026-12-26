//! The built-in emulator as a domain [`DebugSession`].
//!
//! The session owns one worker thread, which runs the commands of the engine
//! ([`Emu8086Debugger`]) one at a time and reports how each ended. The methods of the session
//! never wait for the program: a command is queued, a pause or a stop raises a flag the running
//! program reads before its next instruction, and typed keys go straight to the keyboard.
//!
//! The registers, memory and the other queries read the machine while the program is stopped.
//! While it runs they answer what a session without that capability answers (zeroes, nothing),
//! instead of waiting for a program that may never stop.
//!
//! Events reach the sink from the worker thread, except the first `Paused`, which is reported
//! while the session is created. The sink may call back into the session.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use idearm_domain::CodedError;
use idearm_domain::debug::{
    Breakpoint, CallFrame, DebugCapability, DebugEvent, DisasmLine, MemoryAddressing, MemoryView, RegisterState,
    StackFrame,
};
use idearm_domain::execution::{ExitInfo, SessionState};
use idearm_domain::port::{DebugEventSink, DebugSession};

use crate::cpu::Cpu8086;
use crate::debugger::{DebugControl, Emu8086Debugger, EngineEvent, StopReason};
use crate::dos::{DosInterruptHandler, Keyboard};
use crate::loader::LoadedProgram;
use crate::source_map::SourceMap;

/// How long [`DebugSession::close`] waits for a stopped program to leave its last instruction.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

enum Command {
    Resume,
    StepInto,
    StepOver,
    StepOut,
    /// Keys were typed; a program waiting for the keyboard goes on.
    InputTyped,
    SetBreakpoints(Vec<Breakpoint>),
    Stop,
}

pub struct Emu8086DebugSession {
    shared: Arc<Shared>,
    commands: Sender<Command>,
    control: DebugControl,
    keyboard: Keyboard,
    worker: ThreadId,
}

struct Shared {
    engine: Mutex<Emu8086Debugger>,
    events: DebugEventSink,
    started: Instant,
    /// How the session ended; empty while the program can still run.
    exit: Mutex<Option<Result<ExitInfo, CodedError>>>,
    ended: Condvar,
}

impl Emu8086DebugSession {
    /// Loads an executable (MZ `.EXE`, or `.COM` when there is no MZ header) and stops on its
    /// entry point, which is reported with a `Paused` event before this returns.
    pub fn launch(
        image: &[u8],
        args: &[String],
        source_map: SourceMap,
        breakpoints: &[Breakpoint],
        events: DebugEventSink,
    ) -> Self {
        let engine = Emu8086Debugger::launch(image, args, source_map, breakpoints, forward_to(&events));
        Self::start(engine, events)
    }

    /// Debugs a machine that is already set up, stopped where its `CS:IP` point.
    pub fn new(
        cpu: Cpu8086,
        dos: DosInterruptHandler,
        program: LoadedProgram,
        source_map: SourceMap,
        breakpoints: &[Breakpoint],
        events: DebugEventSink,
    ) -> Self {
        let engine = Emu8086Debugger::new(cpu, dos, program, source_map, breakpoints, forward_to(&events));
        Self::start(engine, events)
    }

    fn start(engine: Emu8086Debugger, events: DebugEventSink) -> Self {
        let control = engine.control();
        let keyboard = engine.keyboard();
        let entry = paused_at(&engine);
        let shared = Arc::new(Shared {
            engine: Mutex::new(engine),
            events,
            started: Instant::now(),
            exit: Mutex::new(None),
            ended: Condvar::new(),
        });
        (shared.events)(entry);

        let (commands, queue) = mpsc::channel();
        let worker = {
            let shared = Arc::clone(&shared);
            thread::spawn(move || work(&shared, queue)).thread().id()
        };
        Self {
            shared,
            commands,
            control,
            keyboard,
            worker,
        }
    }

    fn send(&self, command: Command) {
        // The worker only goes away with the session, or after reporting that it broke.
        let _ = self.commands.send(command);
    }

    /// Reads the machine while the program is stopped; `None` while it runs.
    fn inspect<T>(&self, read: impl FnOnce(&Emu8086Debugger) -> T) -> Option<T> {
        match self.shared.engine.try_lock() {
            Ok(engine) => Some(read(&engine)),
            Err(TryLockError::Poisoned(broken)) => Some(read(&broken.into_inner())),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

impl DebugSession for Emu8086DebugSession {
    fn wait_exit(&self, timeout: Duration) -> Option<Result<ExitInfo, CodedError>> {
        let (exit, _) = self
            .shared
            .ended
            .wait_timeout_while(self.shared.exit(), timeout, |exit| exit.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        exit.clone()
    }

    /// A paused program is still `Running`: only its end changes the state.
    fn state(&self) -> SessionState {
        match &*self.shared.exit() {
            None => SessionState::Running,
            Some(Ok(exit)) if exit.was_stopped => SessionState::Stopped,
            Some(Ok(_)) => SessionState::Exited,
            Some(Err(_)) => SessionState::Failed,
        }
    }

    fn stop(&self) {
        // The flag ends a running program; the command ends a stopped one.
        self.control.request_stop();
        self.send(Command::Stop);
    }

    fn close(&self) -> Result<(), CodedError> {
        self.stop();
        // An event sink that closes the session runs on the worker, which cannot wait for itself.
        if thread::current().id() != self.worker {
            self.wait_exit(CLOSE_TIMEOUT);
        }
        Ok(())
    }

    fn capabilities(&self) -> HashSet<DebugCapability> {
        Emu8086Debugger::capabilities().iter().copied().collect()
    }

    fn resume(&self) {
        self.send(Command::Resume);
    }

    fn step_over(&self) {
        self.send(Command::StepOver);
    }

    fn step_into(&self) {
        self.send(Command::StepInto);
    }

    fn step_out(&self) {
        self.send(Command::StepOut);
    }

    /// Does nothing while the program is stopped, also when it is stopped on a keyboard read.
    fn pause(&self) {
        self.control.request_pause();
    }

    /// Takes effect when the program is stopped: at once if it is now, else on its next stop.
    fn set_breakpoints(&self, breakpoints: &[Breakpoint]) {
        self.send(Command::SetBreakpoints(breakpoints.to_vec()));
    }

    fn send_input(&self, text: &str) {
        self.keyboard.provide_input(text);
        self.send(Command::InputTyped);
    }

    fn instructions_executed(&self) -> u64 {
        self.inspect(Emu8086Debugger::instructions_executed).unwrap_or(0)
    }

    fn registers(&self) -> RegisterState {
        self.inspect(Emu8086Debugger::registers).unwrap_or_default()
    }

    /// A real-mode program addresses memory as `segment:offset`.
    fn memory_addressing(&self) -> MemoryAddressing {
        MemoryAddressing::Segmented
    }

    fn read_memory(&self, segment: u16, offset: u16, length: usize) -> MemoryView {
        self.inspect(|engine| engine.read_memory(segment, offset, length))
            .unwrap_or_else(|| MemoryView::segmented(segment, offset, vec![0; length]))
    }

    fn disassemble(&self, count: usize) -> Vec<DisasmLine> {
        self.inspect(|engine| engine.disassemble(count)).unwrap_or_default()
    }

    fn stack(&self, depth: usize) -> Vec<StackFrame> {
        self.inspect(|engine| engine.stack(depth)).unwrap_or_default()
    }

    fn call_stack(&self, depth: usize) -> Vec<CallFrame> {
        self.inspect(|engine| engine.call_stack(depth)).unwrap_or_default()
    }

    fn evaluate_variable(&self, file_path: &str, line: u32, byte_size: usize) -> Option<u64> {
        self.inspect(|engine| engine.evaluate_variable(file_path, line, byte_size))
            .flatten()
    }

    fn evaluate_expression(&self, expression: &str) -> Option<String> {
        self.inspect(|engine| engine.evaluate_expression(expression)).flatten()
    }
}

impl Drop for Emu8086DebugSession {
    /// A program left running would keep its thread busy for ever.
    fn drop(&mut self) {
        self.control.request_stop();
    }
}

impl Shared {
    fn engine(&self) -> MutexGuard<'_, Emu8086Debugger> {
        self.engine.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn exit(&self) -> MutexGuard<'_, Option<Result<ExitInfo, CodedError>>> {
        self.exit.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn has_ended(&self) -> bool {
        self.exit().is_some()
    }

    /// Records how the session ended and wakes whoever waits for it. The first end stays.
    fn end(&self, exit: Result<ExitInfo, CodedError>) {
        self.exit().get_or_insert(exit);
        self.ended.notify_all();
    }
}

/// The engine's console output and problems, as session events.
fn forward_to(events: &DebugEventSink) -> impl FnMut(EngineEvent) + Send + 'static {
    let events = Arc::clone(events);
    move |event| {
        events(match event {
            EngineEvent::Output(text) => DebugEvent::Output(text),
            EngineEvent::Problem(diagnostic) => DebugEvent::Problem(diagnostic),
        })
    }
}

/// Where the program is stopped. The file is empty and the line 0 when the listing does not
/// know the instruction.
fn paused_at(engine: &Emu8086Debugger) -> DebugEvent {
    let (file, line) = engine
        .location()
        .map(|location| (location.file, location.line))
        .unwrap_or_default();
    DebugEvent::Paused {
        file,
        line,
        registers: engine.registers(),
    }
}

/// Reports that the emulator itself broke if the worker thread dies of a panic, so nothing
/// waits for ever for a program that will never end.
struct ReportCrash<'a>(&'a Shared);

impl Drop for ReportCrash<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.end(Err(CodedError::new(
                "debug.emulator.crashed",
                "The 8086 emulator stopped unexpectedly.",
            )));
        }
    }
}

/// The worker thread: runs the queued commands until the session is dropped.
fn work(shared: &Shared, queue: Receiver<Command>) {
    let _report_crash = ReportCrash(shared);
    for command in queue {
        if shared.has_ended() {
            continue;
        }
        // A command that executes one instruction pauses again at once, so it reports no
        // `Resumed`: Step Into, and a Step Over of anything but a call or an interrupt.
        let runs_freely = match command {
            Command::Resume | Command::StepOut => true,
            Command::StepOver => shared.engine().is_at_call(),
            _ => false,
        };
        if runs_freely {
            (shared.events)(DebugEvent::Resumed);
        }

        // A stop to report, or the end of the session. It is reported after the machine is
        // released, so the sink can read it.
        let outcome = {
            let mut engine = shared.engine();
            let reason = match command {
                Command::Resume => engine.resume(),
                Command::StepInto => engine.step_into(),
                Command::StepOver => engine.step_over(),
                Command::StepOut => engine.step_out(),
                Command::Stop => engine.stop(),
                Command::InputTyped => {
                    // Keys typed while nothing waits for them stay on the keyboard, and an
                    // earlier wake-up may already have read these.
                    if !engine.is_waiting_for_input() || engine.keyboard().is_empty() {
                        continue;
                    }
                    engine.continue_after_input()
                }
                Command::SetBreakpoints(breakpoints) => {
                    engine.set_breakpoints(&breakpoints);
                    continue;
                }
            };
            let duration = shared.started.elapsed();
            match reason {
                StopReason::Paused => Ok(paused_at(&engine)),
                StopReason::WaitingForInput => Ok(DebugEvent::WaitingForInput),
                StopReason::Exited { exit_code, message } => Err(ExitInfo {
                    exit_code,
                    duration,
                    was_stopped: false,
                    interrupted: false,
                    message,
                }),
                StopReason::Stopped => Err(ExitInfo::stopped(duration)),
            }
        };

        match outcome {
            Ok(stop) => (shared.events)(stop),
            Err(exit) => {
                // The exit is known before the event announces it, as in the Java session.
                shared.end(Ok(exit.clone()));
                (shared.events)(if exit.was_stopped {
                    DebugEvent::Stopped
                } else {
                    DebugEvent::Exited(exit)
                });
            }
        }
    }
}
