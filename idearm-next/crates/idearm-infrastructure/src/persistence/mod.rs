//! Where projects, breakpoints, the recent history and the last session are kept on disk.

mod breakpoints;
mod implicit_choices;
mod project_toml;
mod recent_items;
mod session;
mod session_log;

pub use breakpoints::FileBreakpointStore;
pub use implicit_choices::FileImplicitChoiceStore;
pub use project_toml::{CURRENT_SCHEMA, TomlProjectRepository};
pub use recent_items::FileRecentItemsStore;
pub use session::{FileSessionStore, FileWindowBackgroundStore, FileWindowPlacementStore, parse_color};
pub use session_log::FileSessionLog;
