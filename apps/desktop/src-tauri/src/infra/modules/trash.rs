use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::{is_symlink, stable_item_id, symlink_target_exists};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::scanner::{dir_size_no_follow, file_mtime_ms};

pub fn scan_dirs(
    ctx: &ScanContext,
    trash_dirs: &[PathBuf],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    for dir in trash_dirs {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if ctx.cancel.load(Ordering::Relaxed) {
                break;
            }
            let p = entry.path();
            let path_str = p.to_string_lossy().to_string();
            let sym = is_symlink(&p);
            let target_ok = symlink_target_exists(&p);
            // Allow listing direct children inside Trash even if Trash folder itself sits under $HOME.
            if check_path(&ctx.guard, &path_str, ModuleId::Trash, sym, target_ok) != GuardDecision::Allowed {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            let is_dir = meta.is_dir();
            let mut visited = 0u64;
            let size_bytes = if is_dir {
                dir_size_no_follow(&p, &ctx.cancel, &mut visited)
            } else {
                meta.len()
            };
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path_str.clone());
            reporter.record_item(size_bytes);
            reporter.tick("scanning", &path_str, false);
            out.push(ScanItem {
                id: stable_item_id(ModuleId::Trash, &path_str),
                module: ModuleId::Trash,
                category: "trash_item".to_string(),
                name,
                path: path_str,
                size_bytes,
                modified_ms: file_mtime_ms(&p),
                risk: RiskLevel::Caution,
                selected: false,
                is_dir,
                is_symlink: sym,
                description_key: "desc.trashItem".to_string(),
                app_name: None,
                bundle_id: None,
                confidence: None,
                group_id: None,
                is_keep_candidate: None,
                project_root: None,
                idle_days: None,
                logical_size_bytes: None,
                locked_by: Vec::new(),
                has_active_socket: None,
                read_only: None,
                skip_reason_key: None,
            });
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    out
}
