//! Logical project paths written as DOS drive paths.
//!
//! The build planner only hands adapters paths whose segments are safe 8.3
//! names, and the runners check every staged path and generated command again,
//! so nothing is validated here.

/// `obj/Main.obj` on drive `C` becomes `C:\OBJ\MAIN.OBJ`.
pub fn path(drive: char, logical: &str) -> String {
    format!("{drive}:\\{}", logical.replace('/', "\\").to_uppercase())
}

/// A folder to search, where the project root is spelled `"."` and becomes the
/// drive's own root. Staging mirrors the project tree on the drive, so every
/// other folder converts like any other path.
pub fn directory(drive: char, logical: &str) -> String {
    if logical == "." {
        format!("{drive}:\\")
    } else {
        path(drive, logical)
    }
}

/// Whether one path segment is a name the staged drives accept:
/// `[A-Za-z0-9_][A-Za-z0-9_-]{0,7}(\.[A-Za-z0-9_]{1,3})?`.
pub(crate) fn is_safe_83(segment: &str) -> bool {
    let (stem, extension) = match segment.split_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (segment, None),
    };
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut characters = stem.chars();
    characters.next().is_some_and(word)
        && stem.len() <= 8
        && characters.all(|c| word(c) || c == '-')
        && extension.is_none_or(|extension| (1..=3).contains(&extension.len()) && extension.chars().all(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_upper_case_drive_paths() {
        assert_eq!(path('S', "src/Main.asm"), "S:\\SRC\\MAIN.ASM");
        assert_eq!(path('C', "obj\\main.obj"), "C:\\OBJ\\MAIN.OBJ");
    }

    #[test]
    fn the_project_root_is_the_drive_root() {
        assert_eq!(directory('S', "."), "S:\\");
        assert_eq!(directory('S', "inc/mac"), "S:\\INC\\MAC");
    }

    #[test]
    fn only_safe_83_names_are_accepted() {
        for name in ["MAIN.ASM", "a", "_x-1.inc", "ABCDEFGH.TXT", "LOG"] {
            assert!(is_safe_83(name), "{name}");
        }
        for name in [
            "",
            ".",
            "..",
            "-a.asm",
            "ABCDEFGHI.ASM",
            "a.asmx",
            "a.",
            "a.b.c",
            "a b",
            "ñ.asm",
            "a.i-c",
        ] {
            assert!(!is_safe_83(name), "{name}");
        }
    }
}
