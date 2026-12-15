//! The Tool Doctor: the tools this machine offers and the folders the user registers.

use std::path::Path;

use idearm_contract::{CommandError, ToolStatus};
use idearm_domain::port::ToolRegistry;

use super::{Backend, wire};

impl Backend {
    /// Every tool the build would use, by role. It reads the registry the build reads, so it never names
    /// a tool the build would not pick.
    pub fn list_tools(&self) -> Vec<ToolStatus> {
        self.services
            .tools
            .all()
            .iter()
            .map(|(role, tool)| wire::tool_status(role, tool))
            .collect()
    }

    /// Detects again and reloads the registered tools. Returns the list after it.
    pub fn rescan_tools(&self) -> Vec<ToolStatus> {
        self.services.tools.refresh();
        self.list_tools()
    }

    /// Registers the tools found in a folder the user picked, and its subfolders. Returns what was
    /// registered, each under its own id; nothing when the folder holds no known tool.
    pub fn add_tools_folder(&self, folder: &str) -> Result<Vec<ToolStatus>, CommandError> {
        let added = self
            .services
            .tools
            .register_folder(Path::new(folder))
            .map_err(wire::error)?;
        Ok(added
            .iter()
            .map(|tool| wire::tool_status(&tool.tool_id, tool))
            .collect())
    }
}
