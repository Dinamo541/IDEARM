//! Builds the compatibility context of the knowledge corpus from what a project declares.

use idearm_domain::model::{DebugConfiguration, TargetProfile, ToolchainSelection};
use idearm_language::knowledge::{CompatibilityContext, CpuGeneration, Dialect, Feature, Privilege, ProcessorMode};

/// What a project targets, as the corpus needs it to judge availability.
///
/// `target_cpu` wins over the baseline of the profile when it is not blank. `features` are the CPU extensions
/// known to be present; `None` means nobody said, and long mode then gets its SSE and SSE2 baseline.
pub fn compatibility_context(
    profile: Option<&TargetProfile>,
    target_cpu: Option<&str>,
    toolchain: Option<&ToolchainSelection>,
    debug: Option<&DebugConfiguration>,
    features: Option<Vec<Feature>>,
) -> CompatibilityContext {
    let generation = match (target_cpu.filter(|cpu| !cpu.trim().is_empty()), profile) {
        (Some(cpu), _) => CpuGeneration::parse(cpu),
        (None, Some(profile)) => CpuGeneration::parse(&profile.cpu_baseline),
        (None, None) => CpuGeneration::Unknown,
    };

    let mode = profile.map_or(ProcessorMode::Real, |profile| {
        let is = |mode: &str| profile.processor_mode.eq_ignore_ascii_case(mode);
        if profile.code_mode == 64 || is("long") {
            ProcessorMode::Long
        } else if profile.code_mode == 32 || is("protected") {
            // A 16-bit protected profile lands here too, as in the Java reference, which tests this before
            // asking for 16-bit protected mode.
            ProcessorMode::Protected32
        } else {
            ProcessorMode::Real
        }
    });

    let features = features.or_else(|| (mode == ProcessorMode::Long).then(|| vec![Feature::Sse, Feature::Sse2]));

    let dialect = toolchain.map_or(Dialect::Common, |toolchain| {
        let id = toolchain.id.to_lowercase();
        if id.contains("tasm") {
            Dialect::Tasm
        } else if id.contains("masm") {
            Dialect::Masm
        } else if id.contains("nasm") {
            Dialect::Nasm
        } else {
            Dialect::Common
        }
    });

    let abi = match profile {
        Some(profile) if profile.platform.eq_ignore_ascii_case("Windows") => {
            if profile.code_mode == 64 {
                "WIN64"
            } else {
                "STDCALL"
            }
        }
        Some(profile) if profile.platform.eq_ignore_ascii_case("Linux") => {
            if profile.code_mode == 64 {
                "SYSV_AMD64"
            } else {
                "CDECL"
            }
        }
        _ => "DOS16",
    };

    CompatibilityContext {
        architecture: profile
            .map_or("x86", |profile| profile.architecture.as_str())
            .to_owned(),
        generation,
        mode,
        features,
        privilege: Privilege::User,
        dialect,
        dialect_version: toolchain.map(|toolchain| toolchain.version.clone()),
        platform: profile.map(|profile| profile.platform.clone()),
        abi: Some(abi.to_owned()),
        toolchain_id: toolchain.map(|toolchain| toolchain.id.clone()),
        host: None,
        backend: debug.map(|debug| debug.backend.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idearm_domain::model::target_profiles;

    #[test]
    fn a_dos_project_is_real_mode_with_the_dialect_of_its_toolchain() {
        let context = compatibility_context(
            Some(&target_profiles::dos_exe_16()),
            Some("80286"),
            Some(&ToolchainSelection::new("borland-tasm", ">=3.2")),
            Some(&DebugConfiguration::new(DebugConfiguration::EMULATOR)),
            Some(Vec::new()),
        );
        assert_eq!(context.architecture, "x86");
        assert_eq!(context.generation, CpuGeneration::I80286);
        assert_eq!(context.mode, ProcessorMode::Real);
        assert_eq!(context.features, Some(Vec::new()));
        assert_eq!(context.privilege, Privilege::User);
        assert_eq!(context.dialect, Dialect::Tasm);
        assert_eq!(context.dialect_version.as_deref(), Some(">=3.2"));
        assert_eq!(context.platform.as_deref(), Some("DOS"));
        assert_eq!(context.abi.as_deref(), Some("DOS16"));
        assert_eq!(context.toolchain_id.as_deref(), Some("borland-tasm"));
        assert_eq!(context.host, None);
        assert_eq!(context.backend.as_deref(), Some("emu8086"));
    }

    #[test]
    fn a_blank_cpu_falls_back_to_the_baseline_of_the_profile() {
        let profile = target_profiles::win_pe32_console();
        let context = compatibility_context(Some(&profile), Some(" "), None, None, None);
        assert_eq!(context.generation, CpuGeneration::I80386);
        assert_eq!(context.mode, ProcessorMode::Protected32);
        assert_eq!(context.features, None);
        assert_eq!(context.dialect, Dialect::Common);
        assert_eq!(context.abi.as_deref(), Some("STDCALL"));
        assert_eq!(context.backend, None);
    }

    #[test]
    fn long_mode_gets_its_sse_baseline_when_nobody_names_the_features() {
        let nasm = ToolchainSelection::new("nasm", ">=2.14");
        let windows = compatibility_context(
            Some(&target_profiles::win_pe64_console()),
            Some("x86-64"),
            Some(&nasm),
            None,
            None,
        );
        assert_eq!(windows.mode, ProcessorMode::Long);
        assert_eq!(windows.features, Some(vec![Feature::Sse, Feature::Sse2]));
        assert_eq!(windows.dialect, Dialect::Nasm);
        assert_eq!(windows.abi.as_deref(), Some("WIN64"));

        let linux = compatibility_context(
            Some(&target_profiles::linux_elf64()),
            None,
            Some(&nasm),
            None,
            Some(Vec::new()),
        );
        assert_eq!(linux.generation, CpuGeneration::X86_64);
        assert_eq!(linux.features, Some(Vec::new()));
        assert_eq!(linux.abi.as_deref(), Some("SYSV_AMD64"));
    }

    #[test]
    fn nothing_known_is_real_mode_on_an_unknown_cpu() {
        let context = compatibility_context(None, None, None, None, None);
        assert_eq!(context.generation, CpuGeneration::Unknown);
        assert_eq!(context.mode, ProcessorMode::Real);
        assert_eq!(context.platform, None);
        assert_eq!(context.abi.as_deref(), Some("DOS16"));
    }
}
