//! Recognizes a loose Assembly source: the dialect it is written in, its code size and target, and the
//! other files of its folder that belong to the same program (ADR-019).
//!
//! It grew from the import's choice between TASM and MASM. What tells the dialects apart is the table
//! below; what each toolchain can build, and whether its tools are on this machine, is asked of the
//! providers. The answer carries its reasons and says whether it is sure, so the caller can ask the user
//! once instead of guessing.

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use idearm_domain::model::{Project, TargetProfile, TargetSelection, ToolchainSelection, target_profiles};
use idearm_domain::port::{ToolRegistry, ToolchainProvider};

use crate::paths::{self, fold};
use crate::program_start::ProgramStart;

/// How the sources of one toolchain are recognized.
struct Dialect {
    toolchain: &'static str,
    /// The version constraint a project written for it starts with.
    version: &'static str,
    /// Words only this dialect has.
    own: &'static [&'static str],
    /// Two words in a row that only this dialect has, such as `OPTION CASEMAP`.
    own_pairs: &'static [(&'static str, &'static str)],
    /// Words of a syntax it shares with other dialects.
    shared: &'static [&'static str],
}

/// The syntax TASM (in its MASM mode) and MASM both accept.
const MASM_FAMILY: &[&str] = &[
    ".MODEL", ".STACK", ".DATA", ".CODE", "SEGMENT", "ENDS", "PROC", "ENDP", "ASSUME", "DOSSEG", "@DATA", "OFFSET",
    "PTR", "EXTRN", "DUP",
];

const DIALECTS: [Dialect; 3] = [
    Dialect {
        toolchain: "borland-tasm",
        version: ">=3.2",
        own: &[
            "IDEAL", "LOCALS", "QUIRKS", "P8086", "P286", "P386", "P486", "P586", "STARTUPCODE", "EXITCODE", "MASM51",
            "DATASEG", "CODESEG", "UDATASEG", "JUMPS",
        ],
        own_pairs: &[],
        shared: MASM_FAMILY,
    },
    Dialect {
        toolchain: "microsoft-masm",
        version: ">=6.11",
        own: &["INVOKE", "PROTO", "EXTERNDEF", "INCLUDELIB", "TEXTEQU", ".IF", ".ENDIF", ".WHILE", ".ENDW"],
        own_pairs: &[("OPTION", "SCOPED"), ("OPTION", "CASEMAP"), ("OPTION", "DOTNAME"), ("OPTION", "NOKEYWORD")],
        shared: MASM_FAMILY,
    },
    Dialect {
        toolchain: "nasm",
        version: ">=2.14",
        own: &[
            "SECTION", "BITS", "TIMES", "RESB", "RESW", "RESD", "RESQ", "%INCLUDE", "%DEFINE", "%MACRO", "%ENDMACRO",
            "%IF", "%IFDEF", "%ASSIGN", HEX_PREFIX,
        ],
        own_pairs: &[("DEFAULT", "REL")],
        shared: &[],
    },
];

/// Stands for a number written `0x...`, which the MASM family does not accept.
const HEX_PREFIX: &str = "0X";

/// Words only 64-bit code has. The 32-bit registers say nothing: 64-bit code uses them all the time.
const ONLY_64_BITS: &[&str] = &[
    "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "RSP", "RBP", "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15",
    "R8D", "R9D", "R10D", "R11D", "RIP", "SYSCALL",
];

/// Functions of the Windows API a first program calls.
const WINDOWS_API: &[&str] = &[
    "EXITPROCESS", "GETSTDHANDLE", "WRITEFILE", "READFILE", "WRITECONSOLEA", "READCONSOLEA", "MESSAGEBOXA",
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

/// Why the classifier answered as it did. `code` is stable, for the UI to put into words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub code: &'static str,
    pub arguments: Vec<String>,
}

fn reason(code: &'static str, arguments: &[&str]) -> Reason {
    Reason { code, arguments: arguments.iter().map(|argument| argument.to_string()).collect() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// The ways the source can be built, the best first; empty when no toolchain here builds its target.
    pub candidates: Vec<Candidate>,
    pub confidence: Confidence,
    pub reasons: Vec<Reason>,
    /// The other sources of the folder that define what this one declares external, relative to the folder.
    pub modules: Vec<String>,
    /// The files the program includes, relative to the folder.
    pub includes: Vec<String>,
    /// Sources that define a wanted name but start a program of their own, so they are left out.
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

/// What one or more sources contain, as far as the classifier reads them.
#[derive(Debug, Default)]
struct Evidence {
    words: BTreeSet<String>,
    pairs: BTreeSet<(String, String)>,
    externals: BTreeSet<String>,
    publics: BTreeSet<String>,
    /// The files named by INCLUDE and `%include`, as written.
    includes: Vec<String>,
}

impl Evidence {
    fn of(source: &str) -> Self {
        let mut evidence = Self::default();
        for line in paths::lines(source) {
            let code = without_comment(line);
            if let Some(included) = included_file(code) {
                evidence.includes.push(included);
            }
            let tokens = tokens(code);
            for pair in tokens.windows(2) {
                evidence.pairs.insert((pair[0].clone(), pair[1].clone()));
            }
            let names = || tokens.iter().skip(1).filter(|token| !EXTERNAL_TYPES.contains(&token.as_str())).cloned();
            match tokens.first().map(String::as_str) {
                Some("EXTRN" | "EXTERN" | "EXTERNDEF") => evidence.externals.extend(names()),
                Some("PUBLIC" | "GLOBAL") => evidence.publics.extend(names()),
                _ => {}
            }
            evidence.words.extend(tokens);
        }
        evidence
    }

    fn absorb(&mut self, other: Evidence) {
        self.words.extend(other.words);
        self.pairs.extend(other.pairs);
        self.externals.extend(other.externals);
        self.publics.extend(other.publics);
    }

    /// The words and pairs of the dialect's own that the source uses.
    fn own_marks(&self, dialect: &Dialect) -> Vec<String> {
        let words = dialect.own.iter().filter(|word| self.words.contains(**word)).map(|word| word.to_string());
        let pairs = dialect
            .own_pairs
            .iter()
            .filter(|(first, second)| self.pairs.contains(&(first.to_string(), second.to_string())))
            .map(|(first, second)| format!("{first} {second}"));
        words.chain(pairs).collect()
    }

    fn shared_marks(&self, dialect: &Dialect) -> usize {
        dialect.shared.iter().filter(|word| self.words.contains(**word)).count()
    }

    /// The code size the source asks for or shows, with the word that says so.
    fn bits(&self) -> Option<(u32, String)> {
        let declared = self.pairs.iter().find_map(|(first, second)| {
            (first == "BITS").then(|| second.parse::<u32>().ok()).flatten().map(|bits| (bits, format!("BITS {bits}")))
        });
        let long = || ONLY_64_BITS.iter().find(|word| self.words.contains(**word)).map(|word| (64, word.to_string()));
        // `_ExitProcess@4` is how only a 32-bit Windows program names a function it imports.
        let decorated = || {
            let name = self.externals.iter().find(|name| name.starts_with('_') && name.contains('@'))?;
            Some((32, name.clone()))
        };
        declared.or_else(long).or_else(decorated)
    }

    /// The operating system the source calls, with the word that says so.
    fn platform(&self) -> Option<(&'static str, String)> {
        if self.words.contains("SYSCALL") {
            return Some(("Linux", "SYSCALL".into()));
        }
        if self.pairs.contains(&("INT".into(), "0X80".into())) || self.pairs.contains(&("INT".into(), "80H".into())) {
            return Some(("Linux", "INT 80h".into()));
        }
        let plain = |name: &str| name.trim_start_matches('_').split('@').next().unwrap_or_default().to_string();
        let called = self.externals.iter().find(|name| WINDOWS_API.contains(&plain(name).as_str()))?;
        Some(("Windows", called.clone()))
    }

    /// Whether the source says where its program starts.
    fn declares_start(&self, source: &str) -> bool {
        ProgramStart::in_source(source).is_some() || START_LABELS.iter().any(|label| self.publics.contains(*label))
    }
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

/// The words of a line of code in upper case, without what is inside quotes. A dot, `%`, `@`, `?` and
/// `$` belong to a word, so `.MODEL`, `%include` and `@DATA` are one word each.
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
            if current.starts_with(HEX_PREFIX) && current.len() > HEX_PREFIX.len() {
                tokens.push(HEX_PREFIX.to_string());
            }
            tokens.push(std::mem::take(&mut current));
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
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

fn dialect(toolchain: &str) -> Option<&'static Dialect> {
    DIALECTS.iter().find(|dialect| dialect.toolchain == toolchain)
}

/// The version constraint a project for the toolchain starts with.
pub(crate) fn default_version(toolchain: &str) -> &'static str {
    dialect(toolchain).map_or(">=0", |dialect| dialect.version)
}

/// The toolchain most of the sources are written for, among `toolchains`; the first of them on a tie.
pub(crate) fn dialect_of(sources: &[PathBuf], toolchains: &[&'static str]) -> &'static str {
    let evidence: Vec<Evidence> =
        sources.iter().filter_map(|file| paths::read_source(file).ok()).map(|source| Evidence::of(&source)).collect();
    let votes = |toolchain: &str| {
        dialect(toolchain)
            .map_or(0, |dialect| evidence.iter().filter(|file| !file.own_marks(dialect).is_empty()).count())
    };
    let most = toolchains.iter().map(|toolchain| votes(toolchain)).max().unwrap_or(0);
    toolchains.iter().copied().find(|toolchain| votes(toolchain) == most).unwrap_or_default()
}

/// Recognizes loose sources with the toolchains and the tools of this machine.
pub struct SourceClassifier<'a> {
    tools: &'a dyn ToolRegistry,
    toolchains: Vec<&'a dyn ToolchainProvider>,
}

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
        let includes = includes_of(&folder, &sources);
        // A program's macros and procedures often live in its includes, and say as much as the main file.
        for included in &includes {
            if let Ok(text) = paths::read_source(&paths::resolve(&folder, included)) {
                evidence.absorb(Evidence::of(&text));
            }
        }

        let (dialects, decided) = self.dialects(&evidence, &mut reasons);
        let (candidates, target_known) = self.candidates(&dialects, &evidence, &mut reasons);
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
        if !modules.is_empty() {
            reasons.push(reason("modules", &[&modules.join(", ")]));
        }
        if !separate_programs.is_empty() {
            reasons.push(reason("separate-programs", &[&separate_programs.join(", ")]));
        }
        Classification { candidates, confidence, reasons, modules, includes, separate_programs }
    }

    /// The dialects the source may be written in, and whether that part of the answer is settled.
    fn dialects(&self, evidence: &Evidence, reasons: &mut Vec<Reason>) -> (Vec<&'static Dialect>, bool) {
        let known: Vec<&Dialect> = self.toolchains.iter().filter_map(|provider| dialect(provider.id())).collect();
        let most_own = known.iter().map(|dialect| evidence.own_marks(dialect).len()).max().unwrap_or(0);
        if most_own > 0 {
            let leading: Vec<&Dialect> =
                known.into_iter().filter(|dialect| evidence.own_marks(dialect).len() == most_own).collect();
            if let [only] = leading.as_slice() {
                reasons.push(reason("directives", &[only.toolchain, &evidence.own_marks(only).join(", ")]));
                return (leading, true);
            }
            let names: Vec<&str> = leading.iter().map(|dialect| dialect.toolchain).collect();
            reasons.push(reason("conflict", &[&names.join(", ")]));
            return (leading, false);
        }
        let most_shared = known.iter().map(|dialect| evidence.shared_marks(dialect)).max().unwrap_or(0);
        if most_shared > 0 {
            // Every dialect of the family assembles such a source, so which one does it is not a question.
            let family: Vec<&Dialect> =
                known.into_iter().filter(|dialect| evidence.shared_marks(dialect) == most_shared).collect();
            let names: Vec<&str> = family.iter().map(|dialect| dialect.toolchain).collect();
            reasons.push(reason("common-syntax", &[&names.join(", ")]));
            return (family, true);
        }
        reasons.push(reason("no-evidence", &[]));
        (known, false)
    }

    /// What the dialects can build of what the source asks for, installed toolchains first, and whether
    /// the source itself named its target.
    fn candidates(
        &self,
        dialects: &[&'static Dialect],
        evidence: &Evidence,
        reasons: &mut Vec<Reason>,
    ) -> (Vec<Candidate>, bool) {
        let mut offered: Vec<(&Dialect, TargetProfile, bool)> = Vec::new();
        for provider in &self.toolchains {
            let Some(dialect) = dialects.iter().find(|dialect| dialect.toolchain == provider.id()) else { continue };
            let supported = provider.supports();
            for profile in target_profiles::all().into_iter().filter(|profile| supported.contains(&profile.support())) {
                let installed = provider.resolve(&draft(dialect, &profile), self.tools).is_ok();
                offered.push((dialect, profile, installed));
            }
        }
        let several_targets = |offered: &[(&Dialect, TargetProfile, bool)]| {
            offered.iter().map(|(_, profile, _)| &profile.id).collect::<HashSet<_>>().len() > 1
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
            .map(|(dialect, profile, installed)| Candidate {
                toolchain: dialect.toolchain.to_string(),
                toolchain_version: dialect.version.to_string(),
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
fn draft(dialect: &Dialect, profile: &TargetProfile) -> Project {
    Project {
        target: TargetSelection::new(&profile.id, &profile.cpu_baseline),
        toolchain: ToolchainSelection::new(dialect.toolchain, dialect.version),
        ..Project::hello("implicit")
    }
}

/// The sources beside `entry` that define a name it, or a module already chosen, declares external.
/// One that starts a program of its own is left out when the entry starts one too (ADR-003 addendum),
/// and is returned apart.
fn modules_of(folder: &Path, entry: &Path, evidence: &Evidence, entry_starts: bool) -> (Vec<String>, Vec<String>) {
    let beside: Vec<(String, String, Evidence)> = paths::walk_files(folder, 1)
        .unwrap_or_default()
        .into_iter()
        .filter(|file| fold(&file.to_string_lossy()) != fold(&entry.to_string_lossy()))
        .filter(|file| file.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("asm")))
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
    (modules.into_iter().collect(), separate.into_iter().collect())
}

/// Every file the sources include, directly or through another include, that exists inside the folder:
/// looked for beside the file that includes it, then in the folder itself.
fn includes_of(folder: &Path, sources: &[String]) -> Vec<String> {
    let mut found = BTreeSet::new();
    let mut visited: HashSet<String> = sources.iter().map(|source| fold(source)).collect();
    let mut queue: VecDeque<String> = sources.iter().cloned().collect();
    let mut seen = 0;
    while seen < MAX_FILES
        && let Some(current) = queue.pop_front()
    {
        seen += 1;
        let Ok(text) = paths::read_source(&paths::resolve(folder, &current)) else { continue };
        let beside = current.rfind('/').map_or("", |slash| &current[..slash]);
        for included in Evidence::of(&text).includes {
            let name = included.replace('\\', "/");
            if name.starts_with('/') || name.contains(':') || name.split('/').any(|part| part == "..") {
                // A file of the tool's installation or outside the folder is not part of what is mirrored.
                continue;
            }
            let places = [format!("{beside}/{name}"), name.clone()];
            let place = places.iter().map(|place| place.trim_start_matches('/').to_string()).find(|place| {
                paths::is_regular_file(&paths::resolve(folder, place))
            });
            if let Some(place) = place
                && visited.insert(fold(&place))
            {
                found.insert(place.clone());
                queue.push_back(place);
            }
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::{FakeRegistry, FakeToolchain, TempDir};
    use idearm_domain::CodedError;
    use idearm_domain::debug::ExternalDebugger;
    use idearm_domain::model::{ResolvedToolchain, TargetSupport};
    use idearm_domain::port::{AssemblerAdapter, LinkerAdapter};

    /// A toolchain that builds the given targets and whose tools are installed or not.
    pub(crate) struct Offered {
        id: &'static str,
        targets: Vec<TargetProfile>,
        installed: bool,
        tools: FakeToolchain,
    }

    impl Offered {
        pub(crate) fn tasm(installed: bool) -> Self {
            Self::new("borland-tasm", vec![target_profiles::dos_exe_16()], installed)
        }

        pub(crate) fn masm(installed: bool) -> Self {
            Self::new("microsoft-masm", vec![target_profiles::dos_exe_16()], installed)
        }

        /// NASM as on Windows: the Linux target is known, and its linker is missing.
        pub(crate) fn nasm(installed: bool) -> Self {
            let targets = vec![
                target_profiles::win_pe64_console(),
                target_profiles::win_pe32_console(),
                target_profiles::linux_elf64(),
            ];
            Self::new("nasm", targets, installed)
        }

        fn new(id: &'static str, targets: Vec<TargetProfile>, installed: bool) -> Self {
            Self { id, targets, installed, tools: FakeToolchain::borland() }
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
            here.then(|| ResolvedToolchain { provider_id: self.id.into(), tools: Default::default(), environment: None })
                .ok_or_else(|| CodedError::new("toolchain.not-found", "Not installed."))
        }

        fn external_debugger(&self) -> Option<ExternalDebugger> {
            None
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

    fn classify_with(folder: &TempDir, name: &str, text: &str, toolchains: [&Offered; 3]) -> Classification {
        folder.write(name, text);
        let tools = FakeRegistry::empty();
        let toolchains = toolchains.map(|provider| provider as &dyn ToolchainProvider).to_vec();
        SourceClassifier::new(&tools, toolchains).classify(&folder.file(name))
    }

    /// With TASM, MASM and NASM all installed, as on the development machine.
    fn classify(folder: &TempDir, name: &str, text: &str) -> Classification {
        classify_with(folder, name, text, [&Offered::tasm(true), &Offered::masm(true), &Offered::nasm(true)])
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
        assert!(found.confident());
        assert_eq!(found.reasons[0], reason("directives", &["borland-tasm", "IDEAL, DATASEG, CODESEG"]));
        assert_eq!(found.candidates.len(), 1, "{:?}", found.candidates);
    }

    #[test]
    fn a_masm_source_is_a_16_bit_dos_program_for_masm() {
        let folder = TempDir::new("classify-masm");
        let found = classify(&folder, "hello.asm", MASM_HELLO);

        assert_eq!(chosen(&found), ("microsoft-masm", "dos-exe-16", 16));
        assert_eq!(found.best().unwrap().toolchain_version, ">=6.11");
        assert!(found.confident());
        assert_eq!(found.reasons[0], reason("directives", &["microsoft-masm", "INVOKE, PROTO, OPTION CASEMAP"]));
    }

    #[test]
    fn a_nasm_source_with_64_bit_registers_and_the_windows_api_is_a_64_bit_windows_program() {
        let folder = TempDir::new("classify-nasm64");
        let found = classify(&folder, "hello.asm", NASM_WIN64);

        assert_eq!(chosen(&found), ("nasm", "win-pe64-console", 64));
        assert_eq!(found.best().unwrap().cpu, "x86-64");
        assert!(found.confident());
        assert_eq!(codes(&found), ["directives", "bits", "platform"]);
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
    fn a_nasm_source_that_makes_system_calls_is_a_linux_program_even_where_it_cannot_be_built() {
        let folder = TempDir::new("classify-linux");
        let found = classify(&folder, "hello.asm", NASM_LINUX64);

        assert_eq!(chosen(&found), ("nasm", "linux-elf64", 64));
        assert!(!found.best().unwrap().installed);
        assert_eq!(codes(&found), ["directives", "bits", "platform", "not-installed"]);
    }

    #[test]
    fn a_source_both_dos_assemblers_accept_goes_to_the_first_one_installed() {
        let folder = TempDir::new("classify-plain");

        let both = classify(&folder, "HELLO.ASM", PLAIN_DOS_HELLO);
        assert_eq!(chosen(&both), ("borland-tasm", "dos-exe-16", 16));
        assert!(both.confident(), "either assembler builds it, so there is nothing to ask");
        assert_eq!(both.reasons[0], reason("common-syntax", &["borland-tasm, microsoft-masm"]));

        let only_masm =
            classify_with(&folder, "HELLO.ASM", PLAIN_DOS_HELLO, [&Offered::tasm(false), &Offered::masm(true), &Offered::nasm(true)]);
        assert_eq!(chosen(&only_masm), ("microsoft-masm", "dos-exe-16", 16));
        assert!(only_masm.confident());
    }

    #[test]
    fn an_ambiguous_source_has_reasons_low_confidence_and_every_way_to_build_it() {
        let folder = TempDir::new("classify-ambiguous");

        // Nothing in it belongs to one dialect or to a family.
        let bare = classify(&folder, "bare.asm", "start:\n    mov ax, 1\n    ret\n");
        assert_eq!(bare.confidence, Confidence::Low);
        assert_eq!(codes(&bare), ["no-evidence", "target-unknown"]);
        let offered: Vec<&str> = bare.candidates.iter().map(|candidate| candidate.target_profile.as_str()).collect();
        assert_eq!(offered, ["dos-exe-16", "dos-exe-16", "win-pe64-console", "win-pe32-console", "linux-elf64"]);
        assert!(!bare.candidates.last().unwrap().installed, "what cannot be built here comes last");

        // Directives of two dialects at once.
        let mixed = classify(&folder, "mixed.asm", "IDEAL\nINVOKE show\n");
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
        assert_eq!(codes(&found), ["directives", "bits", "unsupported-target"]);
    }

    #[test]
    fn modules_are_the_sources_that_define_what_the_program_declares_external() {
        let folder = TempDir::new("classify-modules");
        folder.write("screen.asm", ".MODEL small\n.CODE\nPUBLIC clear, show\nEXTRN beep:NEAR\nclear PROC\nret\nclear ENDP\nEND\n");
        folder.write("sound.asm", ".MODEL small\n.CODE\nPUBLIC beep\nbeep PROC\nret\nbeep ENDP\nEND\n");
        folder.write("other.asm", ".MODEL small\n.CODE\nPUBLIC unrelated\nunrelated PROC\nret\nunrelated ENDP\nEND\n");
        // A test of the screen routines: it defines `clear` too, but it is a program of its own.
        folder.write("test.asm", ".MODEL small\n.CODE\nPUBLIC clear\nclear PROC\nret\nclear ENDP\nEND clear\n");
        folder.write("macros.inc", "INCLUDE lib\\keys.inc\n");
        folder.write("lib/keys.inc", "ESCAPE EQU 27\n");
        let game = ".MODEL small\nINCLUDE macros.inc ; helpers\nINCLUDE \\TASM\\DOS.INC\nEXTRN clear:NEAR, show:NEAR\n.CODE\nmain PROC\ncall clear\nmain ENDP\nEND main\n";

        let found = classify(&folder, "game.asm", game);

        assert_eq!(found.modules, ["screen.asm", "sound.asm"], "the module of a module joins in");
        assert_eq!(found.separate_programs, ["test.asm"]);
        assert_eq!(found.includes, ["lib/keys.inc", "macros.inc"]);
        assert!(found.reasons.contains(&reason("modules", &["screen.asm, sound.asm"])));
        assert!(found.reasons.contains(&reason("separate-programs", &["test.asm"])));
    }

    #[test]
    fn a_program_that_declares_nothing_external_is_built_alone() {
        let folder = TempDir::new("classify-alone");
        folder.write("exercise2.asm", PLAIN_DOS_HELLO);
        let found = classify(&folder, "exercise1.asm", PLAIN_DOS_HELLO);
        assert!(found.modules.is_empty() && found.separate_programs.is_empty());
    }

    #[test]
    fn the_dialect_of_include_files_counts() {
        let folder = TempDir::new("classify-include");
        folder.write("macros.inc", "LOCALS\n");
        let found = classify(&folder, "main.asm", &PLAIN_DOS_HELLO.replace(".STACK", "INCLUDE macros.inc\n.STACK"));
        assert_eq!(found.reasons[0], reason("directives", &["borland-tasm", "LOCALS"]));
    }

    #[test]
    fn comments_and_strings_are_not_read_as_code() {
        let evidence = Evidence::of("mov dx, OFFSET msg ; an IDEAL place for INVOKE\nmsg DB 'section .text; bits 64'\n");
        assert!(evidence.words.contains("OFFSET") && evidence.words.contains("DB"));
        for word in ["IDEAL", "INVOKE", "SECTION", "BITS"] {
            assert!(!evidence.words.contains(word), "{word}");
        }
        assert_eq!(tokens("mov ax,@data\n  .startup"), ["MOV", "AX", "@DATA", ".STARTUP"]);
        assert_eq!(tokens("int 0x80"), ["INT", "0X", "0X80"]);
    }
}
