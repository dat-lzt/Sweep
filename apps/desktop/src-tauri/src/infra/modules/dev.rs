use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::rules::dev::match_dev_artifact;
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::{is_symlink, stable_item_id, symlink_target_exists};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::platform::NamedLocation;
use crate::infra::scanner::{days_since, dir_size_no_follow, file_mtime_ms};

const MAX_DEV_DEPTH: usize = 5;

fn walk_dev_root(
    ctx: &ScanContext,
    dir: &Path,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    if depth > MAX_DEV_DEPTH || ctx.cancel.load(Ordering::Relaxed) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    let mut children = Vec::new();
    let mut sibling_file_names = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            sibling_file_names.push(name.to_string());
        }
        children.push(p);
    }
    let sibling_refs: Vec<&str> = sibling_file_names.iter().map(|s| s.as_str()).collect();

    for child in children {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let sym = is_symlink(&child);
        if sym || !child.is_dir() {
            continue;
        }
        let Some(name) = child.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == ".git" || name == ".hg" || name == ".svn" {
            continue;
        }

        if let Some(rule) = match_dev_artifact(name, &sibling_refs) {
            let path_str = child.to_string_lossy().to_string();
            if check_path(
                &ctx.guard,
                &path_str,
                ModuleId::Dev,
                false,
                symlink_target_exists(&child),
            ) != GuardDecision::Allowed
            {
                continue;
            }
            if !seen.insert(path_str.clone()) {
                continue;
            }
            let mut visited = 0u64;
            let size_bytes = dir_size_no_follow(&child, &ctx.cancel, &mut visited);
            if size_bytes == 0 {
                continue;
            }
            let mtime = file_mtime_ms(&child);
            let idle = days_since(mtime, ctx.now_ms);
            let proj_root = dir.to_string_lossy().to_string();
            let proj_name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| proj_root.clone());

            reporter.record_item(size_bytes);
            reporter.tick("scanning", &path_str, false);

            out.push(ScanItem {
                id: stable_item_id(ModuleId::Dev, &path_str),
                module: ModuleId::Dev,
                category: rule.category.to_string(),
                name: format!("{proj_name} / {name}"),
                path: path_str,
                size_bytes,
                modified_ms: mtime,
                risk: rule.risk,
                selected: false,
                is_dir: true,
                is_symlink: false,
                description_key: rule.description_key.to_string(),
                app_name: None,
                bundle_id: None,
                confidence: None,
                group_id: None,
                is_keep_candidate: None,
                project_root: Some(proj_root),
                idle_days: Some(idle),
            });
            // Do not descend into matched build artifact folders (e.g., nested node_modules).
            continue;
        }

        walk_dev_root(ctx, &child, depth + 1, seen, out, reporter);
    }
}

pub fn scan_dev(
    ctx: &ScanContext,
    cache_locations: &[NamedLocation],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for loc in cache_locations {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !loc.path.exists() {
            continue;
        }
        let path_str = loc.path.to_string_lossy().to_string();
        let sym = is_symlink(&loc.path);
        if check_path(
            &ctx.guard,
            &path_str,
            ModuleId::Dev,
            sym,
            symlink_target_exists(&loc.path),
        ) != GuardDecision::Allowed
        {
            continue;
        }
        if !seen.insert(path_str.clone()) {
            continue;
        }
        let mut visited = 0u64;
        let size_bytes = dir_size_no_follow(&loc.path, &ctx.cancel, &mut visited);
        if size_bytes == 0 {
            continue;
        }
        let mtime = file_mtime_ms(&loc.path);
        reporter.record_item(size_bytes);
        reporter.tick("scanning", &path_str, false);
        out.push(ScanItem {
            id: stable_item_id(ModuleId::Dev, &path_str),
            module: ModuleId::Dev,
            category: "dev_cache".to_string(),
            name: loc.label.clone(),
            path: path_str,
            size_bytes,
            modified_ms: mtime,
            risk: RiskLevel::Safe,
            selected: false,
            is_dir: loc.path.is_dir(),
            is_symlink: sym,
            description_key: "desc.devCache".to_string(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: None,
            is_keep_candidate: None,
            project_root: None,
            idle_days: Some(days_since(mtime, ctx.now_ms)),
        });
    }

    for root in &ctx.dev_roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if root.is_dir() {
            reporter.tick("scanning", &root.to_string_lossy(), true);
            walk_dev_root(ctx, root, 0, &mut seen, &mut out, reporter);
        }
    }

    out.sort_by(|a, b| {
        b.idle_days
            .unwrap_or(0)
            .cmp(&a.idle_days.unwrap_or(0))
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });
    out
}
