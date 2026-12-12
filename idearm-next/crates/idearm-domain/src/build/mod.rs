//! What a build is made of: the plan, the tool invocations and their results.

pub mod compatibility;
pub mod file_name_rules;
mod planner;

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use planner::{plan, plan_with_includes};

use crate::model::{HostKind, Project, TargetProfile};
use crate::{CodedError, DomainError};

/// Paths are relative slash-separated paths.
///
/// `include_dirs` are project-relative directories the assembler must search for
/// included files; runners stage them next to the sources so DOS tools can
/// resolve them. `target` tells assemblers that emit several object formats
/// (NASM) which one the rest of the build expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssembleRequest {
    pub source: String,
    pub object_file: String,
    /// `None` when listings are disabled.
    pub listing_file: Option<String>,
    pub debug_info: bool,
    pub cpu: String,
    pub include_dirs: Vec<String>,
    pub target: TargetProfile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRequest {
    pub object_files: Vec<String>,
    pub executable: String,
    /// `None` when the map file is disabled.
    pub map_file: Option<String>,
    pub debug_info: bool,
    pub target: TargetProfile,
}

/// The role a build step plays in a plan.
///
/// Runners use the phase to decide what may still run after a failure (every
/// source is assembled so the user sees all errors at once, while linking is
/// skipped), and the application uses it to pick the matching diagnostic parser
/// instead of assuming the last step is the linker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildPhase {
    Assemble,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuildStatus {
    Succeeded,
    Failed,
    Cancelled,
    TimedOut,
}

impl BuildStatus {
    /// The name in files and in what scripts read. It never changes: `tools.toml`, the command line's JSON
    /// and the contract carry it.
    pub fn name(self) -> &'static str {
        match self {
            BuildStatus::Succeeded => "SUCCEEDED",
            BuildStatus::Failed => "FAILED",
            BuildStatus::Cancelled => "CANCELLED",
            BuildStatus::TimedOut => "TIMED_OUT",
        }
    }
}

/// Arguments are adapter-formatted. Outputs are relative to the session output root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolInvocation {
    pub tool_id: String,
    pub phase: BuildPhase,
    pub host_kind: HostKind,
    pub arguments: Vec<String>,
    pub response_file_name: Option<String>,
    pub response_file_contents: Option<String>,
    pub outputs: Vec<String>,
}

/// Everything a runner needs to build one configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    pub project: Project,
    pub configuration: String,
    pub target: TargetProfile,
    pub steps: Vec<ToolInvocation>,
    pub executable: String,
    /// Artifact paths relative to `build/<configuration>`, spelled as they are published.
    pub outputs: Vec<String>,
    /// For each source that produces a listing, the listing's path in `outputs`,
    /// entry source first; a debugger maps addresses back to source lines with it.
    pub listings: Vec<(String, String)>,
    /// Files the sources pull in with INCLUDE, as project-relative paths. They are
    /// not assembled on their own, but a runner must place them where the
    /// assembler will find them, and a freshness check must treat them as inputs.
    pub dependencies: Vec<String>,
}

/// A `None` exit code means the step did not complete with a trustworthy exit sentinel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub invocation: ToolInvocation,
    pub exit_code: Option<i32>,
    pub output: String,
}

/// Turns a path a tool printed (a staged, upper-cased DOS name) back into the
/// project file it stands for.
pub type SourcePathMapper = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// Staged output stays valid until `ToolRunner::release` is called.
#[derive(Clone)]
pub struct ToolRunResult {
    pub status: BuildStatus,
    pub steps: Vec<ToolResult>,
    /// Where the artifacts were staged; `None` when the run produced nothing to publish.
    pub output_directory: Option<PathBuf>,
    pub output: String,
    pub source_paths: SourcePathMapper,
}

impl ToolRunResult {
    /// A result whose tools printed project paths as they are.
    pub fn new(
        status: BuildStatus,
        steps: Vec<ToolResult>,
        output_directory: Option<PathBuf>,
        output: impl Into<String>,
    ) -> Self {
        Self {
            status,
            steps,
            output_directory,
            output: output.into(),
            source_paths: Arc::new(|path: &str| path.to_string()),
        }
    }
}

impl fmt::Debug for ToolRunResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ToolRunResult")
            .field("status", &self.status)
            .field("steps", &self.steps)
            .field("output_directory", &self.output_directory)
            .field("output", &self.output)
            .finish_non_exhaustive()
    }
}

/// One external process to run.
///
/// `inherit_environment` is false by default so a build never depends on
/// machine-wide variables: ML 6.11 and LINK read INCLUDE and LIB from the
/// environment, which would make results differ between machines. The executor
/// still provides the minimum a process needs to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessRequest {
    command: Vec<String>,
    working_directory: Option<PathBuf>,
    environment: BTreeMap<String, String>,
    timeout: Duration,
    inherit_environment: bool,
    interactive: bool,
}

impl ProcessRequest {
    /// A process with no inherited tool configuration, which is what every build step wants.
    pub fn isolated(
        command: Vec<String>,
        working_directory: Option<PathBuf>,
        timeout: Duration,
    ) -> Result<Self, DomainError> {
        if command.is_empty() {
            return Err(DomainError("A process command is required.".into()));
        }
        if timeout.is_zero() {
            return Err(DomainError("Timeout must be positive.".into()));
        }
        Ok(Self {
            command,
            working_directory,
            environment: BTreeMap::new(),
            timeout,
            inherit_environment: false,
            interactive: false,
        })
    }

    /// The same request with extra environment variables for the process (they win over inherited ones).
    pub fn with_environment(mut self, extra: impl IntoIterator<Item = (String, String)>) -> Self {
        self.environment.extend(extra);
        self
    }

    /// The same request, also seeing the variables of the IDE's own process.
    pub fn inheriting_environment(mut self) -> Self {
        self.inherit_environment = true;
        self
    }

    /// The same request with its standard input and output kept as pipes the caller
    /// reads and writes, for a program whose console is shown inside the IDE.
    /// Launchers otherwise discard them.
    pub fn as_interactive(mut self) -> Self {
        self.interactive = true;
        self
    }

    pub fn command(&self) -> &[String] {
        &self.command
    }

    pub fn working_directory(&self) -> Option<&PathBuf> {
        self.working_directory.as_ref()
    }

    pub fn environment(&self) -> &BTreeMap<String, String> {
        &self.environment
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn inherit_environment(&self) -> bool {
        self.inherit_environment
    }

    pub fn interactive(&self) -> bool {
        self.interactive
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    pub exit_code: i32,
    pub output: String,
    pub cancelled: bool,
    pub timed_out: bool,
}

/// A request to stop, shared between the task that works and whoever may cancel it.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// Fails with `task.cancelled` once cancellation was requested.
    pub fn check(&self) -> Result<(), CodedError> {
        if self.cancelled() {
            Err(CodedError::cancelled())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_request_needs_a_command_and_a_positive_timeout() {
        assert!(ProcessRequest::isolated(vec![], None, Duration::from_secs(1)).is_err());
        assert!(ProcessRequest::isolated(vec!["tasm".into()], None, Duration::ZERO).is_err());
    }

    #[test]
    fn a_process_request_is_isolated_until_asked_otherwise() {
        let request = ProcessRequest::isolated(vec!["tasm".into()], None, Duration::from_secs(1)).unwrap();
        assert!(!request.inherit_environment() && !request.interactive());

        let request = request
            .with_environment([("A".to_string(), "1".to_string())])
            .with_environment([("A".to_string(), "2".to_string())])
            .as_interactive();
        assert_eq!(request.environment().get("A").map(String::as_str), Some("2"));
        assert!(request.interactive());
    }

    #[test]
    fn a_cancelled_token_fails_the_check_for_every_holder() {
        let token = CancellationToken::new();
        let shared = token.clone();
        assert!(shared.check().is_ok());
        token.cancel();
        assert_eq!(shared.check().unwrap_err().code, crate::error::TASK_CANCELLED);
    }
}
