//! Conservative DOS 8.3 names that also remain literal in generated tool commands.
//! No renaming occurs.

use std::collections::{HashMap, HashSet};

use crate::CodedError;

/// Whether one path segment is a name DOS tools can see as written (8.3, safe characters).
pub fn is_dos_name(segment: &str) -> bool {
    is_83_name(segment) && !is_device(device_stem(segment))
}

/// Checks a project-relative path.
///
/// `dos_names` says whether every segment must also be a DOS 8.3 name; native
/// 32/64-bit tools accept any name.
pub fn validate_relative_path(path: &str, dos_names: bool) -> Result<(), CodedError> {
    let relative_required = || {
        CodedError::new(
            "path.relative.required",
            format!("Use a relative slash-separated path: {path}"),
        )
        .with_arguments([path])
    };
    if path.trim().is_empty() || path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return Err(relative_required());
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(relative_required());
        }
        // Device names are reserved by Windows as well as DOS, whatever the target.
        if is_device(device_stem(segment)) {
            return Err(CodedError::new(
                "path.dos.reserved",
                format!("DOS device names cannot be used as paths: {path}"),
            )
            .with_arguments([path]));
        }
        if dos_names && !is_83_name(segment) {
            return Err(CodedError::new(
                "path.dos.invalid",
                format!("Every source path segment must use a safe DOS 8.3 name: {path}"),
            )
            .with_arguments([path]));
        }
    }
    Ok(())
}

/// Detects case aliases in any path segment, duplicate files and file/folder
/// conflicts, which collide on Windows and in DOS alike.
pub fn validate_distinct_paths<S: AsRef<str>>(paths: &[S], dos_names: bool) -> Result<(), CodedError> {
    let mut spellings: HashMap<String, String> = HashMap::new();
    let mut files: HashSet<String> = HashSet::new();
    let mut directories: HashSet<String> = HashSet::new();
    for path in paths {
        let path = path.as_ref();
        validate_relative_path(path, dos_names)?;
        let segments: Vec<&str> = path.split('/').collect();
        let mut prefix = String::new();
        for (index, segment) in segments.iter().enumerate() {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(segment);
            let folded = prefix.to_uppercase();
            let earlier = spellings.entry(folded.clone()).or_insert_with(|| prefix.clone());
            if *earlier != prefix {
                return Err(collision(earlier, &prefix));
            }
            if index == segments.len() - 1 {
                if directories.contains(&folded) || !files.insert(folded) {
                    return Err(collision(&prefix, path));
                }
            } else {
                if files.contains(&folded) {
                    return Err(collision(&prefix, path));
                }
                directories.insert(folded);
            }
        }
    }
    Ok(())
}

fn collision(first: &str, second: &str) -> CodedError {
    CodedError::new("path.collision", format!("Paths collide: {first} and {second}")).with_arguments([first, second])
}

/// `NAME` or `NAME.EXT`: one to eight characters, then up to three, from a set
/// that needs no quoting in a DOS command line.
fn is_83_name(segment: &str) -> bool {
    let (stem, extension) = match segment.split_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (segment, None),
    };
    is_name_part(stem, 8) && extension.is_none_or(|extension| is_name_part(extension, 3))
}

fn is_name_part(part: &str, max_length: usize) -> bool {
    let safe = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut characters = part.chars();
    characters.next().is_some_and(safe) && part.len() <= max_length && characters.all(|c| safe(c) || c == '-')
}

fn device_stem(segment: &str) -> &str {
    segment.split('.').next().unwrap_or(segment)
}

fn is_device(stem: &str) -> bool {
    let stem = stem.to_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$")
        || ["COM", "LPT"].iter().any(|port| {
            stem.strip_prefix(port)
                .is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rejected(path: &str) -> bool {
        validate_relative_path(path, true).is_err()
    }

    #[test]
    fn accepts_standard_dos_paths() {
        for path in ["src/main.asm", "SRC/MAIN.ASM", "a/b/c/prog_1.asm", "utils.inc"] {
            assert!(validate_relative_path(path, true).is_ok(), "{path}");
        }
    }

    #[test]
    fn rejects_invalid_path_formats() {
        for path in ["/src/main.asm", "src\\main.asm", "C:src/main.asm", ""] {
            assert!(rejected(path), "{path}");
        }
    }

    #[test]
    fn rejects_non_83_names() {
        for path in [
            "verylongname.asm",
            "src/longextension.asmm",
            "src/space name.asm",
            "src/café.asm",
        ] {
            assert!(rejected(path), "{path}");
        }
    }

    #[test]
    fn rejects_dos_device_names() {
        for path in ["con.asm", "src/nul.txt", "prn", "com1.asm"] {
            assert_eq!(
                validate_relative_path(path, true).unwrap_err().code,
                "path.dos.reserved",
                "{path}"
            );
        }
    }

    #[test]
    fn a_native_target_accepts_long_names_but_not_devices() {
        assert!(validate_relative_path("src/a-very-long-name.asm", false).is_ok());
        assert!(validate_relative_path("src/nul.asm", false).is_err());
    }

    #[test]
    fn detects_case_and_path_collisions() {
        assert!(validate_distinct_paths(&["src/main.asm", "SRC/MAIN.ASM"], true).is_err());
        assert!(validate_distinct_paths(&["src", "src/main.asm"], true).is_err());
        assert!(validate_distinct_paths(&["src/main.asm", "src/helper.asm", "include/mac.inc"], true).is_ok());
    }

    #[test]
    fn a_dos_name_is_83_and_not_a_device() {
        assert!(is_dos_name("MAIN.ASM"));
        assert!(is_dos_name("a-b_c"));
        assert!(!is_dos_name("functions.asm"));
        assert!(!is_dos_name("-a.asm"));
        assert!(!is_dos_name("a.b.c"));
        assert!(!is_dos_name("lpt1.inc"));
        assert!(!is_dos_name(""));
    }
}
