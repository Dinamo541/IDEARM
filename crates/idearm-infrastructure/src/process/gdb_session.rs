//! A debug session for native 32-bit and 64-bit programs, driven by GDB through
//! its machine interface (GDB/MI, `mi3`) over GDB's standard input and output.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use idearm_domain::CodedError;
use idearm_domain::debug::{
    Breakpoint, CallFrame, DebugCapability, DebugEvent, DebugLaunchSpec, DisasmLine, MemoryAddressing, MemoryView,
    RegisterState,
};
use idearm_domain::execution::{ExitInfo, SessionState};
use idearm_domain::files::absolute_normalized;
use idearm_domain::port::{DebugEventSink, DebugSession};
use regex::{Captures, Regex};

use super::gdb_mi::{self, MiKind, MiRecord, MiValue};
use super::tree::{ProcessTree, wait_for};

const GENERAL_64: [&str; 24] = [
    "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "RBP", "RSP", "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15",
    "RIP", "EFLAGS", "CS", "SS", "DS", "ES", "FS", "GS",
];
const GENERAL_32: [&str; 16] = [
    "EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "EBP", "ESP", "EIP", "EFLAGS", "CS", "SS", "DS", "ES", "FS", "GS",
];
const EXEC_ARGUMENTS: &str = "-exec-arguments";
const NO_INPUT: &str = "< /dev/null";
/// The longest an x86 instruction can be, so a byte range is wide enough for the instructions asked for.
const MAX_INSTRUCTION_BYTES: usize = 15;
const SETUP_TIMEOUT: Duration = Duration::from_secs(2);
/// How long closing waits for the events already queued: a sink that never returns must not hold it.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);
/// Why a command failed when GDB was no longer there to answer it.
const GDB_ENDED: &str = "GDB has ended";
/// How long the launch waits for GDB to say whether the program started. A slower start goes on without it, so
/// the user can stop it.
const RUN_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a panel waits for GDB before it shows nothing.
const QUERY_TIMEOUT: Duration = Duration::from_millis(500);

fn pattern(expression: &str) -> Regex {
    Regex::new(expression).expect("a valid pattern")
}

static MEMORY_OPERAND: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^(?:(byte|word|dword|qword)\s*(?:ptr\s*)?)?\[(.+)\]$"));
static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z_.?@][A-Za-z0-9_.?@$]*"));
static NASM_HEX: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b([0-9][0-9A-Fa-f]*)[hH]\b"));

/// GDB itself, when the session owns it; tests drive a session through plain streams instead.
pub(crate) struct GdbProcess {
    pub(crate) child: Child,
    pub(crate) tree: Option<ProcessTree>,
}

/// Who waits for the answer to a command. A waiter that is dropped, or told
/// `None`, learns that GDB ended before answering.
enum Waiter {
    Reply(Sender<MiRecord>),
    Then(Box<dyn FnOnce(Option<MiRecord>) + Send>),
}

impl Waiter {
    fn answer(self, record: Option<MiRecord>) {
        match (self, record) {
            (Waiter::Reply(reply), Some(record)) => {
                let _ = reply.send(record);
            }
            (Waiter::Reply(_), None) => {}
            (Waiter::Then(then), record) => then(record),
        }
    }
}

enum EventMessage {
    Event(DebugEvent),
    /// Answered once every event before it was delivered.
    #[cfg(test)]
    Delivered(Sender<()>),
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct GdbProcessDebugSession {
    inner: Arc<Inner>,
    /// The thread that delivers the events; `None` when it could not start.
    events_thread: Option<ThreadId>,
    /// Never receives anything: it disconnects when the last event has been delivered.
    events_delivered: Mutex<Receiver<()>>,
}

struct Inner {
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    process: Mutex<Option<GdbProcess>>,
    started: Instant,
    exit: Mutex<Option<ExitInfo>>,
    exited: Condvar,
    tokens: AtomicU64,
    waiters: Mutex<HashMap<u64, Waiter>>,
    /// Register names in upper case, by the number GDB gives them.
    register_names: Mutex<BTreeMap<usize, String>>,
    /// The general-purpose registers the panel shows, as `-data-list-register-values` register numbers.
    general_register_numbers: Mutex<String>,
    wide: AtomicBool,
    paused: AtomicBool,
    state: Mutex<SessionState>,
    registers: Mutex<RegisterState>,
    instructions_executed: AtomicU64,
    closed: AtomicBool,
    /// Set by `stop`: the end of GDB's output that follows is expected.
    stopping: AtomicBool,
    /// Set when GDB's output ended: no command can be answered any more.
    gdb_ended: AtomicBool,
    /// Set while a pause is in flight, so the stop it causes is recognised and the program's thread selected.
    interrupt_requested: AtomicBool,
    /// The numbers GDB gave the breakpoints this session inserted, so they can be replaced.
    breakpoint_numbers: Mutex<BTreeSet<String>>,
    /// The breakpoints the user wants and GDB has not been given yet.
    pending_breakpoints: Mutex<Option<Vec<Breakpoint>>>,
    /// Delivers events in order, off the thread that reads GDB.
    events: Mutex<Option<Sender<EventMessage>>>,
    /// Wakes the thread that sends breakpoint changes, which wait for GDB's answers, off the caller's thread.
    breakpoint_work: Mutex<Option<Sender<()>>>,
}

impl GdbProcessDebugSession {
    /// Starts a session over GDB's streams: `commands` is GDB's input, `output` what it prints.
    pub(crate) fn start(
        commands: Box<dyn Write + Send>,
        output: Box<dyn Read + Send>,
        process: Option<GdbProcess>,
        sink: DebugEventSink,
        started: Instant,
    ) -> Self {
        let (events, event_queue) = mpsc::channel();
        let (breakpoint_work, breakpoint_queue) = mpsc::channel();
        let inner = Arc::new(Inner {
            writer: Mutex::new(Some(commands)),
            process: Mutex::new(process),
            started,
            exit: Mutex::new(None),
            exited: Condvar::new(),
            tokens: AtomicU64::new(1),
            waiters: Mutex::default(),
            register_names: Mutex::default(),
            general_register_numbers: Mutex::default(),
            wide: AtomicBool::new(true),
            paused: AtomicBool::new(false),
            state: Mutex::new(SessionState::Running),
            registers: Mutex::default(),
            instructions_executed: AtomicU64::new(0),
            closed: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
            gdb_ended: AtomicBool::new(false),
            interrupt_requested: AtomicBool::new(false),
            breakpoint_numbers: Mutex::default(),
            pending_breakpoints: Mutex::new(None),
            events: Mutex::new(Some(events)),
            breakpoint_work: Mutex::new(Some(breakpoint_work)),
        });
        let (delivering, events_delivered) = mpsc::channel();
        let events_thread = spawn("GdbMi-Events", move || {
            let _delivering: Sender<()> = delivering;
            deliver_events(&event_queue, &sink);
        });
        let reader = Arc::clone(&inner);
        spawn("GdbMi-Reader", move || reader.read_loop(output));
        let worker = Arc::clone(&inner);
        spawn("GdbMi-Breakpoints", move || {
            while breakpoint_queue.recv().is_ok() {
                worker.apply_pending_breakpoints();
            }
        });
        Self {
            inner,
            events_thread,
            events_delivered: Mutex::new(events_delivered),
        }
    }

    /// Configures GDB, loads the program, sets the breakpoints and starts it. When that fails the session is
    /// closed: the program never runs, and the IDE would wait for its end until the user pressed Stop. A GDB
    /// that ended meanwhile is the end of the session; one that is still there fails the launch, because
    /// nothing ended that could have an exit code.
    pub(crate) fn initialize(&self, spec: &DebugLaunchSpec) -> Result<(), CodedError> {
        let Err(reason) = self.inner.initialize(spec) else {
            return Ok(());
        };
        self.inner.emit(DebugEvent::Output(format!(
            "Failed initializing GDB session: {reason}\n"
        )));
        // The thread that reads GDB records how it ended, with its exit code. It may do so after the command
        // that failed because of that end, and closing first would lose the code.
        let ended = reason == GDB_ENDED && self.inner.wait_exit(SETUP_TIMEOUT).is_some();
        self.close()?;
        if ended {
            return Ok(());
        }
        Err(CodedError::new(
            "debug.gdb.start-failed",
            format!("GDB could not start the program: {reason}"),
        )
        .with_arguments([reason]))
    }

    /// Waits until every event emitted so far has been delivered.
    #[cfg(test)]
    fn await_events(&self) {
        let (delivered, wait) = mpsc::channel();
        if let Some(events) = locked(&self.inner.events).as_ref() {
            let _ = events.send(EventMessage::Delivered(delivered));
        }
        let _ = wait.recv_timeout(Duration::from_secs(5));
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> Option<ThreadId> {
    // A session whose threads cannot start never answers; its commands then time out.
    let thread = thread::Builder::new().name(name.into()).spawn(work).ok()?;
    Some(thread.thread().id())
}

fn deliver_events(queue: &Receiver<EventMessage>, sink: &DebugEventSink) {
    // The queue ends when the session is closed; events already emitted are still delivered.
    while let Ok(message) = queue.recv() {
        match message {
            EventMessage::Event(event) => sink(event),
            #[cfg(test)]
            EventMessage::Delivered(answer) => {
                let _ = answer.send(());
            }
        }
    }
}

/// A GDB/MI c-string: quoted, with backslashes and quotes escaped.
fn mi_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn has_line_break(text: &str) -> bool {
    text.contains(['\n', '\r'])
}

fn has_source_line(frame: Option<&MiValue>) -> bool {
    frame.is_some_and(|frame| frame.field("file").is_some() || frame.field("fullname").is_some())
}

/// Why GDB refused a command, in its own words; `None` when it accepted it.
fn refusal(answer: &MiRecord) -> Option<String> {
    let reason = || answer.text("msg").unwrap_or("GDB gave no reason").to_string();
    answer.class.eq_ignore_ascii_case("error").then(reason)
}

/// The source file and line of a frame; an empty file and line 0 when GDB knows neither.
fn source_position(frame: Option<&MiValue>) -> (String, u32) {
    let file = frame
        .and_then(|frame| frame.field("fullname").or_else(|| frame.field("file")))
        .unwrap_or("");
    let line = frame
        .and_then(|frame| frame.field("line"))
        .and_then(|line| line.parse().ok())
        .unwrap_or(0);
    (file.to_string(), line)
}

/// A number as GDB prints it: hexadecimal with `0x`, or decimal.
fn parse_number(text: &str) -> Option<u64> {
    let text = text.trim();
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse::<i64>().ok().map(|value| value as u64),
    }
}

fn parse_hex_bytes(hex: &str) -> Option<Vec<u8>> {
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Watches are written as in the Assembly source: `RAX`, `[RSP+8]`, `dword [count]`
/// or a label. GDB wants `$rax`, a typed dereference, and an address for a label,
/// since NASM labels carry no type. Anything else is passed to GDB unchanged.
fn to_gdb_expression(expression: &str, registers: &HashSet<String>, wide: bool) -> String {
    let text = expression.trim();
    if let Some(memory) = MEMORY_OPERAND.captures(text) {
        let default_size = if wide { "qword" } else { "dword" };
        let size = memory.get(1).map_or(default_size, |size| size.as_str()).to_lowercase();
        let pointee = match size.as_str() {
            "byte" => "unsigned char",
            "word" => "unsigned short",
            "dword" => "unsigned int",
            _ => "unsigned long long",
        };
        return format!("*({pointee} *)({})", operand(&memory[2], registers));
    }
    // Parentheses, casts, $ and quotes mean the user already wrote GDB syntax.
    if text.chars().any(|c| "()$&*\"'".contains(c)) {
        return text.to_string();
    }
    operand(text, registers)
}

fn operand(text: &str, registers: &HashSet<String>) -> String {
    let hex = NASM_HEX.replace_all(text, "0x${1}");
    let translated = NAME.replace_all(&hex, |found: &Captures| {
        let word = &found[0];
        let before = found
            .get(0)
            .and_then(|word| hex[..word.start()].chars().next_back())
            .unwrap_or(' ');
        if before.is_ascii_digit() || before == '$' {
            // The x of 0x10, or a register already written as $rax.
            word.to_string()
        } else if registers.contains(&word.to_uppercase()) {
            format!("${}", word.to_lowercase())
        } else {
            // A label stands for its address, as in NASM.
            format!("((unsigned long long)&{word})")
        }
    });
    translated.into_owned()
}

/// Whole numbers are also shown in hex, the base Assembly programs are read in.
fn with_hex(value: &str) -> String {
    let text = value.trim();
    match text.parse::<u64>() {
        Ok(number) if text.chars().all(|c| c.is_ascii_digit()) => format!("{text} (0x{number:X})"),
        _ => text.to_string(),
    }
}

impl Inner {
    fn emit(&self, event: DebugEvent) {
        if let Some(events) = locked(&self.events).as_ref() {
            let _ = events.send(EventMessage::Event(event));
        }
    }

    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// Records how the session ended, once: whatever ended it first is what stays.
    fn finish(&self, exit: ExitInfo) {
        locked(&self.exit).get_or_insert(exit);
        self.exited.notify_all();
    }

    /// Records the exit of a program that ended by itself and queues its last events as one step: whoever
    /// `wait_exit` wakes may close the session, which drops every event not queued yet, and whoever gets
    /// `Exited` may ask for the exit at once.
    fn finish_with_events(&self, exit: ExitInfo) {
        let mut recorded = locked(&self.exit);
        recorded.get_or_insert_with(|| exit.clone());
        self.emit(DebugEvent::Exited(exit));
        self.emit(DebugEvent::Stopped);
        drop(recorded);
        self.exited.notify_all();
    }

    fn wait_exit(&self, timeout: Duration) -> Option<ExitInfo> {
        let (exit, _) = self
            .exited
            .wait_timeout_while(locked(&self.exit), timeout, |exit| exit.is_none())
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        exit.clone()
    }

    fn set_state(&self, state: SessionState) {
        *locked(&self.state) = state;
    }

    /// Sends a command under a new token and registers who waits for its answer.
    fn send_to(&self, command: &str, waiter: Waiter) {
        let token = self.tokens.fetch_add(1, Ordering::SeqCst);
        locked(&self.waiters).insert(token, waiter);
        let written = match locked(&self.writer).as_mut() {
            Some(writer) => writer
                .write_all(format!("{token}{command}\n").as_bytes())
                .and_then(|()| writer.flush()),
            None => Err(std::io::ErrorKind::BrokenPipe.into()),
        };
        // Checked after the command is registered, so a command sent as GDB ends is failed here or by the reader.
        if written.is_err() || self.gdb_ended.load(Ordering::SeqCst) {
            let unanswered = locked(&self.waiters).remove(&token);
            if let Some(waiter) = unanswered {
                waiter.answer(None);
            }
        }
    }

    fn send(&self, command: &str) -> Receiver<MiRecord> {
        let (reply, answer) = mpsc::channel();
        self.send_to(command, Waiter::Reply(reply));
        answer
    }

    /// Sends a command and runs `then` with its answer, on the thread that reads
    /// GDB; `None` when GDB ended before answering.
    fn send_then(&self, command: &str, then: impl FnOnce(Option<MiRecord>) + Send + 'static) {
        self.send_to(command, Waiter::Then(Box::new(then)));
    }

    /// Sends a command and waits for its answer.
    fn request(&self, command: &str, timeout: Duration) -> Result<MiRecord, &'static str> {
        self.send(command)
            .recv_timeout(timeout)
            .map_err(|failure| match failure {
                RecvTimeoutError::Timeout => "GDB did not answer in time",
                RecvTimeoutError::Disconnected => GDB_ENDED,
            })
    }

    /// A setting GDB refuses does not stop the launch; a program it cannot load or run does.
    fn initialize(self: &Arc<Self>, spec: &DebugLaunchSpec) -> Result<(), String> {
        self.request("-gdb-set pagination off", SETUP_TIMEOUT)?;
        // Asynchronous mode is what makes Pause possible: in GDB's default synchronous mode
        // "-exec-interrupt" gets no reply at all while the program runs, because GDB waits for the
        // target and never reads the command (spike S9, GDB 17.2 on Windows).
        self.request("-gdb-set mi-async on", SETUP_TIMEOUT)?;
        if cfg!(windows) {
            // The program gets its own console window, as in Run: GDB's pipes carry MI, not the program's text.
            self.request("-gdb-set new-console on", SETUP_TIMEOUT)?;
        }

        let executable = absolute_normalized(&spec.executable)
            .to_string_lossy()
            .replace('\\', "/");
        let loaded = self.request(
            &format!("-file-exec-and-symbols \"{executable}\""),
            Duration::from_secs(5),
        )?;
        if let Some(reason) = refusal(&loaded) {
            return Err(reason);
        }

        // Each argument is a quoted MI string, so one with spaces stays one argument. A line break
        // would start a new MI command, so such arguments are never sent.
        let mut arguments = String::from(EXEC_ARGUMENTS);
        if !spec.args.iter().any(|argument| has_line_break(argument)) {
            for argument in &spec.args {
                let quoted = if argument.contains(' ') {
                    format!("\"{argument}\"")
                } else {
                    argument.clone()
                };
                arguments.push_str(&format!(" {}", mi_string(&quoted)));
            }
        }
        if !cfg!(windows) {
            // Outside Windows the program would share GDB's input, which carries the IDE's commands:
            // a program reading the keyboard would swallow them and the session would hang. It reads
            // an empty input instead; GDB starts it through a shell, which applies the redirection.
            arguments.push_str(&format!(" {NO_INPUT}"));
        }
        if arguments.len() > EXEC_ARGUMENTS.len() {
            self.request(&arguments, SETUP_TIMEOUT)?;
        }

        let names = self.request("-data-list-register-names", Duration::from_secs(3))?;
        if let Some(list) = names.list("register-names").filter(|_| names.is_done()) {
            let mut register_names = locked(&self.register_names);
            for (number, name) in list.iter().enumerate() {
                if let Some(name) = name.as_str().filter(|name| !name.trim().is_empty()) {
                    register_names.insert(number, name.to_uppercase());
                }
            }
        }
        self.select_general_registers();

        let mut any_enabled = false;
        for breakpoint in spec.breakpoints.iter().filter(|breakpoint| breakpoint.enabled) {
            any_enabled = true;
            self.insert_breakpoint(breakpoint);
        }
        // Without breakpoints, stop at the entry label; 32-bit Windows programs spell it _main.
        if !any_enabled
            && !self.request("-break-insert -t main", SETUP_TIMEOUT)?.is_done()
            && !self.request("-break-insert -t _main", SETUP_TIMEOUT)?.is_done()
        {
            self.emit(DebugEvent::Output(
                "The program will not stop at its start: GDB found neither main nor _main in it.\n".into(),
            ));
        }
        self.run()
    }

    /// Starts the program and waits for GDB's answer, which comes once the program was created. The events that
    /// come before it are delivered meanwhile.
    fn run(self: &Arc<Self>) -> Result<(), String> {
        // Without a buffer an answer is either taken here or handed back to the closure, never lost in between.
        let (reply, answer) = mpsc::sync_channel(0);
        let session = Arc::clone(self);
        self.send_then("-exec-run", move |record| {
            // GDB ended. That may be noticed here, on the launching thread, before it waits for an answer: only
            // dropping `reply` tells it without blocking.
            let Some(record) = record else {
                return;
            };
            let refused = refusal(&record);
            if let Err(mpsc::SendError(Some(reason))) = reply.send(refused) {
                session.end_refused_run(&reason);
            }
        });
        // No answer yet, or GDB ended, which the thread that reads GDB records as the end of the session.
        match answer.recv_timeout(RUN_TIMEOUT) {
            Ok(Some(reason)) => Err(reason),
            Ok(None) | Err(_) => Ok(()),
        }
    }

    /// GDB refused to run the program after the launch had stopped waiting. Nothing ran, so the session ends as
    /// stopped: any exit code would be taken for the program's.
    fn end_refused_run(&self, reason: &str) {
        if self.stopping.load(Ordering::SeqCst) {
            return;
        }
        self.emit(DebugEvent::Output(format!(
            "GDB could not start the program: {reason}\n"
        )));
        self.set_state(SessionState::Stopped);
        self.finish(ExitInfo::stopped(self.elapsed()));
    }

    /// GDB also lists FPU, vector and pseudo registers (AL, R10D...); the panel
    /// shows the general-purpose ones.
    fn select_general_registers(&self) {
        let names = locked(&self.register_names);
        let wide = names.values().any(|name| name == "RAX");
        self.wide.store(wide, Ordering::SeqCst);
        let general: &[&str] = if wide { &GENERAL_64 } else { &GENERAL_32 };
        let numbers: Vec<String> = general
            .iter()
            .flat_map(|wanted| names.iter().filter(move |(_, name)| name == wanted))
            .map(|(number, _)| number.to_string())
            .collect();
        *locked(&self.general_register_numbers) = numbers.join(" ");
    }

    /// Inserts one breakpoint and remembers its number, so it can be replaced later.
    /// The location is quoted as one MI string, `"src/my file.asm:12"` (verified
    /// with GDB 17.2); unquoted, a space split the location and the breakpoint was
    /// never set.
    fn insert_breakpoint(&self, breakpoint: &Breakpoint) {
        let target = format!("{}:{}", breakpoint.path(), breakpoint.line());
        if has_line_break(&target) {
            return;
        }
        let why_not = match self.request(&format!("-break-insert {}", mi_string(&target)), SETUP_TIMEOUT) {
            Ok(inserted) if inserted.is_done() => {
                if let Some(number) = inserted.tuple("bkpt").and_then(|bkpt| bkpt.field("number")) {
                    locked(&self.breakpoint_numbers).insert(number.to_string());
                }
                return;
            }
            Ok(_) => "the line has no code, or the program was built without debug information.",
            Err(reason) => reason,
        };
        self.emit(DebugEvent::Output(format!(
            "Breakpoint {target} could not be set: {why_not}\n"
        )));
    }

    /// Gives GDB the breakpoints the user wants. GDB only accepts this while the
    /// program is stopped, so a set changed while it runs stays pending until the
    /// next stop.
    fn apply_pending_breakpoints(&self) {
        if self.closed.load(Ordering::SeqCst) || !self.paused.load(Ordering::SeqCst) {
            return;
        }
        let Some(wanted) = locked(&self.pending_breakpoints).take() else {
            return;
        };
        let replaced: Vec<String> = std::mem::take(&mut *locked(&self.breakpoint_numbers))
            .into_iter()
            .collect();
        if !replaced.is_empty() {
            drop(self.send(&format!("-break-delete {}", replaced.join(" "))));
        }
        for breakpoint in wanted.iter().filter(|breakpoint| breakpoint.enabled) {
            self.insert_breakpoint(breakpoint);
        }
    }

    fn request_breakpoint_update(&self) {
        if let Some(work) = locked(&self.breakpoint_work).as_ref() {
            let _ = work.send(());
        }
    }

    fn read_loop(self: Arc<Self>, output: Box<dyn Read + Send>) {
        let mut reader = BufReader::new(output);
        let mut line = Vec::new();
        while !self.closed.load(Ordering::SeqCst) {
            line.clear();
            if !matches!(reader.read_until(b'\n', &mut line), Ok(1..)) {
                break;
            }
            if let Some(record) = gdb_mi::parse(&String::from_utf8_lossy(&line)) {
                self.handle_record(record);
            }
        }
        // GDB's output ended. Commands still waiting for an answer will never get one.
        self.gdb_ended.store(true, Ordering::SeqCst);
        let unanswered: Vec<Waiter> = locked(&self.waiters).drain().map(|(_, waiter)| waiter).collect();
        for waiter in unanswered {
            waiter.answer(None);
        }
        if self.closed.load(Ordering::SeqCst) || self.stopping.load(Ordering::SeqCst) {
            self.finish(ExitInfo::stopped(self.elapsed()));
        } else if locked(&self.exit).is_none() {
            // Nobody closed the session: GDB itself ended or crashed while the program was being debugged.
            self.set_state(SessionState::Exited);
            self.paused.store(false, Ordering::SeqCst);
            // The exit code is GDB's own, not the program's, so it is not reported as how the program ended.
            let code = self.own_exit_code().unwrap_or(1);
            let message = format!("GDB ended before the program finished; GDB's own exit code was {code}");
            self.finish(ExitInfo::interrupted(code, self.elapsed(), message));
        }
    }

    /// The exit code of GDB once its output ended, waiting a moment for the process to be gone. `None`
    /// for a session without a process of its own and for a GDB that is still there.
    fn own_exit_code(&self) -> Option<i32> {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            let status = locked(&self.process).as_mut()?.child.try_wait().ok()?;
            match status {
                Some(status) => return status.code(),
                None if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
                None => return None,
            }
        }
    }

    fn handle_record(self: &Arc<Self>, record: MiRecord) {
        let waiter = record.token.and_then(|token| locked(&self.waiters).remove(&token));
        if let Some(waiter) = waiter {
            waiter.answer(Some(record.clone()));
        }
        match record.kind {
            // A line that is not MI is the program's own output: outside Windows the program has no
            // console window of its own and writes to the terminal GDB shares with it.
            MiKind::Unknown if record.token.is_none() && !record.raw.trim().is_empty() => {
                self.emit(DebugEvent::Output(format!("{}\n", record.raw)));
            }
            MiKind::ConsoleStream | MiKind::TargetStream if !record.stream_message.is_empty() => {
                self.emit(DebugEvent::Output(record.stream_message));
            }
            MiKind::ExecAsync if record.is_stopped() => self.handle_stop(record),
            MiKind::ExecAsync if record.is_running() => {
                self.paused.store(false, Ordering::SeqCst);
                self.set_state(SessionState::Running);
                self.emit(DebugEvent::Resumed);
            }
            _ => {}
        }
    }

    fn handle_stop(self: &Arc<Self>, record: MiRecord) {
        let reason = record.text("reason").unwrap_or("").to_lowercase();
        if !matches!(reason.as_str(), "exited-normally" | "exited" | "exited-signalled") {
            self.paused.store(true, Ordering::SeqCst);
            self.instructions_executed.fetch_add(1, Ordering::SeqCst);
            if locked(&self.pending_breakpoints).is_some() {
                self.request_breakpoint_update();
            }
            self.refresh_registers_and_notify(record.tuple("frame").cloned());
            return;
        }
        self.paused.store(false, Ordering::SeqCst);
        // GDB/MI prints the exit code in octal.
        let code = match record.text("exit-code").map(str::trim).filter(|code| !code.is_empty()) {
            Some(code) => i32::from_str_radix(code, 8).unwrap_or(1),
            None => 0,
        };
        // A program that ends with a non-zero code still ended by itself; only Stop means stopped.
        self.set_state(SessionState::Exited);
        let exit = match code {
            0 => ExitInfo::success(self.elapsed()),
            code => ExitInfo::error(code, self.elapsed(), format!("Process exited with code {code}")),
        };
        self.finish_with_events(exit);
    }

    /// After a stop, reports where the program is and what its registers hold.
    ///
    /// An interrupt is served on Windows by a thread the operating system injects,
    /// which stands in `ntdll!DbgBreakPoint` with no source line (spike S9).
    /// Reporting that frame would mark no editor line and show a foreign thread's
    /// registers, so the program's own thread is selected first.
    fn refresh_registers_and_notify(self: &Arc<Self>, frame: Option<MiValue>) {
        if self.interrupt_requested.swap(false, Ordering::SeqCst) && !has_source_line(frame.as_ref()) {
            let session = Arc::clone(self);
            self.select_program_thread(move |program_frame| session.report_stop(program_frame.or(frame)));
            return;
        }
        self.report_stop(frame);
    }

    /// Selects the first thread that stands in the program's own code and hands
    /// its frame to `then`, or `None` when no such thread is listed.
    fn select_program_thread(self: &Arc<Self>, then: impl FnOnce(Option<MiValue>) + Send + 'static) {
        let session = Arc::clone(self);
        self.send_then("-thread-info", move |info| {
            let threads = info
                .as_ref()
                .filter(|info| info.is_done())
                .and_then(|info| info.list("threads"));
            let own = threads.into_iter().flatten().find_map(|thread| {
                let frame = thread
                    .as_tuple()?
                    .get("frame")
                    .filter(|frame| has_source_line(Some(*frame)))?;
                Some((thread.field("id")?.to_string(), frame.clone()))
            });
            match own {
                Some((id, frame)) => {
                    session.send_then(&format!("-thread-select {id}"), move |selected| {
                        then(selected.map(|_| frame))
                    });
                }
                None => then(None),
            }
        });
    }

    fn report_stop(self: &Arc<Self>, frame: Option<MiValue>) {
        let numbers = locked(&self.general_register_numbers).clone();
        let separator = if numbers.is_empty() { "" } else { " " };
        let session = Arc::clone(self);
        self.send_then(
            &format!("-data-list-register-values x{separator}{numbers}"),
            move |result| {
                // GDB ended before answering: its end is reported instead of this stop.
                let Some(result) = result else {
                    return;
                };
                if let Some(values) = result.list("register-values").filter(|_| result.is_done()) {
                    session.update_registers(values);
                }
                // Without line information the registers still update, but no editor line is marked.
                let (file, line) = source_position(frame.as_ref());
                let registers = locked(&session.registers).clone();
                session.emit(DebugEvent::Paused { file, line, registers });
            },
        );
    }

    fn update_registers(&self, values: &[MiValue]) {
        let names = locked(&self.register_names);
        // GDB's own order is the one the registers panel shows.
        let all: Vec<(String, u64)> = values
            .iter()
            .filter_map(|entry| {
                let name = names.get(&entry.field("number")?.parse::<usize>().ok()?)?;
                Some((name.clone(), parse_number(entry.field("value")?)?))
            })
            .collect();
        let general: &[&str] = if self.wide.load(Ordering::SeqCst) {
            &GENERAL_64
        } else {
            &GENERAL_32
        };
        let mut shown = all.clone();
        shown.retain(|(name, _)| general.contains(&name.as_str()));
        *locked(&self.registers) = RegisterState::from_extended(if shown.is_empty() { all } else { shown });
    }

    /// Lets the program run again with `command`, if it is paused.
    fn run_with(&self, command: &str) {
        if self.paused.swap(false, Ordering::SeqCst) {
            self.set_state(SessionState::Running);
            drop(self.send(command));
            self.emit(DebugEvent::Resumed);
        }
    }

    fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        locked(&self.breakpoint_work).take();
        locked(&self.writer).take();
        if let Some(mut gdb) = locked(&self.process).take() {
            match &gdb.tree {
                Some(tree) => {
                    tree.terminate(&mut gdb.child);
                }
                None => {
                    let _ = gdb.child.kill();
                    wait_for(&mut gdb.child, Duration::from_millis(500));
                }
            }
        }
        self.finish(ExitInfo::stopped(self.elapsed()));
        // Events already emitted, such as the exit, are still delivered.
        locked(&self.events).take();
    }
}

impl DebugSession for GdbProcessDebugSession {
    fn wait_exit(&self, timeout: Duration) -> Option<Result<ExitInfo, CodedError>> {
        self.inner.wait_exit(timeout).map(Ok)
    }

    fn state(&self) -> SessionState {
        *locked(&self.inner.state)
    }

    fn stop(&self) {
        let inner = &self.inner;
        if inner.closed.load(Ordering::SeqCst) {
            return;
        }
        // Set first: GDB may end its output after -gdb-exit before the session is closed, and that end is not a crash.
        inner.stopping.store(true, Ordering::SeqCst);
        inner.set_state(SessionState::Stopped);
        if !inner.paused.load(Ordering::SeqCst) {
            drop(inner.send("-exec-interrupt"));
        }
        drop(inner.send("-gdb-exit"));
        inner.close();
    }

    /// Returns once the events already queued are delivered: the caller then reports the end of the session,
    /// and output that came after that would be lost.
    fn close(&self) -> Result<(), CodedError> {
        self.inner.close();
        // An event sink that closes the session runs on the thread that delivers, which cannot wait for itself.
        if self.events_thread != Some(thread::current().id()) {
            let _ = locked(&self.events_delivered).recv_timeout(CLOSE_TIMEOUT);
        }
        Ok(())
    }

    /// GDB drives the program itself, so the workbench panels all work. Pause is
    /// included because spike S9 proved `-exec-interrupt` works once `mi-async` is
    /// on. Keystrokes are not: on Windows the program owns its console and
    /// elsewhere its input is redirected away from GDB's pipes.
    fn capabilities(&self) -> HashSet<DebugCapability> {
        HashSet::from([
            DebugCapability::Step,
            DebugCapability::Pause,
            DebugCapability::Breakpoints,
            DebugCapability::Registers,
            DebugCapability::Memory,
            DebugCapability::Watches,
            DebugCapability::CallStack,
            DebugCapability::Disassembly,
        ])
    }

    fn resume(&self) {
        self.inner.run_with("-exec-continue");
    }

    fn step_over(&self) {
        self.inner.run_with("-exec-next");
    }

    fn step_into(&self) {
        self.inner.run_with("-exec-step");
    }

    fn step_out(&self) {
        self.inner.run_with("-exec-finish");
    }

    /// Interrupts a running program so an endless loop can be inspected.
    fn pause(&self) {
        let inner = &self.inner;
        if inner.closed.load(Ordering::SeqCst) || inner.paused.load(Ordering::SeqCst) {
            return;
        }
        inner.interrupt_requested.store(true, Ordering::SeqCst);
        drop(inner.send("-exec-interrupt"));
    }

    /// Replaces the breakpoints of a running session without waiting for GDB: the
    /// change is applied on the session's own thread, now if the program is
    /// stopped and otherwise at the next stop.
    fn set_breakpoints(&self, breakpoints: &[Breakpoint]) {
        let inner = &self.inner;
        if inner.closed.load(Ordering::SeqCst) {
            return;
        }
        *locked(&inner.pending_breakpoints) = Some(breakpoints.to_vec());
        if inner.paused.load(Ordering::SeqCst) {
            inner.request_breakpoint_update();
        }
    }

    fn instructions_executed(&self) -> u64 {
        self.inner.instructions_executed.load(Ordering::SeqCst)
    }

    fn registers(&self) -> RegisterState {
        locked(&self.inner.registers).clone()
    }

    /// A 32/64-bit program has one flat address space.
    fn memory_addressing(&self) -> MemoryAddressing {
        MemoryAddressing::Flat
    }

    fn read_memory(&self, segment: u16, offset: u16, length: usize) -> MemoryView {
        self.read_flat_memory((u64::from(segment) << 32) | u64::from(offset), length)
    }

    fn read_flat_memory(&self, address: u64, length: usize) -> MemoryView {
        let command = format!("-data-read-memory-bytes 0x{address:x} {}", length.max(1));
        let answer = self
            .inner
            .request(&command, QUERY_TIMEOUT)
            .ok()
            .filter(MiRecord::is_done);
        let bytes = answer
            .as_ref()
            .and_then(|answer| answer.list("memory")?.first()?.field("contents"))
            .and_then(parse_hex_bytes);
        // Unreadable memory (an unmapped address) shows as empty rather than as zeros.
        MemoryView::flat(address, bytes.unwrap_or_default())
    }

    /// The instructions from the program counter onwards. The range is asked for
    /// in bytes, so it is generous enough for `count` instructions of any length
    /// and then trimmed.
    fn disassemble(&self, count: usize) -> Vec<DisasmLine> {
        if count == 0 || !self.inner.paused.load(Ordering::SeqCst) {
            return Vec::new();
        }
        let command = format!("-data-disassemble -s $pc -e $pc+{} -- 0", count * MAX_INSTRUCTION_BYTES);
        let Ok(answer) = self.inner.request(&command, QUERY_TIMEOUT) else {
            return Vec::new();
        };
        let instructions = answer
            .list("asm_insns")
            .filter(|_| answer.is_done())
            .unwrap_or_default();
        let mut lines: Vec<DisasmLine> = Vec::new();
        for instruction in instructions
            .iter()
            .take_while(|instruction| instruction.as_tuple().is_some())
        {
            if lines.len() >= count {
                break;
            }
            let (Some(address), Some(text)) = (instruction.field("address"), instruction.field("inst")) else {
                continue;
            };
            lines.push(DisasmLine {
                location: address.to_string(),
                bytes: instruction.field("opcodes").unwrap_or("").to_string(),
                text: text.to_string(),
                current: lines.is_empty(),
            });
        }
        lines
    }

    fn call_stack(&self, depth: usize) -> Vec<CallFrame> {
        let command = format!("-stack-list-frames 0 {}", depth.max(1) - 1);
        let Ok(answer) = self.inner.request(&command, QUERY_TIMEOUT) else {
            return Vec::new();
        };
        let entries = answer.list("stack").filter(|_| answer.is_done()).unwrap_or_default();
        let frames = entries.iter().filter(|entry| entry.as_tuple().is_some()).map(|entry| {
            // Each entry is `frame={...}`; older GDBs list the frames bare.
            let nested = entry.as_tuple().and_then(|entry| entry.get("frame"));
            let frame = nested.filter(|frame| frame.as_tuple().is_some()).unwrap_or(entry);
            let level = frame.field("level").and_then(|level| level.parse().ok()).unwrap_or(0);
            let (file, line) = source_position(Some(frame));
            CallFrame::new(
                level,
                frame.field("addr").unwrap_or(""),
                frame.field("func").unwrap_or("??"),
                &file,
                line,
            )
        });
        frames.collect()
    }

    fn evaluate_expression(&self, expression: &str) -> Option<String> {
        if expression.trim().is_empty() {
            return None;
        }
        let registers: HashSet<String> = locked(&self.inner.register_names).values().cloned().collect();
        let translated = to_gdb_expression(expression, &registers, self.inner.wide.load(Ordering::SeqCst));
        let command = format!("-data-evaluate-expression {}", mi_string(&translated));
        let answer = self
            .inner
            .request(&command, QUERY_TIMEOUT)
            .ok()
            .filter(MiRecord::is_done)?;
        answer.text("value").map(with_hex)
    }
}

impl Drop for GdbProcessDebugSession {
    fn drop(&mut self) {
        self.inner.close();
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, PipeWriter};
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;

    use super::*;

    /// A session over in-memory streams: what it sends to GDB, GDB's output and the events it reported.
    struct Fixture {
        session: GdbProcessDebugSession,
        commands: Arc<Mutex<Vec<u8>>>,
        /// GDB's output stays open while this is held, as a running GDB's does;
        /// dropping it is GDB ending.
        gdb_output: Option<PipeWriter>,
        events: Arc<Mutex<Vec<DebugEvent>>>,
    }

    struct Commands(Arc<Mutex<Vec<u8>>>);

    impl Write for Commands {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Fixture {
        fn new() -> Self {
            Self::with_sink(|_| {})
        }

        /// A session whose sink runs `on_event` before the event counts as delivered.
        fn with_sink(on_event: impl Fn(&DebugEvent) + Send + Sync + 'static) -> Self {
            let (reader, gdb_output) = io::pipe().unwrap();
            let commands = Arc::new(Mutex::new(Vec::new()));
            let events = Arc::new(Mutex::new(Vec::new()));
            let seen = Arc::clone(&events);
            let sink: DebugEventSink = Arc::new(move |event| {
                on_event(&event);
                seen.lock().unwrap().push(event);
            });
            let session = GdbProcessDebugSession::start(
                Box::new(Commands(Arc::clone(&commands))),
                Box::new(reader),
                None,
                sink,
                Instant::now(),
            );
            Self {
                session,
                commands,
                gdb_output: Some(gdb_output),
                events,
            }
        }

        /// Hands a line to the session as if the reader had read it.
        fn handle(&self, line: &str) {
            self.session.inner.handle_record(gdb_mi::parse(line).unwrap());
        }

        /// Makes GDB print a line.
        fn gdb_prints(&mut self, line: &str) {
            self.gdb_output
                .as_mut()
                .unwrap()
                .write_all(format!("{line}\n").as_bytes())
                .unwrap();
        }

        fn sent(&self) -> String {
            String::from_utf8(self.commands.lock().unwrap().clone()).unwrap()
        }

        fn wait_until_sent(&self, command: &str) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !self.sent().contains(command) {
                assert!(Instant::now() < deadline, "{command} was never sent: {}", self.sent());
                thread::yield_now();
            }
        }

        fn outputs(&self) -> Vec<String> {
            self.session.await_events();
            let events = self.events.lock().unwrap();
            let text = |event: &DebugEvent| match event {
                DebugEvent::Output(text) => Some(text.clone()),
                _ => None,
            };
            events.iter().filter_map(text).collect()
        }

        fn paused_at(&self) -> Option<(String, u32)> {
            self.session.await_events();
            let events = self.events.lock().unwrap();
            events.iter().find_map(|event| match event {
                DebugEvent::Paused { file, line, .. } => Some((file.clone(), *line)),
                _ => None,
            })
        }

        fn exit(&self) -> ExitInfo {
            self.session
                .wait_exit(Duration::from_secs(5))
                .expect("the session ended")
                .unwrap()
        }
    }

    #[test]
    fn streams_output_events() {
        let fixture = Fixture::new();
        fixture.handle("~\"Hello from debugger\\n\"");

        assert_eq!(fixture.outputs(), ["Hello from debugger\n"]);
    }

    /// Outside Windows the program writes into GDB's own output; those lines are not MI.
    #[test]
    fn lines_that_are_not_mi_are_the_programs_output() {
        let fixture = Fixture::new();
        fixture.handle("Hello from 64-bit Linux Assembly!");

        assert_eq!(fixture.outputs(), ["Hello from 64-bit Linux Assembly!\n"]);
    }

    #[test]
    fn locations_and_arguments_are_quoted_mi_strings() {
        assert_eq!(mi_string("src/my file.asm:12"), "\"src/my file.asm:12\"");
        assert_eq!(mi_string("C:\\a \"b\""), "\"C:\\\\a \\\"b\\\"\"");
    }

    #[test]
    fn handles_exited_normally() {
        // The record arrives through GDB's output, as it does in a real session, and GDB then ends:
        // the end of its output must not replace the exit the program reported.
        let mut fixture = Fixture::new();
        fixture.gdb_prints("*stopped,reason=\"exited-normally\"");
        fixture.gdb_output.take();

        let exit = fixture.exit();
        assert_eq!((exit.exit_code, exit.was_stopped), (0, false));
        assert_eq!(fixture.session.state(), SessionState::Exited);
        fixture.session.await_events();
        let events = fixture.events.lock().unwrap();
        assert!(
            matches!(events.as_slice(), [DebugEvent::Exited(_), DebugEvent::Stopped]),
            "{events:?}"
        );
    }

    /// Whoever closes the session then reports the end of the program, and no output is shown after it.
    #[test]
    fn closing_returns_after_the_last_output_and_the_exit_are_delivered() {
        let (closed, close_returned) = mpsc::channel();
        let close_returned = Mutex::new(close_returned);
        // The sink is busy with the last output until close() returns, or long enough to see it does not.
        let mut fixture = Fixture::with_sink(move |event| {
            if matches!(event, DebugEvent::Output(_)) {
                let _ = close_returned.lock().unwrap().recv_timeout(Duration::from_millis(300));
            }
        });
        fixture.gdb_prints("last line");
        fixture.gdb_prints("*stopped,reason=\"exited-normally\"");
        fixture.exit();

        fixture.session.close().unwrap();
        let delivered = format!("{:?}", fixture.events.lock().unwrap());
        let _ = closed.send(());
        assert!(
            delivered.starts_with("[Output(\"last line\\n\"), Exited(") && delivered.ends_with("), Stopped]"),
            "{delivered}"
        );
    }

    /// The sink runs on the thread that delivers: closing there must neither wait for itself nor lose events.
    #[test]
    fn the_event_sink_may_close_the_session() {
        let session: Arc<OnceLock<GdbProcessDebugSession>> = Arc::default();
        let (reader, mut gdb_output) = io::pipe().unwrap();
        let (seen, events) = mpsc::channel();
        let sink: DebugEventSink = {
            let session = Arc::clone(&session);
            Arc::new(move |event| {
                let started = Instant::now();
                if matches!(event, DebugEvent::Exited(_)) {
                    session.wait().close().unwrap();
                }
                let _ = seen.send((event, started.elapsed()));
            })
        };
        let commands = Box::new(Commands(Arc::default()));
        let started = GdbProcessDebugSession::start(commands, Box::new(reader), None, sink, Instant::now());
        assert!(session.set(started).is_ok());

        gdb_output.write_all(b"*stopped,reason=\"exited-normally\"\n").unwrap();

        let (exited, closing) = events.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(exited, DebugEvent::Exited(_)), "{exited:?}");
        assert!(
            closing < CLOSE_TIMEOUT,
            "closing waited for its own thread: {closing:?}"
        );
        let (stopped, _) = events.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(stopped, DebugEvent::Stopped), "{stopped:?}");
    }

    #[test]
    fn a_program_that_fails_reports_its_exit_code_in_decimal() {
        let fixture = Fixture::new();
        fixture.handle("*stopped,reason=\"exited\",exit-code=\"012\"");

        let exit = fixture.exit();
        assert_eq!((exit.exit_code, exit.was_stopped), (10, false));
    }

    #[test]
    fn sends_numbered_commands() {
        let fixture = Fixture::new();
        let first = fixture.session.inner.send("-gdb-set pagination off");
        let second = fixture.session.inner.send("-exec-continue");

        assert!(fixture.sent().contains("1-gdb-set pagination off\n"));
        assert!(fixture.sent().contains("2-exec-continue\n"));
        assert!(first.try_recv().is_err() && second.try_recv().is_err());

        fixture.handle("1^done");
        assert!(first.try_recv().unwrap().is_done());
        assert!(second.try_recv().is_err());

        fixture.handle("2^running");
        assert!(second.try_recv().unwrap().is_running());
    }

    #[test]
    fn transitions_to_paused_on_a_breakpoint_hit() {
        let fixture = Fixture::new();
        fixture.handle("*stopped,reason=\"breakpoint-hit\",frame={file=\"main.asm\",line=\"14\"}");

        assert!(fixture.session.inner.paused.load(Ordering::SeqCst));
        assert_eq!(fixture.session.instructions_executed(), 1);
        assert_eq!(
            fixture.paused_at(),
            None,
            "the stop is reported once the registers are known"
        );

        fixture.handle("1^done,register-values=[]");
        assert_eq!(fixture.paused_at(), Some(("main.asm".into(), 14)));
    }

    #[test]
    fn prioritizes_fullname_over_file_when_available() {
        let fixture = Fixture::new();
        fixture.handle(concat!(
            "*stopped,reason=\"breakpoint-hit\",",
            "frame={file=\"main.asm\",fullname=\"C:/repo/src/main.asm\",line=\"42\"}"
        ));
        fixture.handle("1^done,register-values=[]");

        assert_eq!(fixture.paused_at(), Some(("C:/repo/src/main.asm".into(), 42)));
    }

    #[test]
    fn the_general_registers_are_read_at_every_stop() {
        let fixture = Fixture::new();
        *locked(&fixture.session.inner.register_names) = [(0, "RAX"), (1, "RBX"), (16, "RIP"), (40, "AL")]
            .map(|(number, name)| (number, name.to_string()))
            .into();
        fixture.session.inner.select_general_registers();

        fixture.handle("*stopped,reason=\"end-stepping-range\",frame={file=\"main.asm\",line=\"3\"}");
        assert!(
            fixture.sent().contains("1-data-list-register-values x 0 1 16\n"),
            "{}",
            fixture.sent()
        );
        fixture.handle(concat!(
            "1^done,register-values=[{number=\"0\",value=\"0x1122334455667788\"},",
            "{number=\"1\",value=\"16\"},{number=\"16\",value=\"0x401050\"}]"
        ));

        assert!(fixture.paused_at().is_some());
        let registers = fixture.session.registers();
        assert_eq!(registers.extended_value("RAX"), Some(0x1122_3344_5566_7788));
        assert_eq!(registers.extended_value("RBX"), Some(16));
        assert_eq!((registers.ax, registers.ip), (0x7788, 0x1050));
    }

    #[test]
    fn a_pause_served_by_a_foreign_thread_reports_the_programs_own_thread() {
        let fixture = Fixture::new();
        fixture.session.pause();
        assert!(fixture.sent().contains("1-exec-interrupt\n"));

        // The stop stands in a system thread without a source line; the program's thread is the second one.
        fixture.handle("*stopped,reason=\"signal-received\",frame={addr=\"0x7ff8\",func=\"ntdll!DbgBreakPoint\"}");
        assert!(fixture.sent().contains("2-thread-info\n"), "{}", fixture.sent());
        fixture.handle(concat!(
            "2^done,threads=[{id=\"3\",frame={addr=\"0x7ff8\",func=\"ntdll!DbgBreakPoint\"}},",
            "{id=\"1\",frame={addr=\"0x401000\",func=\"main\",file=\"main.asm\",line=\"9\"}}]"
        ));
        assert!(fixture.sent().contains("3-thread-select 1\n"), "{}", fixture.sent());
        fixture.handle("3^done");
        fixture.handle("4^done,register-values=[]");

        assert_eq!(fixture.paused_at(), Some(("main.asm".into(), 9)));
    }

    #[test]
    fn stepping_resumes_a_paused_program_only() {
        let fixture = Fixture::new();
        fixture.session.step_over();
        assert_eq!(fixture.sent(), "", "a running program cannot be stepped");

        fixture.handle("*stopped,reason=\"breakpoint-hit\"");
        fixture.session.step_into();
        assert!(fixture.sent().contains("2-exec-step\n"), "{}", fixture.sent());
        assert_eq!(fixture.session.state(), SessionState::Running);
        fixture.session.await_events();
        assert!(
            fixture
                .events
                .lock()
                .unwrap()
                .iter()
                .any(|event| matches!(event, DebugEvent::Resumed))
        );
    }

    #[test]
    fn parses_call_stack_frames() {
        let fixture = Fixture::new();
        let frames = thread::scope(|scope| {
            let frames = scope.spawn(|| fixture.session.call_stack(5));
            fixture.wait_until_sent("1-stack-list-frames 0 4");
            fixture.handle(concat!(
                "1^done,stack=[frame={level=\"0\",addr=\"0x00401000\",func=\"main\",file=\"src/main.asm\",",
                "fullname=\"C:/repo/src/main.asm\",line=\"15\"},",
                "frame={level=\"1\",addr=\"0x7FF61234\",func=\"__start\",file=\"crt0.c\",line=\"45\"}]"
            ));
            frames.join().unwrap()
        });

        assert_eq!(
            frames,
            [
                CallFrame::new(0, "0x00401000", "main", "C:/repo/src/main.asm", 15),
                CallFrame::new(1, "0x7FF61234", "__start", "crt0.c", 45),
            ]
        );
        assert_eq!(
            frames[0].to_display_string(),
            "#0 0x00401000 in main at C:/repo/src/main.asm:15"
        );
    }

    #[test]
    fn evaluates_an_expression() {
        let fixture = Fixture::new();
        let value = thread::scope(|scope| {
            let value = scope.spawn(|| fixture.session.evaluate_expression("$rax + 4"));
            fixture.wait_until_sent("1-data-evaluate-expression \"$rax + 4\"");
            fixture.handle("1^done,value=\"42\"");
            value.join().unwrap()
        });

        assert_eq!(value.as_deref(), Some("42 (0x2A)"));
    }

    #[test]
    fn translates_assembly_watches_into_gdb_expressions() {
        let registers: HashSet<String> = ["RAX", "RSP", "RIP", "EAX", "ESP"].map(str::to_string).into();
        let translate = |expression: &str, wide: bool| to_gdb_expression(expression, &registers, wide);

        assert_eq!(translate("RAX", true), "$rax");
        assert_eq!(translate("rax + 8", true), "$rax + 8");
        assert_eq!(translate("[RSP+8]", true), "*(unsigned long long *)($rsp+8)");
        assert_eq!(translate("[esp]", false), "*(unsigned int *)($esp)");
        assert_eq!(
            translate("byte [message + 10h]", true),
            "*(unsigned char *)(((unsigned long long)&message) + 0x10)"
        );
        assert_eq!(translate("message", true), "((unsigned long long)&message)");
        // Expressions already written for GDB are left alone.
        assert_eq!(translate("$rsp", true), "$rsp");
        assert_eq!(translate("(char)$rax", true), "(char)$rax");
        assert_eq!(translate("[$rsp]", true), "*(unsigned long long *)($rsp)");
    }

    #[test]
    fn memory_is_addressed_flat_before_any_register_is_known() {
        let fixture = Fixture::new();
        assert!(fixture.session.registers().extended.is_empty());
        assert_eq!(fixture.session.memory_addressing(), MemoryAddressing::Flat);
    }

    #[test]
    fn reads_memory_at_a_flat_address() {
        let fixture = Fixture::new();
        let view = thread::scope(|scope| {
            let view = scope.spawn(|| fixture.session.read_flat_memory(0x7FF6_1234_5000, 4));
            fixture.wait_until_sent("1-data-read-memory-bytes 0x7ff612345000 4");
            fixture.handle(concat!(
                "1^done,memory=[{begin=\"0x7ff612345000\",offset=\"0x0\",end=\"0x7ff612345004\",",
                "contents=\"48656c6c\"}]"
            ));
            view.join().unwrap()
        });

        assert!(view.is_flat());
        assert_eq!(view.address, Some(0x7FF6_1234_5000));
        assert!(
            view.to_hex_dump().starts_with("00007FF612345000  48 65 6C 6C"),
            "{}",
            view.to_hex_dump()
        );
    }

    #[test]
    fn disassembles_from_the_program_counter_while_paused() {
        let fixture = Fixture::new();
        assert!(
            fixture.session.disassemble(2).is_empty(),
            "a running program has no current instruction"
        );

        fixture.handle("*stopped,reason=\"breakpoint-hit\"");
        let lines = thread::scope(|scope| {
            let lines = scope.spawn(|| fixture.session.disassemble(2));
            fixture.wait_until_sent("2-data-disassemble -s $pc -e $pc+30 -- 0");
            fixture.handle(concat!(
                "2^done,asm_insns=[{address=\"0x401000\",inst=\"mov eax,0x1\",opcodes=\"b8 01 00 00 00\"},",
                "{address=\"0x401005\",inst=\"ret\"},{address=\"0x401006\",inst=\"nop\"}]"
            ));
            lines.join().unwrap()
        });

        assert_eq!(lines.len(), 2);
        let shown = |line: &DisasmLine| (line.to_display_string(), line.current);
        assert_eq!(
            shown(&lines[0]),
            ("0x401000  b8 01 00 00 00 mov eax,0x1".to_string(), true)
        );
        assert_eq!(shown(&lines[1]), ("0x401005                 ret".to_string(), false));
    }

    /// GDB crashing must fail every waiting command and end the session, not as if the user had stopped it.
    #[test]
    fn gdb_ending_unexpectedly_fails_waiting_commands_and_ends_the_session() {
        let mut fixture = Fixture::new();
        let waiting = fixture.session.inner.send("-data-list-register-names");
        fixture.gdb_output.take();

        assert_eq!(
            waiting.recv_timeout(Duration::from_secs(5)),
            Err(RecvTimeoutError::Disconnected)
        );
        let exit = fixture.exit();
        assert!(!exit.was_stopped);
        assert_eq!(fixture.session.state(), SessionState::Exited);
        assert_eq!(
            fixture.session.inner.request("-exec-continue", SETUP_TIMEOUT),
            Err("GDB has ended")
        );
    }

    #[test]
    fn stop_ends_the_session_as_stopped() {
        let mut fixture = Fixture::new();
        fixture.session.stop();
        fixture.gdb_output.take();

        assert!(fixture.exit().was_stopped);
        assert_eq!(fixture.session.state(), SessionState::Stopped);
        assert!(fixture.sent().contains("-exec-interrupt\n") && fixture.sent().contains("-gdb-exit\n"));
    }

    /// A breakpoint toggled while the program ran must not be dropped, and setting
    /// breakpoints must never wait for GDB on the caller's thread.
    #[test]
    fn breakpoints_changed_while_running_are_sent_at_the_next_stop_without_blocking() {
        let mut fixture = Fixture::new();
        let started = Instant::now();
        fixture
            .session
            .set_breakpoints(&[Breakpoint::new("src/main.asm", 12, true).unwrap()]);
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "set_breakpoints must not wait for GDB"
        );
        thread::sleep(Duration::from_millis(50));
        assert!(
            !fixture.sent().contains("-break-insert"),
            "GDB refuses breakpoints while the program runs"
        );

        fixture.gdb_prints("*stopped,reason=\"signal-received\"");

        fixture.wait_until_sent("-break-insert \"src/main.asm:12\"");
    }

    #[test]
    fn a_session_gdb_cannot_start_ends_with_an_error() {
        let mut fixture = Fixture::new();
        // GDB ends before answering the first setup command.
        fixture.gdb_output.take();

        fixture.session.initialize(&spec()).unwrap();

        // Hand check D22: this was reported as the program ending with exit code 1.
        let exit = fixture.exit();
        assert_eq!((exit.exit_code, exit.was_stopped, exit.interrupted), (1, false, true));
        assert_eq!(
            exit.message,
            "GDB ended before the program finished; GDB's own exit code was 1"
        );
        assert_eq!(fixture.session.state(), SessionState::Exited);
        // The session is closed by now; what it reported before is still delivered, on its own thread.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !fixture
            .outputs()
            .iter()
            .any(|text| text.starts_with("Failed initializing GDB session"))
        {
            assert!(Instant::now() < deadline, "the failure was never reported");
            thread::yield_now();
        }
    }

    /// The exit code in the message is the one the process of GDB ended with, whoever notices its end first.
    #[test]
    fn a_gdb_that_ends_while_it_starts_is_reported_with_its_own_exit_code() {
        let mut gdb = if cfg!(windows) {
            let mut command = Command::new("cmd");
            command.args(["/c", "exit 3"]);
            command
        } else {
            let mut command = Command::new("sh");
            command.args(["-c", "exit 3"]);
            command
        };
        let mut child = gdb.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (commands, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let session = GdbProcessDebugSession::start(
            Box::new(commands),
            Box::new(output),
            Some(GdbProcess { child, tree: None }),
            Arc::new(|_| {}),
            Instant::now(),
        );

        session.initialize(&spec()).unwrap();

        let exit = session.wait_exit(Duration::ZERO).expect("the session ended").unwrap();
        assert_eq!((exit.exit_code, exit.was_stopped, exit.interrupted), (3, false, true));
        assert_eq!(
            exit.message,
            "GDB ended before the program finished; GDB's own exit code was 3"
        );
    }

    /// Nothing ran and GDB did not end either. A session that ended would be shown as the program's exit, so
    /// the launch fails instead.
    #[test]
    fn a_gdb_that_does_not_answer_while_it_starts_fails_the_launch() {
        let fixture = Fixture::new();

        let failure = fixture.session.initialize(&spec()).unwrap_err();

        assert_eq!(
            (failure.code.as_str(), failure.message.as_str()),
            (
                "debug.gdb.start-failed",
                "GDB could not start the program: GDB did not answer in time"
            )
        );
        let events = format!("{:?}", fixture.events.lock().unwrap());
        assert_eq!(
            events,
            "[Output(\"Failed initializing GDB session: GDB did not answer in time\\n\")]"
        );
    }

    /// GDB refusing the program, for example because the file is missing or is not a program.
    #[test]
    fn a_program_gdb_cannot_load_fails_the_launch_with_gdbs_reason() {
        let gdb = ScriptedGdb::new(|token, command| match command {
            _ if command.starts_with("-file-exec-and-symbols") => {
                format!("{token}^error,msg=\"main.exe: not in executable format\"")
            }
            "-exec-run" => format!("{token}^error,msg=\"No executable specified\""),
            _ => format!("{token}^done"),
        });

        let failure = gdb.session.initialize(&spec()).expect_err("the launch fails");

        assert_eq!(
            (failure.code.as_str(), failure.message.as_str()),
            (
                "debug.gdb.start-failed",
                "GDB could not start the program: main.exe: not in executable format"
            )
        );
        assert_eq!(
            gdb.events(),
            "[Output(\"Failed initializing GDB session: main.exe: not in executable format\\n\")]"
        );
    }

    #[test]
    fn a_program_gdb_cannot_run_fails_the_launch_with_gdbs_reason() {
        let gdb = ScriptedGdb::new(|token, command| match command {
            "-exec-run" => format!("{token}^error,msg=\"Error creating process\""),
            _ => format!("{token}^done"),
        });

        let failure = gdb.session.initialize(&spec()).expect_err("the launch fails");

        assert_eq!(
            (failure.code.as_str(), failure.message.as_str()),
            (
                "debug.gdb.start-failed",
                "GDB could not start the program: Error creating process"
            )
        );
        assert_eq!(
            gdb.events(),
            "[Output(\"Failed initializing GDB session: Error creating process\\n\")]"
        );
    }

    /// An older GDB may not know a setting, and a 32-bit Windows program has `_main` instead of `main`.
    #[test]
    fn a_refused_setting_or_a_missing_main_does_not_fail_the_launch() {
        let gdb = ScriptedGdb::new(|token, command| match command {
            "-exec-run" => format!("{token}^running"),
            "-break-insert -t main" => format!("{token}^error,msg=\"Function not defined.\""),
            _ if command.starts_with("-gdb-set") => format!("{token}^error,msg=\"No symbol in current context.\""),
            _ => format!("{token}^done"),
        });

        gdb.session.initialize(&spec()).unwrap();

        gdb.session.await_events();
        assert_eq!(gdb.events(), "[]");
        assert!(gdb.session.wait_exit(Duration::ZERO).is_none());
    }

    /// The program still runs; the user is told why it did not stop where a session without breakpoints does.
    #[test]
    fn a_program_without_an_entry_label_runs_and_says_it_will_not_stop() {
        let gdb = ScriptedGdb::new(|token, command| match command {
            "-exec-run" => format!("{token}^running"),
            _ if command.starts_with("-break-insert") => format!("{token}^error,msg=\"No symbol table is loaded.\""),
            _ => format!("{token}^done"),
        });

        gdb.session.initialize(&spec()).unwrap();

        gdb.session.await_events();
        assert_eq!(
            gdb.events(),
            "[Output(\"The program will not stop at its start: GDB found neither main nor _main in it.\\n\")]"
        );
        assert!(gdb.session.wait_exit(Duration::ZERO).is_none());
    }

    #[test]
    fn events_that_arrive_before_the_answer_to_run_keep_their_order() {
        let gdb = ScriptedGdb::new(|token, command| match command {
            "-exec-run" => {
                format!("*running,thread-id=\"all\"\n~\"hello\"\n*stopped,reason=\"exited-normally\"\n{token}^running")
            }
            _ => format!("{token}^done"),
        });

        gdb.session.initialize(&spec()).unwrap();

        let exit = gdb
            .session
            .wait_exit(Duration::ZERO)
            .expect("the program ended")
            .unwrap();
        assert_eq!((exit.exit_code, exit.was_stopped, exit.interrupted), (0, false, false));
        gdb.session.await_events();
        let events = gdb.events();
        assert!(
            events.starts_with("[Resumed, Output(\"hello\"), Exited(") && events.ends_with("), Stopped]"),
            "{events}"
        );
    }

    /// The launch does not wait for ever, so Stop works; the refusal that comes later still ends the session,
    /// and not as a program that ended with some exit code.
    #[test]
    fn a_refusal_to_run_that_comes_late_ends_the_session_as_stopped() {
        let (run, run_token) = mpsc::channel();
        let mut gdb = ScriptedGdb::new(move |token, command| match command {
            "-exec-run" => {
                let _ = run.send(token.to_string());
                String::new()
            }
            _ => format!("{token}^done"),
        });
        gdb.session.initialize(&spec()).unwrap();
        assert!(gdb.session.wait_exit(Duration::ZERO).is_none());

        let token = run_token.try_recv().unwrap();
        writeln!(gdb.output, "{token}^error,msg=\"Error creating process\"").unwrap();

        let exit = gdb
            .session
            .wait_exit(Duration::from_secs(5))
            .expect("the session ended")
            .unwrap();
        assert!(exit.was_stopped);
        assert_eq!(gdb.session.state(), SessionState::Stopped);
        gdb.session.close().unwrap();
        assert_eq!(
            gdb.events(),
            "[Output(\"GDB could not start the program: Error creating process\\n\")]"
        );
    }

    #[test]
    fn a_gdb_that_is_gone_when_the_program_is_run_does_not_hold_the_launch() {
        assert_launch_returns_when_gdb_dies_at("-exec-run", Vec::new());
    }

    /// A breakpoint that cannot be set is only reported, so the launch goes on to run the program.
    #[test]
    fn a_gdb_that_is_gone_when_a_breakpoint_is_set_does_not_hold_the_launch() {
        let breakpoint = Breakpoint::new("src/main.asm", 12, true).unwrap();
        assert_launch_returns_when_gdb_dies_at("-break-insert", vec![breakpoint]);
    }

    /// The commands fail before the end of GDB's output is noticed, so they are answered on the launching thread.
    fn assert_launch_returns_when_gdb_dies_at(command: &'static str, breakpoints: Vec<Breakpoint>) {
        let gdb = ScriptedGdb::dying_at(Some(command), |token, _| format!("{token}^done"));
        let (done, launched) = mpsc::channel();
        thread::spawn(move || {
            let spec = DebugLaunchSpec { breakpoints, ..spec() };
            let result = gdb.session.initialize(&spec);
            let _ = done.send((gdb, result));
        });

        let (gdb, result) = launched
            .recv_timeout(Duration::from_secs(5))
            .expect("the launch returns");

        result.unwrap();
        drop(gdb.output);
        let exit = gdb
            .session
            .wait_exit(Duration::from_secs(5))
            .expect("the session ended")
            .unwrap();
        assert!(exit.interrupted && !exit.was_stopped, "{exit:?}");
    }

    /// A session whose GDB answers every command at once with what a script says.
    struct ScriptedGdb {
        session: GdbProcessDebugSession,
        /// What GDB prints without being asked.
        output: PipeWriter,
        events: Arc<Mutex<Vec<DebugEvent>>>,
    }

    struct Script<F> {
        answer: F,
        /// `None` once GDB died: every command then fails.
        output: Option<PipeWriter>,
        dies_at: Option<&'static str>,
    }

    impl<F: Fn(&str, &str) -> String> Write for Script<F> {
        /// The session writes each command whole: its token, the command and a line break.
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let line = std::str::from_utf8(bytes).unwrap().trim_end();
            let (token, command) = line.split_at(line.find('-').unwrap());
            if self.dies_at.is_some_and(|last| command.starts_with(last)) {
                self.output.take();
            }
            let output = self.output.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
            writeln!(output, "{}", (self.answer)(token, command))?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl ScriptedGdb {
        fn new(answer: impl Fn(&str, &str) -> String + Send + 'static) -> Self {
            Self::dying_at(None, answer)
        }

        /// A GDB that is gone from the first command that starts with `dies_at` on.
        fn dying_at(dies_at: Option<&'static str>, answer: impl Fn(&str, &str) -> String + Send + 'static) -> Self {
            let (reader, output) = io::pipe().unwrap();
            let events = Arc::new(Mutex::new(Vec::new()));
            let seen = Arc::clone(&events);
            let script = Script {
                answer,
                output: Some(output.try_clone().unwrap()),
                dies_at,
            };
            let session = GdbProcessDebugSession::start(
                Box::new(script),
                Box::new(reader),
                None,
                Arc::new(move |event| seen.lock().unwrap().push(event)),
                Instant::now(),
            );
            Self {
                session,
                output,
                events,
            }
        }

        fn events(&self) -> String {
            format!("{:?}", self.events.lock().unwrap())
        }
    }

    fn spec() -> DebugLaunchSpec {
        DebugLaunchSpec {
            executable: "main.exe".into(),
            project_root: ".".into(),
            resources: Vec::new(),
            args: Vec::new(),
            environment_installation: tool(),
            debugger_installation: tool(),
            breakpoints: Vec::new(),
            staging_directory: ".".into(),
            debugger_kind: "gdb".into(),
            listings: Vec::new(),
        }
    }

    fn tool() -> idearm_domain::model::ToolInstallation {
        idearm_domain::model::ToolInstallation::registered("gdb", "17.2", "gdb", idearm_domain::model::HostKind::Win64)
    }
}
