//! Whether a project's target, CPU baseline and toolchain fit together.

use crate::CodedError;
use crate::model::{TargetProfile, TargetSelection, target_profiles};
use crate::port::ToolchainProvider;

/// The code modes each CPU baseline can run.
const CPU_MODES: &[(&str, &[u32])] = &[
    ("8086", &[16]),
    ("80186", &[16]),
    ("80286", &[16]),
    ("80386", &[16, 32]),
    ("80486", &[16, 32]),
    ("pentium", &[16, 32]),
    ("x86-64", &[16, 32, 64]),
];

/// The catalog profile the selection names, with the selected CPU as its baseline.
pub fn resolve(selection: &TargetSelection, provider: &dyn ToolchainProvider) -> Result<TargetProfile, CodedError> {
    let base = target_profiles::require(&selection.profile)?;
    let cpu = selection.cpu.to_lowercase();
    let runs_code_mode = CPU_MODES
        .iter()
        .any(|(name, modes)| *name == cpu && modes.contains(&base.code_mode));
    if !runs_code_mode {
        return Err(CodedError::new(
            "target.cpu.incompatible",
            format!("CPU baseline is not compatible with this code mode: {}", selection.cpu),
        )
        .with_arguments([&selection.cpu]));
    }
    if !provider.supports().contains(&base.support()) {
        return Err(CodedError::new(
            "toolchain.target.incompatible",
            format!("Toolchain {} does not support {}", provider.id(), base.id),
        )
        .with_arguments([provider.id(), base.id.as_str()]));
    }
    Ok(TargetProfile {
        cpu_baseline: selection.cpu.clone(),
        ..base
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TargetSupport;
    use crate::testing::FakeToolchain;

    #[test]
    fn resolves_valid_dos_exe_profile() {
        let profile = resolve(&TargetSelection::new("dos-exe-16", "8086"), &FakeToolchain::borland()).unwrap();
        assert_eq!(profile.id, "dos-exe-16");
        assert_eq!(profile.cpu_baseline, "8086");
        assert_eq!(profile.code_mode, 16);
        assert_eq!(profile.platform, "DOS");
        assert_eq!(profile.executable_format, "MZ");
    }

    #[test]
    fn accepts_other_compatible_cpus_for_16_bit() {
        let profile = resolve(&TargetSelection::new("dos-exe-16", "80386"), &FakeToolchain::borland()).unwrap();
        assert_eq!(profile.cpu_baseline, "80386");
    }

    #[test]
    fn rejects_unsupported_toolchain_target() {
        let linux_only = FakeToolchain::new("linux-nasm", vec![TargetSupport::new(64, "ELF", "ELF", "Linux")]);
        let failure = resolve(&TargetSelection::new("dos-exe-16", "8086"), &linux_only).unwrap_err();
        assert_eq!(failure.code, "toolchain.target.incompatible");
    }

    #[test]
    fn rejects_invalid_cpu_name() {
        let failure = resolve(&TargetSelection::new("dos-exe-16", "arm64"), &FakeToolchain::borland()).unwrap_err();
        assert_eq!(failure.code, "target.cpu.incompatible");
    }
}
