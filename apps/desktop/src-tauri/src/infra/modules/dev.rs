use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, is_cloud_sync_path, GuardDecision};
use crate::domain::rules::dev::{dev_cache_desc_key, match_dev_artifact};
use crate::domain::rules::process_locks::match_locked_apps;
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::{
    dir_has_active_socket, is_symlink, stable_item_id, symlink_target_exists,
};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::platform::NamedLocation;
use crate::infra::scanner::{days_since, dir_size_stats_no_follow, file_mtime_ms, file_size_stats};

const MAX_DEV_DEPTH: usize = 7;

fn locked_dev_apps(ctx: &ScanContext, path_str: &str) -> Vec<String> {
    match_locked_apps(
        path_str,
        &ctx.running_procs,
        ModuleId::Dev,
        ctx.guard.is_windows(),
    )
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn walk_dev_root(
    ctx: &ScanContext,
    dir: &Path,
    depth: usize,
    seen: &mut HashSet<String>,
    seen_inodes: &mut HashSet<(u64, u64)>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    if depth >= MAX_DEV_DEPTH || ctx.cancel.load(Ordering::Relaxed) {
        return;
    }
    if is_cloud_sync_path(&ctx.guard, &dir.to_string_lossy()) {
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
            if is_cloud_sync_path(&ctx.guard, &path_str) {
                continue;
            }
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
            let stats = dir_size_stats_no_follow(&child, &ctx.cancel, &mut visited, seen_inodes);
            if stats.allocated_bytes == 0 {
                continue;
            }
            let locked_by = locked_dev_apps(ctx, &path_str);
            let has_socket = dir_has_active_socket(&child);
            let mtime = file_mtime_ms(&child);
            let idle = days_since(mtime, ctx.now_ms);
            let proj_root = dir.to_string_lossy().to_string();
            let proj_name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| proj_root.clone());

            reporter.record_item(stats.allocated_bytes);
            reporter.tick("scanning", &path_str, false);

            out.push(ScanItem {
                id: stable_item_id(ModuleId::Dev, &path_str),
                module: ModuleId::Dev,
                category: rule.category.to_string(),
                name: format!("{proj_name} / {name}"),
                path: path_str,
                size_bytes: stats.allocated_bytes,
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
                logical_size_bytes: (stats.logical_bytes != stats.allocated_bytes)
                    .then_some(stats.logical_bytes),
                locked_by,
                has_active_socket: has_socket.then_some(true),
                read_only: None,
                skip_reason_key: None,
            });
            // Do not descend into matched build artifact folders (e.g., nested node_modules).
            continue;
        }

        walk_dev_root(ctx, &child, depth + 1, seen, seen_inodes, out, reporter);
    }
}

pub fn scan_dev(
    ctx: &ScanContext,
    cache_locations: &[NamedLocation],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    scan_dev_with_toolchains(ctx, cache_locations, &[], reporter)
}

pub fn scan_dev_with_toolchains(
    ctx: &ScanContext,
    cache_locations: &[NamedLocation],
    rustup_toolchains: &[(String, PathBuf, bool)],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();

    for loc in cache_locations {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !loc.path.exists() {
            continue;
        }
        let path_str = loc.path.to_string_lossy().to_string();
        if is_cloud_sync_path(&ctx.guard, &path_str) {
            continue;
        }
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
        let Ok(meta) = fs::symlink_metadata(&loc.path) else {
            continue;
        };
        let is_dir = meta.is_dir();
        let mut visited = 0u64;
        let stats = if is_dir {
            dir_size_stats_no_follow(&loc.path, &ctx.cancel, &mut visited, &mut seen_inodes)
        } else {
            file_size_stats(&loc.path, &meta, &mut seen_inodes)
        };
        if stats.allocated_bytes == 0 {
            continue;
        }
        let locked_by = locked_dev_apps(ctx, &path_str);
        let has_socket = is_dir && !sym && dir_has_active_socket(&loc.path);
        let risk = if loc.label == "CoreSimulator caches" {
            RiskLevel::Caution
        } else {
            RiskLevel::Safe
        };
        let mtime = file_mtime_ms(&loc.path);
        reporter.record_item(stats.allocated_bytes);
        reporter.tick("scanning", &path_str, false);
        out.push(ScanItem {
            id: stable_item_id(ModuleId::Dev, &path_str),
            module: ModuleId::Dev,
            category: "dev_cache".to_string(),
            name: loc.label.clone(),
            path: path_str,
            size_bytes: stats.allocated_bytes,
            modified_ms: mtime,
            risk,
            selected: false,
            is_dir,
            is_symlink: sym,
            description_key: dev_cache_desc_key(&loc.label).to_string(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: None,
            is_keep_candidate: None,
            project_root: None,
            idle_days: Some(days_since(mtime, ctx.now_ms)),
            logical_size_bytes: (stats.logical_bytes != stats.allocated_bytes)
                .then_some(stats.logical_bytes),
            locked_by,
            has_active_socket: has_socket.then_some(true),
            read_only: None,
            skip_reason_key: None,
        });
    }

    for (name, tc_path, is_default) in rustup_toolchains {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if *is_default || !tc_path.exists() {
            continue;
        }
        let sym = is_symlink(tc_path);
        if sym || !tc_path.is_dir() {
            continue;
        }
        let path_str = tc_path.to_string_lossy().to_string();
        if is_cloud_sync_path(&ctx.guard, &path_str) {
            continue;
        }
        if check_path(
            &ctx.guard,
            &path_str,
            ModuleId::Dev,
            false,
            symlink_target_exists(tc_path),
        ) != GuardDecision::Allowed
        {
            continue;
        }
        if !seen.insert(path_str.clone()) {
            continue;
        }
        let mut visited = 0u64;
        let stats = dir_size_stats_no_follow(tc_path, &ctx.cancel, &mut visited, &mut seen_inodes);
        if stats.allocated_bytes == 0 {
            continue;
        }
        let locked_by = locked_dev_apps(ctx, &path_str);
        let has_socket = dir_has_active_socket(tc_path);
        let mtime = file_mtime_ms(tc_path);
        reporter.record_item(stats.allocated_bytes);
        reporter.tick("scanning", &path_str, false);
        out.push(ScanItem {
            id: stable_item_id(ModuleId::Dev, &path_str),
            module: ModuleId::Dev,
            category: "dev_toolchain".to_string(),
            name: format!("rustup / {name}"),
            path: path_str,
            size_bytes: stats.allocated_bytes,
            modified_ms: mtime,
            risk: RiskLevel::Advanced,
            selected: false,
            is_dir: true,
            is_symlink: false,
            description_key: "desc.devRustupToolchain".to_string(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: None,
            is_keep_candidate: None,
            project_root: None,
            idle_days: Some(days_since(mtime, ctx.now_ms)),
            logical_size_bytes: (stats.logical_bytes != stats.allocated_bytes)
                .then_some(stats.logical_bytes),
            locked_by,
            has_active_socket: has_socket.then_some(true),
            read_only: Some(true),
            skip_reason_key: None,
        });
    }

    for root in &ctx.dev_roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if root.is_dir() {
            reporter.tick("scanning", &root.to_string_lossy(), true);
            walk_dev_root(ctx, root, 0, &mut seen, &mut seen_inodes, &mut out, reporter);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use tempfile::TempDir;

    use crate::domain::path_guard::PathContext;
    use crate::domain::rules::process_locks::RunningProcessInfo;
    use crate::domain::settings::SettingsV1;
    use crate::domain::types::OsKind;

    fn make_ctx(home: &Path, dev_roots: Vec<PathBuf>, running_procs: Vec<RunningProcessInfo>) -> ScanContext {
        ScanContext {
            cancel: Arc::new(AtomicBool::new(false)),
            guard: PathContext {
                os_kind: OsKind::MacOs,
                home_dir: home.to_string_lossy().to_string(),
                whitelist: Vec::new(),
            },
            settings: SettingsV1::default(),
            roots: Vec::new(),
            dev_roots,
            now_ms: 1_700_000_000_000,
            running_procs,
        }
    }

    fn write_file(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn walks_depth_7_and_stops_before_depth_8() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let root = tmp.path().join("dev");

        let d7_proj = root.join("a/b/c/d/e/f");
        write_file(&d7_proj.join("package.json"), b"{}");
        write_file(&d7_proj.join("node_modules/pkg/index.js"), b"export const x = 1;");

        let d8_proj = root.join("a/b/c/d/e/f/g");
        write_file(&d8_proj.join("package.json"), b"{}");
        write_file(&d8_proj.join("node_modules/pkg/index.js"), b"export const y = 2;");

        let ctx = make_ctx(&home, vec![root], Vec::new());
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Dev, &mut cb);
        let items = scan_dev(&ctx, &[], &mut reporter);

        let d7_expected = d7_proj
            .join("node_modules")
            .to_string_lossy()
            .replace('\\', "/");
        let d8_expected = d8_proj
            .join("node_modules")
            .to_string_lossy()
            .replace('\\', "/");
        assert!(
            items.iter().any(|i| i.path.replace('\\', "/") == d7_expected),
            "depth 7 artifact should be discovered: {items:?}"
        );
        assert!(
            !items.iter().any(|i| i.path.replace('\\', "/") == d8_expected),
            "depth 8 artifact should NOT be discovered: {items:?}"
        );
    }

    #[test]
    fn prunes_cloud_sync_dropbox_subtrees() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let dropbox_proj = home.join("Dropbox/my-app");
        write_file(&dropbox_proj.join("package.json"), b"{}");
        write_file(&dropbox_proj.join("node_modules/pkg/index.js"), b"cloud");

        let local_proj = home.join("Projects/my-app");
        write_file(&local_proj.join("package.json"), b"{}");
        write_file(&local_proj.join("node_modules/pkg/index.js"), b"local");

        let ctx = make_ctx(&home, vec![home.join("Dropbox"), home.join("Projects")], Vec::new());
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Dev, &mut cb);
        let items = scan_dev(&ctx, &[], &mut reporter);

        assert!(items
            .iter()
            .any(|i| i.path.replace('\\', "/").contains("Projects/my-app/node_modules")));
        assert!(!items
            .iter()
            .any(|i| i.path.replace('\\', "/").contains("Dropbox/")));
    }

    #[test]
    fn emits_non_default_rustup_toolchain_as_readonly_advanced_and_skips_default() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let stable = home.join(".rustup/toolchains/stable-aarch64-apple-darwin");
        let nightly = home.join(".rustup/toolchains/nightly-aarch64-apple-darwin");
        write_file(&stable.join("bin/rustc"), b"stable-bin");
        write_file(&nightly.join("bin/rustc"), b"nightly-bin");

        let toolchains = vec![
            ("stable-aarch64-apple-darwin".to_string(), stable, true),
            ("nightly-aarch64-apple-darwin".to_string(), nightly.clone(), false),
        ];

        let ctx = make_ctx(&home, Vec::new(), Vec::new());
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Dev, &mut cb);
        let items = scan_dev_with_toolchains(&ctx, &[], &toolchains, &mut reporter);

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].category, "dev_toolchain");
        assert_eq!(items[0].name, "rustup / nightly-aarch64-apple-darwin");
        assert_eq!(items[0].path, nightly.to_string_lossy());
        assert_eq!(items[0].risk, RiskLevel::Advanced);
        assert_eq!(items[0].read_only, Some(true));
        assert!(!items[0].selected);
        assert_eq!(items[0].description_key, "desc.devRustupToolchain");
    }
}
