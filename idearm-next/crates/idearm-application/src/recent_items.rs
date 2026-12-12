//! The recently opened projects and files: most recent first, without repeats,
//! and at most twenty of each kind so files never push projects out.

use std::io;
use std::path::Path;

use idearm_domain::model::{RecentItem, RecentKind};
use idearm_domain::port::RecentItemsStore;

pub const LIMIT_PER_KIND: usize = 20;

/// The recent items as they are kept between sessions.
pub struct ManageRecentItems<'a> {
    store: &'a dyn RecentItemsStore,
}

impl<'a> ManageRecentItems<'a> {
    pub fn new(store: &'a dyn RecentItemsStore) -> Self {
        Self { store }
    }

    pub fn list(&self) -> io::Result<Vec<RecentItem>> {
        Ok(normalize(&self.store.load()?))
    }

    /// Remembers that `opened` was opened and returns the list after it. A history that cannot be read is
    /// started again, so one damaged file does not stop the list from working.
    pub fn add(&self, opened: RecentItem) -> io::Result<Vec<RecentItem>> {
        let items = remember(&self.store.load().unwrap_or_default(), opened);
        self.store.save(&items)?;
        Ok(items)
    }

    /// Remembers a file the editor opened: every one, inside a project or on its own, as the Java product does.
    /// A file of a project is named relative to it, and is kept by its place on disk.
    pub fn add_file(&self, project_root: Option<&Path>, path: &str) -> io::Result<Vec<RecentItem>> {
        let place = project_root.map_or_else(|| Path::new(path).to_path_buf(), |root| root.join(path));
        self.add(RecentItem::new(RecentKind::File, place))
    }

    /// The list without the items `exists` denies, which are also taken out of the history: a file that
    /// was renamed or deleted, a folder that is gone.
    pub fn list_existing(&self, exists: impl Fn(&RecentItem) -> bool) -> io::Result<Vec<RecentItem>> {
        let items = self.list()?;
        let kept: Vec<RecentItem> = items.iter().filter(|item| exists(item)).cloned().collect();
        if kept.len() != items.len() {
            self.store.save(&kept)?;
        }
        Ok(kept)
    }

    /// Forgets one item and returns the list after it. Nothing on disk is touched but the history.
    pub fn remove(&self, forgotten: &RecentItem) -> io::Result<Vec<RecentItem>> {
        let items: Vec<RecentItem> = self.list()?.into_iter().filter(|item| item != forgotten).collect();
        self.store.save(&items)?;
        Ok(items)
    }

    pub fn clear(&self) -> io::Result<()> {
        self.store.save(&[])
    }
}

/// The list without repeated items and cut to the limit of each kind, keeping its order.
pub fn normalize(items: &[RecentItem]) -> Vec<RecentItem> {
    let mut result: Vec<RecentItem> = Vec::new();
    for item in items {
        let same_kind = result.iter().filter(|other| other.kind() == item.kind()).count();
        if !result.contains(item) && same_kind < LIMIT_PER_KIND {
            result.push(item.clone());
        }
    }
    result
}

/// The list after opening `opened`, which moves to the front.
pub fn remember(items: &[RecentItem], opened: RecentItem) -> Vec<RecentItem> {
    let mut all = vec![opened];
    all.extend_from_slice(items);
    normalize(&all)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A store in memory; `None` stands for a history that cannot be read.
    struct MemoryStore(Mutex<Option<Vec<RecentItem>>>);

    impl RecentItemsStore for MemoryStore {
        fn load(&self) -> io::Result<Vec<RecentItem>> {
            self.0
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| io::Error::other("damaged"))
        }

        fn save(&self, items: &[RecentItem]) -> io::Result<()> {
            *self.0.lock().unwrap() = Some(items.to_vec());
            Ok(())
        }
    }

    #[test]
    fn opened_items_are_kept_most_recent_first_until_cleared() {
        let store = MemoryStore(Mutex::new(Some(Vec::new())));
        let recent = ManageRecentItems::new(&store);

        recent.add(file("one.asm")).unwrap();
        recent.add(RecentItem::new(RecentKind::Project, "project")).unwrap();
        let after = recent.add(file("one.asm")).unwrap();

        assert_eq!(
            after,
            [file("one.asm"), RecentItem::new(RecentKind::Project, "project")]
        );
        assert_eq!(recent.list().unwrap(), after);
        recent.clear().unwrap();
        assert_eq!(recent.list().unwrap(), []);
    }

    #[test]
    fn one_item_is_forgotten_by_its_kind_and_place_and_the_others_stay() {
        let project = RecentItem::new(RecentKind::Project, "work");
        let store = MemoryStore(Mutex::new(Some(vec![file("one.asm"), project.clone(), file("work")])));
        let recent = ManageRecentItems::new(&store);

        assert_eq!(recent.remove(&project).unwrap(), [file("one.asm"), file("work")]);
        // Forgetting what is not there changes nothing.
        assert_eq!(recent.remove(&project).unwrap(), [file("one.asm"), file("work")]);
        assert_eq!(recent.list().unwrap(), [file("one.asm"), file("work")]);
    }

    #[test]
    fn items_that_no_longer_exist_leave_the_list_and_the_history() {
        let store = MemoryStore(Mutex::new(Some(vec![file("kept.asm"), file("gone.asm")])));
        let recent = ManageRecentItems::new(&store);

        let listed = recent.list_existing(|item| item.path().ends_with("kept.asm")).unwrap();

        assert_eq!(listed, [file("kept.asm")]);
        assert_eq!(recent.list().unwrap(), [file("kept.asm")]);
    }

    #[test]
    fn a_damaged_history_is_reported_when_listed_and_replaced_when_something_is_opened() {
        let store = MemoryStore(Mutex::new(None));
        let recent = ManageRecentItems::new(&store);

        assert!(recent.list().is_err());
        assert_eq!(recent.add(file("one.asm")).unwrap(), [file("one.asm")]);
        assert_eq!(recent.list().unwrap(), [file("one.asm")]);
    }

    #[test]
    fn every_opened_file_is_remembered_whether_it_belongs_to_a_project_or_not() {
        let store = MemoryStore(Mutex::new(Some(Vec::new())));
        let recent = ManageRecentItems::new(&store);
        let project = Path::new("course").join("hello");

        recent.add(RecentItem::new(RecentKind::Project, &project)).unwrap();
        recent.add_file(Some(&project), "src/main.asm").unwrap();
        recent.add_file(Some(&project), "src/macros.inc").unwrap();
        let after = recent.add_file(None, "loose.asm").unwrap();

        let in_project = |name: &str| RecentItem::new(RecentKind::File, project.join("src").join(name));
        assert_eq!(
            after,
            [
                file("loose.asm"),
                in_project("macros.inc"),
                in_project("main.asm"),
                RecentItem::new(RecentKind::Project, &project)
            ]
        );
    }

    fn file(name: &str) -> RecentItem {
        RecentItem::new(RecentKind::File, name)
    }

    #[test]
    fn reopening_moves_the_item_to_the_front_without_duplicates() {
        let (first, second) = (file("one.asm"), file("two.asm"));
        assert_eq!(
            remember(&[second.clone(), first.clone()], first.clone()),
            [first, second]
        );
    }

    #[test]
    fn files_do_not_evict_projects() {
        let project = RecentItem::new(RecentKind::Project, "project");
        let mut items = vec![project.clone()];
        for index in 0..45 {
            items = remember(&items, file(&format!("{index}.asm")));
        }
        assert_eq!(items.len(), 21);
        assert_eq!(items[0].name(), "44.asm");
        assert!(items.contains(&project));
        assert!(!items.iter().any(|item| item.name() == "24.asm"));
    }

    #[test]
    fn normalization_deduplicates_equivalent_paths_and_preserves_newest_order() {
        let first = RecentItem::new(
            RecentKind::File,
            Path::new("project").join("src").join("..").join("main.asm"),
        );
        let same = RecentItem::new(RecentKind::File, Path::new("project").join("main.asm"));
        assert_eq!(normalize(&[first.clone(), same]), [first]);
    }
}
