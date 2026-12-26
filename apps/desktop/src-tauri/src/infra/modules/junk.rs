use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;

use crate::domain::path_guard::{check_path, GuardDecision};
use crate::domain::rules::junk::{is_sensitive_browser_relpath, rule_for_category, BROWSER_CACHE_DIRS};
use crate::domain::types::{ModuleId, RiskLevel, ScanItem};
use crate::infra::fs_safe::{is_symlink, stable_item_id, symlink_target_exists};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::platform::NamedLocation;
use crate::infra::scanner::{dir_size_no_follow, file_mtime_ms};

fn try_build_item(
    ctx: &ScanContext,
    path: &Path,
    category: &str,
    label_prefix: Option<&str>,
    seen: &mut HashSet<String>,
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
    let size_bytes = if is_dir {
        dir_size_no_follow(path, &ctx.cancel, &mut visited)
    } else {
        meta.len()
    };
    if size_bytes == 0 {
        return None;
    }

    let rule = rule_for_category(category);
    let base_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path_str.clone());
    let name = match label_prefix {
        Some(prefix) => format!("{prefix} · {base_name}"),
        None => base_name,
    };

    reporter.record_item(size_bytes);
    reporter.tick("scanning", &path_str, false);

    Some(ScanItem {
        id: stable_item_id(ModuleId::Junk, &path_str),
        module: ModuleId::Junk,
        category: rule.category.to_string(),
        name,
        path: path_str,
        size_bytes,
        modified_ms: file_mtime_ms(path),
        risk: rule.risk,
        selected: rule.risk == RiskLevel::Safe,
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
    })
}

fn scan_browser_profile_dir(
    ctx: &ScanContext,
    profile_dir: &Path,
    label: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    for rel in BROWSER_CACHE_DIRS {
        if ctx.cancel.load(Ordering::Relaxed) {
            return;
        }
        let candidate = profile_dir.join(rel);
        if candidate.exists() {
            if let Some(item) = try_build_item(ctx, &candidate, "browser_cache", Some(label), seen, reporter) {
                out.push(item);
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

    for loc in locations {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !loc.path.exists() {
            continue;
        }
        reporter.tick("scanning", &loc.path.to_string_lossy(), true);

        if loc.is_browser_profile_root {
            // Check direct cache dirs (when root itself is a profile) and 1-level child profiles.
            scan_browser_profile_dir(ctx, &loc.path, &loc.label, &mut seen, &mut out, reporter);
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
                            scan_browser_profile_dir(ctx, &p, &label, &mut seen, &mut out, reporter);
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
            if let Some(item) = try_build_item(ctx, &p, loc.category, Some(&loc.label), &mut seen, reporter) {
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
                if let Some(item) = try_build_item(ctx, &p, "custom_junk", None, &mut seen, reporter) {
                    out.push(item);
                }
            }
        }
    }

    out.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    out
}
