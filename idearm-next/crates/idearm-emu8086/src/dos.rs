//! High-level MS-DOS and PC BIOS services: INT 20h, INT 21h, INT 10h, INT 16h and INT 1Ah.
//!
//! Console output is kept two ways: [`DosInterruptHandler::captured_output`] is the tail of
//! everything printed, and [`DosInterruptHandler::take_output`] hands out what was printed
//! since the last call, in chunks, for a console that follows the program as it runs.
//!
//! Keys come from a [`Keyboard`], a queue another thread may fill while the program runs.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::{Datelike, Local, Timelike};

use crate::cpu::{Cpu8086, InterruptHandler, State};

/// How much of the printed text [`DosInterruptHandler::captured_output`] keeps, in characters:
/// a program printing forever must not fill the heap.
pub const CAPTURED_OUTPUT_LIMIT: usize = 64 * 1024;
/// Printed characters are handed out in chunks of about this size, not one per character.
pub const OUTPUT_CHUNK: usize = 4096;

/// A key press: the PC keyboard scan code and the character it types (NUL for keys without one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyStroke {
    pub scan_code: u8,
    pub ascii: char,
}

impl KeyStroke {
    pub const ENTER: KeyStroke = KeyStroke {
        scan_code: 0x1C,
        ascii: '\r',
    };
    pub const ESCAPE: KeyStroke = KeyStroke {
        scan_code: 0x01,
        ascii: '\x1B',
    };
    pub const BACKSPACE: KeyStroke = KeyStroke {
        scan_code: 0x0E,
        ascii: '\x08',
    };
    pub const TAB: KeyStroke = KeyStroke {
        scan_code: 0x0F,
        ascii: '\t',
    };
    pub const UP: KeyStroke = KeyStroke {
        scan_code: 0x48,
        ascii: '\0',
    };
    pub const DOWN: KeyStroke = KeyStroke {
        scan_code: 0x50,
        ascii: '\0',
    };
    pub const LEFT: KeyStroke = KeyStroke {
        scan_code: 0x4B,
        ascii: '\0',
    };
    pub const RIGHT: KeyStroke = KeyStroke {
        scan_code: 0x4D,
        ascii: '\0',
    };

    pub const fn new(scan_code: u8, ascii: char) -> Self {
        Self { scan_code, ascii }
    }

    /// The key that types `c`. Line feed is Enter too, and the arrow characters are the arrow keys.
    pub fn for_char(c: char) -> Self {
        match c {
            '\r' | '\n' => Self::ENTER,
            '\x1B' => Self::ESCAPE,
            '\x08' => Self::BACKSPACE,
            '\t' => Self::TAB,
            '\u{2191}' => Self::UP,
            '\u{2193}' => Self::DOWN,
            '\u{2190}' => Self::LEFT,
            '\u{2192}' => Self::RIGHT,
            ' ' => Self::new(0x39, ' '),
            _ => Self::new(scan_code_for_ascii(c), c),
        }
    }

    /// What a program reads in AL: the low byte of the character.
    fn code(self) -> u8 {
        low_byte(self.ascii)
    }
}

/// The scan code of the key that types a letter or digit; zero for anything else.
pub fn scan_code_for_ascii(c: char) -> u8 {
    match c.to_lowercase().next().unwrap_or(c) {
        '1' => 0x02,
        '2' => 0x03,
        '3' => 0x04,
        '4' => 0x05,
        '5' => 0x06,
        '6' => 0x07,
        '7' => 0x08,
        '8' => 0x09,
        '9' => 0x0A,
        '0' => 0x0B,
        'q' => 0x10,
        'w' => 0x11,
        'e' => 0x12,
        'r' => 0x13,
        't' => 0x14,
        'y' => 0x15,
        'u' => 0x16,
        'i' => 0x17,
        'o' => 0x18,
        'p' => 0x19,
        'a' => 0x1E,
        's' => 0x1F,
        'd' => 0x20,
        'f' => 0x21,
        'g' => 0x22,
        'h' => 0x23,
        'j' => 0x24,
        'k' => 0x25,
        'l' => 0x26,
        'z' => 0x2C,
        'x' => 0x2D,
        'c' => 0x2E,
        'v' => 0x2F,
        'b' => 0x30,
        'n' => 0x31,
        'm' => 0x32,
        _ => 0x00,
    }
}

fn low_byte(c: char) -> u8 {
    c as u32 as u8
}

/// The keys typed and not read yet. Clones share one queue, so the IDE can type from its own
/// thread while the emulator runs.
#[derive(Debug, Clone, Default)]
pub struct Keyboard {
    keys: Arc<Mutex<VecDeque<KeyStroke>>>,
}

impl Keyboard {
    pub fn new() -> Self {
        Self::default()
    }

    fn keys(&self) -> MutexGuard<'_, VecDeque<KeyStroke>> {
        // A panic while the queue was held cannot leave it half-updated.
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Types `input`. The ANSI sequences `ESC [ A` to `ESC [ D` are the arrow keys.
    pub fn provide_input(&self, input: &str) {
        let chars: Vec<char> = input.chars().collect();
        let mut keys = self.keys();
        let mut index = 0;
        while index < chars.len() {
            if chars[index] == '\x1B' && index + 2 < chars.len() && chars[index + 1] == '[' {
                let arrow = match chars[index + 2] {
                    'A' => Some(KeyStroke::UP),
                    'B' => Some(KeyStroke::DOWN),
                    'C' => Some(KeyStroke::RIGHT),
                    'D' => Some(KeyStroke::LEFT),
                    _ => None,
                };
                if let Some(arrow) = arrow {
                    keys.push_back(arrow);
                    index += 3;
                    continue;
                }
            }
            keys.push_back(KeyStroke::for_char(chars[index]));
            index += 1;
        }
    }

    pub fn provide_key(&self, key: KeyStroke) {
        self.keys().push_back(key);
    }

    pub fn is_empty(&self) -> bool {
        self.keys().is_empty()
    }

    fn take(&self) -> Option<KeyStroke> {
        self.keys().pop_front()
    }

    fn peek(&self) -> Option<KeyStroke> {
        self.keys().front().copied()
    }
}

/// A service the program used that the emulator only pretends to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DosProblem {
    pub code: String,
    pub message: String,
    pub arguments: Vec<String>,
}

#[derive(Default)]
pub struct DosInterruptHandler {
    /// The last characters printed, for [`Self::captured_output`].
    captured: String,
    captured_chars: usize,
    /// Printed and not yet moved to `chunks`.
    pending: String,
    pending_chars: usize,
    /// Output ready for [`Self::take_output`].
    chunks: Vec<String>,
    problems: Vec<DosProblem>,
    keyboard: Keyboard,
    /// Text-mode cursor per video page (row 0..=24, column 0..=79).
    cursor_row: [u8; 8],
    cursor_col: [u8; 8],
    interactive: bool,
    /// Unsupported functions already reported, so each is explained once.
    reported: HashSet<u16>,
    /// The line INT 21h 0Ah was reading when the keyboard ran dry.
    line_in_progress: Option<Vec<char>>,
    /// The bytes INT 21h 3Fh had read when the keyboard ran dry.
    read_in_progress: Option<u16>,
}

impl DosInterruptHandler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes keyboard reads wait for keys, as DOS does, instead of answering Enter at once.
    ///
    /// A read that finds no key leaves the CPU in [`State::WaitingForInput`] on the `INT`
    /// instruction; type on the [`Keyboard`] and call [`Cpu8086::input_arrived`] to continue.
    /// Without this, an empty keyboard answers Enter, which keeps scripted runs from stopping.
    pub fn enable_interactive_input(&mut self) {
        self.interactive = true;
    }

    /// The keyboard the program reads; clone it to type from another thread.
    pub fn keyboard(&self) -> &Keyboard {
        &self.keyboard
    }

    pub fn provide_input(&self, input: &str) {
        self.keyboard.provide_input(input);
    }

    pub fn provide_key(&self, key: KeyStroke) {
        self.keyboard.provide_key(key);
    }

    pub fn cursor_row(&self, page: u8) -> u8 {
        self.cursor_row[usize::from(page & 7)]
    }

    pub fn cursor_col(&self, page: u8) -> u8 {
        self.cursor_col[usize::from(page & 7)]
    }

    /// The last [`CAPTURED_OUTPUT_LIMIT`] characters the program printed (up to twice that
    /// between trims).
    pub fn captured_output(&self) -> &str {
        &self.captured
    }

    /// Makes what the program printed since the last flush available to [`Self::take_output`].
    /// Output also becomes available on its own once [`OUTPUT_CHUNK`] characters are pending.
    pub fn flush_output(&mut self) {
        if !self.pending.is_empty() {
            self.chunks.push(std::mem::take(&mut self.pending));
            self.pending_chars = 0;
        }
    }

    pub fn has_output(&self) -> bool {
        !self.chunks.is_empty()
    }

    /// The flushed output, oldest first. Whoever runs the CPU must drain this regularly: a
    /// program printing forever keeps adding chunks.
    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.chunks)
    }

    pub fn has_problems(&self) -> bool {
        !self.problems.is_empty()
    }

    /// The unsupported services the program used since the last call.
    pub fn take_problems(&mut self) -> Vec<DosProblem> {
        std::mem::take(&mut self.problems)
    }

    fn handle_int21(&mut self, cpu: &mut Cpu8086) -> bool {
        let ah = cpu.registers.ah();
        match ah {
            0x00 => terminate(cpu, 0),
            // Read a character with echo. DOS echoes Backspace as a cursor move; the console
            // shows it by removing the last character.
            0x01 => {
                if let Some(c) = self.next_char(cpu) {
                    self.emit_char(c);
                    cpu.registers.set_al(low_byte(c));
                }
            }
            // Display the character in DL.
            0x02 => {
                let dl = cpu.registers.dl();
                self.emit_char(char::from(dl));
                cpu.registers.set_al(dl);
            }
            // Direct console I/O.
            0x06 => {
                if cpu.registers.dl() != 0xFF {
                    self.emit_char(char::from(cpu.registers.dl()));
                } else if self.keyboard.is_empty() {
                    cpu.registers.set_zf(true);
                    cpu.registers.set_al(0);
                } else if let Some(c) = self.next_char(cpu) {
                    cpu.registers.set_zf(false);
                    cpu.registers.set_al(low_byte(c));
                }
            }
            // Character input without echo.
            0x07 | 0x08 => {
                if let Some(c) = self.next_char(cpu) {
                    cpu.registers.set_al(low_byte(c));
                }
            }
            0x09 => self.print_dollar_string(cpu),
            0x0A => self.buffered_input(cpu),
            // Check input status.
            0x0B => cpu.registers.set_al(if self.keyboard.is_empty() { 0x00 } else { 0xFF }),
            // Set interrupt vector AL to DS:DX.
            0x25 => {
                let entry = u32::from(cpu.registers.al()) * 4;
                cpu.memory.write_physical16(entry, cpu.registers.dx);
                cpu.memory.write_physical16(entry + 2, cpu.registers.ds);
            }
            // Get the system date; AL is the day of the week, Sunday = 0.
            0x2A => {
                let today = Local::now().date_naive();
                cpu.registers.set_al(today.weekday().num_days_from_sunday() as u8);
                cpu.registers.cx = today.year() as u16;
                cpu.registers.set_dh(today.month() as u8);
                cpu.registers.set_dl(today.day() as u8);
            }
            // Get the system time, to hundredths of a second.
            0x2C => {
                let now = Local::now().time();
                cpu.registers.set_ch(now.hour() as u8);
                cpu.registers.set_cl(now.minute() as u8);
                cpu.registers.set_dh(now.second() as u8);
                cpu.registers.set_dl((now.nanosecond() / 10_000_000).min(99) as u8);
            }
            // Get the DOS version: 5.0.
            0x30 => {
                cpu.registers.set_al(5);
                cpu.registers.set_ah(0);
                cpu.registers.bx = 0xFF00;
                cpu.registers.cx = 0;
            }
            // Get interrupt vector AL into ES:BX.
            0x35 => {
                let entry = u32::from(cpu.registers.al()) * 4;
                cpu.registers.bx = cpu.memory.read_physical16(entry);
                cpu.registers.es = cpu.memory.read_physical16(entry + 2);
            }
            0x3F => self.read_handle(cpu),
            0x40 => self.write_handle(cpu),
            0x4C => {
                let exit_code = cpu.registers.al();
                terminate(cpu, exit_code);
            }
            _ => {
                // The program keeps running as before, but the student learns why a file or
                // clock call did nothing.
                if self.reported.insert(u16::from(ah)) {
                    self.problem(
                        "emu.dos.unsupported",
                        format!(
                            "The built-in emulator does not provide INT 21h function {ah:02X}h; it returned without doing anything. Debug programs that use it with the external debugger."
                        ),
                        format!("{ah:02X}"),
                    );
                }
                cpu.registers.set_al(0);
            }
        }
        true
    }

    /// INT 21h 09h: print the `$`-terminated string at DS:DX.
    fn print_dollar_string(&mut self, cpu: &mut Cpu8086) {
        let (segment, start) = (cpu.registers.ds, cpu.registers.dx);
        let mut offset = start;
        let mut text = String::new();
        let mut length = 0;
        // A string without its '$' is a classic mistake; DOS prints until it happens to find
        // one. The segment holds 64 KiB, so a string longer than that never ends: stop and
        // explain instead of hanging.
        loop {
            let byte = cpu.memory.read8(segment, offset);
            if byte == b'$' {
                break;
            }
            if length >= 0x10000 {
                let address = format!("{segment:04X}:{start:04X}");
                cpu.fail(
                    "emu.string.unterminated",
                    format!(
                        "INT 21h function 09h printed 64 KiB without finding the '$' that ends the string at {address}."
                    ),
                    vec![address],
                );
                return;
            }
            text.push(char::from(byte));
            length += 1;
            offset = offset.wrapping_add(1);
        }
        self.emit(&text);
        cpu.registers.set_al(b'$');
    }

    /// INT 21h 0Ah: read an edited line into the buffer at DS:DX.
    fn buffered_input(&mut self, cpu: &mut Cpu8086) {
        let (segment, offset) = (cpu.registers.ds, cpu.registers.dx);
        let capacity = usize::from(cpu.memory.read8(segment, offset));
        // Ralf Brown's Interrupt List, INT 21h AH=0Ah: when the first byte (the buffer size) is
        // 0, the function returns at once without waiting for input or changing memory.
        if capacity == 0 {
            return;
        }
        // The buffer size counts the carriage return that ends the line.
        let max_chars = capacity - 1;
        let mut line = self.line_in_progress.take().unwrap_or_default();
        loop {
            let Some(c) = self.next_char(cpu) else {
                self.line_in_progress = Some(line);
                return;
            };
            match c {
                '\r' | '\n' => {
                    // DOS echoes Enter as a carriage return only; the program prints its own
                    // line feed.
                    self.emit_char('\r');
                    break;
                }
                '\x08' => {
                    if line.pop().is_some() {
                        self.emit_char('\x08');
                    }
                }
                // A full buffer drops what is typed and keeps waiting for Enter.
                _ if line.len() < max_chars => {
                    self.emit_char(c);
                    line.push(c);
                }
                _ => {}
            }
        }
        cpu.memory.write8(segment, offset.wrapping_add(1), line.len() as u8);
        let text = offset.wrapping_add(2);
        for (index, &c) in line.iter().enumerate() {
            cpu.memory.write8(segment, text.wrapping_add(index as u16), low_byte(c));
        }
        cpu.memory.write8(segment, text.wrapping_add(line.len() as u16), b'\r');
    }

    /// INT 21h 3Fh: read from a handle. Only the keyboard (handle 0) exists.
    fn read_handle(&mut self, cpu: &mut Cpu8086) {
        let handle = cpu.registers.bx;
        if handle != 0 {
            self.unsupported_handle(cpu, 0x3F, handle);
            return;
        }
        let count = cpu.registers.cx;
        let (segment, offset) = (cpu.registers.ds, cpu.registers.dx);
        let mut read = self.read_in_progress.take().unwrap_or(0);
        while read < count {
            let Some(c) = self.next_char(cpu) else {
                self.read_in_progress = Some(read);
                return;
            };
            if c == '\r' || c == '\n' {
                // A line read from the console ends in CR LF, as far as the buffer allows.
                self.emit("\r\n");
                cpu.memory.write8(segment, offset.wrapping_add(read), b'\r');
                read += 1;
                if read < count {
                    cpu.memory.write8(segment, offset.wrapping_add(read), b'\n');
                    read += 1;
                }
                break;
            }
            self.emit_char(c);
            cpu.memory.write8(segment, offset.wrapping_add(read), low_byte(c));
            read += 1;
        }
        cpu.registers.ax = read;
        cpu.registers.set_cf(false);
    }

    /// INT 21h 40h: write to a handle. Only the console (handles 1 and 2) exists.
    fn write_handle(&mut self, cpu: &mut Cpu8086) {
        let handle = cpu.registers.bx;
        if handle != 1 && handle != 2 {
            self.unsupported_handle(cpu, 0x40, handle);
            return;
        }
        let count = cpu.registers.cx;
        let (segment, offset) = (cpu.registers.ds, cpu.registers.dx);
        if count > 0 {
            let text: String = (0..count)
                .map(|index| char::from(cpu.memory.read8(segment, offset.wrapping_add(index))))
                .collect();
            self.emit(&text);
        }
        cpu.registers.ax = count;
        cpu.registers.set_cf(false);
    }

    /// Fails a file call the DOS way: CF set and AX = 6, "invalid handle".
    fn unsupported_handle(&mut self, cpu: &mut Cpu8086, function: u8, handle: u16) {
        if self.reported.insert(0x2100 | u16::from(function)) {
            self.problem(
                "emu.dos.unsupported",
                format!(
                    "The built-in emulator does not provide INT 21h function {function:02X}h for file handle {handle}; it returned without doing anything."
                ),
                format!("{function:02X}h:{handle}"),
            );
        }
        cpu.registers.set_cf(true);
        cpu.registers.ax = 6;
    }

    fn handle_int10(&mut self, cpu: &mut Cpu8086) -> bool {
        let ah = cpu.registers.ah();
        let page = usize::from(cpu.registers.bh() & 7);
        match ah {
            // Set video mode: the console is always 80x25 text.
            0x00 => {}
            // Set cursor position (DH = row, DL = column, BH = page).
            0x02 => {
                self.cursor_row[page] = cpu.registers.dh().min(24);
                self.cursor_col[page] = cpu.registers.dl().min(79);
            }
            // Get cursor position and shape.
            0x03 => {
                cpu.registers.set_ch(6);
                cpu.registers.set_cl(7);
                cpu.registers.set_dh(self.cursor_row[page]);
                cpu.registers.set_dl(self.cursor_col[page]);
            }
            // Write the character in AL, CX times.
            0x09 | 0x0A => {
                let count = usize::from(cpu.registers.cx);
                if count > 0 {
                    let text = String::from(char::from(cpu.registers.al())).repeat(count);
                    self.emit(&text);
                }
            }
            // Teletype output of the character in AL.
            0x0E => {
                let c = char::from(cpu.registers.al());
                self.emit_char(c);
                match c {
                    '\r' => self.cursor_col[page] = 0,
                    '\n' => self.cursor_row[page] = (self.cursor_row[page] + 1).min(24),
                    '\x08' => self.cursor_col[page] = self.cursor_col[page].saturating_sub(1),
                    _ => {
                        self.cursor_col[page] += 1;
                        if self.cursor_col[page] >= 80 {
                            self.cursor_col[page] = 0;
                            self.cursor_row[page] = (self.cursor_row[page] + 1).min(24);
                        }
                    }
                }
            }
            // Get the current video mode: 80x25 colour text, page 0.
            0x0F => {
                cpu.registers.set_al(3);
                cpu.registers.set_ah(80);
                cpu.registers.set_bh(0);
            }
            // Write the string at ES:BP (CX = length, DH/DL = position, AL = mode).
            0x13 => {
                let mode = cpu.registers.al();
                let count = usize::from(cpu.registers.cx);
                let (segment, offset) = (cpu.registers.es, cpu.registers.bp);
                let has_attributes = mode & 2 != 0;
                let update_cursor = mode & 1 != 0;

                self.cursor_row[page] = cpu.registers.dh().min(24);
                self.cursor_col[page] = cpu.registers.dl().min(79);

                if count > 0 {
                    let step = if has_attributes { 2 } else { 1 };
                    let text: String = (0..count)
                        .map(|index| char::from(cpu.memory.read8(segment, offset.wrapping_add((index * step) as u16))))
                        .collect();
                    self.emit(&text);

                    if update_cursor {
                        let total = usize::from(self.cursor_col[page]) + count;
                        self.cursor_row[page] = (usize::from(self.cursor_row[page]) + total / 80).min(24) as u8;
                        self.cursor_col[page] = (total % 80) as u8;
                    }
                }
            }
            _ => self.unsupported_bios(0x10, ah),
        }
        true
    }

    fn handle_int16(&mut self, cpu: &mut Cpu8086) -> bool {
        let ah = cpu.registers.ah();
        match ah {
            // Read a key: AH = scan code, AL = character.
            0x00 | 0x10 => {
                if let Some(key) = self.next_key(cpu) {
                    cpu.registers.set_al(key.code());
                    cpu.registers.set_ah(key.scan_code);
                }
            }
            // Check for a key without taking it.
            0x01 | 0x11 => match self.keyboard.peek() {
                None => cpu.registers.set_zf(true),
                Some(key) => {
                    cpu.registers.set_zf(false);
                    cpu.registers.set_al(key.code());
                    cpu.registers.set_ah(key.scan_code);
                }
            },
            _ => self.unsupported_bios(0x16, ah),
        }
        true
    }

    fn handle_int1a(&mut self, cpu: &mut Cpu8086) -> bool {
        let ah = cpu.registers.ah();
        match ah {
            // Read the system timer: ticks since midnight, about 18.2 per second.
            0x00 => {
                let now = Local::now().time();
                let seconds =
                    f64::from(now.num_seconds_from_midnight()) + f64::from(now.nanosecond()) / 1_000_000_000.0;
                let ticks = (seconds * (1_193_182.0 / 65_536.0)) as u32;
                cpu.registers.cx = (ticks >> 16) as u16;
                cpu.registers.dx = ticks as u16;
                // AL is the midnight rollover flag.
                cpu.registers.set_al(0);
            }
            _ => self.unsupported_bios(0x1A, ah),
        }
        true
    }

    fn unsupported_bios(&mut self, interrupt: u8, function: u8) {
        if self.reported.insert((u16::from(interrupt) << 8) | u16::from(function)) {
            self.problem(
                "emu.bios.unsupported",
                format!(
                    "The built-in emulator does not provide INT {interrupt:02X}h function {function:02X}h; it returned without doing anything."
                ),
                format!("{interrupt:02X}h:{function:02X}"),
            );
        }
    }

    fn problem(&mut self, code: &str, message: String, argument: String) {
        self.problems.push(DosProblem {
            code: code.to_string(),
            message,
            arguments: vec![argument],
        });
    }

    /// The next key, or `None` when the program has to wait for one: the CPU is then
    /// [`State::WaitingForInput`] and the service must return without finishing.
    fn next_key(&mut self, cpu: &mut Cpu8086) -> Option<KeyStroke> {
        if let Some(key) = self.keyboard.take() {
            return Some(key);
        }
        if !self.interactive {
            return Some(KeyStroke::ENTER);
        }
        // The prompt the program printed must be visible before the user is asked to type.
        self.flush_output();
        cpu.wait_for_input();
        None
    }

    fn next_char(&mut self, cpu: &mut Cpu8086) -> Option<char> {
        self.next_key(cpu).map(|key| key.ascii)
    }

    fn emit_char(&mut self, c: char) {
        self.emit(c.encode_utf8(&mut [0; 4]));
    }

    fn emit(&mut self, text: &str) {
        let chars = text.chars().count();

        self.captured.push_str(text);
        self.captured_chars += chars;
        if self.captured_chars > 2 * CAPTURED_OUTPUT_LIMIT {
            let excess = self.captured_chars - CAPTURED_OUTPUT_LIMIT;
            let cut = self
                .captured
                .char_indices()
                .nth(excess)
                .map_or(self.captured.len(), |(index, _)| index);
            self.captured.drain(..cut);
            self.captured_chars = CAPTURED_OUTPUT_LIMIT;
        }

        self.pending.push_str(text);
        self.pending_chars += chars;
        if self.pending_chars >= OUTPUT_CHUNK {
            self.flush_output();
        }
    }
}

fn terminate(cpu: &mut Cpu8086, exit_code: u8) {
    cpu.set_exit_code(exit_code);
    cpu.set_state(State::Terminated);
}

impl InterruptHandler for DosInterruptHandler {
    fn handle_interrupt(&mut self, number: u8, cpu: &mut Cpu8086) -> bool {
        match number {
            0x20 => {
                terminate(cpu, 0);
                true
            }
            0x21 => self.handle_int21(cpu),
            0x10 => self.handle_int10(cpu),
            0x16 => self.handle_int16(cpu),
            0x1A => self.handle_int1a(cpu),
            _ => false,
        }
    }
}
