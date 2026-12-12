//! What the session log says when a build, a run or a debug session ends (ADR-025).
//!
//! The Problems tab, the Build Log and the Debug Console show the same while the window is open. The log
//! file is for afterwards: a tool, DOSBox or a debugger that closed by itself leaves a line there saying
//! what ended and how. The lines are in English, as the rest of what the tools print.

use std::sync::Arc;

use idearm_contract::events::{BuildEvent, DebugEvent, RunEvent, TaskEvent};
use idearm_contract::{BuildStatus, Diagnostic, ExitInfo, Severity};

use super::Backend;

impl Backend {
    /// Passes the events of a task on as they are, and writes to the session log the one that ends it.
    /// A log that cannot be written never stops a task.
    pub(super) fn logged<E: 'static>(
        self: &Arc<Self>,
        project_root: &str,
        ending: fn(&str, &E) -> Option<String>,
        emit: impl Fn(TaskEvent<E>) + Send + Sync + 'static,
    ) -> impl Fn(TaskEvent<E>) + Send + Sync + 'static {
        let (backend, root) = (Arc::downgrade(self), project_root.to_string());
        move |message| {
            if let (Some(line), Some(backend)) = (ending(&root, &message.event), backend.upgrade()) {
                let _ = backend.services.session_log.append(&line);
            }
            emit(message);
        }
    }
}

pub(super) fn build_ending(root: &str, event: &BuildEvent) -> Option<String> {
    let BuildEvent::Finished { result } = event else {
        return None;
    };
    let errors: Vec<&Diagnostic> = result.diagnostics.iter().filter(|problem| is_error(problem)).collect();
    let how = match result.status {
        BuildStatus::Succeeded => "succeeded".to_string(),
        BuildStatus::Cancelled => "stopped by the user".to_string(),
        BuildStatus::TimedOut => "timed out and its tool was closed".to_string(),
        // A tool that fails without a problem the IDE could read closed by itself or printed nothing useful.
        BuildStatus::Failed if errors.is_empty() => {
            "failed without a diagnostic: a tool closed unexpectedly or reported nothing".to_string()
        }
        BuildStatus::Failed => format!(
            "failed with {} error(s); first: {}",
            errors.len(),
            problem(root, errors[0])
        ),
    };
    Some(format!("build {} of {root}: {how}", result.configuration))
}

pub(super) fn run_ending(root: &str, event: &RunEvent) -> Option<String> {
    match event {
        RunEvent::Exited { exit_info } => Some(format!("run of {root}: {}", exit(exit_info))),
        RunEvent::Failed { diagnostics, message } => {
            Some(format!("run of {root}: {}", failure(root, message, diagnostics)))
        }
        _ => None,
    }
}

pub(super) fn debug_ending(root: &str, event: &DebugEvent) -> Option<String> {
    match event {
        DebugEvent::Stopped => Some(format!("debug of {root}: stopped by the user")),
        DebugEvent::Exited { exit_info } => Some(format!("debug of {root}: {}", exit(exit_info))),
        DebugEvent::Failed { diagnostics, message } => {
            Some(format!("debug of {root}: {}", failure(root, message, diagnostics)))
        }
        _ => None,
    }
}

fn is_error(diagnostic: &Diagnostic) -> bool {
    matches!(diagnostic.severity, Severity::Error | Severity::Fatal)
}

/// A path of the project as it is written in the project, such as `src/main.asm`: the line already names
/// the project. The tools report it under either slash and any letter case. Any other path stays.
fn in_project(root: &str, path: &str) -> String {
    let plain = |text: &str| text.replace('\\', "/").to_ascii_lowercase();
    let root = root.trim_end_matches(['\\', '/']);
    match plain(path).strip_prefix(&plain(root)) {
        Some(rest) if rest.starts_with('/') && rest.len() > 1 => path[root.len() + 1..].replace('\\', "/"),
        _ => path.to_string(),
    }
}

/// One problem as `file:line: [code] message`, the file told from the project. A tool's own message has no
/// code and a problem of the whole project no place: what is missing is left out, not shown empty.
fn problem(root: &str, diagnostic: &Diagnostic) -> String {
    let place = diagnostic
        .location
        .as_ref()
        .map_or(String::new(), |location| match location.line {
            Some(line) => format!("{}:{line}: ", in_project(root, &location.path)),
            None => format!("{}: ", in_project(root, &location.path)),
        });
    let code = match diagnostic.code.trim() {
        "" => String::new(),
        code => format!("[{code}] "),
    };
    format!("{place}{code}{}", diagnostic.message)
}

fn exit(exit: &ExitInfo) -> String {
    let how = if exit.was_stopped {
        "stopped by the user".to_string()
    } else if exit.interrupted {
        // The note says what was closed and with which exit code of its own.
        "ended before the program finished".to_string()
    } else {
        format!("the program ended with exit code {}", exit.exit_code)
    };
    let note = if exit.message.trim().is_empty() {
        String::new()
    } else {
        format!(" ({})", exit.message.trim())
    };
    format!("{how} after {} ms{note}", exit.duration_ms)
}

fn failure(root: &str, message: &str, diagnostics: &[Diagnostic]) -> String {
    let why = if message.trim().is_empty() {
        "no reason was given"
    } else {
        message.trim()
    };
    match diagnostics.iter().find(|diagnostic| is_error(diagnostic)) {
        Some(first) => format!("ended unexpectedly: {why}; first problem: {}", problem(root, first)),
        None => format!("ended unexpectedly: {why}"),
    }
}

#[cfg(test)]
mod tests {
    use idearm_contract::Location;

    use super::*;

    fn error(code: &str, location: Option<(&str, Option<u32>)>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            code: code.into(),
            message: "Illegal instruction".into(),
            location: location.map(|(path, line)| Location {
                path: path.into(),
                line,
                column: None,
                length: None,
            }),
            tool: "tasm".into(),
            raw_line: String::new(),
            arguments: Vec::new(),
        }
    }

    const ROOT: &str = r"C:\Users\ana\hello";

    /// Hand check C23 read `first: C:\Users\...\hello\src\main.asm:18: ...`: TASM names the file in full.
    #[test]
    fn a_file_of_the_project_is_told_from_the_project() {
        let at = |path: &str| problem(ROOT, &error("", Some((path, Some(18)))));
        assert_eq!(
            at(r"C:\Users\ana\hello\src\main.asm"),
            "src/main.asm:18: Illegal instruction"
        );
        assert_eq!(
            at("c:/users/ana/hello/SRC/main.asm"),
            "SRC/main.asm:18: Illegal instruction"
        );
        // A folder whose name only starts the same way, and a path that is already relative, stay.
        assert_eq!(
            at(r"C:\Users\ana\hello2\main.asm"),
            r"C:\Users\ana\hello2\main.asm:18: Illegal instruction"
        );
        assert_eq!(at("src/main.asm"), "src/main.asm:18: Illegal instruction");
    }

    /// Hand check C22 read `first: [] Illegal instruction`: TASM's own messages have no code.
    #[test]
    fn a_problem_shows_its_place_and_its_code_and_never_an_empty_field() {
        assert_eq!(
            problem(ROOT, &error("", Some(("src/main.asm", Some(7))))),
            "src/main.asm:7: Illegal instruction"
        );
        assert_eq!(
            problem(ROOT, &error("tasm.error", Some(("src/main.asm", None)))),
            "src/main.asm: [tasm.error] Illegal instruction"
        );
        assert_eq!(problem(ROOT, &error("", None)), "Illegal instruction");
        assert_eq!(
            problem(ROOT, &error("build.tool.missing", None)),
            "[build.tool.missing] Illegal instruction"
        );
    }

    #[test]
    fn an_emulator_closed_before_the_program_ended_is_not_logged_as_an_exit_code_of_the_program() {
        let ended = |interrupted, message: &str| {
            exit(&ExitInfo {
                exit_code: 0,
                duration_ms: 900,
                was_stopped: false,
                interrupted,
                message: message.into(),
            })
        };
        assert_eq!(
            ended(
                true,
                "DOSBox was closed before the program finished; DOSBox's own exit code was 0"
            ),
            "ended before the program finished after 900 ms (DOSBox was closed before the program finished; DOSBox's own exit code was 0)"
        );
        assert_eq!(ended(false, ""), "the program ended with exit code 0 after 900 ms");
    }
}
