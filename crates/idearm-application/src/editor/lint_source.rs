//! The educational and safety warnings of one Assembly document.
//!
//! Which rules run depends on the target, because most of the educational rules are about DOS: warning a Linux
//! program that it never calls `INT 21h/4Ch` would be wrong. A mistyped mnemonic is the same mistake on every
//! target, so that rule always runs.

use idearm_domain::diagnostic::Diagnostic;
use idearm_domain::files::text_decoding::Charset;
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::knowledge::Dialect;
use idearm_language::linter::{AssemblyLinter, LintContext, UnknownInstructionRule};

use crate::lint_project::source_encoding;

pub struct LintSource {
    dos_linter: AssemblyLinter,
    portable_linter: AssemblyLinter,
}

impl Default for LintSource {
    fn default() -> Self {
        Self::new(AssemblyLinter::default())
    }
}

impl LintSource {
    /// `linter` is the one a DOS target is checked with.
    pub fn new(linter: AssemblyLinter) -> Self {
        let dialect = Dialect::Unknown;
        let portable_linter = AssemblyLinter::with_rules(vec![Box::new(UnknownInstructionRule::new(dialect))], dialect);
        Self {
            dos_linter: linter,
            portable_linter,
        }
    }

    /// Lints one document. `dos_target` says whether the project builds for DOS, which decides whether the
    /// DOS-specific rules apply; `charset` is how the document is stored.
    pub fn execute(
        &self,
        source_text: &str,
        file_path: &str,
        target_cpu: Option<&str>,
        index: Option<&ProjectSymbolIndex>,
        dos_target: bool,
        charset: Charset,
    ) -> Vec<Diagnostic> {
        let linter = if dos_target {
            &self.dos_linter
        } else {
            &self.portable_linter
        };
        let mut context = LintContext::new(file_path).with_encoding(source_encoding(charset));
        context.target_cpu = target_cpu;
        context.index = index;
        linter.lint(source_text, &context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::tests::sample_index;

    const DOS_PROGRAM_WITHOUT_AN_EXIT: &str = "\
.model small
.code
main proc
  mov ax, @data
main endp
end main
";

    const MISTYPED_MNEMONIC: &str = "\
section .text
global _start
_start:
  MUV eax, 1
";

    fn codes(source: &str, target_cpu: &str, index: &ProjectSymbolIndex, dos_target: bool) -> Vec<String> {
        LintSource::default()
            .execute(
                source,
                "main.asm",
                Some(target_cpu),
                Some(index),
                dos_target,
                Charset::Utf8,
            )
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect()
    }

    #[test]
    fn applies_the_dos_rules_to_a_dos_target() {
        let codes = codes(
            DOS_PROGRAM_WITHOUT_AN_EXIT,
            "8086",
            &ProjectSymbolIndex::default(),
            true,
        );
        assert!(codes.iter().any(|code| code == "lint.missing-exit"), "{codes:?}");
    }

    #[test]
    fn does_not_apply_the_dos_rules_to_another_target() {
        // Warning a Linux program that it never returns to DOS would simply be wrong.
        let codes = codes(
            DOS_PROGRAM_WITHOUT_AN_EXIT,
            "80386",
            &ProjectSymbolIndex::default(),
            false,
        );
        assert!(!codes.iter().any(|code| code == "lint.missing-exit"), "{codes:?}");
    }

    #[test]
    fn reports_a_mistyped_mnemonic_on_every_target() {
        for dos_target in [true, false] {
            let codes = codes(MISTYPED_MNEMONIC, "80386", &ProjectSymbolIndex::default(), dos_target);
            assert!(
                codes.iter().any(|code| code.starts_with("lint.unknown-instruction")),
                "a typo is the same mistake whatever the target, dos_target={dos_target}: {codes:?}"
            );
        }
    }

    #[test]
    fn finds_a_missing_exit_in_a_file_of_a_project() {
        let broken = "\
.code
main proc
    mov ax, 1
main endp
";
        let codes = codes(broken, "8086", &sample_index(), true);
        assert!(codes.iter().any(|code| code == "lint.missing-exit"), "{codes:?}");
    }
}
