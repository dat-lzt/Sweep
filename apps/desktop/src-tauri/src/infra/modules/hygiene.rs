use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::{is_symlink, stable_item_id, symlink_target_exists};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::scanner::file_mtime_ms;

const SKIP_DIRS: &[&str] = &[".git", ".hg", ".svn", ".Trash", "node_modules"];

fn walk_hygiene(
    ctx: &ScanContext,
    dir: &Path,
    is_root: bool,
    seen: &mut HashSet<String>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    if ctx.cancel.load(Ordering::Relaxed) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut count = 0usize;
    let mut children = Vec::new();
    for entry in entries.flatten() {
        count += 1;
        children.push(entry.path());
    }

    if count == 0 && !is_root {
        let path_str = dir.to_string_lossy().to_string();
        if check_path(&ctx.guard, &path_str, ModuleId::Hygiene, false, true) == GuardDecision::Allowed
            && seen.insert(path_str.clone())
        {
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path_str.clone());
            reporter.record_item(0);
            reporter.tick("scanning", &path_str, false);
            out.push(ScanItem {
                id: stable_item_id(ModuleId::Hygiene, &path_str),
                module: ModuleId::Hygiene,
                category: "empty_dir".to_string(),
                name,
                path: path_str,
                size_bytes: 0,
                modified_ms: file_mtime_ms(dir),
                risk: RiskLevel::Safe,
                selected: false,
                is_dir: true,
                is_symlink: false,
                description_key: "desc.emptyDir".to_string(),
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
        return;
    }

    for child in children {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let path_str = child.to_string_lossy().to_string();
        if is_symlink(&child) {
            if !symlink_target_exists(&child)
                && check_path(&ctx.guard, &path_str, ModuleId::Hygiene, true, false)
                    == GuardDecision::Allowed
                && seen.insert(path_str.clone())
            {
                let name = child
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path_str.clone());
                reporter.record_item(0);
                reporter.tick("scanning", &path_str, false);
                out.push(ScanItem {
                    id: stable_item_id(ModuleId::Hygiene, &path_str),
                    module: ModuleId::Hygiene,
                    category: "broken_symlink".to_string(),
                    name,
                    path: path_str,
                    size_bytes: 0,
                    modified_ms: file_mtime_ms(&child),
                    risk: RiskLevel::Safe,
                    selected: false,
                    is_dir: false,
                    is_symlink: true,
                    description_key: "desc.brokenSymlink".to_string(),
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
            continue;
        }

        if child.is_dir() {
            if let Some(name) = child.file_name().and_then(|n| n.to_str()) {
                if SKIP_DIRS.contains(&name) {
                    continue;
                }
            }
            walk_hygiene(ctx, &child, false, seen, out, reporter);
        }
    }
}

pub fn scan_hygiene(ctx: &ScanContext, reporter: &mut ProgressReporter<'_>) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for root in &ctx.roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if root.is_dir() {
            reporter.tick("scanning", &root.to_string_lossy(), true);
            walk_hygiene(ctx, root, true, &mut seen, &mut out, reporter);
        }
    }
    out
}
