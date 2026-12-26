//! The DOSBox dialects the IDE knows, the order it tries them in, and the folders
//! every dialect can mount.
//!
//! `[run] environment = "dosbox"` means "pick one": the classic DOSBox 0.74-3
//! comes first because it is the emulator the course uses, then DOSBox-X, then
//! Staging. A project may name one dialect; it is tried first and the others
//! remain as a fallback, so a project still runs on a machine that lacks the
//! chosen one.

/// The "any DOSBox" choice, and the registry role that resolves it.
pub const AUTO: &str = "dosbox";
pub const CLASSIC: &str = "dosbox-0.74";
pub const X: &str = "dosbox-x";
pub const STAGING: &str = "dosbox-staging";

/// The order "any DOSBox" is resolved in.
pub const PREFERENCE: [&str; 3] = [CLASSIC, X, STAGING];

/// Whether an environment id names DOSBox, either one dialect or the automatic choice.
pub fn is_dosbox(id: &str) -> bool {
    id.to_lowercase().starts_with(AUTO)
}

/// The dialect ids to try, in order: the project's own choice when it names a
/// known dialect, then the automatic preference. A choice that is not a DOSBox
/// dialect (a hand-edited value, "host") is ignored.
pub fn candidates(project_choice: &str) -> Vec<&'static str> {
    let choice = project_choice.trim().to_lowercase();
    let mut order: Vec<&'static str> = PREFERENCE
        .iter()
        .copied()
        .filter(|dialect| *dialect == choice)
        .collect();
    order.extend(PREFERENCE.iter().copied().filter(|dialect| *dialect != choice));
    order
}

/// Whether DOSBox can mount the folder: printable ASCII without spaces or batch
/// metacharacters.
///
/// Phase 0 (S4) showed that a host path with spaces or non-ASCII characters cannot
/// be mounted by every dialect, and the generated configuration and batch files
/// must not contain characters the DOS shell interprets. Every staging folder the
/// IDE mounts, and the place it creates them in, must pass this one rule.
pub fn is_mountable(path: &str) -> bool {
    const FORBIDDEN: &str = "&|<>%\"";
    !path.is_empty() && path.chars().all(|c| c > ' ' && c <= '~' && !FORBIDDEN.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ascii_folders_without_spaces_can_be_mounted() {
        assert!(is_mountable("C:\\Users\\domin\\AppData\\Local\\IDEARM\\staging"));
        assert!(is_mountable("/home/ana/.cache/idearm/staging"));
        assert!(!is_mountable("C:\\Users\\Juan Perez\\AppData\\Local\\IDEARM\\staging"));
        assert!(!is_mountable("C:\\Users\\Jos\u{e9}\\AppData\\Local\\IDEARM\\staging"));
        assert!(!is_mountable("C:\\a&b"));
        assert!(!is_mountable(""));
    }

    #[test]
    fn the_classic_dosbox_is_tried_first() {
        assert_eq!(candidates("dosbox"), ["dosbox-0.74", "dosbox-x", "dosbox-staging"]);
    }

    #[test]
    fn a_project_choice_comes_first_and_the_others_remain_as_fallback() {
        assert_eq!(candidates("DOSBox-X"), ["dosbox-x", "dosbox-0.74", "dosbox-staging"]);
        assert_eq!(
            candidates("dosbox-staging"),
            ["dosbox-staging", "dosbox-0.74", "dosbox-x"]
        );
    }

    #[test]
    fn an_unknown_choice_is_ignored() {
        assert_eq!(candidates("nasm"), PREFERENCE);
        assert_eq!(candidates(""), PREFERENCE);
        assert!(is_dosbox("dosbox-0.74"));
        assert!(!is_dosbox("host"));
    }
}
