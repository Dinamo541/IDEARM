//! The recently opened projects and files: most recent first, without repeats,
//! and at most twenty of each kind so files never push projects out.

use idearm_domain::model::RecentItem;

pub const LIMIT_PER_KIND: usize = 20;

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
    use std::path::Path;

    use super::*;
    use idearm_domain::model::RecentKind;

    fn file(name: &str) -> RecentItem {
        RecentItem::new(RecentKind::File, name)
    }

    #[test]
    fn reopening_moves_the_item_to_the_front_without_duplicates() {
        let (first, second) = (file("one.asm"), file("two.asm"));
        assert_eq!(remember(&[second.clone(), first.clone()], first.clone()), [first, second]);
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
        let first = RecentItem::new(RecentKind::File, Path::new("project").join("src").join("..").join("main.asm"));
        let same = RecentItem::new(RecentKind::File, Path::new("project").join("main.asm"));
        assert_eq!(normalize(&[first.clone(), same]), [first]);
    }
}
