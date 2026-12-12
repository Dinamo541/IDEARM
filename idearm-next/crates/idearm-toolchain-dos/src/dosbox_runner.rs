//! Executes a complete DOS build in one DOSBox session. Only disposable copies
//! inside an ASCII staging folder are mounted, so a program or tool can never
//! reach the project sources.
//!
//! The application must release each result after publishing or inspecting its
//! staged outputs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::{BuildPlan, BuildStatus, CancellationToken, ToolRunResult};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::ResolvedToolchain;
use idearm_domain::port::{ProcessExecutor, ToolRunner};

use crate::path_mapper::PathMapper;
use crate::staging;
use crate::support::Failure;

/// Sessions older than this were abandoned by a process that died before releasing them.
const STALE_SESSION_AGE: Duration = Duration::from_secs(6 * 60 * 60);

pub struct DosBoxToolRunner {
    processes: Arc<dyn ProcessExecutor>,
    staging_root: PathBuf,
    /// The session that owns each output folder handed out and not yet released.
    sessions: Mutex<HashMap<PathBuf, PathBuf>>,
}

impl DosBoxToolRunner {
    pub fn new(processes: Arc<dyn ProcessExecutor>, staging_root: &Path) -> Self {
        let staging_root = absolute_normalized(staging_root);
        // An unmountable root must not stop the IDE from starting: native projects never use it, and a DOS
        // build reports the problem when it runs.
        staging::sweep_stale_sessions(&staging_root, STALE_SESSION_AGE);
        Self {
            processes,
            staging_root,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_in(
        &self,
        session: &Path,
        plan: &BuildPlan,
        root: &Path,
        staged: &[String],
        tools: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, Failure> {
        let drive_c = session.join("C");
        let drive_s = session.join("S");
        staging::copy_sources(root, &drive_s, staged)?;
        staging::copy_includes(root, &drive_s, &plan.project.sources.include)?;
        staging::prepare_outputs(plan, &drive_c)?;

        let mut log = String::new();
        let mut results = Vec::new();
        let mut status = staging::run_dos_session(
            self.processes.as_ref(),
            session,
            &staging::steps(plan),
            tools,
            cancellation,
            timeout,
            &mut log,
            &mut results,
        )?;
        if status == BuildStatus::Succeeded {
            status = staging::validate_artifacts(plan, &drive_c, &results, &mut log)?;
        }
        let output_directory = if status == BuildStatus::Succeeded {
            staging::export_artifacts(plan, session)?
        } else {
            staging::discard_outputs(plan, &drive_c)?;
            drive_c
        };
        Ok(ToolRunResult {
            status,
            steps: results,
            output_directory: Some(output_directory),
            output: log,
            source_paths: PathMapper::new(root, staged, None).into_source_paths(),
        })
    }
}

impl ToolRunner for DosBoxToolRunner {
    fn run(
        &self,
        plan: &BuildPlan,
        project_root: &Path,
        toolchain: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, CodedError> {
        staging::require_mountable(&self.staging_root)?;
        let root = absolute_normalized(project_root);
        // Included files are staged and mapped like sources, so a diagnostic inside one opens the real file.
        let staged = staging::staged_files(plan);
        if cancellation.cancelled() {
            return Ok(ToolRunResult {
                source_paths: PathMapper::new(&root, &staged, None).into_source_paths(),
                ..ToolRunResult::new(BuildStatus::Cancelled, Vec::new(), None, "Build cancelled.")
            });
        }
        let failed =
            |failure: Failure| failure.into_coded("build.staging-failed", "Cannot stage or read the DOS build");
        let session = staging::create_session(&self.staging_root, "S", &root).map_err(failed)?;
        match self.run_in(&session, plan, &root, &staged, toolchain, cancellation, timeout) {
            Ok(result) => {
                if let Some(output_directory) = &result.output_directory {
                    self.sessions.lock().unwrap().insert(output_directory.clone(), session);
                }
                Ok(result)
            }
            Err(failure) => {
                let _ = staging::delete_session(&self.staging_root, &session);
                Err(failed(failure))
            }
        }
    }

    fn release(&self, result: &ToolRunResult) {
        let Some(output_directory) = &result.output_directory else {
            return;
        };
        let Some(session) = self.sessions.lock().unwrap().remove(output_directory) else {
            return;
        };
        // What cannot be removed now is swept as a stale session later.
        let _ = staging::delete_session(&self.staging_root, &session);
    }
}
