//! The glob syntax of `[sources] modules` and `exclude`: `*` and `?` stay inside
//! one path segment, `**` crosses segments, `[a-z]` and `[!a-z]` match one
//! character, `{a,b}` matches either alternative, and `\` takes the next character
//! literally. Paths use forward slashes.

/// Whether letter case is ignored, which follows the file system of the host:
/// `src/*.asm` picks up `MAIN.ASM` on Windows and not on Linux.
const IGNORE_CASE: bool = cfg!(windows);

pub(crate) fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let path: Vec<char> = path.chars().collect();
    matches_from(&pattern, &path)
}

fn matches_from(pattern: &[char], path: &[char]) -> bool {
    let Some((&first, rest)) = pattern.split_first() else {
        return path.is_empty();
    };
    match first {
        '*' => {
            let crosses_segments = rest.first() == Some(&'*');
            let rest = if crosses_segments { &rest[1..] } else { rest };
            (0..=path.len())
                .take_while(|&taken| taken == 0 || crosses_segments || path[taken - 1] != '/')
                .any(|taken| matches_from(rest, &path[taken..]))
        }
        '?' => path.first().is_some_and(|&c| c != '/') && matches_from(rest, &path[1..]),
        '[' => match rest.iter().skip(1).position(|&c| c == ']') {
            // The class runs to the first `]` after its first character, so `[]]` matches a bracket.
            Some(close) => {
                let (class, after) = (&rest[..=close], &rest[close + 2..]);
                path.first().is_some_and(|&c| c != '/' && in_class(class, c)) && matches_from(after, &path[1..])
            }
            None => false,
        },
        '{' => match rest.iter().position(|&c| c == '}') {
            Some(close) => rest[..close].split(|&c| c == ',').any(|alternative| {
                let expanded: Vec<char> = alternative.iter().chain(&rest[close + 1..]).copied().collect();
                matches_from(&expanded, path)
            }),
            None => false,
        },
        '\\' => match rest.split_first() {
            Some((&literal, rest)) => path.first() == Some(&literal) && matches_from(rest, &path[1..]),
            None => false,
        },
        literal => path.first().is_some_and(|&c| same(literal, c)) && matches_from(rest, &path[1..]),
    }
}

fn in_class(class: &[char], c: char) -> bool {
    let (negated, class) = match class.split_first() {
        Some((&'!', rest)) => (true, rest),
        _ => (false, class),
    };
    let mut found = false;
    let mut index = 0;
    while index < class.len() {
        if index + 2 < class.len() && class[index + 1] == '-' {
            found |= (fold(class[index])..=fold(class[index + 2])).contains(&fold(c));
            index += 3;
        } else {
            found |= same(class[index], c);
            index += 1;
        }
    }
    found != negated
}

fn same(a: char, b: char) -> bool {
    fold(a) == fold(b)
}

fn fold(c: char) -> char {
    if IGNORE_CASE {
        c.to_lowercase().next().unwrap_or(c)
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn a_star_stays_inside_one_segment() {
        assert!(matches("src/*.asm", "src/main.asm"));
        assert!(!matches("src/*.asm", "src/lib/io.asm"));
        assert!(!matches("*.asm", "src/main.asm"));
        assert!(matches("*", "main.asm"));
    }

    #[test]
    fn a_double_star_crosses_segments() {
        assert!(matches("src/**.asm", "src/lib/io.asm"));
        assert!(matches("**/*.asm", "src/lib/io.asm"));
        assert!(!matches("**/*.asm", "io.asm"));
    }

    #[test]
    fn a_question_mark_is_one_character_of_a_segment() {
        assert!(matches("src/ej?.asm", "src/ej1.asm"));
        assert!(!matches("src/ej?.asm", "src/ej10.asm"));
        assert!(!matches("src?main.asm", "src/main.asm"));
    }

    #[test]
    fn classes_and_alternatives() {
        assert!(matches("ej[0-9].asm", "ej7.asm"));
        assert!(!matches("ej[!0-9].asm", "ej7.asm"));
        assert!(matches("ej[!0-9].asm", "ejx.asm"));
        assert!(matches("src/*.{asm,inc}", "src/video.inc"));
        assert!(!matches("src/*.{asm,inc}", "src/video.txt"));
        assert!(!matches("ej[0-9.asm", "ej7.asm"), "an unclosed class matches nothing");
    }

    #[test]
    fn a_backslash_takes_the_next_character_literally() {
        assert!(matches("a\\*b", "a*b"));
        assert!(!matches("a\\*b", "axb"));
    }

    #[test]
    fn letter_case_follows_the_host_file_system() {
        assert_eq!(matches("src/*.asm", "src/MAIN.ASM"), cfg!(windows));
    }
}
