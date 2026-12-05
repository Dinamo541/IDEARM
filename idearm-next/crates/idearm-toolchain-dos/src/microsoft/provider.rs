//! Supplies the Microsoft MASM 6.11 / LINK 5.31 toolchain family for 16-bit DOS targets.
//!
//! ML 6.11 executes natively on a Windows host, and LINK 5.31 executes inside
//! DOSBox. On a host that cannot run Win32 programs (Linux), ML runs inside
//! DOSBox too, through the DOSXNT extender that ships next to it (S7).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::debug::ExternalDebugger;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::SourceMark::{Leading, Named, Pair};
use idearm_domain::model::{
    HostKind, Project, ResolvedToolchain, SourceDialect, SourceMark, TargetSupport, ToolInstallation,
};
use idearm_domain::port::{AssemblerAdapter, LinkerAdapter, ToolRegistry, ToolchainProvider};

use super::{MasmAssemblerAdapter, MasmLinkerAdapter};
use crate::resolution;
use crate::source_marks::MASM_FAMILY;
use crate::tools::{check_version, required};

#[derive(Debug, Clone, Copy)]
pub struct Microsoft16ToolchainProvider {
    ml_inside_dos: bool,
    assembler: MasmAssemblerAdapter,
}

impl Microsoft16ToolchainProvider {
    pub const ID: &'static str = "microsoft-masm";

    /// Set to `1` or `true` to force ML into DOSBox on Windows as well, which is
    /// how the Linux mode is verified on a Windows machine.
    pub const INSIDE_DOSBOX_VARIABLE: &'static str = "IDEARM_MASM_INSIDE_DOSBOX";

    /// ML runs natively where the host runs Win32 programs, and inside DOSBox elsewhere.
    pub fn new() -> Self {
        let forced = std::env::var(Self::INSIDE_DOSBOX_VARIABLE)
            .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"));
        Self::with_ml_inside_dos(!cfg!(windows) || forced)
    }

    pub fn with_ml_inside_dos(ml_inside_dos: bool) -> Self {
        let assembler = if ml_inside_dos {
            MasmAssemblerAdapter::inside_dos()
        } else {
            MasmAssemblerAdapter::native()
        };
        Self {
            ml_inside_dos,
            assembler,
        }
    }
}

impl Default for Microsoft16ToolchainProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolchainProvider for Microsoft16ToolchainProvider {
    fn id(&self) -> &str {
        Self::ID
    }

    fn supports(&self) -> Vec<TargetSupport> {
        vec![TargetSupport::new(16, "OMF", "MZ", "DOS")]
    }

    fn assembler(&self) -> &dyn AssemblerAdapter {
        &self.assembler
    }

    fn linker(&self) -> &dyn LinkerAdapter {
        &MasmLinkerAdapter
    }

    fn resolve(&self, project: &Project, registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError> {
        if project.toolchain.id != Self::ID {
            return Err(CodedError::new(
                "toolchain.mismatch",
                format!("The project does not select {}.", Self::ID),
            )
            .with_arguments([Self::ID]));
        }
        let mut ml = required(registry, "ml")?;
        let link = required(registry, "link")?;
        let dosbox = resolution::for_build(registry, project)?;

        check_version(&ml.version, &project.toolchain.version, "MASM")?;

        if !matches!(ml.host_kind, HostKind::Win32Console | HostKind::Win64) {
            return Err(unsupported_host(
                "ML must be a Win32/Win64 console executable",
                "ML.EXE",
                ml.host_kind,
            ));
        }
        if self.ml_inside_dos {
            ml = for_dosbox(ml)?;
        }
        let link = with_debug_packer(link);
        if !matches!(link.host_kind, HostKind::DosReal | HostKind::DosDpmi) {
            return Err(unsupported_host(
                "LINK must be a 16-bit DOS executable",
                "LINK.EXE",
                link.host_kind,
            ));
        }

        Ok(ResolvedToolchain {
            provider_id: Self::ID.to_string(),
            tools: BTreeMap::from([("ml".to_string(), ml), ("link".to_string(), link)]),
            environment: Some(dosbox),
        })
    }

    fn external_debugger(&self) -> Option<ExternalDebugger> {
        Some(ExternalDebugger {
            kind: "cv",
            tool_ids: &["cv", "codeview", "td"],
            name: "CodeView",
            executable: "CV.EXE",
            assembler: "MASM",
        })
    }

    fn dialect(&self) -> SourceDialect {
        SourceDialect {
            default_version: ">=6.11",
            own: MASM_ONLY,
            shared: MASM_FAMILY,
        }
    }
}

/// Directives MASM 6 has and TASM 3 does not: prototypes and INVOKE, OPTION, and the `.IF` family.
const MASM_ONLY: &[SourceMark] = &[
    Leading("INVOKE"),
    Leading("EXTERNDEF"),
    Leading("INCLUDELIB"),
    Leading(".IF"),
    Leading(".ENDIF"),
    Leading(".WHILE"),
    Leading(".ENDW"),
    Named("PROTO"),
    Named("TEXTEQU"),
    Pair("OPTION", "SCOPED"),
    Pair("OPTION", "CASEMAP"),
    Pair("OPTION", "DOTNAME"),
    Pair("OPTION", "NOKEYWORD"),
];

fn unsupported_host(rule: &str, program: &str, host_kind: HostKind) -> CodedError {
    let host = match host_kind {
        HostKind::DosReal => "DOS_REAL",
        HostKind::DosDpmi => "DOS_DPMI",
        HostKind::Win32Console => "WIN32_CONSOLE",
        HostKind::Win64 => "WIN64",
        HostKind::LinuxElf => "LINUX_ELF",
    };
    CodedError::new("toolchain.unsupported-host", format!("{rule}: {host}")).with_arguments([program, host])
}

/// ML as DOSBox runs it: a DOS-extended program that needs DOSXNT.EXE beside it
/// on drive T:, and ML.ERR for the text of its messages when the installation has it.
fn for_dosbox(mut ml: ToolInstallation) -> Result<ToolInstallation, CodedError> {
    let folder = folder_of(&ml);
    let extender = find_in(folder.as_deref(), "DOSXNT.EXE").ok_or_else(|| {
        CodedError::new(
            "toolchain.missing-companion",
            "ML needs DOSXNT.EXE next to its registered executable to run inside DOSBox.",
        )
        .with_arguments(["DOSXNT.EXE", "ML"])
    })?;
    ml.companions.insert("DOSXNT.EXE".to_string(), extender);
    if let Some(messages) = find_in(folder.as_deref(), "ML.ERR") {
        ml.companions.insert("ML.ERR".to_string(), messages);
    }
    ml.host_kind = HostKind::DosDpmi;
    Ok(ml)
}

/// LINK /CO runs CVPACK on the program it wrote to compact its CodeView
/// information, and warns (L4081) when it cannot; CVPACK is DOS-extended like ML,
/// so DOSXNT travels with it.
fn with_debug_packer(mut link: ToolInstallation) -> ToolInstallation {
    let folder = folder_of(&link);
    let packer = find_in(folder.as_deref(), "CVPACK.EXE");
    let extender = find_in(folder.as_deref(), "DOSXNT.EXE");
    if let (Some(packer), Some(extender)) = (packer, extender) {
        link.companions.entry("CVPACK.EXE".to_string()).or_insert(packer);
        link.companions.entry("DOSXNT.EXE".to_string()).or_insert(extender);
    }
    link
}

fn folder_of(tool: &ToolInstallation) -> Option<PathBuf> {
    absolute_normalized(&tool.executable).parent().map(Path::to_path_buf)
}

/// A file in a folder, matched without regard to case as DOS names are.
fn find_in(folder: Option<&Path>, name: &str) -> Option<PathBuf> {
    fs::read_dir(folder?)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name))
                && path.is_file()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{MapRegistry, installation, project, touch};

    fn native() -> Microsoft16ToolchainProvider {
        Microsoft16ToolchainProvider::with_ml_inside_dos(false)
    }

    fn inside_dosbox() -> Microsoft16ToolchainProvider {
        Microsoft16ToolchainProvider::with_ml_inside_dos(true)
    }

    /// A registry with ML (of the given host kind) and LINK in `folder`.
    fn masm(folder: &Path, ml_host: HostKind) -> MapRegistry {
        let mut registry = MapRegistry::default();
        registry
            .add("ml", installation("ml", "6.11", &touch(folder.join("ML.EXE")), ml_host))
            .add(
                "link",
                installation("link", "5.31", &touch(folder.join("LINK.EXE")), HostKind::DosReal),
            );
        registry
    }

    fn with_dosbox(mut registry: MapRegistry, folder: &Path) -> MapRegistry {
        let dosbox = touch(folder.join("DOSBOX.EXE"));
        registry.add("dosbox", installation("dosbox", "0.74-3", &dosbox, HostKind::Win64));
        registry
    }

    fn sample() -> Project {
        project("microsoft-masm", ">=6.11", "dosbox")
    }

    #[test]
    fn declares_correct_id_and_target_support() {
        let provider = native();
        assert_eq!(provider.id(), "microsoft-masm");
        assert!(
            provider
                .supports()
                .contains(&TargetSupport::new(16, "OMF", "MZ", "DOS"))
        );
        assert_eq!(provider.assembler().host(), HostKind::Win32Console);
        assert_eq!(provider.linker().host(), HostKind::DosReal);
        assert_eq!(inside_dosbox().assembler().host(), HostKind::DosDpmi);
    }

    #[test]
    fn codeview_reads_its_debug_information() {
        let debugger = native().external_debugger().unwrap();
        assert_eq!(
            (debugger.kind, debugger.executable, debugger.assembler),
            ("cv", "CV.EXE", "MASM")
        );
        assert_eq!(debugger.tool_ids, ["cv", "codeview", "td"]);
    }

    #[test]
    fn resolves_successfully_with_valid_registry() {
        let temp = tempfile::tempdir().unwrap();
        touch(temp.path().join("DOSXNT.EXE"));
        let registry = with_dosbox(masm(temp.path(), HostKind::Win32Console), temp.path());

        let resolved = native().resolve(&sample(), &registry).unwrap();

        assert_eq!(resolved.provider_id, "microsoft-masm");
        assert_eq!(resolved.tools["ml"].executable, temp.path().join("ML.EXE"));
        assert_eq!(resolved.tools["ml"].host_kind, HostKind::Win32Console);
        assert_eq!(resolved.tools["link"].executable, temp.path().join("LINK.EXE"));
        assert_eq!(resolved.environment.unwrap().executable, temp.path().join("DOSBOX.EXE"));
    }

    #[test]
    fn rejects_mismatched_toolchain_id() {
        let failure = native().resolve(&project("borland-tasm", ">=3.2", "dosbox"), &MapRegistry::default());
        assert_eq!(failure.unwrap_err().code, "toolchain.mismatch");
    }

    #[test]
    fn rejects_missing_tools() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = MapRegistry::default();
        let ml = touch(temp.path().join("ML.EXE"));
        registry.add("ml", installation("ml", "6.11", &ml, HostKind::Win32Console));

        let failure = native().resolve(&sample(), &registry).unwrap_err();

        assert_eq!(failure.code, "toolchain.not-found");
        assert_eq!(failure.arguments, ["link"]);
    }

    #[test]
    fn rejects_incompatible_host_kinds() {
        let temp = tempfile::tempdir().unwrap();
        // ML must not be a DOS program (it is Win32).
        let registry = with_dosbox(masm(temp.path(), HostKind::DosReal), temp.path());

        let failure = native().resolve(&sample(), &registry).unwrap_err();

        assert_eq!(failure.code, "toolchain.unsupported-host");
        assert_eq!(failure.arguments, ["ML.EXE", "DOS_REAL"]);
    }

    #[test]
    fn honours_the_projects_dialect_preference() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = masm(temp.path(), HostKind::Win32Console);
        let classic = touch(temp.path().join("dosbox.exe"));
        let auto = touch(temp.path().join("dosbox-x.exe"));
        registry
            .add(
                "dosbox-0.74",
                installation("dosbox-0.74", "0.74", &classic, HostKind::Win64),
            )
            .add("dosbox", installation("dosbox-x", "auto", &auto, HostKind::Win64));

        let resolved = native()
            .resolve(&project("microsoft-masm", ">=6.11", "dosbox-0.74"), &registry)
            .unwrap();

        let environment = resolved.environment.unwrap();
        assert_eq!(
            environment.tool_id, "dosbox-0.74",
            "The build must use the selected dialect"
        );
        assert_eq!(environment.executable, classic);
    }

    #[test]
    fn falls_back_to_generic_dosbox_when_preferred_dialect_missing() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = masm(temp.path(), HostKind::Win32Console);
        // The preferred "dosbox-0.74" is not installed; only the generic auto-pick is.
        let auto = touch(temp.path().join("dosbox-x.exe"));
        registry.add("dosbox", installation("dosbox-x", "auto", &auto, HostKind::Win64));

        let resolved = native()
            .resolve(&project("microsoft-masm", ">=6.11", "dosbox-0.74"), &registry)
            .unwrap();

        assert_eq!(resolved.environment.unwrap().executable, auto);
    }

    #[test]
    fn still_validates_the_chosen_dosbox_executable_exists() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = masm(temp.path(), HostKind::Win32Console);
        let ghost = temp.path().join("gone").join("dosbox.exe"); // never created
        registry.add(
            "dosbox-0.74",
            installation("dosbox-0.74", "0.74", &ghost, HostKind::Win64),
        );

        let failure = native()
            .resolve(&project("microsoft-masm", ">=6.11", "dosbox-0.74"), &registry)
            .unwrap_err();

        assert_eq!(failure.code, "toolchain.invalid-path");
    }

    /// Where Win32 programs cannot run (Linux), ML runs inside DOSBox with the DOS extender beside it.
    #[test]
    fn ml_runs_inside_dosbox_with_its_extender() {
        let temp = tempfile::tempdir().unwrap();
        let extender = touch(temp.path().join("DOSXNT.EXE"));
        let registry = with_dosbox(masm(temp.path(), HostKind::Win32Console), temp.path());

        let resolved = inside_dosbox().resolve(&sample(), &registry).unwrap();

        assert_eq!(resolved.tools["ml"].host_kind, HostKind::DosDpmi);
        assert_eq!(
            resolved.tools["ml"].companions["DOSXNT.EXE"],
            absolute_normalized(&extender)
        );
    }

    #[test]
    fn ml_inside_dosbox_needs_its_extender() {
        let temp = tempfile::tempdir().unwrap();
        let registry = with_dosbox(masm(temp.path(), HostKind::Win32Console), temp.path());

        let failure = inside_dosbox().resolve(&sample(), &registry).unwrap_err();

        assert_eq!(failure.code, "toolchain.missing-companion");
        // The message names the program that needs the file: "ML needs DOSXNT.EXE", not TLINK.
        assert_eq!(failure.arguments, ["DOSXNT.EXE", "ML"]);
    }

    #[test]
    fn link_takes_the_debug_packer_when_the_installation_has_it() {
        let temp = tempfile::tempdir().unwrap();
        touch(temp.path().join("DOSXNT.EXE"));
        touch(temp.path().join("cvpack.exe"));
        let registry = with_dosbox(masm(temp.path(), HostKind::Win32Console), temp.path());

        let resolved = native().resolve(&sample(), &registry).unwrap();

        let companions: Vec<&str> = resolved.tools["link"].companions.keys().map(String::as_str).collect();
        assert_eq!(companions, ["CVPACK.EXE", "DOSXNT.EXE"]);
    }
}
