//! The emulator behind the domain's debug ports: what the IDE sees of a session. These are the
//! Java `Emu8086DebugSessionTest` and `Emu8086FaultsAndInputTest` cases that depend on the worker
//! thread and on the events, which the engine tests cannot show.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{breakpoint, machine, main_asm, program, write_code};
use idearm_domain::debug::{Breakpoint, DebugCapability, DebugEvent, DebugLaunchSpec, RegisterState};
use idearm_domain::diagnostic::Severity;
use idearm_domain::execution::{ExitInfo, SessionState};
use idearm_domain::model::{HostKind, ToolInstallation, target_profiles};
use idearm_domain::port::{DebugEnvironmentProvider, DebugEventSink, DebugSession};
use idearm_emu8086::{Cpu8086, DosInterruptHandler, Emu8086DebugEnvironmentProvider, Emu8086DebugSession, SourceMap};

const PATIENCE: Duration = Duration::from_secs(3);

/// Every event a session reported, in order.
#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<DebugEvent>>>);

impl Recorder {
    fn sink(&self) -> DebugEventSink {
        let events = Arc::clone(&self.0);
        Arc::new(move |event| events.lock().unwrap().push(event))
    }

    fn all(&self) -> Vec<DebugEvent> {
        self.0.lock().unwrap().clone()
    }

    fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    /// The first event from index `from` on that `pick` accepts, waiting for it to arrive.
    fn wait_for<T>(&self, from: usize, pick: impl Fn(&DebugEvent) -> Option<T>) -> T {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(found) = self.all().iter().skip(from).find_map(&pick) {
                return found;
            }
            assert!(
                Instant::now() < deadline,
                "no such event from index {from} in {:?}",
                self.all()
            );
            sleep(Duration::from_millis(5));
        }
    }

    /// The next stop from index `from` on, as `(line, registers)`.
    fn wait_for_pause(&self, from: usize) -> (u32, RegisterState) {
        self.wait_for(from, |event| match event {
            DebugEvent::Paused { line, registers, .. } => Some((*line, registers.clone())),
            _ => None,
        })
    }

    fn wait_for_input_request(&self, from: usize) {
        self.wait_for(from, |event| matches!(event, DebugEvent::WaitingForInput).then_some(()));
    }

    fn outputs(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                DebugEvent::Output(text) => Some(text),
                _ => None,
            })
            .collect()
    }
}

fn session(cpu: Cpu8086, source_map: SourceMap, breakpoints: &[Breakpoint]) -> (Emu8086DebugSession, Recorder) {
    let events = Recorder::default();
    let session = Emu8086DebugSession::new(
        cpu,
        DosInterruptHandler::new(),
        program(),
        source_map,
        breakpoints,
        events.sink(),
    );
    (session, events)
}

fn exit_of(session: &dyn DebugSession) -> ExitInfo {
    session
        .wait_exit(PATIENCE)
        .expect("the session ended")
        .expect("the emulator did not break")
}

#[test]
fn initial_pause_and_step_into() {
    let mut cpu = machine();
    // MOV AX, 1234h / MOV BX, 5678h
    write_code(&mut cpu, &[0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56]);
    let (session, events) = session(cpu, main_asm(&[(1, 0x0000), (2, 0x0003)]), &[]);

    // The stop on the entry point is reported while the session is created.
    let reported = events.all();
    assert_eq!(reported.len(), 1, "{reported:?}");
    match &reported[0] {
        DebugEvent::Paused { file, line, registers } => {
            assert_eq!((file.as_str(), *line, registers.ax), ("MAIN.ASM", 1, 0x0000));
        }
        other => panic!("expected the initial pause, got {other:?}"),
    }
    assert_eq!(session.state(), SessionState::Running);

    session.step_into();

    let (line, registers) = events.wait_for_pause(1);
    assert_eq!(line, 2);
    assert_eq!((registers.ax, registers.ip), (0x1234, 0x0003));
    assert_eq!(
        kinds(&events.all()),
        ["paused", "paused"],
        "a step into reports no Resumed"
    );
    assert_eq!(
        session.registers(),
        registers,
        "the session reads the machine the event described"
    );
}

/// What each event is, without what it carries.
fn kinds(events: &[DebugEvent]) -> Vec<&'static str> {
    events
        .iter()
        .map(|event| match event {
            DebugEvent::Paused { .. } => "paused",
            DebugEvent::Resumed => "resumed",
            DebugEvent::Exited(_) => "exited",
            _ => "other",
        })
        .collect()
}

/// `Resumed` announces a program that runs freely. A command that executes one instruction
/// pauses again at once and reports none, as in the Java session.
#[test]
fn resumed_is_reported_only_by_the_commands_that_run_freely() {
    let mut cpu = machine();
    // 0000: MOV AX, 1 / 0003: CALL 000A / 0006: NOP / 0007: CALL 000A / 000A: MOV BX, 2 / 000D: RET
    // After the second CALL returns to 000A the procedure's code runs once more as plain code,
    // and its RET, with nothing to return to, is where Resume is left to go.
    write_code(
        &mut cpu,
        &[
            0xB8, 0x01, 0x00, 0xE8, 0x04, 0x00, 0x90, 0xE8, 0x00, 0x00, 0xBB, 0x02, 0x00, 0xC3,
        ],
    );
    let (session, events) = session(cpu, SourceMap::new(), &[]);
    let after = |command: &dyn Fn(), ip: u16| {
        let from = events.count();
        command();
        let stop = events.wait_for(from, |event| match event {
            DebugEvent::Paused { registers, .. } => Some(registers.ip),
            _ => None,
        });
        assert_eq!(stop, ip);
        kinds(&events.all()[from..])
    };

    assert_eq!(after(&|| session.step_into(), 0x0003), ["paused"]);
    // A Step Over of a CALL runs the procedure.
    assert_eq!(after(&|| session.step_over(), 0x0006), ["resumed", "paused"]);
    // A Step Over of one instruction is a step.
    assert_eq!(after(&|| session.step_over(), 0x0007), ["paused"]);
    assert_eq!(after(&|| session.step_into(), 0x000A), ["paused"]);
    // The procedure returns to 000A, the instruction after the second CALL.
    assert_eq!(after(&|| session.step_out(), 0x000A), ["resumed", "paused"]);

    let from = events.count();
    session.resume();
    session.stop();
    session
        .wait_exit(PATIENCE)
        .expect("the session ended")
        .expect("the emulator did not break");
    assert_eq!(kinds(&events.all()[from..])[0], "resumed");
}

#[test]
fn a_variable_is_read_through_ds_as_a_byte_or_a_word() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0x90]);
    cpu.memory.write8(0x2000, 0x0000, 0x48);
    cpu.memory.write8(0x2000, 0x0015, 0x34);
    cpu.memory.write8(0x2000, 0x0016, 0x12);
    let mut map = main_asm(&[(9, 0x0000)]);
    map.add_data_mapping("MAIN.ASM", 3, 0x0000);
    map.add_data_mapping("MAIN.ASM", 4, 0x0015);
    let (session, _) = session(cpu, map, &[]);

    assert_eq!(session.evaluate_variable("MAIN.ASM", 3, 1), Some(0x48));
    assert_eq!(session.evaluate_variable("src/main.asm", 4, 2), Some(0x1234));
    assert_eq!(session.evaluate_variable("MAIN.ASM", 4, 1), Some(0x34));
    assert_eq!(
        session.evaluate_variable("MAIN.ASM", 9, 2),
        None,
        "a code line holds no variable"
    );
    assert_eq!(session.evaluate_variable("OTHER.ASM", 3, 1), None);
    assert_eq!(
        session.evaluate_variable("MAIN.ASM", 4, 4),
        None,
        "only bytes and words are read"
    );
}

#[test]
fn step_over_runs_the_call_and_stops_after_it() {
    let mut cpu = machine();
    // 0000: CALL 0005 / 0003: NOP / 0004: HLT / 0005: MOV AX, 42h / 0008: RET
    write_code(&mut cpu, &[0xE8, 0x02, 0x00, 0x90, 0xF4, 0xB8, 0x42, 0x00, 0xC3]);
    let (session, events) = session(cpu, main_asm(&[(1, 0x0000), (2, 0x0003), (5, 0x0005)]), &[]);

    session.step_over();

    let (line, registers) = events.wait_for_pause(1);
    assert_eq!((line, registers.ax, registers.ip), (2, 0x0042, 0x0003));
}

#[test]
fn a_breakpoint_set_while_paused_stops_on_the_next_resume() {
    let mut cpu = machine();
    // 0000: MOV AX, 1 / 0003: MOV BX, 2 / 0006: HLT
    write_code(&mut cpu, &[0xB8, 0x01, 0x00, 0xBB, 0x02, 0x00, 0xF4]);
    // Launched with no breakpoints at all, as a student pressing F5 straight away does.
    let (session, events) = session(cpu, main_asm(&[(1, 0x0000), (2, 0x0003)]), &[]);

    session.set_breakpoints(&[breakpoint("MAIN.ASM", 2, true)]);
    session.resume();

    let (line, registers) = events.wait_for_pause(1);
    assert_eq!((line, registers.ip), (2, 0x0003));
    assert_eq!(registers.ax, 0x0001, "the first instruction ran, the second did not");

    // Cleared again, the program runs to its end.
    session.set_breakpoints(&[]);
    session.resume();
    assert_eq!(exit_of(&session).exit_code, 0);
}

#[test]
fn a_stopped_machine_answers_the_panels() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0xB8, 0x34, 0x12]); // MOV AX, 1234h
    cpu.memory.write8(0x2000, 0x0010, 0xAA);
    cpu.memory.write8(0x2000, 0x0011, 0xBB);
    cpu.memory.push(&mut cpu.registers, 0x1234);
    cpu.registers.bx = 0x0010;
    let (session, _) = session(cpu, main_asm(&[(1, 0x0000)]), &[]);

    assert_eq!(session.read_memory(0x2000, 0x0010, 2).bytes, [0xAA, 0xBB]);
    assert_eq!(session.stack(1)[0].value, 0x1234);
    assert_eq!(session.evaluate_expression("bx").as_deref(), Some("16 (0x0010)"));
    assert_eq!(
        session.evaluate_expression("message"),
        None,
        "labels are not known to the emulator"
    );
    assert_eq!(session.disassemble(1)[0].text, "MOV AX, 1234h");
    let frames = session.call_stack(5);
    assert_eq!(
        (frames[0].address.as_str(), frames[0].file.as_str(), frames[0].line),
        ("1000:0000", "MAIN.ASM", 1)
    );
    assert!(
        session.registers().extended.is_empty(),
        "a 16-bit machine has no wider registers"
    );
    assert_eq!(session.instructions_executed(), 0);
}

#[test]
fn the_emulator_declares_what_the_workbench_may_offer() {
    let (session, _) = session(machine(), SourceMap::new(), &[]);
    let capabilities = session.capabilities();
    for capability in [
        DebugCapability::Step,
        DebugCapability::Pause,
        DebugCapability::Registers,
        DebugCapability::Breakpoints,
        DebugCapability::ProgramInput,
    ] {
        assert!(capabilities.contains(&capability), "{capability:?}");
    }
}

#[test]
fn a_paused_endless_loop_reports_where_it_is_and_can_be_stopped() {
    let mut cpu = machine();
    // 0000: NOP / 0001: JMP 0000 — the endless loop a student writes by accident
    write_code(&mut cpu, &[0x90, 0xEB, 0xFD]);
    let (session, events) = session(cpu, main_asm(&[(7, 0x0000), (8, 0x0001)]), &[]);

    session.resume();
    sleep(Duration::from_millis(50));

    // The panels ask while the program runs: they get an answer at once instead of hanging.
    let asked = Instant::now();
    session.registers();
    session.read_memory(0x1000, 0, 16);
    session.call_stack(4);
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "a query waited for the running program"
    );

    let mark = events.count();
    session.pause();
    let (line, registers) = events.wait_for_pause(mark);

    assert_eq!(
        session.state(),
        SessionState::Running,
        "the program is paused, not finished"
    );
    assert!(matches!(line, 7 | 8), "paused on line {line}");
    assert_eq!(registers.cs, 0x1000);
    assert!(session.instructions_executed() > 100, "the loop was running");
    assert!(session.wait_exit(Duration::ZERO).is_none());

    session.resume();
    sleep(Duration::from_millis(50));
    session.stop();

    assert!(exit_of(&session).was_stopped);
    assert_eq!(session.state(), SessionState::Stopped);
}

#[test]
fn stop_completes_the_exit() {
    let (session, events) = session(machine(), SourceMap::new(), &[]);

    session.stop();

    assert!(exit_of(&session).was_stopped);
    assert_eq!(session.state(), SessionState::Stopped);
    events.wait_for(1, |event| matches!(event, DebugEvent::Stopped).then_some(()));

    // A stopped session runs nothing more and reports nothing more.
    let reported = events.count();
    session.resume();
    session.stop();
    sleep(Duration::from_millis(50));
    assert_eq!(events.count(), reported, "{:?}", events.all());
}

/// Stop set the CPU to TERMINATED in the first Java version, and the run loop then reported a
/// false "exit code 0" after Stopped.
#[test]
fn stopping_a_running_program_does_not_report_an_exit() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0x90, 0xEB, 0xFD]); // NOP / JMP 0000
    let (session, events) = session(cpu, SourceMap::new(), &[]);

    session.resume();
    sleep(Duration::from_millis(50));
    session.stop();

    assert!(exit_of(&session).was_stopped);
    sleep(Duration::from_millis(100));
    let reported = events.all();
    assert!(matches!(reported.last(), Some(DebugEvent::Stopped)), "{reported:?}");
    assert!(
        !reported.iter().any(|event| matches!(event, DebugEvent::Exited(_))),
        "{reported:?}"
    );
}

/// A program printing in an endless loop sent one event per character, which flooded the IDE.
#[test]
fn an_endless_printing_loop_sends_chunks_and_still_pauses() {
    let mut cpu = machine();
    // 0000: MOV AH, 02h / MOV DL, 'A' / INT 21h / JMP 0000
    write_code(&mut cpu, &[0xB4, 0x02, 0xB2, 0x41, 0xCD, 0x21, 0xEB, 0xF8]);
    let (session, events) = session(cpu, SourceMap::new(), &[]);

    session.resume();
    sleep(Duration::from_millis(200));
    let mark = events.count();
    session.pause();
    events.wait_for_pause(mark);

    let outputs = events.outputs();
    let printed: usize = outputs.iter().map(String::len).sum();
    assert!(printed > 1000, "printed {printed}");
    assert!(
        outputs.len() * 100 < printed,
        "{} events for {printed} characters",
        outputs.len()
    );
}

#[test]
fn a_program_that_ends_reports_its_exit_once_and_last() {
    let mut cpu = machine();
    // MOV AH, 02h / MOV DL, 'A' / INT 21h / MOV AX, 4C07h / INT 21h
    write_code(
        &mut cpu,
        &[0xB4, 0x02, 0xB2, 0x41, 0xCD, 0x21, 0xB8, 0x07, 0x4C, 0xCD, 0x21],
    );
    let (session, events) = session(cpu, SourceMap::new(), &[]);

    session.resume();
    let exit = exit_of(&session);

    assert_eq!((exit.exit_code, exit.was_stopped), (7, false));
    assert_eq!(session.state(), SessionState::Exited);
    events.wait_for(1, |event| matches!(event, DebugEvent::Exited(_)).then_some(()));
    session.stop();
    session.resume();
    sleep(Duration::from_millis(50));

    let reported = events.all();
    assert!(
        matches!(reported.last(), Some(DebugEvent::Exited(reported)) if *reported == exit),
        "{reported:?}"
    );
    assert_eq!(
        reported.iter().filter(|event| event.is_terminal()).count(),
        1,
        "{reported:?}"
    );
    assert_eq!(events.outputs().concat(), "A");
    assert_eq!(
        session.state(),
        SessionState::Exited,
        "a late stop does not rewrite how the program ended"
    );
}

#[test]
fn division_by_zero_pauses_on_the_div_line_with_an_explanation() {
    let mut cpu = machine();
    // 0000: MOV AX, 10 / 0003: MOV BL, 0 / 0005: DIV BL / 0007: MOV AX, 4C00h / 000A: INT 21h
    write_code(
        &mut cpu,
        &[0xB8, 0x0A, 0x00, 0xB3, 0x00, 0xF6, 0xF3, 0xB8, 0x00, 0x4C, 0xCD, 0x21],
    );
    let mut map = SourceMap::new();
    map.add_mapping("src/main.asm", 7, 0x0000);
    map.add_mapping("src/main.asm", 8, 0x0003);
    map.add_mapping("src/main.asm", 9, 0x0005);
    let (session, events) = session(cpu, map, &[]);

    session.resume();

    let problem = events.wait_for(1, |event| match event {
        DebugEvent::Problem(diagnostic) => Some(diagnostic.clone()),
        _ => None,
    });
    assert_eq!(problem.code, "emu.divide-error");
    assert_eq!(problem.severity, Severity::Error);
    assert_eq!(problem.location.as_ref().and_then(|location| location.line), Some(9));
    let (line, registers) = events.wait_for_pause(1);
    assert_eq!(line, 9);
    assert_eq!(registers.ip, 0x0005, "IP points at the DIV itself");

    // The program cannot go past the fault: continuing ends it.
    session.resume();
    let exit = exit_of(&session);
    assert_eq!(exit.exit_code, 255);
    assert!(exit.message.contains("Division by zero"), "{}", exit.message);
}

#[test]
fn an_unsupported_dos_function_is_reported_once_and_the_program_goes_on() {
    let mut cpu = machine();
    // MOV AH, 3Dh (open a file, which the emulator does not do) / INT 21h / INT 21h / HLT
    write_code(&mut cpu, &[0xB4, 0x3D, 0xCD, 0x21, 0xCD, 0x21, 0xF4]);
    let (session, events) = session(cpu, SourceMap::new(), &[]);

    session.resume();
    exit_of(&session);

    let problems: Vec<_> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            DebugEvent::Problem(diagnostic) => Some(diagnostic),
            _ => None,
        })
        .collect();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, "emu.dos.unsupported");
    assert_eq!(problems[0].severity, Severity::Warning);
}

#[test]
fn a_program_reading_a_line_waits_for_the_user_to_type_it() {
    let mut cpu = machine();
    // Buffer at DS:0100 (size 10) / MOV AH, 0Ah / MOV DX, 0100h / INT 21h / MOV AX, 4C00h / INT 21h
    cpu.memory.write8(0x2000, 0x0100, 10);
    write_code(
        &mut cpu,
        &[0xB4, 0x0A, 0xBA, 0x00, 0x01, 0xCD, 0x21, 0xB8, 0x00, 0x4C, 0xCD, 0x21],
    );
    let (session, events) = session(cpu, SourceMap::new(), &[]);

    session.resume();
    events.wait_for_input_request(1);
    assert!(
        session.wait_exit(Duration::ZERO).is_none(),
        "the program waits for the keyboard instead of reading Enter"
    );
    assert_eq!(session.state(), SessionState::Running);

    // The line arrives in two parts: the program asks again in between, then goes on by itself.
    let mark = events.count();
    session.send_input("An");
    events.wait_for_input_request(mark);
    session.send_input("a\r");
    exit_of(&session);

    assert_eq!(
        session.read_memory(0x2000, 0x0101, 4).bytes,
        [3, b'A', b'n', b'a'],
        "count, then the characters"
    );
    assert!(
        events.outputs().concat().starts_with("Ana"),
        "the typed line is echoed: {:?}",
        events.outputs()
    );
    let requests = events
        .all()
        .iter()
        .filter(|event| matches!(event, DebugEvent::WaitingForInput))
        .count();
    assert_eq!(requests, 2, "{:?}", events.all());
}

#[test]
fn read_character_returns_the_key_typed_before_the_program_ran() {
    let mut cpu = machine();
    // MOV AH, 01h / INT 21h / HLT
    write_code(&mut cpu, &[0xB4, 0x01, 0xCD, 0x21, 0xF4]);
    let (session, events) = session(cpu, SourceMap::new(), &[]);

    session.send_input("x");
    session.resume();
    exit_of(&session);

    assert_eq!(session.registers().al(), b'x');
    assert!(
        !events
            .all()
            .iter()
            .any(|event| matches!(event, DebugEvent::WaitingForInput)),
        "{:?}",
        events.all()
    );
}

#[test]
fn stopping_while_the_program_waits_for_a_key_ends_the_session() {
    let mut cpu = machine();
    // MOV AH, 07h / INT 21h (read a key without echo) / HLT
    write_code(&mut cpu, &[0xB4, 0x07, 0xCD, 0x21, 0xF4]);
    let (session, events) = session(cpu, SourceMap::new(), &[]);
    session.resume();
    events.wait_for_input_request(1);

    let asked = Instant::now();
    session.stop();
    let exit = session
        .wait_exit(Duration::from_secs(1))
        .expect("the session ended")
        .unwrap();

    assert!(exit.was_stopped);
    assert!(asked.elapsed() < Duration::from_secs(1));
    events.wait_for(1, |event| matches!(event, DebugEvent::Stopped).then_some(()));
    assert!(
        matches!(events.all().last(), Some(DebugEvent::Stopped)),
        "{:?}",
        events.all()
    );
}

/// The workbench reads the panels and gives the next command from inside its event handler.
#[test]
fn the_event_sink_may_call_back_into_the_session() {
    let mut cpu = machine();
    // MOV AX, 1234h / MOV AX, 4C00h / INT 21h
    write_code(&mut cpu, &[0xB8, 0x34, 0x12, 0xB8, 0x00, 0x4C, 0xCD, 0x21]);
    let handle: Arc<OnceLock<Arc<Emu8086DebugSession>>> = Arc::default();
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink: DebugEventSink = {
        let (handle, seen) = (Arc::clone(&handle), Arc::clone(&seen));
        Arc::new(move |event| {
            let Some(session) = handle.get() else {
                return;
            };
            match event {
                DebugEvent::Paused { line: 2, .. } => {
                    seen.lock()
                        .unwrap()
                        .push(format!("paused with AX={:04X}", session.registers().ax));
                    session.resume();
                }
                DebugEvent::Exited(_) => {
                    let known = session.wait_exit(Duration::ZERO).is_some();
                    seen.lock().unwrap().push(format!("exited, exit known: {known}"));
                    session.close().unwrap();
                }
                _ => {}
            }
        })
    };
    let session = Arc::new(Emu8086DebugSession::new(
        cpu,
        DosInterruptHandler::new(),
        program(),
        main_asm(&[(1, 0x0000), (2, 0x0003)]),
        &[],
        sink,
    ));
    assert!(handle.set(Arc::clone(&session)).is_ok());

    session.step_into();
    exit_of(&*session);

    let deadline = Instant::now() + PATIENCE;
    while seen.lock().unwrap().len() < 2 && Instant::now() < deadline {
        sleep(Duration::from_millis(5));
    }
    assert_eq!(
        *seen.lock().unwrap(),
        ["paused with AX=1234", "exited, exit known: true"]
    );
}

#[test]
fn closing_a_running_session_stops_it() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0x90, 0xEB, 0xFD]); // NOP / JMP 0000
    let (session, _) = session(cpu, SourceMap::new(), &[]);
    session.resume();
    sleep(Duration::from_millis(20));

    session.close().unwrap();

    assert_eq!(session.state(), SessionState::Stopped);
}

#[test]
fn dropping_a_running_session_ends_its_thread() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0x90, 0xEB, 0xFD]); // NOP / JMP 0000
    let (session, events) = session(cpu, SourceMap::new(), &[]);
    session.resume();
    sleep(Duration::from_millis(20));

    drop(session);

    // The worker and the machine hold the sink, and with it this list, until they are gone.
    let deadline = Instant::now() + PATIENCE;
    while Arc::strong_count(&events.0) > 1 && Instant::now() < deadline {
        sleep(Duration::from_millis(5));
    }
    assert_eq!(Arc::strong_count(&events.0), 1, "the worker thread is still alive");
}

// --- The provider ---

/// A .COM program: MOV AX, 1234h / MOV BX, 5678h / MOV AX, 4C00h / INT 21h.
const PROGRAM: [u8; 11] = [0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56, 0xB8, 0x00, 0x4C, 0xCD, 0x21];

/// The listing echoes the bytes of the source; the comment holds a CP437 `ñ` (0xA4).
const SOURCE: &[u8] = b".MODEL tiny\r\n.CODE\r\nORG 100h\r\n    mov ax, 1234h ; a\xA4o\r\n    mov bx, 5678h\r\n    mov ax, 4C00h\r\n    int 21h\r\nEND\r\n";

const LISTING: &[u8] = b"Turbo Assembler\t Version 4.1\t    09/14/26 22:51:55\t    Page 1\r\nmain.asm\r\n\r\n      1\t\t\t\t     .MODEL tiny\r\n      2\t0000\t\t\t     .CODE\r\n      3\t0100\t\t\t     ORG 100h\r\n      4\t0100  B8 1234\t\t\t     mov ax, 1234h ; a\xA4o\r\n      5\t0103  BB 5678\t\t\t     mov bx, 5678h\r\n      6\t0106  B8 4C00\t\t\t     mov ax, 4C00h\r\n      7\t0109  CD 21\t\t\t     int 21h\r\n      8\t\t\t\t     END\r\n";

/// A project folder on disk with the program, its source and its listing.
struct Project(PathBuf);

impl Project {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("idearm-emu8086-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("build")).unwrap();
        std::fs::write(root.join("src/main.asm"), SOURCE).unwrap();
        std::fs::write(root.join("build/main.lst"), LISTING).unwrap();
        std::fs::write(root.join("build/main.com"), PROGRAM).unwrap();
        Self(root)
    }

    fn spec(&self, breakpoints: Vec<Breakpoint>) -> DebugLaunchSpec {
        let tool = |id: &str| ToolInstallation::registered(id, "1.0", "emu8086", HostKind::Win32Console);
        DebugLaunchSpec {
            executable: self.0.join("build/main.com"),
            project_root: self.0.clone(),
            resources: Vec::new(),
            args: Vec::new(),
            environment_installation: tool("emu8086"),
            debugger_installation: tool("emu8086-debug"),
            breakpoints,
            staging_directory: self.0.join("staging"),
            debugger_kind: "emu8086".into(),
            listings: vec![("src/main.asm".into(), self.0.join("build/main.lst"))],
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_provider_debugs_dos_programs_under_the_id_the_use_case_asks_for() {
    let provider = Emu8086DebugEnvironmentProvider;
    assert_eq!(provider.id(), "emu8086");
    assert!(provider.supports(&target_profiles::dos_exe_16()));
    assert!(!provider.supports(&target_profiles::win_pe32_console()));
    assert!(!provider.supports(&target_profiles::linux_elf64()));
}

#[test]
fn the_provider_starts_a_session_on_the_first_source_line_of_the_program() {
    let project = Project::new("launch");
    let events = Recorder::default();
    let breakpoints = vec![breakpoint("src/main.asm", 6, true)];

    let session = Emu8086DebugEnvironmentProvider
        .launch_debug(project.spec(breakpoints), events.sink())
        .unwrap();

    // The path is the one the project uses, so the editor can open it.
    match &events.all()[..] {
        [DebugEvent::Paused { file, line, registers }] => {
            assert_eq!((file.as_str(), *line, registers.ip), ("src/main.asm", 4, 0x0100));
        }
        other => panic!("expected the initial pause, got {other:?}"),
    }

    session.resume();
    let (line, registers) = events.wait_for_pause(1);
    assert_eq!((line, registers.ax, registers.bx), (6, 0x1234, 0x5678));

    session.resume();
    assert_eq!(exit_of(&*session).exit_code, 0);
    session.close().unwrap();
}

#[test]
fn only_the_listing_of_the_entry_module_maps_source_lines() {
    let project = Project::new("modules");
    // The entry listing does not describe the instruction at 0109.
    let unlisted = b"      7\t0109  CD 21\t\t\t     int 21h\r\n";
    let at = LISTING
        .windows(unlisted.len())
        .position(|window| window == unlisted)
        .unwrap();
    std::fs::write(
        project.0.join("build/main.lst"),
        [&LISTING[..at], &LISTING[at + unlisted.len()..]].concat(),
    )
    .unwrap();
    // A second module: its listing counts from its own start, wherever the linker placed its code.
    std::fs::write(project.0.join("src/util.asm"), ".CODE\r\n    int 21h\r\nEND\r\n").unwrap();
    let listing = b"Turbo Assembler\t Version 4.1\r\n      1\t0000\t\t\t     .CODE\r\n      2\t0109  CD 21\t\t\t     int 21h\r\n      3\t\t\t\t     END\r\n";
    std::fs::write(project.0.join("build/util.lst"), listing).unwrap();
    let mut spec = project.spec(vec![breakpoint("src/util.asm", 2, true)]);
    spec.listings
        .push(("src/util.asm".into(), project.0.join("build/util.lst")));
    let events = Recorder::default();

    let session = Emu8086DebugEnvironmentProvider
        .launch_debug(spec, events.sink())
        .unwrap();

    // The breakpoint in the other module resolves to nothing, so the program runs to its end.
    session.resume();
    assert_eq!(exit_of(&*session).exit_code, 0);
    session.close().unwrap();
}

#[test]
fn a_program_without_a_listing_is_still_debugged() {
    let project = Project::new("no-listing");
    std::fs::remove_file(project.0.join("build/main.lst")).unwrap();
    let events = Recorder::default();

    let session = Emu8086DebugEnvironmentProvider
        .launch_debug(project.spec(Vec::new()), events.sink())
        .unwrap();

    assert!(matches!(&events.all()[..], [DebugEvent::Paused { file, line: 0, .. }] if file.is_empty()));
    assert_eq!(session.disassemble(1)[0].text, "MOV AX, 1234h");
    session.close().unwrap();
}

#[test]
fn a_program_that_cannot_be_read_fails_the_launch() {
    let project = Project::new("no-program");
    std::fs::remove_file(project.0.join("build/main.com")).unwrap();
    let events = Recorder::default();

    let failure = Emu8086DebugEnvironmentProvider
        .launch_debug(project.spec(Vec::new()), events.sink())
        .err()
        .unwrap();

    assert_eq!(failure.code, "debug.executable.unreadable");
    assert!(events.all().is_empty());
}
