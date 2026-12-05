//! Reports changes anywhere under a project folder, coalescing bursts such as a
//! build into one notification.
//!
//! On Windows the watch is a single recursive one on the project folder. Watching
//! each subfolder separately would hold a handle on it, and a folder deleted while
//! watched stays "pending delete" until the handle closes: the build, which
//! deletes and immediately recreates `build/debug`, would then fail.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use idearm_domain::files::absolute_normalized;
use idearm_domain::port::FileWatch;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Changes closer together than this are reported once.
const QUIET: Duration = Duration::from_millis(250);

pub(crate) struct ProjectTreeWatcher {
    closed: Arc<AtomicBool>,
    /// Dropping it stops the watch and ends the notifying thread.
    _watcher: RecommendedWatcher,
}

impl FileWatch for ProjectTreeWatcher {}

impl Drop for ProjectTreeWatcher {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

impl ProjectTreeWatcher {
    pub(crate) fn start(root: &Path, on_change: Box<dyn Fn() + Send + Sync>) -> notify::Result<Self> {
        let root = absolute_normalized(root);
        let (sender, events) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |event| {
            let _ = sender.send(event);
        })?;
        watcher.watch(&root, RecursiveMode::Recursive)?;

        let closed = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&closed);
        // Git's object store changes on every commit and fetch and holds nothing a person browses;
        // everything else, hidden folders included, is shown by the explorer and therefore watched.
        let ignored = root.join(".git").join("objects");
        thread::Builder::new()
            .name("idearm-project-watcher".into())
            .spawn(move || {
                notify_changes(&events, &ignored, &stop, on_change.as_ref());
            })?;
        Ok(Self {
            closed,
            _watcher: watcher,
        })
    }
}

fn notify_changes(events: &Receiver<notify::Result<Event>>, ignored: &Path, closed: &AtomicBool, on_change: &dyn Fn()) {
    // The loop ends when the watcher, which owns the sending side, is dropped.
    while let Ok(first) = events.recv() {
        let mut changed = is_change(&first, ignored);
        while let Ok(next) = events.recv_timeout(QUIET) {
            changed |= is_change(&next, ignored);
        }
        if changed && !closed.load(Ordering::SeqCst) {
            on_change();
        }
    }
}

/// A failed or overflowed watch counts as a change: something may have been missed.
fn is_change(event: &notify::Result<Event>, ignored: &Path) -> bool {
    match event {
        Ok(event) if matches!(event.kind, EventKind::Access(_)) => false,
        Ok(event) => event.paths.is_empty() || event.paths.iter().any(|path| !path.starts_with(ignored)),
        Err(_) => true,
    }
}
