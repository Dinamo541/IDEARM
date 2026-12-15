//! The educational warnings for every source a build uses, such as a program that never returns to DOS or an
//! instruction the selected CPU does not have.
//!
//! The rules describe MASM/TASM programs for DOS, so a native NASM project gets no warnings rather than wrong
//! ones. Paths in the warnings are project-relative, as in build diagnostics.

use std::fs;
use std::path::Path;

use idearm_domain::diagnostic::Diagnostic;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::text_decoding::{self, Charset};
use idearm_domain::model::{Project, target_profiles};
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::linter::{AssemblyLinter, LintContext, SourceEncoding};

use crate::{paths, source_set};

const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;

/// How the linter needs to know a file is stored: only whether it is UTF-8.
pub(crate) fn source_encoding(charset: Charset) -> SourceEncoding {
    if charset == Charset::Utf8 {
        SourceEncoding::Utf8
    } else {
        SourceEncoding::Other
    }
}

#[derive(Default)]
pub struct LintProject {
    linter: AssemblyLinter,
}

impl LintProject {
    pub fn new(linter: AssemblyLinter) -> Self {
        Self { linter }
    }

    pub fn execute(
        &self,
        project_root: &Path,
        project: &Project,
        index: Option<&ProjectSymbolIndex>,
    ) -> Vec<Diagnostic> {
        if !target_profiles::require(&project.target.profile).is_ok_and(|target| target.is_dos()) {
            return Vec::new();
        }
        let root = absolute_normalized(project_root);
        // The build reports broken patterns; warnings are only an extra.
        let Ok(expanded) = source_set::expand(project, &root) else {
            return Vec::new();
        };
        let mut sources = vec![&expanded.sources.entry];
        for module in &expanded.sources.modules {
            if !sources.contains(&module) {
                sources.push(module);
            }
        }

        let mut warnings = Vec::new();
        for relative in sources {
            let file = absolute_normalized(&paths::resolve(&root, relative));
            let small_enough = fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.len() <= MAX_SOURCE_BYTES);
            if !file.starts_with(&root) || !paths::is_regular_file(&file) || !small_enough {
                continue;
            }
            // A file that cannot be read simply gets no warnings.
            let Ok(bytes) = fs::read(&file) else {
                continue;
            };
            let decoded = text_decoding::decode(&bytes);
            let shown = relative.replace('\\', "/");
            let mut context = LintContext::new(&shown)
                .with_target_cpu(&project.target.cpu)
                .with_encoding(source_encoding(decoded.format.charset));
            context.index = index;
            warnings.extend(self.linter.lint(&decoded.text, &context));
        }
        warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use idearm_domain::model::{Sources, TargetSelection, ToolchainSelection};

    const NO_EXIT: &str = "\
.MODEL small
.STACK 100h
.CODE
main PROC
    mov ax, @data
    mov ds, ax
    push 5
main ENDP
END main
";

    #[test]
    fn warns_about_every_module_of_a_dos_project() {
        let root = TempDir::new("lint");
        root.write("src/main.asm", NO_EXIT);
        root.write(
            "src/util.asm",
            ".MODEL small\n.CODE\nshow PROC\n    shl ax, 4\n    ret\nshow ENDP\nEND\n",
        );
        let project = Project {
            sources: Sources {
                modules: vec!["src/*.asm".into()],
                ..Sources::entry_only("src/main.asm")
            },
            ..Project::hello("LINT")
        };

        let warnings = LintProject::default().execute(root.path(), &project, Some(&ProjectSymbolIndex::default()));

        let codes: Vec<&str> = warnings.iter().map(|warning| warning.code.as_str()).collect();
        assert!(codes.contains(&"lint.missing-exit"), "{codes:?}");
        assert!(codes.contains(&"lint.cpu-baseline-push"), "{codes:?}");
        assert!(codes.contains(&"lint.cpu-baseline-shift"), "{codes:?}");
        // Paths are project-relative, like build diagnostics, so the Problems panel can open them.
        assert!(
            warnings.iter().all(|w| w
                .location
                .as_ref()
                .is_some_and(|location| location.path.starts_with("src/"))),
            "{warnings:?}"
        );
        assert!(warnings.iter().all(|warning| !warning.arguments.is_empty()));
    }

    #[test]
    fn a_native_project_gets_no_dos_warnings() {
        let root = TempDir::new("lint-native");
        root.write("src/main.asm", NO_EXIT);
        let project = Project {
            target: TargetSelection::new("win-pe64-console", "x86-64"),
            toolchain: ToolchainSelection::new("nasm", ">=2.14"),
            ..Project::hello("NATIVE")
        };
        let warnings = LintProject::default().execute(root.path(), &project, Some(&ProjectSymbolIndex::default()));
        assert_eq!(warnings, []);
    }

    #[test]
    fn a_missing_source_is_left_to_the_build() {
        let root = TempDir::new("lint-empty");
        assert_eq!(
            LintProject::default().execute(root.path(), &Project::hello("EMPTY"), None),
            []
        );
    }
}
