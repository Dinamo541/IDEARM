//! Where a MASM or TASM source says that a program starts in it.
//!
//! A program has exactly one start. The module that holds it ends with
//! `END main`; every other module of the same program ends with a bare `END`.
//! `.STARTUP` (MASM) and `STARTUPCODE` (TASM) declare the start as well. A second
//! file that declares its own start is therefore not a module but a program of
//! its own, and the linker does not say so: TLINK 3.01 links two of them without
//! a word, starts in the first object and adds up both stacks (verified: two
//! `.STACK 100h` programs gave one entry point and a 200h stack in the map).
//!
//! Only the start of each line is read, without comments. Nothing after the first
//! `END` is assembled, so the scan stops there.

use std::path::Path;

use crate::paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProgramStart {
    /// 1-based line of the declaration.
    pub line: u32,
    /// 1-based column where it begins.
    pub column: u32,
    /// The declaration as written, such as `END MAIN` or `.STARTUP`.
    pub declaration: String,
}

impl ProgramStart {
    /// The start the file declares; nothing when it declares none or cannot be
    /// read (the workspace check and the assembler report an unreadable source).
    pub(crate) fn in_file(file: &Path) -> Option<Self> {
        Self::in_source(&paths::read_source(file).ok()?)
    }

    pub(crate) fn in_source(source: &str) -> Option<Self> {
        for (index, line) in paths::lines(source).enumerate() {
            let code = line.split(';').next().unwrap_or(line);
            let mut words = code.split_whitespace();
            let Some(first) = words.next() else { continue };
            let start = |declaration: String| Self {
                line: index as u32 + 1,
                column: code[..code.find(first).unwrap_or(0)].chars().count() as u32 + 1,
                declaration,
            };
            match first.to_uppercase().as_str() {
                "END" => return words.next().map(|label| start(format!("{first} {label}"))),
                ".STARTUP" | "STARTUPCODE" => return Some(start(first.to_string())),
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(source: &str) -> Option<String> {
        ProgramStart::in_source(source).map(|start| start.declaration)
    }

    #[test]
    fn finds_the_label_after_end() {
        let start =
            ProgramStart::in_source(".CODE\nmain PROC\n    ret\nmain ENDP\n\n  end   main ; start here\n").unwrap();
        assert_eq!((start.line, start.column), (6, 3));
        assert_eq!(start.declaration, "end main");
    }

    #[test]
    fn a_bare_end_is_a_module_of_another_program() {
        assert_eq!(
            declaration(".CODE\nPUBLIC Beep\nBeep PROC\nBeep ENDP\nEND ; no start here\n"),
            None
        );
    }

    #[test]
    fn startup_directives_declare_the_start_too() {
        assert_eq!(
            declaration(".MODEL SMALL\n.CODE\n.STARTUP\n.EXIT\nEND\n").as_deref(),
            Some(".STARTUP")
        );
        assert_eq!(
            declaration("MODEL SMALL\nCODESEG\nSTARTUPCODE\nEXITCODE\nEND\n").as_deref(),
            Some("STARTUPCODE")
        );
    }

    #[test]
    fn comments_and_text_after_the_first_end_are_not_read() {
        assert_eq!(declaration("; END main\n.CODE\nEND\nEND main\n"), None);
    }

    #[test]
    fn ending_directives_of_procedures_and_segments_are_not_the_end_of_the_file() {
        assert_eq!(
            declaration("CODE SEGMENT\nmain PROC\nmain ENDP\nCODE ENDS\nENDS\n"),
            None
        );
    }

    #[test]
    fn an_unreadable_file_declares_nothing() {
        assert_eq!(
            ProgramStart::in_file(Path::new("no-such-folder").join("missing.asm").as_path()),
            None
        );
    }
}
