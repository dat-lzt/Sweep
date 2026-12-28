use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::stable_item_id;
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::scanner::{days_since, walk_files_no_follow};

pub fn scan_large(ctx: &ScanContext, reporter: &mut ProgressReporter<'_>) -> Vec<ScanItem> {
    let min_bytes = ctx.settings.large_file_min_mb.saturating_mul(1024 * 1024);
    let min_days = ctx.settings.old_file_min_days;
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for root in &ctx.roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !root.is_dir() {
            continue;
        }
        reporter.tick("scanning", &root.to_string_lossy(), true);
        walk_files_no_follow(root, &ctx.cancel, |path, size_bytes, modified_ms| {
            let path_str = path.to_string_lossy().to_string();
            reporter.tick("scanning", &path_str, false);
            if size_bytes < min_bytes {
                return;
            }
            let idle = days_since(modified_ms, ctx.now_ms);
            if check_path(&ctx.guard, &path_str, ModuleId::Large, false, true) != GuardDecision::Allowed {
                return;
            }
            if !seen.insert(path_str.clone()) {
                return;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path_str.clone());
            reporter.record_item(size_bytes);
            out.push(ScanItem {
                id: stable_item_id(ModuleId::Large, &path_str),
                module: ModuleId::Large,
                category: if idle >= min_days && min_days > 0 {
                    "old_large_file".to_string()
                } else {
                    "large_file".to_string()
                },
                name,
                path: path_str,
                size_bytes,
                modified_ms,
                risk: RiskLevel::Caution,
                selected: false,
                is_dir: false,
                is_symlink: false,
                description_key: "desc.largeFile".to_string(),
                app_name: None,
                bundle_id: None,
                confidence: None,
                group_id: None,
                is_keep_candidate: None,
                project_root: None,
                idle_days: Some(idle),
                logical_size_bytes: None,
                locked_by: Vec::new(),
                has_active_socket: None,
                read_only: None,
                skip_reason_key: None,
            });
        });
    }

    out.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    out
}
