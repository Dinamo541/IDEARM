//! Checks the `[run]` values that end up inside a generated DOSBox configuration
//! and batch file.
//!
//! Those files are written from `idearm.toml`, which may come from anyone: a line
//! break in `cycles` or in an argument would add commands of its own. Values are
//! therefore checked against what DOSBox accepts before anything is written, and
//! a DOS program's arguments must fit the 126-character command tail.

use crate::diagnostic::{Diagnostic, Severity};
use crate::model::{RunConfiguration, TargetProfile};

/// DOSBox 0.74-3 clamps larger values to 63 MB; every dialect accepts 1-63 (spike S7).
pub const MIN_MEMSIZE: u32 = 1;
pub const MAX_MEMSIZE: u32 = 63;
/// A DOS program receives at most 126 characters after its name.
pub const MAX_DOS_ARGUMENTS: usize = 126;

const UNSAFE: &str = "&|<>^%\"";

/// The problems that prevent running this configuration; empty when it may run.
pub fn problems(run: &RunConfiguration, target: &TargetProfile) -> Vec<Diagnostic> {
    let mut problems = Vec::new();
    if !target.is_dos() {
        // A native program's arguments reach a batch file (Windows) or GDB's command channel; a line break
        // would start a command of its own there. Emulator settings do not apply.
        for argument in &run.args {
            if argument.chars().any(|c| c < ' ') {
                let shown = printable(argument);
                problems.push(problem(
                    "run.argument.unsafe",
                    format!("Program arguments cannot contain line breaks or control characters: {shown}"),
                    vec![shown],
                ));
            }
        }
        return problems;
    }
    if !is_cycles(&run.cycles) {
        let shown = printable(&run.cycles);
        problems.push(problem(
            "run.cycles.invalid",
            format!("cycles must be auto, max, max N%, fixed N or a number: {shown}"),
            vec![shown],
        ));
    }
    if !(MIN_MEMSIZE..=MAX_MEMSIZE).contains(&run.memsize) {
        problems.push(problem(
            "run.memsize.invalid",
            format!(
                "memsize must be between {MIN_MEMSIZE} and {MAX_MEMSIZE} MB: {}",
                run.memsize
            ),
            vec![
                run.memsize.to_string(),
                MIN_MEMSIZE.to_string(),
                MAX_MEMSIZE.to_string(),
            ],
        ));
    }
    for argument in &run.args {
        if argument
            .chars()
            .any(|c| !(' '..='~').contains(&c) || UNSAFE.contains(c))
        {
            let shown = printable(argument);
            problems.push(problem(
                "run.argument.unsafe",
                format!("Program arguments cannot contain & | < > ^ % or quotes: {shown}"),
                vec![shown],
            ));
        }
    }
    if run.args.join(" ").chars().count() > MAX_DOS_ARGUMENTS {
        problems.push(problem(
            "run.arguments.tooLong",
            format!("A DOS program receives at most {MAX_DOS_ARGUMENTS} characters of arguments."),
            vec![MAX_DOS_ARGUMENTS.to_string()],
        ));
    }
    problems
}

/// `auto`, `max`, `max N%`, `fixed N` or `N`, in any letter case.
fn is_cycles(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let digits =
        |text: &str, max: usize| !text.is_empty() && text.len() <= max && text.bytes().all(|b| b.is_ascii_digit());
    value == "auto"
        || value == "max"
        || value
            .strip_prefix("max ")
            .and_then(|rest| rest.strip_suffix('%'))
            .is_some_and(|n| digits(n, 3))
        || value.strip_prefix("fixed ").is_some_and(|n| digits(n, 7))
        || digits(&value, 7)
}

/// Control characters are shown as \n, \r or \xNN, so the message itself stays on one line.
fn printable(value: &str) -> String {
    let mut text = String::new();
    for c in value.chars() {
        match c {
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            c if c < ' ' => text.push_str(&format!("\\x{:02X}", c as u32)),
            c => text.push(c),
        }
    }
    text
}

fn problem(code: &str, message: String, arguments: Vec<String>) -> Diagnostic {
    Diagnostic::new(Severity::Error, code, message, None, "idearm", "").with_arguments(arguments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::target_profiles;

    fn run(cycles: &str, memsize: u32, args: &[&str]) -> RunConfiguration {
        RunConfiguration {
            cycles: cycles.into(),
            memsize,
            args: args.iter().map(|arg| arg.to_string()).collect(),
            ..RunConfiguration::default()
        }
    }

    fn dos_problems(run: &RunConfiguration) -> Vec<Diagnostic> {
        problems(run, &target_profiles::dos_exe_16())
    }

    #[test]
    fn the_default_run_settings_are_valid() {
        assert!(dos_problems(&RunConfiguration::default()).is_empty());
    }

    #[test]
    fn accepted_cycles() {
        for cycles in ["auto", "max", "MAX 80%", "fixed 3000", "3000"] {
            assert!(dos_problems(&run(cycles, 16, &[])).is_empty(), "{cycles}");
        }
    }

    #[test]
    fn cycles_that_could_inject_lines_are_rejected() {
        for cycles in [
            "auto\r\n[autoexec]",
            "max\nmount d c:\\",
            "fast",
            "",
            "max 1000%",
            "fixed 12345678",
        ] {
            let problems = dos_problems(&run(cycles, 16, &[]));
            assert_eq!(problems[0].code, "run.cycles.invalid", "{cycles:?}");
            assert!(!problems[0].message.contains('\n'));
        }
    }

    #[test]
    fn memory_outside_what_every_dialect_accepts_is_rejected() {
        assert_eq!(dos_problems(&run("auto", 64, &[]))[0].code, "run.memsize.invalid");
        assert_eq!(dos_problems(&run("auto", 0, &[]))[0].code, "run.memsize.invalid");
    }

    #[test]
    fn arguments_that_would_add_batch_commands_are_rejected() {
        let problems = dos_problems(&run("auto", 16, &["ok", "x\r\nmount d c:\\"]));
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].code, "run.argument.unsafe");
        assert_eq!(problems[0].arguments, ["x\\r\\nmount d c:\\"]);
    }

    #[test]
    fn arguments_longer_than_the_dos_command_tail_are_rejected() {
        let long = "a".repeat(127);
        assert_eq!(
            dos_problems(&run("auto", 16, &[&long]))[0].code,
            "run.arguments.tooLong"
        );
    }

    #[test]
    fn emulator_settings_do_not_apply_to_native_targets() {
        assert!(problems(&run("whatever\n", 0, &["a b"]), &target_profiles::win_pe64_console()).is_empty());
    }

    #[test]
    fn a_native_argument_with_a_line_break_is_rejected() {
        let problems = problems(&run("auto", 16, &["x\n-gdb-exit"]), &target_profiles::linux_elf64());
        assert_eq!(problems[0].code, "run.argument.unsafe");
    }
}
