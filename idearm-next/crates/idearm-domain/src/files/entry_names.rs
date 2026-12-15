//! Checks and normalizes what the user types when creating or renaming an entry
//! in the explorer.
//!
//! It behaves like VS Code: a slash in a new name creates the intermediate folders
//! (`lib/io.asm`), a trailing slash asks for a folder, and problems are reported
//! while the user types. On top of that, extensions are always stored in lower
//! case, and in a DOS project a name the DOS tools cannot see is flagged before
//! the build fails on it.

use super::file_names;
use crate::build::file_name_rules;

/// What the typed text creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
}

/// How serious a finding is: an error blocks the operation, the others only inform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Ok,
    Info,
    Warning,
    Error,
}

/// A finding as a message key and its arguments; the presentation layer translates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub severity: Severity,
    pub code: String,
    pub arguments: Vec<String>,
}

impl Check {
    pub fn ok() -> Self {
        Self {
            severity: Severity::Ok,
            code: String::new(),
            arguments: Vec::new(),
        }
    }

    pub fn new(severity: Severity, code: &str, arguments: Vec<String>) -> Self {
        Self {
            severity,
            code: code.to_string(),
            arguments,
        }
    }

    fn error(code: &str) -> Self {
        Self::new(Severity::Error, code, Vec::new())
    }

    pub fn blocking(&self) -> bool {
        self.severity == Severity::Error
    }
}

const FORBIDDEN: &str = "<>:\"|?*";
/// The longest name NTFS and most other file systems store, in UTF-16 units.
const MAX_SEGMENT: usize = 255;

/// Checks a typed name without touching the file system.
///
/// `dos_target` says whether the project builds for DOS, whose tools only see 8.3 names.
pub fn check(typed: &str, kind: Kind, dos_target: bool) -> Check {
    if typed.trim().is_empty() {
        return Check::error("explorer.name.empty");
    }
    if typed.starts_with(['/', '\\']) || has_drive_prefix(typed) {
        return Check::error("explorer.name.absolute");
    }
    let segments = segments(typed);
    if segments.is_empty() {
        return Check::error("explorer.name.empty");
    }
    for segment in &segments {
        let problem = check_segment(segment);
        if problem.blocking() {
            return problem;
        }
    }
    if dos_target && let Some(segment) = segments.iter().find(|segment| !file_name_rules::is_dos_name(segment)) {
        return Check::new(Severity::Warning, "explorer.name.notDos", vec![segment.to_string()]);
    }
    let normalized = normalize(typed, kind);
    if normalized != segments.join("/") {
        return Check::new(
            Severity::Info,
            "explorer.name.lowerCaseExtension",
            vec![file_names::last_segment(&normalized).to_string()],
        );
    }
    Check::ok()
}

/// The relative path to create: slash-separated, without empty segments, and with
/// a lower-case extension on the final file name. Folder names are kept exactly
/// as typed.
pub fn normalize(typed: &str, kind: Kind) -> String {
    let mut segments: Vec<String> = segments(typed).into_iter().map(str::to_string).collect();
    if kind == Kind::File
        && let Some(last) = segments.last_mut()
    {
        *last = file_names::with_lower_case_extension(last);
    }
    segments.join("/")
}

/// A typed name ending in a separator asks for a folder, as in VS Code.
pub fn requested_kind(typed: &str, requested: Kind) -> Kind {
    if typed.ends_with(['/', '\\']) {
        Kind::Folder
    } else {
        requested
    }
}

/// A rename changes one name in place; moving an entry is a different operation.
pub fn check_rename(typed: &str, kind: Kind, dos_target: bool) -> Check {
    if typed.contains(['/', '\\']) {
        return Check::error("explorer.name.separator");
    }
    check(typed, kind, dos_target)
}

fn has_drive_prefix(typed: &str) -> bool {
    matches!(typed.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
}

/// The typed text split at either separator; only a trailing separator is dropped.
fn segments(typed: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = typed.split(['/', '\\']).collect();
    if parts.last().is_some_and(|last| last.is_empty()) {
        parts.pop();
    }
    parts
}

fn check_segment(segment: &str) -> Check {
    if segment.is_empty() {
        return Check::error("explorer.name.emptySegment");
    }
    if segment != segment.trim() {
        return Check::error("explorer.name.whitespace");
    }
    if segment == "." || segment == ".." {
        return Check::error("explorer.name.relative");
    }
    if let Some(invalid) = segment.chars().find(|&c| c < ' ' || FORBIDDEN.contains(c)) {
        let shown = if invalid < ' ' {
            "?".to_string()
        } else {
            invalid.to_string()
        };
        return Check::new(Severity::Error, "explorer.name.invalidCharacter", vec![shown]);
    }
    if segment.ends_with('.') {
        return Check::error("explorer.name.trailingDot");
    }
    if is_device(segment.split('.').next().unwrap_or(segment)) {
        return Check::new(Severity::Error, "explorer.name.reserved", vec![segment.to_string()]);
    }
    if segment.encode_utf16().count() > MAX_SEGMENT {
        return Check::error("explorer.name.tooLong");
    }
    Check::ok()
}

/// The device names Windows reserves, which include COM0 and LPT0 that DOS does not know.
fn is_device(stem: &str) -> bool {
    let stem = stem.to_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$")
        || ["COM", "LPT"].iter().any(|port| {
            stem.strip_prefix(port)
                .is_some_and(|number| matches!(number.as_bytes(), [b'0'..=b'9']))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_are_always_stored_in_lower_case() {
        assert_eq!(normalize("Main.ASM", Kind::File), "Main.asm");
        assert_eq!(normalize("src/Video.INC", Kind::File), "src/Video.inc");
        assert_eq!(normalize("notes", Kind::File), "notes");
        assert_eq!(normalize(".gitignore", Kind::File), ".gitignore");
    }

    #[test]
    fn names_keep_the_spelling_the_user_typed() {
        assert_eq!(normalize("GameLoop.asm", Kind::File), "GameLoop.asm");
        assert_eq!(normalize("Sprites", Kind::Folder), "Sprites");
        assert_eq!(
            normalize("Assets.V2", Kind::Folder),
            "Assets.V2",
            "folders have no extension"
        );
    }

    #[test]
    fn the_user_is_told_when_the_extension_was_lowered() {
        let check = check("MAIN.ASM", Kind::File, true);
        assert_eq!(check.severity, Severity::Info);
        assert_eq!(check.code, "explorer.name.lowerCaseExtension");
        assert_eq!(check.arguments, ["MAIN.asm"]);
        assert!(!check.blocking());
    }

    #[test]
    fn slashes_create_nested_folders_and_a_trailing_slash_asks_for_a_folder() {
        assert_eq!(normalize("lib\\io/disk.asm", Kind::File), "lib/io/disk.asm");
        assert_eq!(requested_kind("assets/", Kind::File), Kind::Folder);
        assert_eq!(normalize("assets/", Kind::Folder), "assets");
        assert_eq!(requested_kind("main.asm", Kind::File), Kind::File);
    }

    #[test]
    fn rejects_names_windows_cannot_store_or_that_leave_the_folder() {
        let cases = [
            ("", "explorer.name.empty"),
            ("   ", "explorer.name.empty"),
            ("/abs.asm", "explorer.name.absolute"),
            ("C:/abs.asm", "explorer.name.absolute"),
            (" lead.asm", "explorer.name.whitespace"),
            ("trail.asm ", "explorer.name.whitespace"),
            ("../up.asm", "explorer.name.relative"),
            ("a//b.asm", "explorer.name.emptySegment"),
            ("what?.asm", "explorer.name.invalidCharacter"),
            ("pipe|.asm", "explorer.name.invalidCharacter"),
            ("dot.", "explorer.name.trailingDot"),
            ("CON", "explorer.name.reserved"),
            ("nul.asm", "explorer.name.reserved"),
            ("src/lpt1.inc", "explorer.name.reserved"),
        ];
        for (typed, code) in cases {
            let check = check(typed, Kind::File, false);
            assert!(check.blocking(), "{typed:?}");
            assert_eq!(check.code, code, "{typed:?}");
        }
    }

    #[test]
    fn warns_when_dos_tools_cannot_see_the_name() {
        for typed in [
            "functions.asm",
            "main.asm1",
            "my file.asm",
            "señal.asm",
            "long-folder-name/a.asm",
        ] {
            let check = check(typed, Kind::File, true);
            assert_eq!(check.severity, Severity::Warning, "{typed}");
            assert_eq!(check.code, "explorer.name.notDos");
        }
    }

    #[test]
    fn long_names_are_fine_outside_dos_projects() {
        assert_eq!(check("functions.asm", Kind::File, false), Check::ok());
    }

    #[test]
    fn a_rename_changes_one_name_only() {
        assert_eq!(
            check_rename("lib/io.asm", Kind::File, true).code,
            "explorer.name.separator"
        );
        assert_eq!(check_rename("io.asm", Kind::File, true), Check::ok());
    }
}
