//! Supplies the coherent TASM/TLINK family; machine paths belong to the tool registry.

use std::collections::BTreeMap;

use idearm_domain::CodedError;
use idearm_domain::debug::ExternalDebugger;
use idearm_domain::model::SourceMark::Leading;
use idearm_domain::model::{HostKind, Project, ResolvedToolchain, SourceDialect, SourceMark, TargetSupport};
use idearm_domain::port::{AssemblerAdapter, LinkerAdapter, ToolRegistry, ToolchainProvider};

use super::{TasmAssemblerAdapter, TlinkLinkerAdapter};
use crate::resolution;
use crate::source_marks::MASM_FAMILY;
use crate::tools::{check_version, required};

#[derive(Debug, Clone, Copy, Default)]
pub struct BorlandToolchainProvider;

impl BorlandToolchainProvider {
    pub const ID: &'static str = "borland-tasm";
}

impl ToolchainProvider for BorlandToolchainProvider {
    fn id(&self) -> &str {
        Self::ID
    }

    fn supports(&self) -> Vec<TargetSupport> {
        vec![TargetSupport::new(16, "OMF", "MZ", "DOS")]
    }

    fn assembler(&self) -> &dyn AssemblerAdapter {
        &TasmAssemblerAdapter
    }

    fn linker(&self) -> &dyn LinkerAdapter {
        &TlinkLinkerAdapter
    }

    fn resolve(&self, project: &Project, registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError> {
        if project.toolchain.id != Self::ID {
            return Err(CodedError::new(
                "toolchain.mismatch",
                format!("The project does not select {}.", Self::ID),
            )
            .with_arguments([Self::ID]));
        }
        let tasm = required(registry, "tasm")?;
        let tlink = required(registry, "tlink")?;
        let dosbox = resolution::for_build(registry, project)?;
        check_version(&tasm.version, &project.toolchain.version, "TASM")?;
        if tlink.host_kind == HostKind::DosDpmi {
            // TLINK 4.x and later are DPMI programs: without their runtime they cannot start.
            for runtime in ["RTM.EXE", "DPMI16BI.OVL"] {
                let present = tlink
                    .companions
                    .iter()
                    .any(|(name, file)| name.eq_ignore_ascii_case(runtime) && file.is_file());
                if !present {
                    return Err(CodedError::new(
                        "toolchain.missing-companion",
                        format!("TLINK requires {runtime} next to its registered executable."),
                    )
                    .with_arguments([runtime, "TLINK"]));
                }
            }
        }
        Ok(ResolvedToolchain {
            provider_id: Self::ID.to_string(),
            tools: BTreeMap::from([("tasm".to_string(), tasm), ("tlink".to_string(), tlink)]),
            environment: Some(dosbox),
        })
    }

    fn external_debugger(&self) -> Option<ExternalDebugger> {
        Some(ExternalDebugger {
            kind: "td",
            tool_ids: &["td", "turbo-debugger", "cv"],
            name: "Turbo Debugger",
            executable: "TD.EXE",
            assembler: "TASM",
        })
    }

    fn dialect(&self) -> SourceDialect {
        SourceDialect {
            default_version: ">=3.2",
            own: TASM_ONLY,
            shared: MASM_FAMILY,
        }
    }
}

/// Directives TASM has and MASM does not: Ideal mode and its simplified segments, and TASM's own switches.
const TASM_ONLY: &[SourceMark] = &[
    Leading("IDEAL"),
    Leading("LOCALS"),
    Leading("QUIRKS"),
    Leading("MASM51"),
    Leading("JUMPS"),
    Leading("P8086"),
    Leading("P286"),
    Leading("P386"),
    Leading("P486"),
    Leading("P586"),
    Leading("STARTUPCODE"),
    Leading("EXITCODE"),
    Leading("DATASEG"),
    Leading("CODESEG"),
    Leading("UDATASEG"),
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::testing::{MapRegistry, installation, project, touch};

    const PROVIDER: BorlandToolchainProvider = BorlandToolchainProvider;

    /// A registry with TASM and TLINK in `folder`, TLINK being of the given host kind.
    fn borland(folder: &Path, tlink_host: HostKind) -> MapRegistry {
        let mut registry = MapRegistry::default();
        registry
            .add(
                "tasm",
                installation("tasm", "4.1", &touch(folder.join("TASM.EXE")), HostKind::DosReal),
            )
            .add(
                "tlink",
                installation("tlink", "7.1", &touch(folder.join("TLINK.EXE")), tlink_host),
            );
        registry
    }

    #[test]
    fn declares_correct_id_and_target_support() {
        assert_eq!(PROVIDER.id(), "borland-tasm");
        assert!(
            PROVIDER
                .supports()
                .contains(&TargetSupport::new(16, "OMF", "MZ", "DOS"))
        );
        assert_eq!(PROVIDER.assembler().host(), HostKind::DosReal);
        assert_eq!(PROVIDER.linker().host(), HostKind::DosReal);
    }

    #[test]
    fn turbo_debugger_reads_its_debug_information() {
        let debugger = PROVIDER.external_debugger().unwrap();
        assert_eq!(
            (debugger.kind, debugger.executable, debugger.assembler),
            ("td", "TD.EXE", "TASM")
        );
        assert_eq!(debugger.tool_ids, ["td", "turbo-debugger", "cv"]);
    }

    #[test]
    fn resolves_successfully_with_valid_registry() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = borland(temp.path(), HostKind::DosReal);
        let dosbox = touch(temp.path().join("dosbox.exe"));
        registry.add("dosbox", installation("dosbox-0.74", "0.74", &dosbox, HostKind::Win64));

        let resolved = PROVIDER
            .resolve(&project("borland-tasm", ">=3.2", "dosbox"), &registry)
            .unwrap();

        assert_eq!(resolved.provider_id, "borland-tasm");
        assert_eq!(resolved.tools["tasm"].executable, temp.path().join("TASM.EXE"));
        assert_eq!(resolved.tools["tlink"].executable, temp.path().join("TLINK.EXE"));
        assert_eq!(resolved.environment.unwrap().executable, dosbox);
    }

    #[test]
    fn rejects_mismatched_toolchain_id() {
        let failure = PROVIDER
            .resolve(&project("microsoft-masm", ">=3.2", "dosbox"), &MapRegistry::default())
            .unwrap_err();
        assert_eq!(failure.code, "toolchain.mismatch");
    }

    #[test]
    fn rejects_missing_dosbox() {
        let temp = tempfile::tempdir().unwrap();
        let registry = borland(temp.path(), HostKind::DosReal);
        let failure = PROVIDER
            .resolve(&project("borland-tasm", ">=3.2", "dosbox"), &registry)
            .unwrap_err();
        assert_eq!(failure.code, "toolchain.not-found");
    }

    #[test]
    fn honours_the_projects_dialect_preference() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = borland(temp.path(), HostKind::DosReal);
        let classic = touch(temp.path().join("dosbox.exe"));
        let auto = touch(temp.path().join("dosbox-x.exe"));
        registry
            .add(
                "dosbox-0.74",
                installation("dosbox-0.74", "0.74", &classic, HostKind::Win64),
            )
            .add("dosbox", installation("dosbox-x", "auto", &auto, HostKind::Win64));

        let resolved = PROVIDER
            .resolve(&project("borland-tasm", ">=3.2", "dosbox-0.74"), &registry)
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
        let mut registry = borland(temp.path(), HostKind::DosReal);
        let auto = touch(temp.path().join("dosbox-x.exe"));
        registry.add("dosbox", installation("dosbox-x", "auto", &auto, HostKind::Win64));

        let resolved = PROVIDER
            .resolve(&project("borland-tasm", ">=3.2", "dosbox-0.74"), &registry)
            .unwrap();

        assert_eq!(
            resolved.environment.unwrap().executable,
            auto,
            "A missing preferred dialect falls back to the auto-pick"
        );
    }

    #[test]
    fn still_validates_the_chosen_dosbox_executable_exists() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = borland(temp.path(), HostKind::DosReal);
        let ghost = temp.path().join("gone").join("dosbox.exe"); // never created
        registry.add(
            "dosbox-0.74",
            installation("dosbox-0.74", "0.74", &ghost, HostKind::Win64),
        );

        let failure = PROVIDER
            .resolve(&project("borland-tasm", ">=3.2", "dosbox-0.74"), &registry)
            .unwrap_err();

        assert_eq!(failure.code, "toolchain.invalid-path");
    }

    /// TLINK 4.x and later are DPMI programs: without RTM.EXE and DPMI16BI.OVL they cannot start.
    #[test]
    fn a_dpmi_tlink_without_its_runtime_names_the_missing_file() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = borland(temp.path(), HostKind::DosDpmi);
        let dosbox = touch(temp.path().join("dosbox.exe"));
        registry.add("dosbox", installation("dosbox-0.74", "0.74", &dosbox, HostKind::Win64));

        let failure = PROVIDER
            .resolve(&project("borland-tasm", ">=3.2", "dosbox"), &registry)
            .unwrap_err();

        assert_eq!(failure.code, "toolchain.missing-companion");
        assert_eq!(failure.arguments, ["RTM.EXE", "TLINK"]);
    }

    #[test]
    fn an_older_tasm_than_the_project_asks_for_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let mut registry = borland(temp.path(), HostKind::DosReal);
        let dosbox = touch(temp.path().join("dosbox.exe"));
        registry.add("dosbox", installation("dosbox-0.74", "0.74", &dosbox, HostKind::Win64));

        let failure = PROVIDER
            .resolve(&project("borland-tasm", ">=5.0", "dosbox"), &registry)
            .unwrap_err();

        assert_eq!(failure.code, "toolchain.version-mismatch");
        assert_eq!(failure.arguments, ["4.1", ">=5.0"]);
    }
}
