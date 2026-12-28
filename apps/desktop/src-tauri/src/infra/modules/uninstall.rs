use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::rules::uninstall::{match_residual_confidence, InstalledApp};
use crate::domain::types::{MatchConfidence, ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::{is_symlink, stable_item_id, symlink_target_exists};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::scanner::{dir_size_no_follow, file_mtime_ms};

pub fn scan_uninstall(
    ctx: &ScanContext,
    apps: &[InstalledApp],
    residual_roots: &[PathBuf],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    // Collect top-level entries inside residual roots once so we don't re-read dirs per app.
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    for root in residual_roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if is_symlink(&p) {
                continue;
            }
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                candidates.push((name.to_string(), p));
            }
        }
    }

    for app in apps {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let app_path = Path::new(&app.install_path);
        reporter.tick("scanning", &app.install_path, false);

        if app_path.exists()
            && check_path(
                &ctx.guard,
                &app.install_path,
                ModuleId::Uninstall,
                is_symlink(app_path),
                symlink_target_exists(app_path),
            ) == GuardDecision::Allowed
            && seen.insert(app.install_path.clone())
        {
            let mut visited = 0u64;
            let size_bytes = if app_path.is_dir() {
                dir_size_no_follow(app_path, &ctx.cancel, &mut visited)
            } else {
                fs::symlink_metadata(app_path).map(|m| m.len()).unwrap_or(0)
            };
            reporter.record_item(size_bytes);
            out.push(ScanItem {
                id: stable_item_id(ModuleId::Uninstall, &app.install_path),
                module: ModuleId::Uninstall,
                category: "installed_app".to_string(),
                name: app.name.clone(),
                path: app.install_path.clone(),
                size_bytes,
                modified_ms: file_mtime_ms(app_path),
                risk: RiskLevel::Advanced,
                selected: false,
                is_dir: app_path.is_dir(),
                is_symlink: false,
                description_key: "desc.installedApp".to_string(),
                app_name: Some(app.name.clone()),
                bundle_id: app.bundle_id.clone(),
                confidence: Some(MatchConfidence::Exact),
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

        for (cand_name, cand_path) in &candidates {
            if ctx.cancel.load(Ordering::Relaxed) {
                break;
            }
            let Some(confidence) = match_residual_confidence(app, cand_name) else {
                continue;
            };
            let path_str = cand_path.to_string_lossy().to_string();
            if check_path(
                &ctx.guard,
                &path_str,
                ModuleId::Uninstall,
                is_symlink(cand_path),
                symlink_target_exists(cand_path),
            ) != GuardDecision::Allowed
            {
                continue;
            }
            if !seen.insert(path_str.clone()) {
                continue;
            }
            let mut visited = 0u64;
            let is_dir = cand_path.is_dir();
            let size_bytes = if is_dir {
                dir_size_no_follow(cand_path, &ctx.cancel, &mut visited)
            } else {
                fs::symlink_metadata(cand_path).map(|m| m.len()).unwrap_or(0)
            };
            if size_bytes == 0 {
                continue;
            }
            let (risk, desc_key) = match confidence {
                MatchConfidence::Exact => (RiskLevel::Caution, "desc.residualExact"),
                MatchConfidence::Fuzzy => (RiskLevel::Advanced, "desc.residualFuzzy"),
            };
            reporter.record_item(size_bytes);
            out.push(ScanItem {
                id: stable_item_id(ModuleId::Uninstall, &path_str),
                module: ModuleId::Uninstall,
                category: "app_residual".to_string(),
                name: format!("{} · {cand_name}", app.name),
                path: path_str,
                size_bytes,
                modified_ms: file_mtime_ms(cand_path),
                risk,
                selected: false,
                is_dir,
                is_symlink: false,
                description_key: desc_key.to_string(),
                app_name: Some(app.name.clone()),
                bundle_id: app.bundle_id.clone(),
                confidence: Some(confidence),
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
