//! Which installed DOSBox a DOS build runs in.
//!
//! A dialect the project names is used when it is installed. Otherwise the
//! automatic order applies (`dosbox::PREFERENCE`, DOSBox 0.74-3 first),
//! restricted to dialects that build without showing a window; only when none of
//! those is installed does a build fall back to one that shows a window.

use idearm_domain::CodedError;
use idearm_domain::execution::dosbox;
use idearm_domain::model::{Project, ToolInstallation};
use idearm_domain::port::ToolRegistry;

use crate::dialect::DosBoxDialect;

pub fn for_build(registry: &dyn ToolRegistry, project: &Project) -> Result<ToolInstallation, CodedError> {
    let choice = project.run.environment.to_lowercase();
    let mut installed = Vec::new();
    let mut missing = Vec::new();
    for dialect in dosbox::candidates(&choice) {
        if let Some(tool) = registry.find(dialect) {
            if exists(&tool) {
                installed.push(tool)
            } else {
                missing.push(tool)
            }
        }
    }
    let named = dosbox::PREFERENCE.contains(&choice.as_str());
    let chosen = installed
        .iter()
        .find(|tool| named && dialect_of(tool).id() == choice)
        .or_else(|| installed.iter().find(|tool| dialect_of(tool).invisible_build()))
        .or_else(|| installed.first())
        .cloned()
        .or_else(|| registry.find(dosbox::AUTO))
        // A registered DOSBox whose program was moved or deleted is reported as such, not as "not found".
        .or_else(|| missing.into_iter().next());
    let installation = chosen.ok_or_else(|| {
        CodedError::new(
            "toolchain.not-found",
            "Register your own dosbox installation before building.",
        )
        .with_arguments([dosbox::AUTO])
    })?;
    if !exists(&installation) {
        let executable = installation.executable.display().to_string();
        return Err(CodedError::new(
            "toolchain.invalid-path",
            format!("The registered dosbox executable does not exist: {executable}"),
        )
        .with_arguments([dosbox::AUTO.to_string(), executable]));
    }
    Ok(installation)
}

/// The dialect an installation belongs to; a tool registered simply as "dosbox" is the classic one.
fn dialect_of(tool: &ToolInstallation) -> DosBoxDialect {
    DosBoxDialect::for_id(&tool.tool_id).unwrap_or(DosBoxDialect::Classic)
}

fn exists(tool: &ToolInstallation) -> bool {
    tool.executable.is_file()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::{MapRegistry, installation, project};
    use idearm_domain::model::HostKind;

    fn registry(tools: &tempfile::TempDir, dialects: &[&str]) -> MapRegistry {
        let mut registry = MapRegistry::default();
        for dialect in dialects {
            let executable = tools.path().join(format!("{dialect}.exe"));
            fs::write(&executable, "").unwrap();
            registry.add(dialect, installation(dialect, "1", &executable, HostKind::Win64));
        }
        registry
    }

    fn chosen(dialects: &[&str], environment: &str) -> String {
        let tools = tempfile::tempdir().unwrap();
        for_build(&registry(&tools, dialects), &project("borland-tasm", "*", environment))
            .unwrap()
            .tool_id
    }

    #[test]
    fn builds_use_the_classic_dosbox_first() {
        assert_eq!(
            chosen(&["dosbox-0.74", "dosbox-x", "dosbox-staging"], "dosbox"),
            "dosbox-0.74"
        );
    }

    #[test]
    fn without_the_classic_dosbox_builds_stay_invisible_with_dosbox_x() {
        assert_eq!(chosen(&["dosbox-x", "dosbox-staging"], "dosbox"), "dosbox-x");
    }

    #[test]
    fn staging_alone_still_builds_with_its_window() {
        assert_eq!(chosen(&["dosbox-staging"], "dosbox"), "dosbox-staging");
    }

    #[test]
    fn a_dialect_the_project_names_is_honoured() {
        assert_eq!(
            chosen(&["dosbox-0.74", "dosbox-x", "dosbox-staging"], "dosbox-staging"),
            "dosbox-staging"
        );
    }

    #[test]
    fn a_missing_choice_falls_back_to_the_automatic_order() {
        assert_eq!(chosen(&["dosbox-0.74"], "dosbox-x"), "dosbox-0.74");
    }

    #[test]
    fn no_dosbox_at_all_is_reported_as_not_found() {
        let failure = for_build(&MapRegistry::default(), &project("borland-tasm", "*", "dosbox")).unwrap_err();
        assert_eq!(failure.code, "toolchain.not-found");
        assert_eq!(failure.arguments, ["dosbox"]);
    }
}
