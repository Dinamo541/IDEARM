//! Recognizes a loose Assembly source: the dialect it is written in, its code size and target, and the
//! other files of its folder that belong to the same program (ADR-019).
//!
//! It grew from the import's choice between TASM and MASM. What a dialect looks like is declared by its
//! toolchain provider (`ToolchainProvider::dialect`), as is what the toolchain can build and whether its
//! tools are on this machine; this module only reads the source and combines what the registered
//! providers say, so a new toolchain needs no change here. The answer carries its reasons and says
//! whether it is sure, so the caller can ask the user once instead of guessing.

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use idearm_domain::model::{
    Project, SourceDialect, SourceMark, TargetProfile, TargetSelection, ToolchainSelection, target_profiles,
};
use idearm_domain::port::{ToolRegistry, ToolchainProvider};

use crate::paths::{self, fold};
use crate::program_start::ProgramStart;

/// The directives that follow the name they define in every x86 assembler, so the word before them is
/// a symbol and never a directive: `bits DB 8` defines a byte called `bits`.
const DEFINITIONS: &[&str] = &[
    "DB", "DW", "DD", "DQ", "DT", "DF", "DP", "EQU", "LABEL", "MACRO", "STRUC", "STRUCT",
];

/// Words only 64-bit code has. The 32-bit registers say nothing: 64-bit code uses them all the time.
const ONLY_64_BITS: &[&str] = &[
    "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "RSP", "RBP", "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15",
    "R8D", "R9D", "R10D", "R11D", "RIP", "SYSCALL",
];

/// Instructions only 32-bit code has.
const ONLY_32_BITS: &[&str] = &["PUSHAD", "POPAD", "PUSHFD", "POPFD"];
/// Registers 64-bit code cannot push or pop, so doing it shows 32-bit code.
const REGISTERS_32: &[&str] = &["EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "ESP", "EBP"];

/// Functions of the Windows API a first program calls.
const WINDOWS_API: &[&str] = &[
    "EXITPROCESS",
    "GETSTDHANDLE",
    "WRITEFILE",
    "READFILE",
    "WRITECONSOLEA",
    "READCONSOLEA",
    "MESSAGEBOXA",
];

/// The words that follow a name in `EXTRN name:type`.
const EXTERNAL_TYPES: &[&str] = &[
    "NEAR", "FAR", "BYTE", "WORD", "DWORD", "FWORD", "QWORD", "TBYTE", "PROC", "ABS", "DATAPTR", "CODEPTR",
];

/// The names a program without an `END label` starts at.
const START_LABELS: &[&str] = &["MAIN", "_MAIN", "_START", "START", "WINMAIN"];

/// How many files one program may pull in before the walk is treated as runaway.
const MAX_FILES: usize = 256;

/// One way to build and run a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub toolchain: String,
    pub toolchain_version: String,
    pub target_profile: String,
    pub cpu: String,
    /// 16, 32 or 64.
    pub bits: u32,
    /// Whether the tools of the toolchain are on this machine.
    pub installed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// The source and the installed tools leave one answer.
    High,
    /// Several answers are possible, or nothing was recognized: the user should be asked.
    Low,
}

/// Why the classifier answered as it did. `code` is stable, for the UI to put into words; a toolchain
/// or a target profile among the arguments is its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub code: &'static str,
    pub arguments: Vec<String>,
}

fn reason(code: &'static str, arguments: &[&str]) -> Reason {
    Reason {
        code,
        arguments: arguments.iter().map(|argument| argument.to_string()).collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// The ways the source can be built, the best first; empty when no toolchain here builds its target.
    pub candidates: Vec<Candidate>,
    pub confidence: Confidence,
    pub reasons: Vec<Reason>,
    /// Whether the source says where its program starts. One that does not is a module of another program.
    pub starts: bool,
    /// The other sources of the folder that define what this one declares external, relative to the folder.
    pub modules: Vec<String>,
    /// The files the program includes, relative to the folder.
    pub includes: Vec<String>,
    /// Included files, as written, that are outside the folder: through `..` or on a named drive.
    pub outside_includes: Vec<String>,
    /// Sources left out because they start a program of their own: one that defines a wanted name, or
    /// one that is built with a module of this program.
    pub separate_programs: Vec<String>,
}

impl Classification {
    pub fn best(&self) -> Option<&Candidate> {
        self.candidates.first()
    }

    pub fn confident(&self) -> bool {
        self.confidence == Confidence::High && !self.candidates.is_empty()
    }
}

/// One statement of a source, without its label, its comment and what its strings hold.
#[derive(Debug)]
struct Statement {
    /// Its words in upper case.
    words: Vec<String>,
    /// `name = value`: the first word is a symbol.
    assigns: bool,
    /// A colon among its operands, as in `EXTRN show:NEAR`.
    typed: bool,
}

impl Statement {
    /// `None` for a line without code.
    fn of(code: &str) -> Option<Self> {
        let mut tokens = tokens(code);
        // `label:` in front of a statement; `es:[di]` never opens one.
        if tokens.get(1).is_some_and(|second| second == ":") {
            tokens.drain(..2);
        }
        let assigns = tokens.get(1).is_some_and(|second| second == "=");
        let typed = tokens.iter().skip(1).any(|token| token == ":");
        let words: Vec<String> = tokens
            .into_iter()
            .filter(|token| token != ":" && token != "=")
            .collect();
        (!words.is_empty()).then_some(Self { words, assigns, typed })
    }

    /// Whether the statement defines a name, and its words from the directive on.
    fn parts(&self, definitions: &HashSet<&str>) -> (bool, &[String]) {
        let named = self.assigns
            || self
                .words
                .get(1)
                .is_some_and(|second| definitions.contains(second.as_str()));
        (named, if named { &self.words[1..] } else { &self.words })
    }

    fn has(&self, mark: &SourceMark, definitions: &HashSet<&str>) -> bool {
        let (named, rest) = self.parts(definitions);
        let opens = |word: &str| rest.first().is_some_and(|first| first == word);
        match *mark {
            SourceMark::Leading(word) => !named && opens(word),
            SourceMark::Named(word) => named && opens(word),
            SourceMark::Pair(word, next) => !named && opens(word) && rest.get(1).is_some_and(|second| second == next),
            SourceMark::Untyped(word) => !named && opens(word) && !self.typed,
        }
    }
}

fn shown(mark: &SourceMark) -> String {
    match *mark {
        SourceMark::Leading(word) | SourceMark::Named(word) | SourceMark::Untyped(word) => word.to_string(),
        SourceMark::Pair(word, next) => format!("{word} {next}"),
    }
}

/// What one or more sources contain, as far as the classifier reads them.
#[derive(Debug, Default)]
struct Evidence {
    statements: Vec<Statement>,
    externals: BTreeSet<String>,
    publics: BTreeSet<String>,
    /// The files named by INCLUDE and `%include`, as written.
    includes: Vec<String>,
}

impl Evidence {
    fn of(source: &str) -> Self {
        let mut evidence = Self::default();
        // The character that closes a `COMMENT ! ... !` block that is open.
        let mut block: Option<char> = None;
        for line in paths::lines(source) {
            if let Some(end) = block {
                if line.contains(end) {
                    block = None;
                }
                continue;
            }
            if let Some(opened) = comment_block(line) {
                block = opened;
                continue;
            }
            let code = without_comment(line);
            if let Some(included) = included_file(code) {
                evidence.includes.push(included);
            }
            let Some(statement) = Statement::of(code) else { continue };
            let names = || {
                statement
                    .words
                    .iter()
                    .skip(1)
                    .filter(|word| !EXTERNAL_TYPES.contains(&word.as_str()))
                    .cloned()
            };
            match statement.words[0].as_str() {
                "EXTRN" | "EXTERN" | "EXTERNDEF" => evidence.externals.extend(names()),
                "PUBLIC" | "GLOBAL" => evidence.publics.extend(names()),
                _ => {}
            }
            evidence.statements.push(statement);
        }
        evidence
    }

    fn absorb(&mut self, other: Evidence) {
        self.statements.extend(other.statements);
        self.externals.extend(other.externals);
        self.publics.extend(other.publics);
    }

    /// The marks among `marks` the source shows, each one once, as they are shown to the user.
    fn marks(&self, marks: &[SourceMark], definitions: &HashSet<&str>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for mark in marks {
            let name = shown(mark);
            if !found.contains(&name) && self.statements.iter().any(|statement| statement.has(mark, definitions)) {
                found.push(name);
            }
        }
        found
    }

    fn uses(&self, word: &str) -> bool {
        self.statements
            .iter()
            .any(|statement| statement.words.iter().any(|used| used == word))
    }

    fn pair(&self, first: &str, second: &[&str]) -> Option<String> {
        self.statements.iter().find_map(|statement| {
            let pair = statement
                .words
                .windows(2)
                .find(|pair| pair[0] == first && second.contains(&pair[1].as_str()))?;
            Some(format!("{} {}", pair[0], pair[1]))
        })
    }

    /// The code size the source asks for or shows, with the word that says so. A source that declares
    /// several sizes is taken by the last one: that is the code the program ends in.
    fn bits(&self) -> Option<(u32, String)> {
        let declared = self.statements.iter().rev().find_map(|statement| {
            let declares = statement.words[0] == "BITS" && !statement.assigns;
            let bits = statement.words.get(1).filter(|_| declares)?.parse::<u32>().ok()?;
            Some((bits, format!("BITS {bits}")))
        });
        let word = |words: &[&str], bits| {
            words
                .iter()
                .find(|word| self.uses(word))
                .map(|word| (bits, word.to_string()))
        };
        // `_ExitProcess@4` is how only a 32-bit Windows program names a function it imports.
        let decorated = || {
            let name = self
                .externals
                .iter()
                .find(|name| name.starts_with('_') && name.contains('@'))?;
            Some((32, name.clone()))
        };
        let pushed = || {
            ["PUSH", "POP"]
                .iter()
                .find_map(|stack| self.pair(stack, REGISTERS_32))
                .map(|pair| (32, pair))
        };
        declared
            .or_else(|| word(ONLY_64_BITS, 64))
            .or_else(|| word(ONLY_32_BITS, 32))
            .or_else(pushed)
            .or_else(decorated)
    }

    /// The operating system the source calls, with the word that says so.
    fn platform(&self) -> Option<(&'static str, String)> {
        if self.uses("SYSCALL") {
            return Some(("Linux", "SYSCALL".into()));
        }
        if let Some(interrupt) = self.pair("INT", &["0X80", "80H"]) {
            return Some(("Linux", interrupt));
        }
        let plain = |name: &str| {
            name.trim_start_matches('_')
                .split('@')
                .next()
                .unwrap_or_default()
                .to_string()
        };
        let called = self
            .externals
            .iter()
            .find(|name| WINDOWS_API.contains(&plain(name).as_str()))?;
        Some(("Windows", called.clone()))
    }

    /// Whether the source says where its program starts.
    fn declares_start(&self, source: &str) -> bool {
        ProgramStart::in_source(source).is_some() || START_LABELS.iter().any(|label| self.publics.contains(*label))
    }
}

/// Whether the source names where its program starts: `END label`, `.STARTUP`, or a public `main` or
/// `_start`. A module ends with a bare `END` and exports other names.
pub(crate) fn names_its_start(file: &Path) -> bool {
    paths::read_source(file).is_ok_and(|text| Evidence::of(&text).declares_start(&text))
}

/// Whether the line opens a `COMMENT delimiter ... delimiter` block of the MASM family: `Some(None)`
/// when it also closes it, `Some(Some(delimiter))` when it stays open.
fn comment_block(line: &str) -> Option<Option<char>> {
    let rest = line.trim_start();
    let word = rest.get(..7).filter(|word| word.eq_ignore_ascii_case("COMMENT"))?;
    let after = &rest[word.len()..];
    if !after.starts_with(char::is_whitespace) {
        return None;
    }
    let delimiter = after.trim_start().chars().next()?;
    let text = &after.trim_start()[delimiter.len_utf8()..];
    Some((!text.contains(delimiter)).then_some(delimiter))
}

/// The line up to its comment; a semicolon inside quotes is text.
fn without_comment(line: &str) -> &str {
    let mut quote = None;
    for (index, c) in line.char_indices() {
        match (quote, c) {
            (None, ';') => return &line[..index],
            (None, '\'' | '"') => quote = Some(c),
            (Some(open), c) if c == open => quote = None,
            _ => {}
        }
    }
    line
}

/// The words of a line of code in upper case, without what is inside quotes, with `:` and `=` as words
/// of their own. A dot, `%`, `@`, `?` and `$` belong to a word, so `.MODEL`, `%include` and `@DATA` are
/// one word each.
fn tokens(code: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    for c in code.chars().chain([' ']) {
        if let Some(open) = quote {
            if c == open {
                quote = None;
            }
            continue;
        }
        if c.is_ascii_alphanumeric() || "_.%@?$".contains(c) {
            current.push(c.to_ascii_uppercase());
            continue;
        }
        if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
        match c {
            '\'' | '"' => quote = Some(c),
            ':' | '=' => tokens.push(c.to_string()),
            _ => {}
        }
    }
    tokens
}

/// The file an `INCLUDE name` or `%include "name"` line names.
fn included_file(code: &str) -> Option<String> {
    let code = code.trim();
    let (directive, rest) = code.split_once(char::is_whitespace)?;
    if !directive.eq_ignore_ascii_case("INCLUDE") && !directive.eq_ignore_ascii_case("%INCLUDE") {
        return None;
    }
    let name = rest.trim().trim_matches(['"', '\'', '<', '>']).trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The words that follow a name: the definitions every assembler has, and what the providers declare.
fn definitions(dialects: &[SourceDialect]) -> HashSet<&'static str> {
    let named = dialects
        .iter()
        .flat_map(|dialect| dialect.own.iter().chain(dialect.shared))
        .filter_map(|mark| match *mark {
            SourceMark::Named(word) => Some(word),
            _ => None,
        });
    DEFINITIONS.iter().copied().chain(named).collect()
}

/// The toolchain most of the sources are written for, among `toolchains`; the first of them on a tie.
pub(crate) fn toolchain_of<'a>(
    sources: &[PathBuf],
    toolchains: &[&'a dyn ToolchainProvider],
) -> Option<&'a dyn ToolchainProvider> {
    let dialects: Vec<SourceDialect> = toolchains.iter().map(|provider| provider.dialect()).collect();
    let definitions = definitions(&dialects);
    let evidence: Vec<Evidence> = sources
        .iter()
        .filter_map(|file| paths::read_source(file).ok())
        .map(|source| Evidence::of(&source))
        .collect();
    let votes: Vec<usize> = dialects
        .iter()
        .map(|dialect| {
            evidence
                .iter()
                .filter(|file| !file.marks(dialect.own, &definitions).is_empty())
                .count()
        })
        .collect();
    let most = votes.iter().copied().max()?;
    toolchains
        .iter()
        .zip(votes)
        .find(|(_, votes)| *votes == most)
        .map(|(provider, _)| *provider)
}

/// Recognizes loose sources with the toolchains and the tools of this machine.
pub struct SourceClassifier<'a> {
    tools: &'a dyn ToolRegistry,
    toolchains: Vec<&'a dyn ToolchainProvider>,
}

/// A toolchain and what its provider declares about its sources.
type Offer<'a> = (&'a dyn ToolchainProvider, SourceDialect);

impl<'a> SourceClassifier<'a> {
    /// `toolchains` are in order of preference: the first one wins when the source fits several equally.
    pub fn new(tools: &'a dyn ToolRegistry, toolchains: Vec<&'a dyn ToolchainProvider>) -> Self {
        Self { tools, toolchains }
    }

    /// Classifies a source by what it and the files it includes contain. Its folder is only read.
    pub fn classify(&self, source: &Path) -> Classification {
        let folder = source.parent().unwrap_or(Path::new(".")).to_path_buf();
        let entry = paths::relative_slashed(&folder, source).unwrap_or_default();
        let text = paths::read_source(source).unwrap_or_default();
        let mut evidence = Evidence::of(&text);
        let starts = evidence.declares_start(&text);

        let mut reasons = Vec::new();
        let (modules, separate_programs) = modules_of(&folder, source, &evidence, starts);
        let mut sources = vec![entry];
        sources.extend(modules.iter().cloned());
        let (includes, outside_includes) = includes_of(&folder, &sources);
        // A program's macros and procedures often live in its includes, and say as much as the main file.
        for included in &includes {
            if let Ok(text) = paths::read_source(&paths::resolve(&folder, included)) {
                evidence.absorb(Evidence::of(&text));
            }
        }

        let (offers, decided) = self.dialects(&evidence, &mut reasons);
        let (candidates, target_known) = self.candidates(&offers, &evidence, &mut reasons);
        let confidence = match candidates.first() {
            Some(best) if decided => {
                // Whatever else the leading toolchain could build as well makes the answer a guess.
                let rivals = candidates
                    .iter()
                    .filter(|other| other.toolchain == best.toolchain && other.installed == best.installed)
                    .count();
                if rivals == 1 && !target_known {
                    reasons.push(reason("only-installed", &[&best.toolchain, &best.target_profile]));
                }
                if rivals == 1 { Confidence::High } else { Confidence::Low }
            }
            _ => Confidence::Low,
        };
        if candidates.first().is_some_and(|best| !best.installed) {
            reasons.push(reason("not-installed", &[&candidates[0].toolchain]));
        }
        if !starts {
            reasons.push(reason("no-start", &[]));
        }
        if !modules.is_empty() {
            reasons.push(reason("modules", &[&modules.join(", ")]));
        }
        if !separate_programs.is_empty() {
            reasons.push(reason("separate-programs", &[&separate_programs.join(", ")]));
        }
        Classification {
            candidates,
            confidence,
            reasons,
            starts,
            modules,
            includes,
            outside_includes,
            separate_programs,
        }
    }

    /// The toolchains the source may be written for, and whether that part of the answer is settled.
    fn dialects(&self, evidence: &Evidence, reasons: &mut Vec<Reason>) -> (Vec<Offer<'a>>, bool) {
        let offers: Vec<Offer<'a>> = self
            .toolchains
            .iter()
            .map(|provider| (*provider, provider.dialect()))
            .collect();
        let all: Vec<SourceDialect> = offers.iter().map(|(_, dialect)| *dialect).collect();
        let definitions = definitions(&all);
        let ids = |offers: &[Offer]| {
            offers
                .iter()
                .map(|(provider, _)| provider.id())
                .collect::<Vec<_>>()
                .join(", ")
        };

        let own = |offer: &Offer| evidence.marks(offer.1.own, &definitions);
        let written_for: Vec<Offer<'a>> = offers.iter().filter(|offer| !own(offer).is_empty()).copied().collect();
        if let [only] = written_for.as_slice() {
            reasons.push(reason("directives", &[only.0.id(), &own(only).join(", ")]));
            return (written_for, true);
        }
        if !written_for.is_empty() {
            // Directives of several assemblers at once: none of them is a safe guess.
            reasons.push(reason("conflict", &[&ids(&written_for)]));
            return (written_for, false);
        }
        let shared = |offer: &Offer| evidence.marks(offer.1.shared, &definitions).len();
        let most_shared = offers.iter().map(shared).max().unwrap_or(0);
        if most_shared > 0 {
            // Every dialect of the family assembles such a source, so which one does it is not a question.
            let family: Vec<Offer<'a>> = offers
                .into_iter()
                .filter(|offer| shared(offer) == most_shared)
                .collect();
            reasons.push(reason("common-syntax", &[&ids(&family)]));
            return (family, true);
        }
        reasons.push(reason("no-evidence", &[]));
        (offers, false)
    }

    /// What the toolchains can build of what the source asks for, installed toolchains first, and whether
    /// the source itself named its target.
    fn candidates(&self, offers: &[Offer], evidence: &Evidence, reasons: &mut Vec<Reason>) -> (Vec<Candidate>, bool) {
        let mut offered: Vec<(&Offer, TargetProfile, bool)> = Vec::new();
        for offer in offers {
            let (provider, dialect) = offer;
            let supported = provider.supports();
            for profile in target_profiles::all()
                .into_iter()
                .filter(|profile| supported.contains(&profile.support()))
            {
                let installed = provider
                    .resolve(&draft(provider.id(), dialect, &profile), self.tools)
                    .is_ok();
                offered.push((offer, profile, installed));
            }
        }
        let several_targets = |offered: &[(&Offer, TargetProfile, bool)]| {
            offered
                .iter()
                .map(|(_, profile, _)| &profile.id)
                .collect::<HashSet<_>>()
                .len()
                > 1
        };
        let mut target_known = !several_targets(&offered);
        // Only a toolchain with several targets leaves the choice to the source.
        if several_targets(&offered) {
            if let Some((bits, word)) = evidence.bits() {
                offered.retain(|(_, profile, _)| profile.code_mode == bits);
                reasons.push(reason("bits", &[&bits.to_string(), &word]));
            }
            if let Some((platform, word)) = evidence.platform() {
                offered.retain(|(_, profile, _)| profile.platform.eq_ignore_ascii_case(platform));
                reasons.push(reason("platform", &[platform, &word]));
            }
            target_known = !several_targets(&offered);
            if offered.is_empty() {
                reasons.push(reason("unsupported-target", &[]));
            } else if !target_known {
                reasons.push(reason("target-unknown", &[]));
            }
        }
        // A stable sort: among equals the order of the providers and of their targets stays.
        offered.sort_by_key(|(_, _, installed)| !installed);
        let candidates = offered
            .into_iter()
            .map(|((provider, dialect), profile, installed)| Candidate {
                toolchain: provider.id().to_string(),
                toolchain_version: dialect.default_version.to_string(),
                target_profile: profile.id,
                cpu: profile.cpu_baseline,
                bits: profile.code_mode,
                installed,
            })
            .collect();
        (candidates, target_known)
    }
}

/// The least a provider needs to say whether its tools are here.
pub(crate) fn draft(toolchain: &str, dialect: &SourceDialect, profile: &TargetProfile) -> Project {
    Project {
        target: TargetSelection::new(&profile.id, &profile.cpu_baseline),
        toolchain: ToolchainSelection::new(toolchain, dialect.default_version),
        ..Project::hello("implicit")
    }
}

/// The sources beside `entry` that define a name it, or a module already chosen, declares external.
/// One that starts a program of its own is left out when the entry starts one too (ADR-003 addendum),
/// and is returned apart, with the other programs that use one of the chosen modules.
fn modules_of(folder: &Path, entry: &Path, evidence: &Evidence, entry_starts: bool) -> (Vec<String>, Vec<String>) {
    let beside: Vec<(String, String, Evidence)> = paths::walk_files(folder, 1)
        .unwrap_or_default()
        .into_iter()
        .filter(|file| fold(&file.to_string_lossy()) != fold(&entry.to_string_lossy()))
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("asm"))
        })
        .filter_map(|file| {
            let text = paths::read_source(&file).ok()?;
            let evidence = Evidence::of(&text);
            Some((paths::relative_slashed(folder, &file)?, text, evidence))
        })
        .collect();
    let mut wanted: BTreeSet<String> = evidence.externals.clone();
    let mut modules = BTreeSet::new();
    let mut separate = BTreeSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for (name, text, evidence) in &beside {
            if modules.contains(name) || separate.contains(name) || evidence.publics.is_disjoint(&wanted) {
                continue;
            }
            if entry_starts && evidence.declares_start(text) {
                separate.insert(name.clone());
                continue;
            }
            modules.insert(name.clone());
            wanted.extend(evidence.externals.iter().cloned());
            grew = true;
        }
    }
    if entry_starts {
        // Another program built with a module of this one: named, so the user sees it is not part of it.
        let chosen = beside.iter().filter(|(name, ..)| modules.contains(name));
        let provided: BTreeSet<&String> = chosen.flat_map(|(_, _, evidence)| &evidence.publics).collect();
        for (name, text, evidence) in &beside {
            let shares = evidence.externals.iter().any(|wanted| provided.contains(wanted));
            if shares && !modules.contains(name) && evidence.declares_start(text) {
                separate.insert(name.clone());
            }
        }
    }
    (modules.into_iter().collect(), separate.into_iter().collect())
}

/// Every file the sources include, directly or through another include, that exists inside the folder:
/// looked for beside the file that includes it, then in the folder itself. Apart, as written, the
/// includes that leave the folder through `..` or name a drive. A path from the root of the drive, such
/// as `\TASM\DOS.INC`, is a file of the assembler's own installation and is left to the assembler.
fn includes_of(folder: &Path, sources: &[String]) -> (Vec<String>, Vec<String>) {
    let mut found = BTreeSet::new();
    let mut outside = BTreeSet::new();
    let mut visited: HashSet<String> = sources.iter().map(|source| fold(source)).collect();
    let mut queue: VecDeque<String> = sources.iter().cloned().collect();
    let mut seen = 0;
    while seen < MAX_FILES
        && let Some(current) = queue.pop_front()
    {
        seen += 1;
        let Ok(text) = paths::read_source(&paths::resolve(folder, &current)) else {
            continue;
        };
        let beside = current.rfind('/').map_or("", |slash| &current[..slash]);
        for included in Evidence::of(&text).includes {
            let name = included.replace('\\', "/");
            if name.contains(':') || name.split('/').any(|part| part == "..") {
                outside.insert(included);
                continue;
            }
            if name.starts_with('/') {
                continue;
            }
            let places = [format!("{beside}/{name}"), name.clone()];
            let place = places
                .iter()
                .map(|place| place.trim_start_matches('/').to_string())
                .find(|place| paths::is_regular_file(&paths::resolve(folder, place)));
            if let Some(place) = place
                && visited.insert(fold(&place))
            {
                found.insert(place.clone());
                queue.push_back(place);
            }
        }
    }
    (found.into_iter().collect(), outside.into_iter().collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::{FakeRegistry, FakeToolchain, TempDir};
    use idearm_domain::CodedError;
    use idearm_domain::debug::ExternalDebugger;
    use idearm_domain::model::SourceMark::{Leading, Named, Pair, Untyped};
    use idearm_domain::model::{ResolvedToolchain, TargetSupport};
    use idearm_domain::port::{AssemblerAdapter, LinkerAdapter};

    // What the real providers declare, cut down to what these tests use.
    const FAMILY: &[SourceMark] = &[
        Leading(".MODEL"),
        Leading(".STACK"),
        Leading(".DATA"),
        Leading(".CODE"),
        Named("SEGMENT"),
        Named("PROC"),
    ];
    const TASM: SourceDialect = SourceDialect {
        default_version: ">=3.2",
        own: &[
            Leading("IDEAL"),
            Leading("LOCALS"),
            Leading("DATASEG"),
            Leading("CODESEG"),
        ],
        shared: FAMILY,
    };
    const MASM: SourceDialect = SourceDialect {
        default_version: ">=6.11",
        own: &[Leading("INVOKE"), Named("PROTO"), Pair("OPTION", "CASEMAP")],
        shared: FAMILY,
    };
    const NASM: SourceDialect = SourceDialect {
        default_version: ">=2.14",
        own: &[
            Leading("SECTION"),
            Leading("SEGMENT"),
            Leading("BITS"),
            Leading("TIMES"),
            Named("RESB"),
            Pair("DEFAULT", "REL"),
            Untyped("GLOBAL"),
            Untyped("EXTERN"),
        ],
        shared: &[],
    };

    /// A toolchain that builds the given targets and whose tools are installed or not.
    pub(crate) struct Offered {
        id: &'static str,
        targets: Vec<TargetProfile>,
        dialect: SourceDialect,
        pub(crate) installed: bool,
        tools: FakeToolchain,
    }

    impl Offered {
        pub(crate) fn tasm(installed: bool) -> Self {
            Self::new("borland-tasm", vec![target_profiles::dos_exe_16()], TASM, installed)
        }

        pub(crate) fn masm(installed: bool) -> Self {
            Self::new("microsoft-masm", vec![target_profiles::dos_exe_16()], MASM, installed)
        }

        /// NASM as on Windows: the Linux target is known, and its linker is missing.
        pub(crate) fn nasm(installed: bool) -> Self {
            let targets = vec![
                target_profiles::win_pe64_console(),
                target_profiles::win_pe32_console(),
                target_profiles::linux_elf64(),
            ];
            Self::new("nasm", targets, NASM, installed)
        }

        pub(crate) fn new(
            id: &'static str,
            targets: Vec<TargetProfile>,
            dialect: SourceDialect,
            installed: bool,
        ) -> Self {
            Self {
                id,
                targets,
                dialect,
                installed,
                tools: FakeToolchain::borland(),
            }
        }
    }

    impl ToolchainProvider for Offered {
        fn id(&self) -> &str {
            self.id
        }

        fn supports(&self) -> Vec<TargetSupport> {
            self.targets.iter().map(TargetProfile::support).collect()
        }

        fn assembler(&self) -> &dyn AssemblerAdapter {
            &self.tools
        }

        fn linker(&self) -> &dyn LinkerAdapter {
            &self.tools
        }

        fn resolve(&self, project: &Project, _registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError> {
            let here = self.installed && project.target.profile != "linux-elf64";
            here.then(|| ResolvedToolchain {
                provider_id: self.id.into(),
                tools: Default::default(),
                environment: None,
            })
            .ok_or_else(|| CodedError::new("toolchain.not-found", "Not installed."))
        }

        fn external_debugger(&self) -> Option<ExternalDebugger> {
            None
        }

        fn dialect(&self) -> SourceDialect {
            self.dialect
        }
    }

    pub(crate) const TASM_HELLO: &str = "\
IDEAL
MODEL small
STACK 100h
DATASEG
greeting DB 'Hello; from TASM$'
CODESEG
start:
    mov ax, @data
    mov ds, ax
    mov ah, 9
    mov dx, OFFSET greeting
    int 21h
    mov ax, 4C00h
    int 21h
END start
";

    pub(crate) const MASM_HELLO: &str = "\
.MODEL small, c
OPTION CASEMAP:NONE
show PROTO
.STACK 100h
.CODE
main PROC
    INVOKE show
    mov ax, 4C00h
    int 21h
main ENDP
END main
";

    pub(crate) const PLAIN_DOS_HELLO: &str = "\
.MODEL small
.STACK 100h
.DATA
greeting DB 'Hello$'
.CODE
main PROC
    mov ax, @DATA
    mov ds, ax
    mov ax, 4C00h
    int 21h
main ENDP
END main
";

    pub(crate) const NASM_WIN64: &str = "\
default rel
global main
extern ExitProcess
section .text
main:
    sub rsp, 40
    xor ecx, ecx
    call ExitProcess
";

    const NASM_WIN32: &str = "\
global _main
extern _ExitProcess@4
section .text
_main:
    push 0
    call _ExitProcess@4
";

    const NASM_LINUX64: &str = "\
global _start
section .text
_start:
    mov eax, 60
    xor edi, edi
    syscall
";

    fn classify_with(folder: &TempDir, name: &str, text: &str, toolchains: &[&Offered]) -> Classification {
        folder.write(name, text);
        let tools = FakeRegistry::empty();
        let toolchains = toolchains
            .iter()
            .map(|provider| *provider as &dyn ToolchainProvider)
            .collect();
        SourceClassifier::new(&tools, toolchains).classify(&folder.file(name))
    }

    /// With TASM, MASM and NASM all installed, as on the development machine.
    fn classify(folder: &TempDir, name: &str, text: &str) -> Classification {
        classify_with(
            folder,
            name,
            text,
            &[&Offered::tasm(true), &Offered::masm(true), &Offered::nasm(true)],
        )
    }

    fn chosen(classification: &Classification) -> (&str, &str, u32) {
        let best = classification.best().expect("a candidate");
        (best.toolchain.as_str(), best.target_profile.as_str(), best.bits)
    }

    fn codes(classification: &Classification) -> Vec<&str> {
        classification.reasons.iter().map(|reason| reason.code).collect()
    }

    #[test]
    fn a_tasm_source_is_a_16_bit_dos_program_for_tasm() {
        let folder = TempDir::new("classify-tasm");
        let found = classify(&folder, "HELLO.ASM", TASM_HELLO);

        assert_eq!(chosen(&found), ("borland-tasm", "dos-exe-16", 16));
        assert!(found.confident() && found.starts);
        assert_eq!(
            found.reasons[0],
            reason("directives", &["borland-tasm", "IDEAL, DATASEG, CODESEG"])
        );
        assert_eq!(found.candidates.len(), 1, "{:?}", found.candidates);
    }

    #[test]
    fn a_masm_source_is_a_16_bit_dos_program_for_masm() {
        let folder = TempDir::new("classify-masm");
        let found = classify(&folder, "hello.asm", MASM_HELLO);

        assert_eq!(chosen(&found), ("microsoft-masm", "dos-exe-16", 16));
        assert_eq!(found.best().unwrap().toolchain_version, ">=6.11");
        assert!(found.confident());
        assert_eq!(
            found.reasons[0],
            reason("directives", &["microsoft-masm", "INVOKE, PROTO, OPTION CASEMAP"])
        );
    }

    #[test]
    fn a_nasm_source_with_64_bit_registers_and_the_windows_api_is_a_64_bit_windows_program() {
        let folder = TempDir::new("classify-nasm64");
        let found = classify(&folder, "hello.asm", NASM_WIN64);

        assert_eq!(chosen(&found), ("nasm", "win-pe64-console", 64));
        assert_eq!(found.best().unwrap().cpu, "x86-64");
        assert!(found.confident());
        assert_eq!(codes(&found), ["directives", "bits", "platform"]);
        assert_eq!(
            found.reasons[0],
            reason("directives", &["nasm", "SECTION, DEFAULT REL, GLOBAL, EXTERN"])
        );
        assert_eq!(found.reasons[1], reason("bits", &["64", "RSP"]));
        assert_eq!(found.reasons[2], reason("platform", &["Windows", "EXITPROCESS"]));
    }

    #[test]
    fn a_nasm_source_with_decorated_names_is_a_32_bit_windows_program() {
        let folder = TempDir::new("classify-nasm32");
        let found = classify(&folder, "hello.asm", NASM_WIN32);

        assert_eq!(chosen(&found), ("nasm", "win-pe32-console", 32));
        assert!(found.confident());
        assert_eq!(found.reasons[1], reason("bits", &["32", "_EXITPROCESS@4"]));

        let declared = classify(&folder, "declared.asm", "bits 32\nsection .text\nextern ExitProcess\n");
        assert_eq!(chosen(&declared), ("nasm", "win-pe32-console", 32));
        assert_eq!(declared.reasons[1], reason("bits", &["32", "BITS 32"]));
    }

    #[test]
    fn the_code_size_is_the_last_one_declared_and_pushing_a_32_bit_register_shows_32_bit_code() {
        let folder = TempDir::new("classify-bits");

        // A program that starts in 16-bit code and switches: what follows the last BITS is what it is.
        let switched = classify(
            &folder,
            "switch.asm",
            "bits 16\nsection .text\n    cli\nbits 32\n    hlt\n",
        );
        assert_eq!(switched.reasons[1], reason("bits", &["32", "BITS 32"]));
        let back = classify(&folder, "back.asm", "bits 32\nsection .text\nbits 16\n    hlt\n");
        assert_eq!(codes(&back), ["directives", "bits", "unsupported-target", "no-start"]);

        let frame = classify(
            &folder,
            "frame.asm",
            "global main\nsection .text\nmain:\n    push ebp\n    pop ebp\n    ret\n",
        );
        assert_eq!(chosen(&frame), ("nasm", "win-pe32-console", 32));
        assert_eq!(frame.reasons[1], reason("bits", &["32", "PUSH EBP"]));
        let all = classify(
            &folder,
            "all.asm",
            "global main\nsection .text\nmain:\n    pushad\n    popad\n    ret\n",
        );
        assert_eq!(all.reasons[1], reason("bits", &["32", "PUSHAD"]));
        // In 64-bit code EBP is an ordinary register.
        let wide = classify(
            &folder,
            "wide.asm",
            "global main\nsection .text\nmain:\n    mov ebp, 1\n    push rbp\n    ret\n",
        );
        assert_eq!(wide.reasons[1], reason("bits", &["64", "RBP"]));
    }

    #[test]
    fn a_nasm_source_that_makes_system_calls_is_a_linux_program_even_where_it_cannot_be_built() {
        let folder = TempDir::new("classify-linux");
        let found = classify(&folder, "hello.asm", NASM_LINUX64);

        assert_eq!(chosen(&found), ("nasm", "linux-elf64", 64));
        assert!(!found.best().unwrap().installed);
        assert_eq!(codes(&found), ["directives", "bits", "platform", "not-installed"]);

        // The old 32-bit Linux call is recognized, in either spelling, and nothing here builds it.
        for call in ["int 0x80", "int 80h"] {
            let old = classify(
                &folder,
                "old.asm",
                &format!("global _start\nsection .text\n_start:\n    {call}\n"),
            );
            assert!(
                old.reasons
                    .contains(&reason("platform", &["Linux", &call.to_uppercase()])),
                "{:?}",
                old.reasons
            );
        }
    }

    #[test]
    fn a_source_both_dos_assemblers_accept_goes_to_the_first_one_installed() {
        let folder = TempDir::new("classify-plain");

        let both = classify(&folder, "HELLO.ASM", PLAIN_DOS_HELLO);
        assert_eq!(chosen(&both), ("borland-tasm", "dos-exe-16", 16));
        assert!(
            both.confident(),
            "either assembler builds it, so there is nothing to ask"
        );
        assert_eq!(
            both.reasons[0],
            reason("common-syntax", &["borland-tasm, microsoft-masm"])
        );

        let only_masm = classify_with(
            &folder,
            "HELLO.ASM",
            PLAIN_DOS_HELLO,
            &[&Offered::tasm(false), &Offered::masm(true), &Offered::nasm(true)],
        );
        assert_eq!(chosen(&only_masm), ("microsoft-masm", "dos-exe-16", 16));
        assert!(only_masm.confident());
    }

    /// A word is a directive only where a directive can stand. These are DOS exercises whose symbols
    /// happen to be called as NASM's directives are.
    #[test]
    fn a_symbol_named_like_a_directive_of_another_assembler_is_not_that_directive() {
        let folder = TempDir::new("classify-symbols");
        let exercise = "\
.MODEL small
.STACK 100h
.DATA
bits    DB 8
times   DW ?
section DB 'A$'
global  EQU 3
invoke  = 2
.CODE
main PROC
    mov al, bits
    mov cx, times
    mov ax, 4C00h
    int 21h
main ENDP
END main
";
        let found = classify(&folder, "EXERCISE.ASM", exercise);

        assert_eq!(chosen(&found), ("borland-tasm", "dos-exe-16", 16));
        assert!(found.confident());
        assert_eq!(
            found.reasons[0],
            reason("common-syntax", &["borland-tasm, microsoft-masm"])
        );
        let offered: Vec<&str> = found
            .candidates
            .iter()
            .map(|candidate| candidate.toolchain.as_str())
            .collect();
        assert_eq!(offered, ["borland-tasm", "microsoft-masm"], "NASM is not even offered");
    }

    #[test]
    fn a_directive_in_a_comment_a_string_or_a_comment_block_is_not_read() {
        let folder = TempDir::new("classify-comments");
        let source = "\
COMMENT !
  section .text    this header was copied from a NASM example
  INVOKE show
!
COMMENT @ IDEAL on one line @
.MODEL small ; bits 64
.DATA
note DB 'section .text; times 3', 13, 10, '$'
.CODE
main PROC
    mov ax, 4C00h   ; INVOKE nothing
    int 21h
main ENDP
END main
";
        let found = classify(&folder, "NOTES.ASM", source);

        assert_eq!(codes(&found), ["common-syntax"], "{:?}", found.reasons);
        assert!(found.confident() && found.starts);
        let statement = |line: &str| Statement::of(without_comment(line)).map(|statement| statement.words);
        assert_eq!(statement("mov ax,@data ; .startup").unwrap(), ["MOV", "AX", "@DATA"]);
        assert_eq!(statement("next: mov dl, es:[di]").unwrap(), ["MOV", "DL", "ES", "DI"]);
        assert!(statement("main:").is_none() && statement("   ; only a comment").is_none());
    }

    /// NASM accepts `segment` and `.data` too, but writes them the other way round.
    #[test]
    fn a_nasm_source_that_says_segment_is_not_taken_for_a_dos_program() {
        let folder = TempDir::new("classify-segment");
        let source = "segment .data\nmessage db 'hi', 0\nsegment .text\nglobal main\nextern printf\nmain:\n    ret\n";
        let found = classify(&folder, "hello.asm", source);

        assert_eq!(
            found.reasons[0],
            reason("directives", &["nasm", "SEGMENT, GLOBAL, EXTERN"])
        );
        assert!(
            found.candidates.iter().all(|candidate| candidate.toolchain == "nasm"),
            "{:?}",
            found.candidates
        );
        assert!(
            !found.confident(),
            "nothing says for which processor it is, so the user is asked"
        );

        // The MASM family writes the name first, and types what it imports.
        let dos = "DATA SEGMENT\nDATA ENDS\nCODE SEGMENT\nEXTRN show:NEAR\nGLOBAL count:WORD\nCODE ENDS\nEND\n";
        let found = classify(&folder, "SEGS.ASM", dos);
        assert_eq!(
            found.reasons[0],
            reason("common-syntax", &["borland-tasm, microsoft-masm"])
        );
    }

    #[test]
    fn an_ambiguous_source_has_reasons_low_confidence_and_every_way_to_build_it() {
        let folder = TempDir::new("classify-ambiguous");

        // Nothing in it belongs to one dialect or to a family.
        let bare = classify(&folder, "bare.asm", "start:\n    mov ax, 1\n    ret\n");
        assert_eq!(bare.confidence, Confidence::Low);
        assert_eq!(codes(&bare), ["no-evidence", "target-unknown", "no-start"]);
        let offered: Vec<&str> = bare
            .candidates
            .iter()
            .map(|candidate| candidate.target_profile.as_str())
            .collect();
        assert_eq!(
            offered,
            [
                "dos-exe-16",
                "dos-exe-16",
                "win-pe64-console",
                "win-pe32-console",
                "linux-elf64"
            ]
        );
        assert!(
            !bare.candidates.last().unwrap().installed,
            "what cannot be built here comes last"
        );

        // Directives of two dialects at once, however many of each.
        let mixed = classify(&folder, "mixed.asm", "IDEAL\nINVOKE show\nshow PROTO\n");
        assert_eq!(mixed.confidence, Confidence::Low);
        assert_eq!(mixed.reasons[0], reason("conflict", &["borland-tasm, microsoft-masm"]));
        assert_eq!(mixed.candidates.len(), 2);

        // NASM, but nothing says for which processor or system.
        let nasm = classify(&folder, "nasm.asm", "section .text\nglobal main\nmain:\n    ret\n");
        assert_eq!(nasm.confidence, Confidence::Low);
        assert_eq!(codes(&nasm), ["directives", "target-unknown"]);
        assert_eq!(chosen(&nasm), ("nasm", "win-pe64-console", 64));
    }

    #[test]
    fn a_target_no_toolchain_builds_leaves_no_candidate() {
        let folder = TempDir::new("classify-unsupported");
        let found = classify(&folder, "boot.asm", "bits 16\nsection .text\n    times 510 db 0\n");

        assert!(found.candidates.is_empty() && !found.confident());
        assert_eq!(codes(&found), ["directives", "bits", "unsupported-target", "no-start"]);
    }

    /// The classifier knows no toolchain by name: one it never heard of is picked up from what its
    /// provider declares.
    #[test]
    fn a_new_toolchain_is_recognized_from_what_its_provider_declares() {
        let folder = TempDir::new("classify-new");
        let dialect = SourceDialect {
            default_version: ">=1.31",
            own: &[Leading("FORMAT"), Named("RB")],
            shared: &[],
        };
        let flat = Offered::new(
            "flat-assembler",
            vec![target_profiles::win_pe64_console()],
            dialect,
            true,
        );
        let silent = Offered::new(
            "quiet",
            vec![target_profiles::dos_exe_16()],
            SourceDialect::default(),
            true,
        );
        let all = [&Offered::tasm(true), &Offered::nasm(true), &flat, &silent];

        let found = classify_with(
            &folder,
            "hello.asm",
            "format PE64 console\nbuffer rb 16\nformat_name db 0\n",
            &all,
        );
        assert_eq!(chosen(&found), ("flat-assembler", "win-pe64-console", 64));
        assert_eq!(found.best().unwrap().toolchain_version, ">=1.31");
        assert_eq!(
            found.reasons[0],
            reason("directives", &["flat-assembler", "FORMAT, RB"])
        );
        assert_eq!(found.confidence, Confidence::High);

        // A provider that declares nothing is never guessed, and is offered when the user is asked.
        let bare = classify_with(&folder, "bare.asm", "start:\n    ret\n", &all);
        assert_eq!(bare.confidence, Confidence::Low);
        assert!(
            bare.candidates.iter().any(|candidate| candidate.toolchain == "quiet"),
            "{:?}",
            bare.candidates
        );
        let dos = classify_with(&folder, "dos.asm", PLAIN_DOS_HELLO, &all);
        assert_eq!(chosen(&dos).0, "borland-tasm");
        assert_eq!(dos.candidates.len(), 1);
    }

    #[test]
    fn modules_are_the_sources_that_define_what_the_program_declares_external() {
        let folder = TempDir::new("classify-modules");
        folder.write(
            "screen.asm",
            ".MODEL small\n.CODE\nPUBLIC clear, show\nEXTRN beep:NEAR\nclear PROC\nret\nclear ENDP\nEND\n",
        );
        folder.write(
            "sound.asm",
            ".MODEL small\n.CODE\nPUBLIC beep\nbeep PROC\nret\nbeep ENDP\nEND\n",
        );
        folder.write(
            "other.asm",
            ".MODEL small\n.CODE\nPUBLIC unrelated\nunrelated PROC\nret\nunrelated ENDP\nEND\n",
        );
        // A test of the screen routines: it defines `clear` too, but it is a program of its own.
        folder.write(
            "test.asm",
            ".MODEL small\n.CODE\nPUBLIC clear\nclear PROC\nret\nclear ENDP\nEND clear\n",
        );
        folder.write("macros.inc", "INCLUDE lib\\keys.inc\n");
        folder.write("lib/keys.inc", "ESCAPE EQU 27\n");
        let game = ".MODEL small\nINCLUDE macros.inc ; helpers\nINCLUDE \\TASM\\DOS.INC\nINCLUDE ..\\shared\\io.inc\nEXTRN clear:NEAR, show:NEAR\n.CODE\nmain PROC\ncall clear\nmain ENDP\nEND main\n";

        let found = classify(&folder, "game.asm", game);

        assert_eq!(
            found.modules,
            ["screen.asm", "sound.asm"],
            "the module of a module joins in"
        );
        assert_eq!(found.separate_programs, ["test.asm"]);
        assert_eq!(found.includes, ["lib/keys.inc", "macros.inc"]);
        assert_eq!(
            found.outside_includes,
            ["..\\shared\\io.inc"],
            "a file of the assembler's own is not one of them"
        );
        assert!(found.reasons.contains(&reason("modules", &["screen.asm, sound.asm"])));
        assert!(found.reasons.contains(&reason("separate-programs", &["test.asm"])));

        // A module is not a program: it does not say where one starts.
        let module = classify(
            &folder,
            "sound.asm",
            ".MODEL small\n.CODE\nPUBLIC beep\nbeep PROC\nret\nbeep ENDP\nEND\n",
        );
        assert!(!module.starts);
        assert!(module.reasons.contains(&reason("no-start", &[])));
    }

    #[test]
    fn a_program_that_declares_nothing_external_is_built_alone() {
        let folder = TempDir::new("classify-alone");
        folder.write("exercise2.asm", PLAIN_DOS_HELLO);
        let found = classify(&folder, "exercise1.asm", PLAIN_DOS_HELLO);
        assert!(found.modules.is_empty() && found.separate_programs.is_empty());
    }

    #[test]
    fn another_program_that_uses_the_same_module_is_named_as_left_out() {
        let folder = TempDir::new("classify-shared");
        let program = |name: &str| {
            format!(
                ".MODEL small\n.STACK 100h\nEXTRN finish:NEAR\n.CODE\n{name} PROC\ncall finish\n{name} ENDP\nEND {name}\n"
            )
        };
        folder.write(
            "shared.asm",
            ".MODEL small\n.CODE\nPUBLIC finish\nfinish PROC\nret\nfinish ENDP\nEND\n",
        );
        folder.write("second.asm", &program("second"));
        folder.write("alone.asm", PLAIN_DOS_HELLO);

        let found = classify(&folder, "first.asm", &program("first"));

        assert_eq!(found.modules, ["shared.asm"]);
        assert_eq!(
            found.separate_programs,
            ["second.asm"],
            "a program that shares nothing is not mentioned"
        );
        assert!(found.reasons.contains(&reason("separate-programs", &["second.asm"])));
    }

    #[test]
    fn the_dialect_of_include_files_counts() {
        let folder = TempDir::new("classify-include");
        folder.write("macros.inc", "LOCALS\n");
        let found = classify(
            &folder,
            "main.asm",
            &PLAIN_DOS_HELLO.replace(".STACK", "INCLUDE macros.inc\n.STACK"),
        );
        assert_eq!(found.reasons[0], reason("directives", &["borland-tasm", "LOCALS"]));
    }
}
