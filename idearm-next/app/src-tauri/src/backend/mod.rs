//! What the commands do, without Tauri: the composed services, the tasks and terminals that run, and the
//! mapping between the domain and the wire types. No domain logic lives here.
//!
//! Nothing under this module may name `tauri`. `tests/backend.rs` compiles these files on their own,
//! because on Windows a test program that links Tauri's dialogs does not start without the manifest of
//! the application.

pub mod composition;
mod editor;
mod knowledge;
mod project;
mod run_file;
mod session_log;
mod setup;
mod tasks;
mod terminal;
mod tools;
pub mod wire;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use idearm_domain::model::Project;
use idearm_domain::port::FileWatch;
use idearm_language::index::ProjectSymbolIndex;

use composition::Composition;

/// What the commands share: the composed services, the tasks and terminals, and what is known of each project.
pub struct Backend {
    services: Composition,
    tasks: tasks::Tasks,
    terminals: terminal::Terminals,
    /// The symbols of each project a document was asked about, by project root.
    symbols: Mutex<HashMap<String, Arc<Mutex<ProjectSymbolIndex>>>>,
    /// The description of each project as it was last read or written in this session, by project root:
    /// what Project Properties falls back on when `idearm.toml` cannot be read any more (ADR-023).
    descriptions: Mutex<HashMap<PathBuf, Project>>,
    /// The mirrors of the implicit projects used in this session, to tell their paths from the user's folders.
    mirrors: run_file::Mirrors,
    /// Follows the changes on disk of the open project; dropping it stops.
    watch: Mutex<Option<Box<dyn FileWatch>>>,
}

impl Backend {
    pub fn new(services: Composition) -> Self {
        Self {
            services,
            tasks: tasks::Tasks::default(),
            terminals: terminal::Terminals::default(),
            symbols: Mutex::default(),
            descriptions: Mutex::default(),
            mirrors: run_file::Mirrors::default(),
            watch: Mutex::default(),
        }
    }
}

/// The value behind a lock, also after a thread panicked while it held it.
fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
