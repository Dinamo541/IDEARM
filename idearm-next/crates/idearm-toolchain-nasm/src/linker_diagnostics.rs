//! Reads GNU ld output. ld names itself by the path it was started with, so on
//! Windows a line starts with `C:/msys64/ucrt64/bin/ld.exe:`. Observed with ld 2.46:
//!
//! ```text
//! .../ld.exe: obj/main.obj: in function `main':
//! C:/project//src/main.asm:6:(.text+0x1): undefined reference to `WriteFileX'      (debug build, DWARF)
//! .../ld.exe: obj/main.obj:src/main.asm:(.text+0x1): undefined reference to `WriteFileX'   (release build)
//! .../ld.exe: warning: cannot find entry symbol main; defaulting to 0000000140001000
//! .../ld.exe: cannot find -lkernel33: No such file or directory
//! .../ld.exe: i386 architecture of input file `w32.obj' is incompatible with i386:x86-64 output
//! ```
//!
//! A missing entry label is only a warning to ld, but the program it writes
//! starts at an arbitrary instruction, so it is reported as an error and the
//! build fails.

use std::sync::LazyLock;

use idearm_domain::diagnostic::{Diagnostic, Location, Severity};
use idearm_domain::port::DiagnosticParser;
use regex::Regex;

use crate::lines;

/// "ld:", "ld.exe:" or a path ending in one of them; a drive letter's colon is not the separator.
static FROM_LD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:[A-Za-z]:)?[^:]*?\bld(?:\.bfd)?(?:\.exe)?:\s*(.*)$").unwrap());
static WARNING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^warning:\s*(.*)$").unwrap());
static IN_FUNCTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^.*:\s*in function .*$").unwrap());
/// object:source:(section+offset): message
static OBJECT_SOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[A-Za-z]:)?[^:]+:((?:[A-Za-z]:)?[^:()]+):\(.+?\):\s*(.*)$").unwrap());
/// object:(section+offset): message
static OBJECT_ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^((?:[A-Za-z]:)?[^:]+):\(.+?\):\s*(.*)$").unwrap());
/// source:line:(section+offset): message, or source:line: message
static SOURCE_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:[A-Za-z]:)?[^:]+):(\d+):(?:\(.+?\):)?\s*(.*)$").unwrap());

#[derive(Debug, Clone, Copy, Default)]
pub struct GnuLinkerDiagnosticParser;

impl DiagnosticParser for GnuLinkerDiagnosticParser {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        let mut result = Vec::new();
        for raw in lines(output) {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            // Older ld versions print object lines without their own name in front.
            let from_ld = FROM_LD.captures(line);
            if from_ld.is_none()
                && let Some(source_line) = SOURCE_LINE.captures(line)
            {
                let path = source_paths(&source_name(source_line[1].trim()));
                result.push(located(&source_line[3], path, source_line[2].parse().ok(), raw));
                continue;
            }
            let from_linker = from_ld.is_some();
            let message = from_ld
                .as_ref()
                .map_or(line, |captures| captures.get(1).map_or("", |text| text.as_str().trim()));
            if IN_FUNCTION.is_match(message) {
                // Context for the next line, which carries the error itself.
                continue;
            }
            if from_linker && let Some(warning) = WARNING.captures(message) {
                let text = warning[1].trim();
                let severity = if text.starts_with("cannot find entry symbol") {
                    Severity::Error
                } else {
                    Severity::Warning
                };
                result.push(Diagnostic::new(severity, "", text, None, "ld", raw));
                continue;
            }
            if let Some(object_source) = OBJECT_SOURCE.captures(message) {
                result.push(located(
                    &object_source[2],
                    source_paths(object_source[1].trim()),
                    None,
                    raw,
                ));
                continue;
            }
            if let Some(object_only) = OBJECT_ONLY.captures(message) {
                result.push(located(&object_only[2], source_paths(object_only[1].trim()), None, raw));
                continue;
            }
            if from_linker {
                result.push(Diagnostic::new(Severity::Error, "", message, None, "ld", raw));
            }
        }
        result
    }
}

/// With debug information ld joins NASM's compilation folder and the source name
/// as NASM received it: `C:/project/src/` + `/` + `src/main.asm`. The name after
/// the join is the project-relative path.
fn source_name(reported: &str) -> String {
    let path = reported.replace('\\', "/");
    // A path may itself start with "//"; the join is looked for after its first character.
    match path.get(1..).and_then(|rest| rest.find("//")) {
        Some(join) => path[join + 3..].to_string(),
        None => reported.to_string(),
    }
}

fn located(message: &str, path: String, line: Option<u32>, raw: &str) -> Diagnostic {
    Diagnostic::new(
        Severity::Error,
        "",
        message.trim(),
        Some(Location::new(path, line, None)),
        "ld",
        raw,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(output: &str) -> Vec<Diagnostic> {
        GnuLinkerDiagnosticParser.parse(output, &|path: &str| path.to_string())
    }

    #[test]
    fn parses_undefined_reference() {
        let diagnostics = parse("build/obj/main.obj:(.text+0x1a): undefined reference to `ExitProcess'\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert_eq!(diagnostics[0].location.as_ref().unwrap().path, "build/obj/main.obj");
        assert!(diagnostics[0].message.contains("undefined reference"));
    }

    #[test]
    fn parses_ld_warning() {
        let diagnostics = parse("ld: warning: cannot find entry symbol _start; defaulting to 0000000000401000\n");
        assert_eq!(diagnostics.len(), 1);
        // ld only warns, but the program would start at an arbitrary instruction.
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert!(diagnostics[0].message.contains("cannot find entry symbol"));
    }

    #[test]
    fn parses_file_with_line() {
        let diagnostics = parse("src/main.asm:10: undefined reference to `_start'\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].location,
            Some(Location::new("src/main.asm", Some(10), None))
        );
    }

    /// Lines exactly as ld 2.46 from MSYS2 prints them when started by its full path.
    #[test]
    fn reads_windows_ld_output() {
        let ld = "C:\\msys64\\ucrt64\\bin\\ld.exe: ";
        let output = [
            format!("{ld}C:\\stage\\obj\\main.obj: in function `main':"),
            "C:\\proj\\/src/main.asm:6:(.text+0x1): undefined reference to `WriteFileX'".to_string(),
            format!("{ld}C:\\stage\\obj\\main.obj:src/main.asm:(.text+0x1): undefined reference to `ExitProcessX'"),
            format!("{ld}warning: cannot find entry symbol main; defaulting to 0000000140001000"),
            format!("{ld}cannot find -lkernel33: No such file or directory"),
            format!("{ld}warning: something harmless"),
            String::new(),
        ]
        .join("\n");

        let diagnostics = parse(&output);

        assert_eq!(diagnostics.len(), 5, "{diagnostics:?}");
        // The compilation folder joined to the name is dropped: the name is the project-relative path.
        assert_eq!(
            diagnostics[0].location,
            Some(Location::new("src/main.asm", Some(6), None))
        );
        assert_eq!(diagnostics[0].message, "undefined reference to `WriteFileX'");
        assert_eq!(diagnostics[1].location, Some(Location::new("src/main.asm", None, None)));
        assert_eq!(diagnostics[2].severity, Severity::Error);
        assert!(diagnostics[2].message.starts_with("cannot find entry symbol main"));
        assert_eq!(diagnostics[3].location, None);
        assert_eq!(
            diagnostics[3].message,
            "cannot find -lkernel33: No such file or directory"
        );
        assert_eq!(diagnostics[4].severity, Severity::Warning);
    }

    #[test]
    fn the_compilation_folder_is_dropped_from_a_source_name() {
        assert_eq!(source_name("C:/project/src//src/main.asm"), "src/main.asm");
        assert_eq!(source_name("C:\\proj\\/src/main.asm"), "src/main.asm");
        assert_eq!(source_name("src/main.asm"), "src/main.asm");
    }
}
