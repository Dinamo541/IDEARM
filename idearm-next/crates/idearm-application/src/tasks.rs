//! Background tasks, one per project at a time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use idearm_domain::CodedError;
use idearm_domain::build::CancellationToken;
use idearm_domain::files::absolute_normalized;

/// A task running on its own thread.
pub struct TaskHandle<T> {
    cancellation: CancellationToken,
    thread: JoinHandle<T>,
}

impl<T> TaskHandle<T> {
    /// Requests cancellation; the task ends only after its process and workspace cleanup.
    pub fn cancel(&self) {
        self.cancellation.cancel();
    }

    pub fn cancellation_requested(&self) -> bool {
        self.cancellation.cancelled()
    }

    pub fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    /// Waits for the task and returns what it produced; `Err` carries the payload of a task that panicked.
    pub fn join(self) -> thread::Result<T> {
        self.thread.join()
    }
}

#[derive(Default)]
struct Registry {
    /// The cancellation token of the active task of each project; the number tells its task apart from a later one.
    active: HashMap<PathBuf, (u64, CancellationToken)>,
    next_id: u64,
    closed: bool,
}

/// One active operation per project; file system locks additionally protect separate IDE processes.
#[derive(Default)]
pub struct TaskManager {
    registry: Arc<Mutex<Registry>>,
}

impl TaskManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts `action` on a new thread, unless the project already has a task running.
    pub fn submit<T, F>(&self, project: &Path, action: F) -> Result<TaskHandle<T>, CodedError>
    where
        T: Send + 'static,
        F: FnOnce(&CancellationToken) -> T + Send + 'static,
    {
        let key = absolute_normalized(project);
        let cancellation = CancellationToken::new();
        let mut registry = self.registry.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if registry.closed {
            return Err(CodedError::new("tasks.closed", "The task manager is closed."));
        }
        if registry.active.contains_key(&key) {
            return Err(CodedError::new(
                "project.busy",
                "Another task is active for this project.",
            ));
        }
        let id = registry.next_id;
        registry.next_id += 1;
        registry.active.insert(key.clone(), (id, cancellation.clone()));
        // Released before the thread exists: a task that ends at once, or cannot start, frees its project itself.
        drop(registry);

        let finished = Finished {
            registry: Arc::clone(&self.registry),
            key,
            id,
        };
        let token = cancellation.clone();
        let thread = thread::Builder::new().name("idearm-task".into()).spawn(move || {
            // Dropped when the action returns or panics, so the project never stays busy.
            let _finished = finished;
            action(&token)
        });
        match thread {
            Ok(thread) => Ok(TaskHandle { cancellation, thread }),
            Err(failure) => Err(
                CodedError::new("tasks.unavailable", format!("Cannot start a task: {failure}"))
                    .with_arguments([failure.to_string()]),
            ),
        }
    }

    /// Refuses new tasks and asks the running ones to stop. Their handles still report how they end.
    pub fn close(&self) {
        let mut registry = self.registry.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        registry.closed = true;
        for (_, cancellation) in registry.active.values() {
            cancellation.cancel();
        }
    }
}

impl Drop for TaskManager {
    fn drop(&mut self) {
        self.close();
    }
}

/// Frees the project of a task when dropped.
struct Finished {
    registry: Arc<Mutex<Registry>>,
    key: PathBuf,
    id: u64,
}

impl Drop for Finished {
    fn drop(&mut self) {
        let mut registry = self.registry.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if registry.active.get(&self.key).is_some_and(|(id, _)| *id == self.id) {
            registry.active.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// A task that reports it started and then runs until it is cancelled.
    fn until_cancelled(started: mpsc::Sender<()>) -> impl FnOnce(&CancellationToken) -> String + Send {
        move |cancellation| {
            started.send(()).unwrap();
            while !cancellation.cancelled() {
                thread::sleep(Duration::from_millis(1));
            }
            "cancelled".to_string()
        }
    }

    #[test]
    fn a_task_runs_on_its_own_thread_and_hands_back_its_result() {
        let tasks = TaskManager::new();
        let handle = tasks.submit(Path::new("project"), |_| 6 * 7).unwrap();
        assert_eq!(handle.join().unwrap(), 42);
    }

    #[test]
    fn a_project_runs_one_task_at_a_time_however_its_path_is_spelled() {
        let tasks = TaskManager::new();
        let (started, running) = mpsc::channel();
        let first = tasks.submit(Path::new("project"), until_cancelled(started)).unwrap();
        running.recv().unwrap();

        let busy = tasks
            .submit(&Path::new("project").join("src").join(".."), |_| ())
            .err()
            .unwrap();
        assert_eq!(busy.code, "project.busy");
        assert!(
            tasks.submit(Path::new("other-project"), |_| ()).is_ok(),
            "another project is free"
        );

        first.cancel();
        assert!(first.cancellation_requested());
        assert_eq!(first.join().unwrap(), "cancelled");
        // The project is released before the handle reports the end, so a new task can start at once.
        assert_eq!(
            tasks.submit(Path::new("project"), |_| "again").unwrap().join().unwrap(),
            "again"
        );
    }

    #[test]
    fn a_task_that_panics_frees_its_project() {
        let tasks = TaskManager::new();
        let handle = tasks
            .submit(Path::new("project"), |_| -> () { panic!("task failed") })
            .unwrap();
        assert!(handle.join().is_err());
        assert!(tasks.submit(Path::new("project"), |_| ()).is_ok());
    }

    #[test]
    fn closing_cancels_running_tasks_and_refuses_new_ones() {
        let tasks = TaskManager::new();
        let (started, running) = mpsc::channel();
        let handle = tasks.submit(Path::new("project"), until_cancelled(started)).unwrap();
        running.recv().unwrap();

        tasks.close();

        assert_eq!(handle.join().unwrap(), "cancelled");
        assert_eq!(
            tasks.submit(Path::new("project"), |_| ()).err().unwrap().code,
            "tasks.closed"
        );
    }
}
