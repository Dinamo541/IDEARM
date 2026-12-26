//! The educational linter (ADR-011): checks that catch common student mistakes while the source is being typed,
//! such as a program that never exits, an instruction the target CPU does not have, a jump to nowhere or a
//! mistyped mnemonic.

mod cpu_baseline;
mod dos_non_ascii;
mod rules;

use idearm_domain::diagnostic::{Diagnostic, Location, Severity};

pub use cpu_baseline::CpuBaselineRule;
pub use dos_non_ascii::DosNonAsciiStringRule;
pub use rules::{AddressingModeRule, MissingTerminationRule, UndefinedSymbolRule, UnknownInstructionRule};

use crate::index::ProjectSymbolIndex;
use crate::knowledge::Dialect;
use crate::lexer::AssemblyLexer;
use crate::model::SourceFileNode;
use crate::parser::AssemblyParser;

/// The name every diagnostic of this linter carries as its tool.
pub const TOOL: &str = "idearm-linter";

/// What a rule needs to know about how a file is stored: only whether it is UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceEncoding {
    Utf8,
    /// A single-byte DOS code page such as CP437, or anything else that is not UTF-8.
    Other,
}

/// The file being checked and the project around it.
#[derive(Debug, Clone, Copy)]
pub struct LintContext<'a> {
    pub file_path: &'a str,
    /// The CPU the project targets, such as `"8086"` or `"x86-64"`. `None` means the 8086.
    pub target_cpu: Option<&'a str>,
    /// The symbols of the other files of the project, when there is a project.
    pub index: Option<&'a ProjectSymbolIndex>,
    /// How the file is stored, when the caller knows.
    pub encoding: Option<SourceEncoding>,
}

impl<'a> LintContext<'a> {
    pub fn new(file_path: &'a str) -> Self {
        Self {
            file_path,
            target_cpu: None,
            index: None,
            encoding: None,
        }
    }

    pub fn with_target_cpu(mut self, target_cpu: &'a str) -> Self {
        self.target_cpu = Some(target_cpu);
        self
    }

    pub fn with_index(mut self, index: &'a ProjectSymbolIndex) -> Self {
        self.index = Some(index);
        self
    }

    pub fn with_encoding(mut self, encoding: SourceEncoding) -> Self {
        self.encoding = Some(encoding);
        self
    }

    fn location(&self, line: u32, column: u32) -> Location {
        Location::new(self.file_path, Some(line), Some(column))
    }
}

/// A check over a parsed source file.
pub trait LintRule: Send + Sync {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic>;
}

/// Runs a set of rules over a source file.
pub struct AssemblyLinter {
    rules: Vec<Box<dyn LintRule>>,
    parser: AssemblyParser,
}

impl Default for AssemblyLinter {
    fn default() -> Self {
        Self::new(Dialect::Unknown)
    }
}

impl AssemblyLinter {
    /// A linter with every built-in rule, for sources of the given dialect.
    pub fn new(dialect: Dialect) -> Self {
        let rules: Vec<Box<dyn LintRule>> = vec![
            Box::new(MissingTerminationRule),
            Box::new(CpuBaselineRule),
            Box::new(UndefinedSymbolRule),
            Box::new(UnknownInstructionRule::new(dialect)),
            Box::new(AddressingModeRule),
            Box::new(DosNonAsciiStringRule::default()),
        ];
        Self::with_rules(rules, dialect)
    }

    pub fn with_rules(rules: Vec<Box<dyn LintRule>>, dialect: Dialect) -> Self {
        Self {
            rules,
            parser: AssemblyParser::new(AssemblyLexer::new(dialect)),
        }
    }

    /// Parses and checks a source text. A blank text has no diagnostics.
    pub fn lint(&self, source: &str, context: &LintContext<'_>) -> Vec<Diagnostic> {
        if source.trim().is_empty() {
            return Vec::new();
        }
        self.lint_ast(&self.parser.parse(source), context)
    }

    /// Checks an already parsed file. A file whose encoding the caller did not state is taken as UTF-8.
    pub fn lint_ast(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        let context = LintContext {
            encoding: context.encoding.or(Some(SourceEncoding::Utf8)),
            ..*context
        };
        self.rules.iter().flat_map(|rule| rule.check(ast, &context)).collect()
    }
}

fn diagnostic(
    severity: Severity,
    code: &str,
    message: String,
    location: Location,
    raw_line: impl Into<String>,
    arguments: Vec<String>,
) -> Diagnostic {
    Diagnostic::new(severity, code, message, Some(location), TOOL, raw_line).with_arguments(arguments)
}
