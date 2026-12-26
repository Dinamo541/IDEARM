//! Toolchain provider for NASM and GNU ld: 32-bit and 64-bit Windows PE programs,
//! and Linux ELF programs when the IDE itself runs on Linux.

use std::collections::BTreeMap;

use idearm_domain::CodedError;
use idearm_domain::debug::ExternalDebugger;
use idearm_domain::model::SourceMark::{Leading, Named, Pair, Untyped};
use idearm_domain::model::{
    Project, ResolvedToolchain, SourceDialect, SourceMark, TargetSupport, ToolInstallation, target_profiles,
};
use idearm_domain::port::{AssemblerAdapter, LinkerAdapter, ToolRegistry, ToolchainProvider};

use crate::assembler::NasmAssemblerAdapter;
use crate::linker::GnuLinkerAdapter;
use crate::native_host;

#[derive(Debug, Clone, Copy, Default)]
pub struct NasmToolchainProvider;

impl NasmToolchainProvider {
    pub const ID: &'static str = "nasm";
}

impl ToolchainProvider for NasmToolchainProvider {
    fn id(&self) -> &str {
        Self::ID
    }

    fn supports(&self) -> Vec<TargetSupport> {
        vec![
            TargetSupport::new(64, "COFF", "PE32+", "Windows"),
            TargetSupport::new(32, "COFF", "PE32", "Windows"),
            TargetSupport::new(64, "ELF", "ELF64", "Linux"),
        ]
    }

    fn assembler(&self) -> &dyn AssemblerAdapter {
        &NasmAssemblerAdapter
    }

    fn linker(&self) -> &dyn LinkerAdapter {
        &GnuLinkerAdapter
    }

    fn resolve(&self, project: &Project, registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError> {
        if project.toolchain.id != Self::ID {
            return Err(CodedError::new(
                "toolchain.mismatch",
                format!("The project does not select {}.", Self::ID),
            )
            .with_arguments([Self::ID]));
        }
        if native_host::windows() {
            let target = target_profiles::require(&project.target.profile)?;
            if target.platform.eq_ignore_ascii_case("Linux") {
                // MSYS2/MinGW ld only writes PE files; an ELF program needs a Linux linker (Linux or WSL).
                return Err(CodedError::new(
                    "toolchain.target.host",
                    "Linux ELF programs are built on Linux (or in WSL); this Windows linker only produces PE files.",
                ));
            }
        }
        let nasm = required(registry, "nasm")?;
        // GNU ld always ships with GCC (binutils); the adapter passes ld options, which gcc would not accept.
        let linker = required(registry, "ld")?;
        Ok(ResolvedToolchain {
            provider_id: Self::ID.to_string(),
            tools: BTreeMap::from([("nasm".to_string(), nasm), ("ld".to_string(), linker)]),
            environment: None,
        })
    }

    /// None: NASM programs are native, and GDB debugs them.
    fn external_debugger(&self) -> Option<ExternalDebugger> {
        None
    }

    fn dialect(&self) -> SourceDialect {
        SourceDialect {
            default_version: ">=2.14",
            own: NASM_ONLY,
            shared: &[],
        }
    }
}

/// What NASM writes and the MASM family does not: `section`, or `segment` before the name instead of
/// after it; `bits` and `times`; the preprocessor; and `global` and `extern` without a `:type`.
const NASM_ONLY: &[SourceMark] = &[
    Leading("SECTION"),
    Leading("SEGMENT"),
    Leading("BITS"),
    Leading("TIMES"),
    Leading("%INCLUDE"),
    Leading("%DEFINE"),
    Leading("%MACRO"),
    Leading("%ENDMACRO"),
    Leading("%IF"),
    Leading("%IFDEF"),
    Leading("%ASSIGN"),
    Leading("RESB"),
    Leading("RESW"),
    Leading("RESD"),
    Leading("RESQ"),
    Named("RESB"),
    Named("RESW"),
    Named("RESD"),
    Named("RESQ"),
    Pair("DEFAULT", "REL"),
    Untyped("GLOBAL"),
    Untyped("EXTERN"),
];

fn required(registry: &dyn ToolRegistry, id: &str) -> Result<ToolInstallation, CodedError> {
    let installation = registry.find(id).ok_or_else(|| {
        CodedError::new(
            "toolchain.not-found",
            format!("Register your own {id} installation before building."),
        )
        .with_arguments([id])
    })?;
    if !installation.executable.is_file() {
        let executable = installation.executable.display().to_string();
        return Err(CodedError::new(
            "toolchain.invalid-path",
            format!("The registered {id} executable does not exist: {executable}"),
        )
        .with_arguments([id.to_string(), executable]));
    }
    Ok(installation)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use idearm_domain::model::{HostKind, TargetSelection, ToolchainSelection};

    struct Registry(BTreeMap<String, ToolInstallation>);

    impl ToolRegistry for Registry {
        fn find(&self, tool_id: &str) -> Option<ToolInstallation> {
            self.0.get(tool_id).cloned()
        }
    }

    /// A registry whose named tools are empty files in `folder`.
    fn registry(folder: &Path, tools: &[&str]) -> Registry {
        Registry(
            tools
                .iter()
                .map(|tool| {
                    let executable = folder.join(format!("{tool}.exe"));
                    fs::write(&executable, "").unwrap();
                    (
                        tool.to_string(),
                        ToolInstallation::registered(*tool, "1", executable, HostKind::Win64),
                    )
                })
                .collect(),
        )
    }

    fn project(toolchain: &str, profile: &str) -> Project {
        Project {
            target: TargetSelection::new(profile, "x86-64"),
            toolchain: ToolchainSelection::new(toolchain, "*"),
            ..Project::hello("APP")
        }
    }

    #[test]
    fn toolchain_provider_declares_supported_profiles() {
        let provider = NasmToolchainProvider;
        assert_eq!(provider.id(), "nasm");
        for profile in [
            target_profiles::win_pe64_console(),
            target_profiles::win_pe32_console(),
            target_profiles::linux_elf64(),
        ] {
            assert!(provider.supports().contains(&profile.support()), "{}", profile.id);
        }
    }

    #[test]
    fn nasm_has_no_dos_debugger() {
        assert_eq!(NasmToolchainProvider.external_debugger(), None);
    }

    #[test]
    fn resolves_nasm_and_ld_without_an_emulator() {
        let temp = tempfile::tempdir().unwrap();
        let registry = registry(temp.path(), &["nasm", "ld"]);

        let resolved = NasmToolchainProvider
            .resolve(&project("nasm", "win-pe64-console"), &registry)
            .unwrap();

        assert_eq!(resolved.provider_id, "nasm");
        assert_eq!(resolved.tools.keys().collect::<Vec<_>>(), ["ld", "nasm"]);
        assert_eq!(resolved.environment, None);
    }

    #[test]
    fn rejects_a_project_of_another_toolchain() {
        let temp = tempfile::tempdir().unwrap();
        let failure = NasmToolchainProvider
            .resolve(
                &project("borland-tasm", "win-pe64-console"),
                &registry(temp.path(), &["nasm", "ld"]),
            )
            .unwrap_err();
        assert_eq!(failure.code, "toolchain.mismatch");
    }

    #[test]
    fn a_missing_linker_is_named() {
        let temp = tempfile::tempdir().unwrap();
        let failure = NasmToolchainProvider
            .resolve(&project("nasm", "win-pe64-console"), &registry(temp.path(), &["nasm"]))
            .unwrap_err();
        assert_eq!(failure.code, "toolchain.not-found");
        assert_eq!(failure.arguments, ["ld"]);
    }

    #[test]
    fn a_registered_tool_that_was_removed_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        let registry = registry(temp.path(), &["nasm", "ld"]);
        fs::remove_file(temp.path().join("nasm.exe")).unwrap();
        let failure = NasmToolchainProvider
            .resolve(&project("nasm", "win-pe64-console"), &registry)
            .unwrap_err();
        assert_eq!(failure.code, "toolchain.invalid-path");
    }

    #[cfg(windows)]
    #[test]
    fn linux_programs_are_not_linked_on_windows() {
        let temp = tempfile::tempdir().unwrap();
        let failure = NasmToolchainProvider
            .resolve(&project("nasm", "linux-elf64"), &registry(temp.path(), &["nasm", "ld"]))
            .unwrap_err();
        assert_eq!(failure.code, "toolchain.target.host");
    }
}
