use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::port::BuildWorkspace;

/// Removes the generated folders of a project. It shares the build lock, so Clean
/// cannot remove an active build's output.
pub struct CleanProject<'a> {
    workspace: &'a dyn BuildWorkspace,
}

impl<'a> CleanProject<'a> {
    pub fn new(workspace: &'a dyn BuildWorkspace) -> Self {
        Self { workspace }
    }

    pub fn execute(&self, root: &Path) -> Result<(), CodedError> {
        let _lock = self.workspace.lock(root)?;
        self.workspace.clean(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeWorkspace;

    #[test]
    fn invokes_clean_on_workspace_under_lock() {
        let workspace = FakeWorkspace::default();
        CleanProject::new(&workspace).execute(Path::new("my-project")).unwrap();
        assert_eq!(workspace.journal(), ["lock", "clean", "unlock"]);
    }
}
