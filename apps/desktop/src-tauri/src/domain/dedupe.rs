use std::collections::HashSet;

use crate::domain::error::SweepError;
use crate::domain::types::{KeepStrategy, ScanItem};

fn path_depth(path: &str) -> usize {
    path.split(['/', '\\'])
        .filter(|seg| !seg.is_empty())
        .count()
}

/// Picks the index inside `items` to KEEP according to `strategy`.
/// Tie-breakers always prefer the shallower path, then lexicographically smallest path.
pub fn select_keep_index(items: &[&ScanItem], strategy: KeepStrategy) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let mut best_idx = 0usize;
    for (idx, item) in items.iter().enumerate().skip(1) {
        let best = items[best_idx];
        let better = match strategy {
            KeepStrategy::Oldest => item
                .modified_ms
                .cmp(&best.modified_ms)
                .then_with(|| path_depth(&item.path).cmp(&path_depth(&best.path)))
                .then_with(|| item.path.cmp(&best.path))
                .is_lt(),
            KeepStrategy::Newest => best
                .modified_ms
                .cmp(&item.modified_ms)
                .then_with(|| path_depth(&item.path).cmp(&path_depth(&best.path)))
                .then_with(|| item.path.cmp(&best.path))
                .is_lt(),
            KeepStrategy::Shallowest => path_depth(&item.path)
                .cmp(&path_depth(&best.path))
                .then_with(|| item.modified_ms.cmp(&best.modified_ms))
                .then_with(|| item.path.cmp(&best.path))
                .is_lt(),
        };
        if better {
            best_idx = idx;
        }
    }
    Some(best_idx)
}

/// Enforces that at least one copy in a duplicate group remains un-selected.
pub fn validate_group_selection(
    group_id: &str,
    group_item_ids: &[String],
    selected_ids: &HashSet<String>,
) -> Result<(), SweepError> {
    if group_item_ids.is_empty() {
        return Ok(());
    }
    let kept = group_item_ids.iter().any(|id| !selected_ids.contains(id));
    if !kept {
        return Err(SweepError::duplicate_keep_required(group_id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::error::ErrorCode;
    use crate::domain::types::{ModuleId, RiskLevel};

    fn make_item(id: &str, path: &str, mtime: i64) -> ScanItem {
        ScanItem {
            id: id.into(),
            module: ModuleId::Duplicates,
            category: "duplicates".into(),
            name: id.into(),
            path: path.into(),
            size_bytes: 1024,
            modified_ms: mtime,
            risk: RiskLevel::Caution,
            selected: false,
            is_dir: false,
            is_symlink: false,
            description_key: "desc.duplicate".into(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: Some("grp-1".into()),
            is_keep_candidate: None,
            project_root: None,
            idle_days: None,
            logical_size_bytes: None,
            locked_by: Vec::new(),
            has_active_socket: None,
            read_only: None,
            skip_reason_key: None,
        }
    }

    #[test]
    fn selects_keep_by_strategy() {
        let a = make_item("a", "/x/y/z/a.bin", 100);
        let b = make_item("b", "/x/b.bin", 200);
        let c = make_item("c", "/x/y/c.bin", 300);
        let list = vec![&a, &b, &c];

        assert_eq!(select_keep_index(&list, KeepStrategy::Oldest), Some(0));
        assert_eq!(select_keep_index(&list, KeepStrategy::Newest), Some(2));
        assert_eq!(select_keep_index(&list, KeepStrategy::Shallowest), Some(1));
    }

    #[test]
    fn rejects_deleting_every_copy_in_group() {
        let ids = vec!["1".to_string(), "2".to_string()];
        let all_selected: HashSet<String> = ids.iter().cloned().collect();
        let err = validate_group_selection("grp-1", &ids, &all_selected).unwrap_err();
        assert_eq!(err.code, ErrorCode::DuplicateKeepRequired);

        let one_selected: HashSet<String> = ["1".to_string()].into_iter().collect();
        assert!(validate_group_selection("grp-1", &ids, &one_selected).is_ok());
    }
}
