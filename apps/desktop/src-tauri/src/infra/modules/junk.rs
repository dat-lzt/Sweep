use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::rules::ai::MACOS_AI_CACHE_DIR_NAMES;
use crate::domain::rules::junk::{
    is_sensitive_browser_relpath, rule_for_category, BROWSER_CACHE_DIRS,
    BROWSER_CAUTION_CACHE_DIRS,
};
use crate::domain::rules::process_locks::match_locked_apps;
use crate::domain::types::{ModuleId, OsKind, RiskLevel, ScanItem};
use crate::infra::fs_safe::{
    dir_has_active_socket, is_symlink, stable_item_id, symlink_target_exists,
};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::platform::NamedLocation;
use crate::infra::scanner::{dir_size_stats_no_follow, file_mtime_ms, file_size_stats};

fn try_build_item(
    ctx: &ScanContext,
    path: &Path,
    category: &str,
    label_prefix: Option<&str>,
    seen: &mut HashSet<String>,
    seen_inodes: &mut HashSet<(u64, u64)>,
    reporter: &mut ProgressReporter<'_>,
) -> Option<ScanItem> {
    if ctx.cancel.load(Ordering::Relaxed) {
        return None;
    }
    let path_str = path.to_string_lossy().to_string();
    if is_sensitive_browser_relpath(&path_str) {
        return None;
    }
    let sym = is_symlink(path);
    let target_ok = symlink_target_exists(path);
    if check_path(&ctx.guard, &path_str, ModuleId::Junk, sym, target_ok) != GuardDecision::Allowed {
        return None;
    }
    if !seen.insert(path_str.clone()) {
        return None;
    }

    let meta = fs::symlink_metadata(path).ok()?;
    let is_dir = meta.is_dir();
    let mut visited = 0u64;
    let stats = if is_dir {
        dir_size_stats_no_follow(path, &ctx.cancel, &mut visited, seen_inodes)
    } else {
        file_size_stats(path, &meta, seen_inodes)
    };
    if stats.allocated_bytes == 0 {
        return None;
    }

    let rule = rule_for_category(category);
    let locked_by: Vec<String> = match_locked_apps(
        &path_str,
        &ctx.running_procs,
        ModuleId::Junk,
        ctx.guard.is_windows(),
    )
    .into_iter()
    .map(str::to_string)
    .collect();
    let has_socket = is_dir && !sym && dir_has_active_socket(path);
    let selected = rule.risk == RiskLevel::Safe && locked_by.is_empty() && !has_socket;
    let base_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path_str.clone());
    let name = match label_prefix {
        Some(prefix) => format!("{prefix} · {base_name}"),
        None => base_name,
    };

    reporter.record_item(stats.allocated_bytes);
    reporter.tick("scanning", &path_str, false);

    Some(ScanItem {
        id: stable_item_id(ModuleId::Junk, &path_str),
        module: ModuleId::Junk,
        category: rule.category.to_string(),
        name,
        path: path_str,
        size_bytes: stats.allocated_bytes,
        modified_ms: file_mtime_ms(path),
        risk: rule.risk,
        selected,
        is_dir,
        is_symlink: sym,
        description_key: rule.description_key.to_string(),
        app_name: None,
        bundle_id: None,
        confidence: None,
        group_id: None,
        is_keep_candidate: None,
        project_root: None,
        idle_days: None,
        logical_size_bytes: (stats.logical_bytes != stats.allocated_bytes)
            .then_some(stats.logical_bytes),
        locked_by,
        has_active_socket: has_socket.then_some(true),
        read_only: None,
        skip_reason_key: None,
    })
}

fn has_symlink_component(base: &Path, rel: &str) -> bool {
    let mut cur = base.to_path_buf();
    for comp in Path::new(rel).components() {
        cur.push(comp);
        if is_symlink(&cur) {
            return true;
        }
    }
    false
}

fn scan_browser_profile_dir(
    ctx: &ScanContext,
    profile_dir: &Path,
    label: &str,
    seen: &mut HashSet<String>,
    seen_inodes: &mut HashSet<(u64, u64)>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    for (category, dirs) in [
        ("browser_cache", BROWSER_CACHE_DIRS),
        ("browser_service_worker", BROWSER_CAUTION_CACHE_DIRS),
    ] {
        for rel in dirs {
            if ctx.cancel.load(Ordering::Relaxed) {
                return;
            }
            if has_symlink_component(profile_dir, rel) {
                continue;
            }
            let candidate = profile_dir.join(rel);
            if candidate.exists() {
                if let Some(item) = try_build_item(
                    ctx,
                    &candidate,
                    category,
                    Some(label),
                    seen,
                    seen_inodes,
                    reporter,
                ) {
                    out.push(item);
                }
            }
        }
    }
}

pub fn scan_locations(
    ctx: &ScanContext,
    locations: &[NamedLocation],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();

    // Process app_updater_cache entries before generic app_cache dirs so `.ShipIt`
    // directories are classified as Caution updater caches rather than Safe app caches.
    let ordered_locs = locations
        .iter()
        .filter(|loc| loc.category == "app_updater_cache")
        .chain(locations.iter().filter(|loc| loc.category != "app_updater_cache"));

    for loc in ordered_locs {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !loc.path.exists() {
            continue;
        }
        reporter.tick("scanning", &loc.path.to_string_lossy(), true);

        if loc.category == "app_updater_cache" {
            if let Some(mut item) = try_build_item(
                ctx,
                &loc.path,
                "app_updater_cache",
                None,
                &mut seen,
                &mut seen_inodes,
                reporter,
            ) {
                if !loc.label.is_empty() {
                    item.name = loc.label.clone();
                }
                out.push(item);
            }
            continue;
        }

        if loc.is_browser_profile_root {
            // Check direct cache dirs (when root itself is a profile) and 1-level child profiles.
            scan_browser_profile_dir(
                ctx,
                &loc.path,
                &loc.label,
                &mut seen,
                &mut seen_inodes,
                &mut out,
                reporter,
            );
            if let Ok(entries) = fs::read_dir(&loc.path) {
                for entry in entries.flatten() {
                    if ctx.cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let p = entry.path();
                    if p.is_dir() && !is_symlink(&p) {
                        let profile_name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        if profile_name == "Default"
                            || profile_name.starts_with("Profile ")
                            || profile_name.contains(".default")
                            || profile_name.ends_with(".default-release")
                        {
                            let label = format!("{} ({profile_name})", loc.label);
                            scan_browser_profile_dir(
                                ctx,
                                &p,
                                &label,
                                &mut seen,
                                &mut seen_inodes,
                                &mut out,
                                reporter,
                            );
                        }
                    }
                }
            }
            continue;
        }

        let Ok(entries) = fs::read_dir(&loc.path) else {
            continue;
        };
        for entry in entries.flatten() {
            if ctx.cancel.load(Ordering::Relaxed) {
                break;
            }
            let p = entry.path();
            // Avoid duplicating DiagnosticReports under both logs and crash_reports.
            if loc.category == "logs"
                && p.file_name().and_then(|n| n.to_str()) == Some("DiagnosticReports")
            {
                continue;
            }
            // Exclude macOS AI app cache dirs so they are only reported under ModuleId::Ai.
            if loc.category == "app_cache" && ctx.guard.os_kind == OsKind::MacOs {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if MACOS_AI_CACHE_DIR_NAMES
                        .iter()
                        .any(|excluded| excluded.eq_ignore_ascii_case(name))
                    {
                        continue;
                    }
                }
            }
            if let Some(item) = try_build_item(
                ctx,
                &p,
                loc.category,
                Some(&loc.label),
                &mut seen,
                &mut seen_inodes,
                reporter,
            ) {
                out.push(item);
            }
        }
    }

    // Append user-configured custom junk dirs (marked Caution, unchecked by default).
    for raw_dir in &ctx.settings.custom_junk_dirs {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let dir = Path::new(raw_dir);
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if ctx.cancel.load(Ordering::Relaxed) {
                    break;
                }
                let p = entry.path();
                if let Some(item) = try_build_item(
                    ctx,
                    &p,
                    "custom_junk",
                    None,
                    &mut seen,
                    &mut seen_inodes,
                    reporter,
                ) {
                    out.push(item);
                }
            }
        }
    }

    out.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use tempfile::TempDir;

    use crate::domain::path_guard::PathContext;
    use crate::domain::rules::process_locks::RunningProcessInfo;
    use crate::domain::settings::SettingsV1;

    fn make_ctx(home: &Path, running_procs: Vec<RunningProcessInfo>) -> ScanContext {
        ScanContext {
            cancel: Arc::new(AtomicBool::new(false)),
            guard: PathContext {
                os_kind: OsKind::MacOs,
                home_dir: home.to_string_lossy().to_string(),
                whitelist: Vec::new(),
            },
            settings: SettingsV1::default(),
            roots: Vec::new(),
            dev_roots: Vec::new(),
            now_ms: 1_700_000_000_000,
            running_procs,
        }
    }

    fn write_file(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn service_worker_cache_emits_caution_and_unchecked() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let chrome_root = home.join("Library/Application Support/Google/Chrome");
        let sw_file = chrome_root.join("Default/Service Worker/CacheStorage/entry.bin");
        write_file(&sw_file, b"offline-cache-data");

        let ctx = make_ctx(&home, Vec::new());
        let locs = vec![NamedLocation {
            category: "browser_cache",
            label: "Chrome".into(),
            path: chrome_root,
            is_browser_profile_root: true,
        }];
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Junk, &mut cb);
        let items = scan_locations(&ctx, &locs, &mut reporter);

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].category, "browser_service_worker");
        assert_eq!(items[0].risk, RiskLevel::Caution);
        assert!(!items[0].selected);
        assert_eq!(items[0].description_key, "desc.browserServiceWorker");
    }

    #[test]
    fn running_chrome_locks_cache_and_unchecks_safe_item() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let chrome_root = home.join("Library/Application Support/Google/Chrome");
        write_file(&chrome_root.join("Default/Cache/data.bin"), b"chrome-cache");

        let ctx = make_ctx(
            &home,
            vec![RunningProcessInfo {
                name: "Google Chrome".into(),
                exe_path: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into(),
            }],
        );
        let locs = vec![NamedLocation {
            category: "browser_cache",
            label: "Chrome".into(),
            path: chrome_root,
            is_browser_profile_root: true,
        }];
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Junk, &mut cb);
        let items = scan_locations(&ctx, &locs, &mut reporter);

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].risk, RiskLevel::Safe);
        assert_eq!(items[0].locked_by, vec!["Chrome"]);
        assert!(!items[0].selected);
    }

    #[test]
    fn app_updater_cache_emits_updater_dir_as_caution_and_unchecked() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let caches = home.join("Library/Caches");
        let shipit = caches.join("com.example.App.ShipIt");
        write_file(&shipit.join("update.zip"), b"updater-payload");

        let pending = home.join("Library/Application Support/ExampleApp/pending");
        write_file(&pending.join("installer.dmg"), b"dmg-payload");

        let ctx = make_ctx(&home, Vec::new());
        let locs = vec![
            NamedLocation {
                category: "app_cache",
                label: "User Caches".into(),
                path: caches,
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "app_updater_cache",
                label: "com.example.App.ShipIt".into(),
                path: shipit.clone(),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "app_updater_cache",
                label: "ExampleApp updater".into(),
                path: pending.clone(),
                is_browser_profile_root: false,
            },
        ];
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Junk, &mut cb);
        let items = scan_locations(&ctx, &locs, &mut reporter);

        assert_eq!(items.len(), 2);
        let shipit_item = items.iter().find(|i| i.path == shipit.to_string_lossy()).unwrap();
        assert_eq!(shipit_item.category, "app_updater_cache");
        assert_eq!(shipit_item.risk, RiskLevel::Caution);
        assert!(!shipit_item.selected);
        assert_eq!(shipit_item.name, "com.example.App.ShipIt");

        let pending_item = items.iter().find(|i| i.path == pending.to_string_lossy()).unwrap();
        assert_eq!(pending_item.category, "app_updater_cache");
        assert_eq!(pending_item.risk, RiskLevel::Caution);
        assert!(!pending_item.selected);
        assert_eq!(pending_item.name, "ExampleApp updater");
    }

    #[test]
    fn excludes_macos_ai_cache_dirs_from_app_cache_and_keeps_normal() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let caches = home.join("Library/Caches");
        for excluded in [
            "com.anthropic.claudefordesktop",
            "com.todesktop.230313mzl4w4u92",
            "dev.zed.Zed",
        ] {
            write_file(&caches.join(excluded).join("cache.bin"), b"ai-cache");
        }
        let normal = caches.join("com.example.normal");
        write_file(&normal.join("cache.bin"), b"normal-cache");

        let ctx = make_ctx(&home, Vec::new());
        let locs = vec![NamedLocation {
            category: "app_cache",
            label: "User Caches".into(),
            path: caches,
            is_browser_profile_root: false,
        }];
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Junk, &mut cb);
        let items = scan_locations(&ctx, &locs, &mut reporter);

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, normal.to_string_lossy());
        assert_eq!(items[0].category, "app_cache");
    }

    #[cfg(unix)]
    #[test]
    fn skips_browser_cache_with_symlink_intermediate_component() {
        use std::os::unix::fs::symlink;

        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let chrome_root = home.join("Library/Application Support/Google/Chrome");
        let profile_dir = chrome_root.join("Default");
        fs::create_dir_all(&profile_dir).unwrap();

        let external = tmp.path().join("external_sw");
        write_file(&external.join("CacheStorage/file.bin"), b"external-secret");
        symlink(&external, profile_dir.join("Service Worker")).unwrap();

        let ctx = make_ctx(&home, Vec::new());
        let locs = vec![NamedLocation {
            category: "browser_cache",
            label: "Chrome".into(),
            path: chrome_root,
            is_browser_profile_root: true,
        }];
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Junk, &mut cb);
        let items = scan_locations(&ctx, &locs, &mut reporter);

        assert!(items.is_empty(), "expected symlinked intermediate dir to be skipped, got {items:?}");
    }
}
