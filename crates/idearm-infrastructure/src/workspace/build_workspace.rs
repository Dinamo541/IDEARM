//! Owns the generated `build` and `dist` folders; a folder without the marker is
//! always treated as user data.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::thread::{self, ThreadId};

use idearm_domain::CodedError;
use idearm_domain::model::Project;
use idearm_domain::port::{BuildWorkspace, GENERATED_MARKER, GENERATED_MARKER_CONTENT, WorkspaceLock};

use super::safe_paths;
use crate::failure::{Failure, reason};
use crate::is_configuration_name;

#[derive(Debug, Default)]
pub struct FileBuildWorkspace;

impl FileBuildWorkspace {
    pub fn new() -> Self {
        Self
    }
}

/// The project locks this process holds, by project root.
static HELD_LOCKS: LazyLock<Mutex<HashMap<PathBuf, HeldLock>>> = LazyLock::new(Mutex::default);

struct HeldLock {
    owner: ThreadId,
    file: File,
    depth: u32,
}

fn held_locks() -> MutexGuard<'static, HashMap<PathBuf, HeldLock>> {
    HELD_LOCKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// One level of a project lock; dropping it releases that level only.
struct LockHandle {
    root: PathBuf,
}

impl WorkspaceLock for LockHandle {}

impl Drop for LockHandle {
    fn drop(&mut self) {
        let mut held = held_locks();
        let Some(lock) = held.get_mut(&self.root) else {
            return;
        };
        lock.depth -= 1;
        if lock.depth == 0
            && let Some(lock) = held.remove(&self.root)
        {
            let _ = lock.file.unlock();
        }
    }
}

fn busy() -> CodedError {
    CodedError::new("project.busy", "Another operation owns this project.")
}

fn error(code: &str, cause: io::Error) -> CodedError {
    let reason = cause.to_string();
    CodedError::new(code, reason.clone()).with_arguments([reason])
}

fn missing(code: &str, what: &str, path: &str) -> Failure {
    CodedError::new(code, format!("The {what} does not exist: {path}"))
        .with_arguments([path])
        .into()
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

fn acquire(project_root: &Path) -> Result<LockHandle, Failure> {
    let root = safe_paths::root(project_root)?;
    let mut held = held_locks();
    if let Some(lock) = held.get_mut(&root) {
        if lock.owner != thread::current().id() {
            return Err(busy().into());
        }
        lock.depth += 1;
        return Ok(LockHandle { root });
    }
    let local = root.join(".idearm");
    safe_paths::inspect_ancestors(&root, &local)?;
    fs::create_dir_all(&local)?;
    safe_paths::inspect(&local)?;
    let path = local.join("operation.lock");
    safe_paths::inspect_ancestors(&root, &path)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(busy().into()),
        Err(TryLockError::Error(failure)) => return Err(failure.into()),
    }
    held.insert(
        root.clone(),
        HeldLock {
            owner: thread::current().id(),
            file,
            depth: 1,
        },
    );
    Ok(LockHandle { root })
}

fn validate(project_root: &Path, project: &Project) -> Result<(), Failure> {
    let root = safe_paths::root(project_root)?;
    let entry = safe_paths::relative(&root, &project.sources.entry)?;
    safe_paths::inspect_ancestors(&root, &entry)?;
    if !is_file(&entry) {
        return Err(missing("project.entry.missing", "entry source", &project.sources.entry));
    }
    for module in &project.sources.modules {
        let path = safe_paths::relative(&root, module)?;
        safe_paths::inspect_ancestors(&root, &path)?;
        if !is_file(&path) {
            return Err(missing("project.module.missing", "module source", module));
        }
    }
    for include in &project.sources.include {
        let directory = safe_paths::relative(&root, include)?;
        safe_paths::inspect_ancestors(&root, &directory)?;
        if !is_dir(&directory) {
            return Err(missing("project.include.missing", "include directory", include));
        }
    }
    Ok(())
}

fn invalidate(project_root: &Path, configuration: &str) -> io::Result<()> {
    let root = safe_paths::root(project_root)?;
    let build = ensure_generated(&root, "build")?;
    let output = configuration_folder(&build, configuration)?;
    if exists(&output) {
        delete_validated_tree(&output)?;
    }
    fs::create_dir(&output)
}

fn publish(
    project_root: &Path,
    configuration: &str,
    staged_output: Option<&Path>,
    outputs: &[String],
) -> io::Result<()> {
    let root = safe_paths::root(project_root)?;
    let build = ensure_generated(&root, "build")?;
    let destination = configuration_folder(&build, configuration)?;
    let staged = safe_paths::root(staged_output.ok_or_else(|| reason("workspace.staged.missing"))?)?;
    let mut sources = Vec::new();
    for output in outputs {
        let source = safe_paths::relative(&staged, output)?;
        safe_paths::inspect_ancestors(&staged, &source)?;
        if !is_file(&source) {
            return Err(reason(format!("workspace.output.missing: {output}")));
        }
        sources.push(source);
    }
    // Prepare the entire result first so a missing artifact cannot publish half a build.
    let pending = tempfile::Builder::new().prefix(".publish-").tempdir_in(&build)?.keep();
    let published = (|| {
        for (output, source) in outputs.iter().zip(&sources) {
            let target = safe_paths::relative(&pending, output)?;
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            safe_paths::inspect_ancestors(&staged, source)?;
            fs::copy(source, &target)?;
        }
        if exists(&destination) {
            delete_validated_tree(&destination)?;
        }
        fs::rename(&pending, &destination)
    })();
    if exists(&pending) {
        delete_validated_tree(&pending)?;
    }
    published
}

fn clean(project_root: &Path) -> io::Result<()> {
    let root = safe_paths::root(project_root)?;
    let mut owned = Vec::new();
    // Validate all targets before removing anything, including markers and every descendant.
    for name in ["build", "dist"] {
        let directory = root.join(name);
        if !exists(&directory) {
            continue;
        }
        verify_generated(&root, &directory)?;
        tree(&directory)?;
        owned.push(directory);
    }
    for directory in owned {
        verify_generated(&root, &directory)?;
        delete_validated_tree(&directory)?;
    }
    Ok(())
}

fn ensure_generated(root: &Path, name: &str) -> io::Result<PathBuf> {
    let directory = root.join(name);
    if exists(&directory) {
        verify_generated(root, &directory)?;
    } else {
        fs::create_dir(&directory)?;
        let mut marker = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join(GENERATED_MARKER))?;
        marker.write_all(GENERATED_MARKER_CONTENT.as_bytes())?;
    }
    Ok(directory)
}

fn verify_generated(root: &Path, directory: &Path) -> io::Result<()> {
    let generated_name = directory
        .file_name()
        .is_some_and(|name| name == "build" || name == "dist");
    if directory.parent() != Some(root) || !generated_name {
        return Err(reason(format!(
            "workspace.generated.invalidBoundary: {}",
            directory.display()
        )));
    }
    safe_paths::inspect_ancestors(root, directory)?;
    let marker = directory.join(GENERATED_MARKER);
    safe_paths::inspect(&marker)?;
    if !is_file(&marker) || fs::read(&marker)? != GENERATED_MARKER_CONTENT.as_bytes() {
        return Err(reason(format!(
            "workspace.generated.invalidMarker: {}",
            directory.display()
        )));
    }
    Ok(())
}

fn configuration_folder(build: &Path, configuration: &str) -> io::Result<PathBuf> {
    if !is_configuration_name(configuration) {
        return Err(reason("workspace.configuration.invalid"));
    }
    let path = build.join(configuration);
    safe_paths::inspect_ancestors(build, &path)?;
    Ok(path)
}

/// The folder and everything in it, children before their parent, each one inspected.
fn tree(directory: &Path) -> io::Result<Vec<PathBuf>> {
    fn collect(folder: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            // A link is listed, never entered; the inspection below refuses it.
            if entry.file_type()?.is_dir() {
                collect(&entry.path(), paths)?;
            }
            paths.push(entry.path());
        }
        Ok(())
    }
    safe_paths::inspect(directory)?;
    let mut paths = Vec::new();
    collect(directory, &mut paths)?;
    paths.push(directory.to_path_buf());
    for path in &paths {
        safe_paths::inspect_ancestors(directory, path)?;
    }
    Ok(paths)
}

fn delete_validated_tree(directory: &Path) -> io::Result<()> {
    for path in tree(directory)? {
        safe_paths::inspect_ancestors(directory, &path)?;
        if is_dir(&path) {
            fs::remove_dir(&path)?
        } else {
            fs::remove_file(&path)?
        }
    }
    Ok(())
}

impl BuildWorkspace for FileBuildWorkspace {
    /// Locks the project for one operation, and lets that operation nest.
    ///
    /// The file lock keeps other processes out. Inside one process it has to be
    /// re-entrant, because Run and Package hold the project while they delegate to
    /// a build: a second lock on the same file would otherwise report the caller's
    /// own lock as a busy project. Re-entry is granted to the owning thread only,
    /// so two tasks still cannot build the same project at once.
    fn lock(&self, project_root: &Path) -> Result<Box<dyn WorkspaceLock + '_>, CodedError> {
        match acquire(project_root) {
            Ok(handle) => Ok(Box::new(handle)),
            Err(failure) => Err(failure.coded_or(|cause| error("project.lock.failed", cause))),
        }
    }

    fn validate_sources(&self, project_root: &Path, project: &Project) -> Result<(), CodedError> {
        validate(project_root, project)
            .map_err(|failure| failure.coded_or(|cause| error("project.source.unsafe", cause)))
    }

    fn invalidate(&self, project_root: &Path, configuration: &str) -> Result<(), CodedError> {
        invalidate(project_root, configuration).map_err(|cause| error("workspace.invalidate.failed", cause))
    }

    fn publish(
        &self,
        project_root: &Path,
        configuration: &str,
        staged_output: Option<&Path>,
        outputs: &[String],
    ) -> Result<(), CodedError> {
        publish(project_root, configuration, staged_output, outputs)
            .map_err(|cause| error("workspace.publish.failed", cause))
    }

    fn clean(&self, project_root: &Path) -> Result<(), CodedError> {
        clean(project_root).map_err(|cause| error("workspace.clean.refused", cause))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn lock_from_another_thread(project_root: &Path) -> Result<(), CodedError> {
        thread::scope(|scope| {
            scope
                .spawn(|| FileBuildWorkspace::new().lock(project_root).map(drop))
                .join()
                .unwrap()
        })
    }

    #[test]
    fn acquires_and_releases_the_workspace_lock() {
        let temp = TempDir::new();
        let workspace = FileBuildWorkspace::new();

        drop(workspace.lock(temp.path()).unwrap());
        // After releasing, locking succeeds again, from any thread.
        drop(workspace.lock(temp.path()).unwrap());
        lock_from_another_thread(temp.path()).unwrap();
    }

    #[test]
    fn the_owning_thread_may_lock_again_while_delegating() {
        let temp = TempDir::new();
        let workspace = FileBuildWorkspace::new();
        // Run and Package hold the project and then delegate to a build, which locks it again.
        let outer = workspace.lock(temp.path()).unwrap();
        drop(workspace.lock(temp.path()).unwrap());
        // Releasing the nested level must not free the project while the outer operation runs.
        assert_eq!(lock_from_another_thread(temp.path()).unwrap_err().code, "project.busy");
        drop(outer);
        drop(workspace.lock(temp.path()).unwrap());
    }

    #[test]
    fn another_thread_is_refused_while_an_operation_runs() {
        let temp = TempDir::new();
        let workspace = FileBuildWorkspace::new();
        let _held = workspace.lock(temp.path()).unwrap();
        assert_eq!(lock_from_another_thread(temp.path()).unwrap_err().code, "project.busy");
    }

    #[test]
    fn a_missing_entry_source_is_reported() {
        let temp = TempDir::new();
        let workspace = FileBuildWorkspace::new();
        let mut project = Project::hello("TEST");
        project.sources.entry = "src/MAIN.ASM".into();

        let failure = workspace.validate_sources(temp.path(), &project).unwrap_err();
        assert_eq!(
            (failure.code.as_str(), failure.arguments),
            ("project.entry.missing", vec!["src/MAIN.ASM".into()])
        );

        temp.write("src/MAIN.ASM", "end");
        workspace.validate_sources(temp.path(), &project).unwrap();
        project.sources.modules = vec!["../outside.asm".into()];
        assert_eq!(
            workspace.validate_sources(temp.path(), &project).unwrap_err().code,
            "project.source.unsafe"
        );
    }

    #[test]
    fn publishes_artifacts_and_cleans_the_workspace() {
        let (temp, staged) = (TempDir::new(), TempDir::new());
        let workspace = FileBuildWorkspace::new();
        staged.write("HELLO.EXE", "EXE_BINARY_DATA");

        workspace.invalidate(temp.path(), "release").unwrap();
        workspace
            .publish(temp.path(), "release", Some(staged.path()), &["HELLO.EXE".to_string()])
            .unwrap();

        let published = temp.file("build/release/HELLO.EXE");
        assert_eq!(fs::read_to_string(&published).unwrap(), "EXE_BINARY_DATA");
        assert_eq!(
            fs::read_dir(temp.file("build")).unwrap().count(),
            2,
            "only the marker and the configuration"
        );

        // Clean deletes the generated build directory.
        workspace.clean(temp.path()).unwrap();
        assert!(!temp.file("build").exists());
    }

    #[test]
    fn a_missing_artifact_publishes_nothing() {
        let (temp, staged) = (TempDir::new(), TempDir::new());
        let workspace = FileBuildWorkspace::new();
        staged.write("bin/main.exe", "MZ");

        let outputs = ["bin/main.exe".to_string(), "bin/main.map".to_string()];
        let failure = workspace
            .publish(temp.path(), "debug", Some(staged.path()), &outputs)
            .unwrap_err();
        assert_eq!(failure.code, "workspace.publish.failed");
        assert!(failure.message.starts_with("workspace.output.missing"), "{failure}");
        assert!(!temp.file("build/debug").exists());
    }

    #[test]
    fn a_folder_the_ide_did_not_generate_is_never_cleaned() {
        let temp = TempDir::new();
        let workspace = FileBuildWorkspace::new();
        temp.write("build/notes.txt", "mine");

        assert_eq!(
            workspace.clean(temp.path()).unwrap_err().code,
            "workspace.clean.refused"
        );
        assert_eq!(
            workspace.invalidate(temp.path(), "debug").unwrap_err().code,
            "workspace.invalidate.failed"
        );
        assert_eq!(fs::read_to_string(temp.file("build/notes.txt")).unwrap(), "mine");
    }
}
