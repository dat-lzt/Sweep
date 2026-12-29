use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::rules::uninstall::{
    classify_orphan_residual, InstalledApp, ORPHAN_MIN_IDLE_DAYS,
};
use crate::domain::types::{MatchConfidence, ModuleId, OsKind, RiskLevel, ScanItem};
use crate::infra::fs_safe::{is_symlink, stable_item_id, symlink_target_exists};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::scanner::{dir_size_stats_no_follow, file_mtime_ms, file_size_stats};

const MS_PER_DAY: i64 = 86_400_000;

/// Scans ONLY orphaned leftovers belonging to uninstalled third-party apps.
/// Installed application bundles are managed exclusively by the Apps workbench (W8),
/// and Caches/Logs are intentionally excluded from orphan roots to avoid overlapping Junk.
pub fn scan_orphan_residuals(
    ctx: &ScanContext,
    installed_apps: &[InstalledApp],
    running_exe_paths: &[String],
    orphan_roots: &[PathBuf],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut seen_inodes = HashSet::new();
    let is_macos = ctx.guard.os_kind == OsKind::MacOs;

    for root in orphan_roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let root_name = root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        reporter.tick("scanning", &root.to_string_lossy(), true);

        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            if ctx.cancel.load(Ordering::Relaxed) {
                break;
            }
            let cand_path = entry.path();
            if is_symlink(&cand_path) {
                continue;
            }
            let Some(cand_name) = cand_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(confidence) = classify_orphan_residual(
                cand_name,
                &root_name,
                installed_apps,
                running_exe_paths,
                is_macos,
            ) else {
                continue;
            };

            let modified_ms = file_mtime_ms(&cand_path);
            let idle_days = if ctx.now_ms > modified_ms && modified_ms > 0 {
                ((ctx.now_ms - modified_ms) / MS_PER_DAY) as u64
            } else {
                0
            };
            if idle_days < ORPHAN_MIN_IDLE_DAYS {
                continue;
            }

            let path_str = cand_path.to_string_lossy().to_string();
            if check_path(
                &ctx.guard,
                &path_str,
                ModuleId::Uninstall,
                false,
                symlink_target_exists(&cand_path),
            ) != GuardDecision::Allowed
            {
                continue;
            }
            if !seen.insert(path_str.clone()) {
                continue;
            }

            let Ok(meta) = fs::symlink_metadata(&cand_path) else {
                continue;
            };
            let is_dir = meta.is_dir();
            // On macOS, only Preferences stores individual *.plist files; ignore loose files
            // (notes, .store, .db, .md, .data) inside Application Support / Containers / Saved State.
            if is_macos && !root_name.eq_ignore_ascii_case("preferences") && !is_dir {
                continue;
            }
            let mut visited = 0u64;
            let stats = if is_dir {
                dir_size_stats_no_follow(&cand_path, &ctx.cancel, &mut visited, &mut seen_inodes)
            } else {
                file_size_stats(&cand_path, &meta, &mut seen_inodes)
            };
            if stats.allocated_bytes == 0 {
                continue;
            }

            let (risk, desc_key) = match confidence {
                MatchConfidence::Exact => (RiskLevel::Caution, "desc.orphanResidualExact"),
                MatchConfidence::Fuzzy => (RiskLevel::Advanced, "desc.orphanResidualFuzzy"),
            };

            reporter.record_item(stats.allocated_bytes);
            reporter.tick("scanning", &path_str, false);

            out.push(ScanItem {
                id: stable_item_id(ModuleId::Uninstall, &path_str),
                module: ModuleId::Uninstall,
                category: "app_residual".to_string(),
                name: format!("{root_name} · {cand_name}"),
                path: path_str,
                size_bytes: stats.allocated_bytes,
                modified_ms,
                risk,
                selected: false,
                is_dir,
                is_symlink: false,
                description_key: desc_key.to_string(),
                app_name: None,
                bundle_id: (confidence == MatchConfidence::Exact).then(|| cand_name.to_string()),
                confidence: Some(confidence),
                group_id: None,
                is_keep_candidate: None,
                project_root: None,
                idle_days: Some(idle_days),
                logical_size_bytes: (stats.logical_bytes != stats.allocated_bytes)
                    .then_some(stats.logical_bytes),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use tempfile::TempDir;

    use crate::domain::path_guard::PathContext;
    use crate::domain::settings::SettingsV1;

    fn make_ctx(home: &Path, now_ms: i64) -> ScanContext {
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
            now_ms,
            running_procs: Vec::new(),
        }
    }

    fn write_file(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn emits_only_old_orphaned_residuals_and_never_installed_apps() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let app_support = home.join("Library/Application Support");
        let saved_state = home.join("Library/Saved Application State");

        // Orphaned third-party dir (fuzzy) + savedState (exact)
        write_file(&app_support.join("RemovedStudio/cache.bin"), b"old-data");
        write_file(
            &saved_state.join("com.removed.OldTool.savedState/data.data"),
            b"state-data",
        );
        // Installed app data (must NOT be emitted)
        write_file(&app_support.join("Notion/state.bin"), b"live-data");
        // Apple protected dir (must NOT be emitted)
        write_file(&app_support.join("com.apple.Safari/db"), b"apple-data");
        // Recently touched orphan (< 7 days old -> must NOT be emitted)
        let recent_dir = app_support.join("com.fresh.App");
        write_file(&recent_dir.join("data.bin"), b"fresh");

        // Compute `now_ms` 10 days after files were written for old dirs, then check recent via
        // using a `now_ms` where mtime is ~10 days ago for all except testing 0-day case separately.
        let file_mtime = file_mtime_ms(&app_support.join("RemovedStudio"));
        let installed = vec![InstalledApp {
            name: "Notion".into(),
            bundle_id: Some("notion.id".into()),
            install_path: "/Applications/Notion.app".into(),
            version: Some("3.0".into()),
        }];

        // With now_ms = file_mtime + 2 days, NOTHING passes ORPHAN_MIN_IDLE_DAYS (7).
        let fresh_ctx = make_ctx(&home, file_mtime + 2 * MS_PER_DAY);
        let mut cb = |_, _, _, _, _, _| {};
        let mut rep = ProgressReporter::new(ModuleId::Uninstall, &mut cb);
        let fresh_items = scan_orphan_residuals(
            &fresh_ctx,
            &installed,
            &[],
            &[app_support.clone(), saved_state.clone()],
            &mut rep,
        );
        assert!(fresh_items.is_empty());

        // With now_ms = file_mtime + 10 days, only orphaned items appear (all unselected, zero installed_app).
        let old_ctx = make_ctx(&home, file_mtime + 10 * MS_PER_DAY);
        let mut cb2 = |_, _, _, _, _, _| {};
        let mut rep2 = ProgressReporter::new(ModuleId::Uninstall, &mut cb2);
        let items = scan_orphan_residuals(
            &old_ctx,
            &installed,
            &[],
            &[app_support, saved_state],
            &mut rep2,
        );

        assert!(!items.iter().any(|i| i.category == "installed_app"));
        assert!(!items.iter().any(|i| i.path.contains("Notion")));
        assert!(!items.iter().any(|i| i.path.contains("com.apple.Safari")));

        let exact = items
            .iter()
            .find(|i| i.path.contains("com.removed.OldTool.savedState"))
            .expect("expected exact orphan savedState");
        assert_eq!(exact.risk, RiskLevel::Caution);
        assert_eq!(exact.confidence, Some(MatchConfidence::Exact));
        assert_eq!(exact.description_key, "desc.orphanResidualExact");
        assert!(!exact.selected);

        let fuzzy = items
            .iter()
            .find(|i| i.path.contains("RemovedStudio"))
            .expect("expected fuzzy orphan dir");
        assert_eq!(fuzzy.risk, RiskLevel::Advanced);
        assert_eq!(fuzzy.confidence, Some(MatchConfidence::Fuzzy));
        assert_eq!(fuzzy.description_key, "desc.orphanResidualFuzzy");
        assert!(!fuzzy.selected);
    }
}
