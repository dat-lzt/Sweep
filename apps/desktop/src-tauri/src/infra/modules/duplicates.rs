use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::domain::dedupe::select_keep_index;
use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::stable_item_id;
use crate::infra::hasher::{find_duplicate_groups, CandidateFile};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::scanner::walk_files_no_follow;

pub fn scan_duplicates(ctx: &ScanContext, reporter: &mut ProgressReporter<'_>) -> Vec<ScanItem> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();

    for root in &ctx.roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !root.is_dir() {
            continue;
        }
        reporter.tick("indexing", &root.to_string_lossy(), true);
        walk_files_no_follow(root, &ctx.cancel, |path, size_bytes, modified_ms| {
            let path_str = path.to_string_lossy().to_string();
            reporter.tick("indexing", &path_str, false);
            if size_bytes == 0 {
                return;
            }
            if check_path(&ctx.guard, &path_str, ModuleId::Duplicates, false, true)
                != GuardDecision::Allowed
            {
                return;
            }
            if !seen.insert(path_str.clone()) {
                return;
            }
            candidates.push(CandidateFile {
                path: path.to_path_buf(),
                size_bytes,
                modified_ms,
            });
        });
    }

    if ctx.cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }

    let groups = find_duplicate_groups(candidates, &ctx.cancel, |p| {
        reporter.tick("hashing", &p.to_string_lossy(), false);
    });

    let mut out = Vec::new();
    for group in groups {
        let mut group_items: Vec<ScanItem> = group
            .files
            .into_iter()
            .map(|f| {
                let path_str = f.path.to_string_lossy().to_string();
                let name = f
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path_str.clone());
                ScanItem {
                    id: stable_item_id(ModuleId::Duplicates, &path_str),
                    module: ModuleId::Duplicates,
                    category: "duplicate_file".to_string(),
                    name,
                    path: path_str,
                    size_bytes: f.size_bytes,
                    modified_ms: f.modified_ms,
                    risk: RiskLevel::Caution,
                    selected: false,
                    is_dir: false,
                    is_symlink: false,
                    description_key: "desc.duplicate".to_string(),
                    app_name: None,
                    bundle_id: None,
                    confidence: None,
                    group_id: Some(group.group_id.clone()),
                    is_keep_candidate: Some(false),
                    project_root: None,
                    idle_days: None,
                    logical_size_bytes: None,
                    locked_by: Vec::new(),
                    has_active_socket: None,
                    read_only: None,
                    skip_reason_key: None,
                }
            })
            .collect();

        let refs: Vec<&ScanItem> = group_items.iter().collect();
        let keep_idx = select_keep_index(&refs, ctx.settings.default_keep_strategy).unwrap_or(0);
        for (idx, item) in group_items.iter_mut().enumerate() {
            let is_keep = idx == keep_idx;
            item.is_keep_candidate = Some(is_keep);
            // Duplicate items remain unchecked by default so Caution items are opt-in.
            item.selected = false;
            reporter.record_item(if is_keep { 0 } else { item.size_bytes });
        }
        out.extend(group_items);
    }

    out
}
