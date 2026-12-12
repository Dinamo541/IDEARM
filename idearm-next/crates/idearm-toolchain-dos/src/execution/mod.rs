//! Running and debugging assembled DOS programs inside an isolated DOSBox session.

mod debug_provider;
mod run_provider;
mod session;

pub use debug_provider::DosBoxDebugEnvironmentProvider;
pub use run_provider::DosBoxExecutionEnvironmentProvider;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::execution::dosbox;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::TargetProfile;

use crate::support::{Failure, copy_new, is_directory, walk_files};

/// A session has no deadline: the user decides when the program is done.
const NO_TIMEOUT: Duration = Duration::from_secs(365 * 24 * 60 * 60);

/// Written by the generated batch as `RC=<code>`; DOSBox itself never reports the program status.
const EXIT_SENTINEL: &str = "EXITCODE.TXT";

/// DOS programs DOSBox can start: MZ executables and COM files.
fn supports_dos_program(profile: &TargetProfile) -> bool {
    profile.platform.eq_ignore_ascii_case("DOS")
        && (profile.executable_format.eq_ignore_ascii_case("MZ")
            || profile.executable_format.eq_ignore_ascii_case("COM"))
}

fn require_mountable(directory: &Path, message: &str) -> Result<(), CodedError> {
    let shown = directory.display().to_string();
    if dosbox::is_mountable(&shown) {
        return Ok(());
    }
    Err(CodedError::new("execution.staging.nonAscii", format!("{message}: {shown}")).with_arguments([shown]))
}

/// The name DOS gives the program on drive C:.
fn dos_name(executable: &Path) -> String {
    executable
        .file_name()
        .map(|name| name.to_string_lossy().to_uppercase())
        .unwrap_or_default()
}

/// The lines that find the exact status of the program that just ended.
///
/// DOS only offers "if errorlevel n", which is true for n and anything above, so
/// the status is found by climbing from 1 to 255 and keeping the last match.
/// DOSBox reports nothing about the program itself, so the status is left in a
/// sentinel file the session reads afterwards.
fn exit_code_ladder() -> Vec<String> {
    let mut lines = vec!["set RC=0".to_string()];
    lines.extend((1..=255).map(|level| format!("if errorlevel {level} set RC={level}")));
    lines.push(format!("echo RC=%RC%>C:\\{EXIT_SENTINEL}"));
    lines
}

/// Copies the declared runtime resources next to the program, keeping their
/// place in the project. `name` spells each copied path, which a debug session
/// upper-cases as DOS would.
fn copy_resources(
    project_root: &Path,
    drive_c: &Path,
    resources: &[PathBuf],
    name: fn(&Path) -> String,
) -> Result<(), Failure> {
    for resource in resources {
        let absolute = absolute_normalized(resource);
        let Ok(relative) = absolute.strip_prefix(project_root) else {
            let shown = resource.display().to_string();
            return Err(CodedError::new(
                "run.resource.traversal",
                format!("Runtime resources must live inside the project: {shown}"),
            )
            .with_arguments([shown])
            .into());
        };
        let destination = drive_c.join(name(relative));
        if is_directory(&absolute) {
            for file in walk_files(&absolute)? {
                let inner = file.strip_prefix(&absolute).map_err(std::io::Error::other)?;
                let target = destination.join(name(inner));
                create_parent(&target)?;
                copy_new(&file, &target)?;
            }
            continue;
        }
        create_parent(&destination)?;
        copy_new(&absolute, &destination)?;
    }
    Ok(())
}

fn create_parent(path: &Path) -> std::io::Result<()> {
    match path.parent() {
        Some(parent) => fs::create_dir_all(parent),
        None => Ok(()),
    }
}
