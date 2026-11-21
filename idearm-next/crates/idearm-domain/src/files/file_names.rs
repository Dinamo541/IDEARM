//! The naming convention for every file the IDE writes into a project.
//!
//! Names keep the spelling the user chose, and extensions are always lower case
//! (`Main.ASM` becomes `Main.asm`). DOS does not care: it upper-cases names itself
//! inside the emulator, which is why staging copies there stay upper case while
//! nothing upper case reaches the project.

/// The name with its extension in lower case; a leading dot (".gitignore") is part of the name.
pub fn with_lower_case_extension(file_name: &str) -> String {
    match extension_dot(file_name) {
        Some(dot) => format!("{}{}", &file_name[..dot], file_name[dot..].to_lowercase()),
        None => file_name.to_string(),
    }
}

/// The name without its extension, spelled as written.
pub fn stem(file_name: &str) -> &str {
    match extension_dot(file_name) {
        Some(dot) => &file_name[..dot],
        None => file_name,
    }
}

/// The extension without its dot, in lower case, or an empty string.
pub fn extension(file_name: &str) -> String {
    match extension_dot(file_name) {
        Some(dot) => file_name[dot + 1..].to_lowercase(),
        None => String::new(),
    }
}

/// The last segment of a slash- or backslash-separated path.
pub fn last_segment(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(separator) => &path[separator + 1..],
        None => path,
    }
}

/// Where the extension starts; a dot that begins or ends the name starts none.
fn extension_dot(file_name: &str) -> Option<usize> {
    file_name.rfind('.').filter(|&dot| dot > 0 && dot < file_name.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_name_at_its_last_dot() {
        assert_eq!(stem("Main.ASM"), "Main");
        assert_eq!(extension("Main.ASM"), "asm");
        assert_eq!(with_lower_case_extension("Main.ASM"), "Main.asm");
        assert_eq!(stem("a.b.INC"), "a.b");
    }

    #[test]
    fn a_leading_or_trailing_dot_is_part_of_the_name() {
        assert_eq!(stem(".gitignore"), ".gitignore");
        assert_eq!(extension(".gitignore"), "");
        assert_eq!(with_lower_case_extension("NOTES."), "NOTES.");
        assert_eq!(extension("notes"), "");
    }

    #[test]
    fn the_last_segment_follows_either_separator() {
        assert_eq!(last_segment("src/lib\\Video.asm"), "Video.asm");
        assert_eq!(last_segment("main.asm"), "main.asm");
    }
}
