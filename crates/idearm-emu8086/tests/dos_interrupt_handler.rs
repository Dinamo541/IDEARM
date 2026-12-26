use idearm_emu8086::dos::{CAPTURED_OUTPUT_LIMIT, OUTPUT_CHUNK};
use idearm_emu8086::{Cpu8086, CpuRegisters, DosInterruptHandler, KeyStroke, RealModeMemory, State};

fn setup() -> (Cpu8086, DosInterruptHandler) {
    let registers = CpuRegisters {
        cs: 0x1000,
        ip: 0x0000,
        ds: 0x2000,
        ..CpuRegisters::new()
    };
    (
        Cpu8086::new(registers, RealModeMemory::new()),
        DosInterruptHandler::new(),
    )
}

fn write_bytes(cpu: &mut Cpu8086, offset: u16, bytes: &[u8]) {
    for (index, &byte) in bytes.iter().enumerate() {
        cpu.memory.write8(0x2000, offset + index as u16, byte);
    }
}

#[test]
fn int21h_char_output_and_string_output() {
    let (mut cpu, mut handler) = setup();

    // AH = 02h: print 'X'
    cpu.registers.set_ah(0x02);
    cpu.registers.set_dl(b'X');
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(handler.captured_output(), "X");
    assert!(
        handler.take_output().is_empty(),
        "output is handed out in chunks, on flush"
    );
    handler.flush_output();
    assert_eq!(handler.take_output(), ["X"]);

    // AH = 09h: print the '$'-terminated string at DS:DX
    write_bytes(&mut cpu, 0x0050, b"Hello World!$");
    cpu.registers.set_ah(0x09);
    cpu.registers.dx = 0x0050;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(handler.captured_output(), "XHello World!");
    handler.flush_output();
    assert_eq!(handler.take_output(), ["Hello World!"]);
}

/// A program printing in an endless loop sent one event per character and kept every character
/// forever.
#[test]
fn endless_output_is_chunked_and_the_capture_is_bounded() {
    let (mut cpu, mut handler) = setup();
    let mut chunks = Vec::new();

    let printed = 10 * CAPTURED_OUTPUT_LIMIT;
    for index in 0..printed {
        cpu.registers.set_ah(0x02);
        cpu.registers.set_dl(b'A' + (index % 26) as u8);
        cpu.trigger_interrupt(0x21, &mut handler);
        chunks.extend(handler.take_output());
    }
    handler.flush_output();
    chunks.extend(handler.take_output());

    assert!(handler.captured_output().chars().count() <= 2 * CAPTURED_OUTPUT_LIMIT);
    assert!(chunks.len() <= printed / OUTPUT_CHUNK + 1, "chunks: {}", chunks.len());
    assert_eq!(
        chunks.iter().map(String::len).sum::<usize>(),
        printed,
        "no character is lost"
    );
}

#[test]
fn int21h_exit_process() {
    let (mut cpu, mut handler) = setup();
    cpu.registers.set_ah(0x4C);
    cpu.registers.set_al(42);
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(cpu.state(), State::Terminated);
    assert_eq!(cpu.exit_code(), 42);
}

#[test]
fn int20h_terminate_program() {
    let (mut cpu, mut handler) = setup();
    cpu.trigger_interrupt(0x20, &mut handler);
    assert_eq!(cpu.state(), State::Terminated);
    assert_eq!(cpu.exit_code(), 0);
}

#[test]
fn int21h_interrupt_vectors() {
    let (mut cpu, mut handler) = setup();
    // Set vector 60h to 1234:5678
    cpu.registers.set_ah(0x25);
    cpu.registers.set_al(0x60);
    cpu.registers.ds = 0x1234;
    cpu.registers.dx = 0x5678;
    cpu.trigger_interrupt(0x21, &mut handler);

    // Get vector 60h
    cpu.registers.set_ah(0x35);
    cpu.registers.set_al(0x60);
    cpu.registers.es = 0;
    cpu.registers.bx = 0;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(cpu.registers.es, 0x1234);
    assert_eq!(cpu.registers.bx, 0x5678);
}

#[test]
fn int21h_write_handle_stdout_and_stderr() {
    let (mut cpu, mut handler) = setup();
    let first = b"Output to stdout";
    write_bytes(&mut cpu, 0x0100, first);

    // AH = 40h, BX = 1 (stdout)
    cpu.registers.set_ah(0x40);
    cpu.registers.bx = 1;
    cpu.registers.cx = first.len() as u16;
    cpu.registers.dx = 0x0100;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(!cpu.registers.cf(), "CF is clear on success");
    assert_eq!(
        usize::from(cpu.registers.ax),
        first.len(),
        "AX is the number of bytes written"
    );
    assert_eq!(handler.captured_output(), "Output to stdout");

    let second = b" [err]";
    write_bytes(&mut cpu, 0x0200, second);

    // AH = 40h, BX = 2 (stderr)
    cpu.registers.set_ah(0x40);
    cpu.registers.bx = 2;
    cpu.registers.cx = second.len() as u16;
    cpu.registers.dx = 0x0200;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(!cpu.registers.cf());
    assert_eq!(usize::from(cpu.registers.ax), second.len());
    assert_eq!(handler.captured_output(), "Output to stdout [err]");

    // AH = 40h with a handle that does not exist
    cpu.registers.set_ah(0x40);
    cpu.registers.bx = 3;
    cpu.registers.cx = 5;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(cpu.registers.cf(), "CF is set for an unsupported handle");
    assert_eq!(cpu.registers.ax, 6, "AX is the invalid-handle error");
}

#[test]
fn int21h_read_handle_stdin() {
    let (mut cpu, mut handler) = setup();
    handler.provide_input("INPUT_DATA\r");

    // AH = 3Fh, BX = 0 (stdin), CX = 20
    cpu.registers.set_ah(0x3F);
    cpu.registers.bx = 0;
    cpu.registers.cx = 20;
    cpu.registers.dx = 0x0300;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(!cpu.registers.cf());
    let read = cpu.registers.ax;
    assert!(read > 0, "AX is the number of bytes read");
    let text: String = (0..read)
        .map(|index| char::from(cpu.memory.read8(0x2000, 0x0300 + index)))
        .collect();
    assert_eq!(text, "INPUT_DATA\r\n");

    // AH = 3Fh with a handle that does not exist
    cpu.registers.set_ah(0x3F);
    cpu.registers.bx = 4;
    cpu.registers.cx = 10;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(cpu.registers.cf());
    assert_eq!(cpu.registers.ax, 6);
}

#[test]
fn int21h_get_system_date() {
    let (mut cpu, mut handler) = setup();
    cpu.registers.set_ah(0x2A);
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(cpu.registers.cx >= 2026, "year in CX");
    assert!((1..=12).contains(&cpu.registers.dh()), "month in DH");
    assert!((1..=31).contains(&cpu.registers.dl()), "day in DL");
    assert!(cpu.registers.al() <= 6, "day of the week in AL, Sunday = 0");
}

#[test]
fn int21h_get_system_time() {
    let (mut cpu, mut handler) = setup();
    cpu.registers.set_ah(0x2C);
    cpu.trigger_interrupt(0x21, &mut handler);

    assert!(cpu.registers.ch() <= 23, "hours in CH");
    assert!(cpu.registers.cl() <= 59, "minutes in CL");
    assert!(cpu.registers.dh() <= 59, "seconds in DH");
    assert!(cpu.registers.dl() <= 99, "hundredths in DL");
}

#[test]
fn int10h_cursor_position_tracking() {
    let (mut cpu, mut handler) = setup();
    // Set the cursor on page 0: row 15, column 40
    cpu.registers.set_ah(0x02);
    cpu.registers.set_bh(0);
    cpu.registers.set_dh(15);
    cpu.registers.set_dl(40);
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.cursor_row(0), 15);
    assert_eq!(handler.cursor_col(0), 40);

    // Get the cursor of page 0
    cpu.registers.set_ah(0x03);
    cpu.registers.set_bh(0);
    cpu.registers.set_dh(0);
    cpu.registers.set_dl(0);
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(cpu.registers.dh(), 15);
    assert_eq!(cpu.registers.dl(), 40);
    assert_eq!(cpu.registers.ch(), 6);
    assert_eq!(cpu.registers.cl(), 7);

    // Page 1 is tracked on its own
    cpu.registers.set_ah(0x02);
    cpu.registers.set_bh(1);
    cpu.registers.set_dh(5);
    cpu.registers.set_dl(10);
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.cursor_row(1), 5);
    assert_eq!(handler.cursor_col(1), 10);
    assert_eq!(handler.cursor_row(0), 15, "page 0 is untouched");
}

#[test]
fn int10h_write_character_repeat() {
    let (mut cpu, mut handler) = setup();
    // AH = 09h: write '*' 5 times
    cpu.registers.set_ah(0x09);
    cpu.registers.set_al(b'*');
    cpu.registers.set_bh(0);
    cpu.registers.set_bl(0x0F);
    cpu.registers.cx = 5;
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.captured_output(), "*****");

    // AH = 0Ah: write '#' 3 times
    cpu.registers.set_ah(0x0A);
    cpu.registers.set_al(b'#');
    cpu.registers.set_bh(0);
    cpu.registers.cx = 3;
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.captured_output(), "*****###");
}

#[test]
fn int10h_write_string() {
    let (mut cpu, mut handler) = setup();
    let text = b"HELLO DOS";
    write_bytes(&mut cpu, 0x0500, text);

    // Mode 0: characters only, cursor not updated
    cpu.registers.set_ah(0x13);
    cpu.registers.set_al(0x00);
    cpu.registers.set_bh(0);
    cpu.registers.set_bl(0x07);
    cpu.registers.cx = text.len() as u16;
    cpu.registers.set_dh(2);
    cpu.registers.set_dl(5);
    cpu.registers.es = 0x2000;
    cpu.registers.bp = 0x0500;
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.captured_output(), "HELLO DOS");
    assert_eq!(handler.cursor_row(0), 2);
    assert_eq!(
        handler.cursor_col(0),
        5,
        "mode 0 leaves the cursor where the call put it"
    );

    // Mode 1: characters only, cursor updated
    cpu.registers.set_ah(0x13);
    cpu.registers.set_al(0x01);
    cpu.registers.set_bh(0);
    cpu.registers.set_bl(0x07);
    cpu.registers.cx = 4;
    cpu.registers.set_dh(3);
    cpu.registers.set_dl(10);
    cpu.registers.es = 0x2000;
    cpu.registers.bp = 0x0500; // "HELL"
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.captured_output(), "HELLO DOSHELL");
    assert_eq!(handler.cursor_row(0), 3);
    assert_eq!(handler.cursor_col(0), 14, "mode 1 advances the cursor by the length");

    // Mode 2: characters and attributes interleaved
    write_bytes(&mut cpu, 0x0600, &[b'A', 0x07, b'B', 0x04, b'C', 0x02]);
    cpu.registers.set_ah(0x13);
    cpu.registers.set_al(0x02);
    cpu.registers.set_bh(0);
    cpu.registers.cx = 3;
    cpu.registers.set_dh(10);
    cpu.registers.set_dl(20);
    cpu.registers.es = 0x2000;
    cpu.registers.bp = 0x0600;
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.captured_output(), "HELLO DOSHELLABC");
}

#[test]
fn int1ah_system_timer_ticks() {
    let (mut cpu, mut handler) = setup();
    cpu.registers.set_ah(0x00);
    cpu.registers.set_al(0x55);
    cpu.trigger_interrupt(0x1A, &mut handler);

    let ticks = (u32::from(cpu.registers.cx) << 16) | u32::from(cpu.registers.dx);
    // A day is 1,573,040 ticks at 18.2 Hz.
    assert!(ticks < 1_573_041, "ticks since midnight: {ticks}");
    assert_eq!(cpu.registers.al(), 0, "the midnight rollover flag in AL is clear");
}

#[test]
fn int16h_scan_codes_for_special_and_normal_keys() {
    /// INT 16h AH = 00h: the scan code and character of the next key.
    fn read_key(cpu: &mut Cpu8086, handler: &mut DosInterruptHandler) -> (u8, u8) {
        cpu.registers.set_ah(0x00);
        cpu.trigger_interrupt(0x16, handler);
        (cpu.registers.ah(), cpu.registers.al())
    }

    let (mut cpu, mut handler) = setup();

    // Enter: scan code 1Ch, character 0Dh. Peek first with AH = 01h.
    handler.provide_key(KeyStroke::ENTER);
    cpu.registers.set_ah(0x01);
    cpu.trigger_interrupt(0x16, &mut handler);
    assert!(!cpu.registers.zf(), "ZF is clear when a key is waiting");
    assert_eq!(cpu.registers.ah(), 0x1C);
    assert_eq!(cpu.registers.al(), b'\r');
    assert_eq!(read_key(&mut cpu, &mut handler), (0x1C, b'\r'));

    handler.provide_key(KeyStroke::ESCAPE);
    assert_eq!(read_key(&mut cpu, &mut handler), (0x01, 0x1B));

    // The arrow keys have a scan code and no character.
    handler.provide_key(KeyStroke::UP);
    assert_eq!(read_key(&mut cpu, &mut handler), (0x48, 0x00));
    handler.provide_key(KeyStroke::DOWN);
    assert_eq!(read_key(&mut cpu, &mut handler), (0x50, 0x00));
    handler.provide_key(KeyStroke::LEFT);
    assert_eq!(read_key(&mut cpu, &mut handler), (0x4B, 0x00));
    handler.provide_key(KeyStroke::RIGHT);
    assert_eq!(read_key(&mut cpu, &mut handler), (0x4D, 0x00));

    // The ANSI escape sequence of an arrow key
    handler.provide_input("\x1B[A");
    assert_eq!(read_key(&mut cpu, &mut handler), (0x48, 0x00));

    // The Unicode arrow character
    handler.provide_input("\u{2191}");
    assert_eq!(read_key(&mut cpu, &mut handler), (0x48, 0x00));

    // A letter
    handler.provide_input("A");
    assert_eq!(read_key(&mut cpu, &mut handler), (0x1E, b'A'));
}

#[test]
fn int21h_buffered_input_zero_and_one_max_len() {
    let (mut cpu, mut handler) = setup();
    // Ralf Brown's Interrupt List, INT 21h AH=0Ah:
    // 1. A buffer size of 0 returns at once, memory untouched.
    cpu.memory.write8(0x2000, 0x0100, 0);
    cpu.memory.write8(0x2000, 0x0101, 0x55);
    cpu.memory.write8(0x2000, 0x0102, 0xAA);
    cpu.registers.set_ah(0x0A);
    cpu.registers.dx = 0x0100;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(cpu.memory.read8(0x2000, 0x0100), 0);
    assert_eq!(cpu.memory.read8(0x2000, 0x0101), 0x55, "byte 1 is untouched");
    assert_eq!(cpu.memory.read8(0x2000, 0x0102), 0xAA, "byte 2 is untouched");

    // 2. A buffer size of 1 holds no characters: typing is ignored until Enter.
    cpu.memory.write8(0x2000, 0x0200, 1);
    cpu.memory.write8(0x2000, 0x0201, 0xFF);
    cpu.memory.write8(0x2000, 0x0202, 0xFF);
    cpu.memory.write8(0x2000, 0x0203, 0x77);

    handler.provide_input("hello\r");
    cpu.registers.set_ah(0x0A);
    cpu.registers.dx = 0x0200;
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(cpu.memory.read8(0x2000, 0x0200), 1);
    assert_eq!(cpu.memory.read8(0x2000, 0x0201), 0, "no characters fit");
    assert_eq!(
        cpu.memory.read8(0x2000, 0x0202),
        b'\r',
        "the carriage return ends the line"
    );
    assert_eq!(
        cpu.memory.read8(0x2000, 0x0203),
        0x77,
        "the byte past the buffer is untouched"
    );
}
