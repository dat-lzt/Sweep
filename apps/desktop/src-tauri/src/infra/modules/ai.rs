use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use walkdir::WalkDir;

use crate::domain::path_guard::{check_path, is_cloud_sync_path, GuardDecision};
use crate::domain::rules::ai::{
    extract_orphan_command_candidates, is_protected_ai_name, rule_for_ai_category,
    AI_WORKTREE_MIN_IDLE_DAYS,
};
use crate::domain::rules::process_locks::match_locked_apps;
use crate::domain::types::{ModuleId, ScanItem};
use crate::infra::fs_safe::{dir_has_active_socket, is_symlink, stable_item_id};
use crate::infra::modules::{ProgressReporter, ScanContext};
use crate::infra::platform::NamedLocation;
use crate::infra::scanner::{days_since, dir_size_stats_no_follow, file_mtime_ms, file_size_stats};

const MAX_AI_WORKTREE_DEPTH: usize = 6;
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const MAX_GIT_OUTPUT_BYTES: u64 = 1024 * 1024;
const MAX_GIT_MARKER_BYTES: u64 = 4096;
const GIT_TIMEOUT: Duration = Duration::from_secs(3);

fn locked_ai_apps(ctx: &ScanContext, path_str: &str) -> Vec<String> {
    match_locked_apps(
        path_str,
        &ctx.running_procs,
        ModuleId::Ai,
        ctx.guard.is_windows(),
    )
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn is_checkable_abs_command(cmd: &str, is_windows: bool) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    if trimmed.chars().any(|c| {
        matches!(
            c,
            '|' | '&'
                | ';'
                | '$'
                | '`'
                | '>'
                | '<'
                | '"'
                | '\''
                | '\n'
                | '\r'
                | '('
                | ')'
                | '*'
                | '?'
        )
    }) {
        return false;
    }
    if is_windows {
        let bytes = trimmed.as_bytes();
        let is_drive_abs = bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/');
        let is_unc_abs = trimmed.starts_with("\\\\") && trimmed.len() > 2;
        is_drive_abs || is_unc_abs
    } else {
        trimmed.starts_with('/') && trimmed.len() > 1
    }
}

fn is_linked_worktree_candidate(dir: &Path) -> bool {
    const WORKTREE_BLOCK_MARKERS: &[&str] = &[
        "locked",
        "rebase-merge",
        "rebase-apply",
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "BISECT_LOG",
    ];

    let git_marker = dir.join(".git");
    let Ok(meta) = fs::symlink_metadata(&git_marker) else {
        return false;
    };
    if !meta.file_type().is_file() || meta.len() > MAX_GIT_MARKER_BYTES {
        return false;
    }
    let Ok(file) = File::open(&git_marker) else {
        return false;
    };
    let mut content = String::new();
    if file
        .take(MAX_GIT_MARKER_BYTES + 1)
        .read_to_string(&mut content)
        .is_err()
    {
        return false;
    }
    let Some(raw_gitdir) = content.trim().strip_prefix("gitdir:") else {
        return false;
    };
    let raw_gitdir = raw_gitdir.trim();
    if raw_gitdir.is_empty() {
        return false;
    }
    let norm_gitdir = raw_gitdir.replace('\\', "/");
    // Linked worktrees point to `<gitdir>/worktrees/<name>`, whereas checked-out
    // submodules point to `<gitdir>/modules/<name>`.
    if !norm_gitdir.contains("/worktrees/") || norm_gitdir.contains("/modules/") {
        return false;
    }

    let gitdir_path = {
        let candidate = Path::new(raw_gitdir);
        if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            dir.join(candidate)
        }
    };
    let Ok(gitdir_meta) = fs::symlink_metadata(&gitdir_path) else {
        return false;
    };
    if !gitdir_meta.is_dir() {
        return false;
    }

    !WORKTREE_BLOCK_MARKERS
        .iter()
        .any(|marker| fs::symlink_metadata(gitdir_path.join(marker)).is_ok())
}

fn dir_contains_protected_ai_name(dir: &Path) -> bool {
    const MAX_PROTECTED_CHECK_DEPTH: usize = 3;
    const MAX_PROTECTED_CHECK_ENTRIES: usize = 1000;

    for entry in WalkDir::new(dir)
        .follow_links(false)
        .follow_root_links(false)
        .max_depth(MAX_PROTECTED_CHECK_DEPTH)
        .into_iter()
        .take(MAX_PROTECTED_CHECK_ENTRIES)
        .flatten()
    {
        if entry.depth() == 0 {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if is_protected_ai_name(&name) {
            return true;
        }
    }
    false
}

#[cfg(unix)]
fn same_device_as_parent(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Some(parent) = dir.parent() else {
        return false;
    };
    let (Ok(meta), Ok(parent_meta)) = (fs::symlink_metadata(dir), fs::symlink_metadata(parent))
    else {
        return false;
    };
    meta.dev() == parent_meta.dev()
}

#[cfg(not(unix))]
fn same_device_as_parent(dir: &Path) -> bool {
    dir.parent().is_some()
}

fn run_git_readonly(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().ok()?;

    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout)
            .take(MAX_GIT_OUTPUT_BYTES)
            .read_to_end(&mut buf);
        buf
    });

    let deadline = Instant::now() + GIT_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    drop(reader);
                    return None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                drop(reader);
                return None;
            }
        }
    };

    let bytes = reader.join().ok()?;
    if !status.success() {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn is_worktree_safe_to_report(dir: &Path) -> bool {
    // 1. Must have a completely clean working tree (override status.showUntrackedFiles=no).
    let Some(status_out) =
        run_git_readonly(dir, &["status", "--porcelain", "--untracked-files=normal"])
    else {
        return false;
    };
    if !status_out.trim().is_empty() {
        return false;
    }

    // 2. Skip worktrees with submodules (even uninitialized ones).
    if fs::symlink_metadata(dir.join(".gitmodules")).is_ok() {
        let Some(sub_out) = run_git_readonly(dir, &["submodule", "status"]) else {
            return false;
        };
        if !sub_out.trim().is_empty() {
            return false;
        }
    }

    // 3. HEAD must be merged into a default target branch (origin/HEAD, main, or master)
    // and never compared against the branch itself.
    let Some(branch_out) = run_git_readonly(dir, &["rev-parse", "--abbrev-ref", "HEAD"]) else {
        return false;
    };
    let current_branch = branch_out.trim();
    if current_branch.is_empty() || matches!(current_branch, "main" | "master") {
        return false;
    }

    let mut targets = Vec::new();
    if let Some(origin_head) =
        run_git_readonly(dir, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
    {
        let ref_name = origin_head.trim();
        let short = ref_name.strip_prefix("origin/").unwrap_or(ref_name);
        if !ref_name.is_empty()
            && (current_branch == "HEAD" || (ref_name != current_branch && short != current_branch))
        {
            targets.push(ref_name.to_string());
        }
    }

    if let Some(heads_out) =
        run_git_readonly(dir, &["for-each-ref", "--format=%(refname:short)", "refs/heads"])
    {
        for line in heads_out.lines() {
            let ref_name = line.trim();
            if matches!(ref_name, "main" | "master")
                && ref_name != current_branch
                && !targets.iter().any(|t| t == ref_name)
            {
                targets.push(ref_name.to_string());
            }
        }
    }

    if targets.is_empty() {
        return false;
    }

    targets
        .iter()
        .any(|target| run_git_readonly(dir, &["merge-base", "--is-ancestor", "HEAD", target]).is_some())
}

fn scan_ai_locations(
    ctx: &ScanContext,
    locations: &[NamedLocation],
    seen: &mut HashSet<String>,
    seen_inodes: &mut HashSet<(u64, u64)>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    for loc in locations {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if !loc.path.exists() || is_symlink(&loc.path) {
            continue;
        }
        let loc_str = loc.path.to_string_lossy().to_string();
        if is_cloud_sync_path(&ctx.guard, &loc_str) {
            continue;
        }
        let rule = rule_for_ai_category(loc.category);
        let Ok(entries) = fs::read_dir(&loc.path) else {
            continue;
        };
        for entry in entries.flatten() {
            if ctx.cancel.load(Ordering::Relaxed) {
                break;
            }
            let p = entry.path();
            let file_name = p
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default();
            if file_name.is_empty() || is_protected_ai_name(&file_name) {
                continue;
            }
            let sym = is_symlink(&p);
            if sym {
                continue;
            }
            let p_str = p.to_string_lossy().to_string();
            if is_cloud_sync_path(&ctx.guard, &p_str) {
                continue;
            }
            if check_path(&ctx.guard, &p_str, ModuleId::Ai, false, true)
                != GuardDecision::Allowed
            {
                continue;
            }
            if !seen.insert(p_str.clone()) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            let is_dir = meta.is_dir();
            if is_dir && dir_contains_protected_ai_name(&p) {
                continue;
            }
            let mut visited = 0u64;
            let stats = if is_dir {
                dir_size_stats_no_follow(&p, &ctx.cancel, &mut visited, seen_inodes)
            } else {
                file_size_stats(&p, &meta, seen_inodes)
            };
            if stats.allocated_bytes == 0 {
                continue;
            }
            let locked_by = locked_ai_apps(ctx, &p_str);
            let has_socket = is_dir && !sym && dir_has_active_socket(&p);
            let mtime = file_mtime_ms(&p);

            reporter.record_item(stats.allocated_bytes);
            reporter.tick("scanning", &p_str, false);

            out.push(ScanItem {
                id: stable_item_id(ModuleId::Ai, &p_str),
                module: ModuleId::Ai,
                category: rule.category.to_string(),
                name: format!("{} / {file_name}", loc.label),
                path: p_str,
                size_bytes: stats.allocated_bytes,
                modified_ms: mtime,
                risk: rule.risk,
                selected: false,
                is_dir,
                is_symlink: false,
                description_key: rule.description_key.to_string(),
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
                read_only: rule.read_only.then_some(true),
                skip_reason_key: None,
            });
        }
    }
}

fn scan_ai_worktrees(
    ctx: &ScanContext,
    seen: &mut HashSet<String>,
    seen_inodes: &mut HashSet<(u64, u64)>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    let rule = rule_for_ai_category("ai_worktree");

    for root in &ctx.dev_roots {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if is_symlink(root) || !root.is_dir() {
            continue;
        }
        let root_str = root.to_string_lossy().to_string();
        if is_cloud_sync_path(&ctx.guard, &root_str) {
            continue;
        }
        reporter.tick("scanning", &root_str, true);

        let mut it = WalkDir::new(root)
            .follow_links(false)
            .follow_root_links(false)
            .max_depth(MAX_AI_WORKTREE_DEPTH)
            .into_iter();

        while let Some(entry_res) = it.next() {
            if ctx.cancel.load(Ordering::Relaxed) {
                break;
            }
            let Ok(entry) = entry_res else {
                continue;
            };
            if !entry.file_type().is_dir() {
                continue;
            }
            let dir = entry.path();
            let dir_str = dir.to_string_lossy().to_string();
            if is_symlink(dir) || is_cloud_sync_path(&ctx.guard, &dir_str) {
                it.skip_current_dir();
                continue;
            }
            if entry.depth() > 0 {
                if let Some(name) = dir.file_name().and_then(|n| n.to_str()) {
                    if matches!(name, ".git" | ".hg" | ".svn" | "node_modules" | "target") {
                        it.skip_current_dir();
                        continue;
                    }
                }
            }
            if entry.depth() == 0 || !is_linked_worktree_candidate(dir) {
                continue;
            }

            // Never descend inside a matched worktree candidate.
            it.skip_current_dir();

            let mtime = file_mtime_ms(dir);
            let idle = days_since(mtime, ctx.now_ms);
            if idle < AI_WORKTREE_MIN_IDLE_DAYS {
                continue;
            }
            if check_path(&ctx.guard, &dir_str, ModuleId::Ai, false, true)
                != GuardDecision::Allowed
            {
                continue;
            }
            if !same_device_as_parent(dir) {
                continue;
            }
            if !seen.insert(dir_str.clone()) {
                continue;
            }
            if !is_worktree_safe_to_report(dir) {
                continue;
            }

            let mut visited = 0u64;
            let stats = dir_size_stats_no_follow(dir, &ctx.cancel, &mut visited, seen_inodes);
            if stats.allocated_bytes == 0 {
                continue;
            }
            let locked_by = locked_ai_apps(ctx, &dir_str);
            let has_socket = dir_has_active_socket(dir);
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| dir_str.clone());

            reporter.record_item(stats.allocated_bytes);
            reporter.tick("scanning", &dir_str, false);

            out.push(ScanItem {
                id: stable_item_id(ModuleId::Ai, &dir_str),
                module: ModuleId::Ai,
                category: rule.category.to_string(),
                name,
                path: dir_str,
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
                project_root: None,
                idle_days: Some(idle),
                logical_size_bytes: (stats.logical_bytes != stats.allocated_bytes)
                    .then_some(stats.logical_bytes),
                locked_by,
                has_active_socket: has_socket.then_some(true),
                read_only: rule.read_only.then_some(true),
                skip_reason_key: None,
            });
        }
    }
}

fn scan_ai_orphan_configs(
    ctx: &ScanContext,
    config_files: &[PathBuf],
    seen: &mut HashSet<String>,
    out: &mut Vec<ScanItem>,
    reporter: &mut ProgressReporter<'_>,
) {
    let rule = rule_for_ai_category("ai_orphan_config");

    for cfg_path in config_files {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        if is_symlink(cfg_path) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(cfg_path) else {
            continue;
        };
        if !meta.file_type().is_file() || meta.len() > MAX_CONFIG_BYTES {
            continue;
        }
        let cfg_str = cfg_path.to_string_lossy().to_string();
        if is_cloud_sync_path(&ctx.guard, &cfg_str) {
            continue;
        }
        if check_path(&ctx.guard, &cfg_str, ModuleId::Ai, false, true) != GuardDecision::Allowed {
            continue;
        }
        let Ok(file) = File::open(cfg_path) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file
            .take(MAX_CONFIG_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() as u64 > MAX_CONFIG_BYTES
        {
            continue;
        }
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        let cfg_name = cfg_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| cfg_str.clone());
        let mtime = file_mtime_ms(cfg_path);

        for (label, cmd) in extract_orphan_command_candidates(&json) {
            if !is_checkable_abs_command(&cmd, ctx.guard.is_windows()) {
                continue;
            }
            if Path::new(&cmd).exists() {
                continue;
            }
            let dedup_key = format!("{cfg_str}#{label}");
            if !seen.insert(dedup_key.clone()) {
                continue;
            }

            reporter.record_item(0);
            reporter.tick("scanning", &cfg_str, false);

            out.push(ScanItem {
                id: stable_item_id(ModuleId::Ai, &dedup_key),
                module: ModuleId::Ai,
                category: rule.category.to_string(),
                name: format!("{cfg_name} · {label}"),
                path: cfg_str.clone(),
                size_bytes: 0,
                modified_ms: mtime,
                risk: rule.risk,
                selected: false,
                is_dir: false,
                is_symlink: false,
                description_key: rule.description_key.to_string(),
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
                read_only: Some(true),
                skip_reason_key: None,
            });
        }
    }
}

pub fn scan_ai(
    ctx: &ScanContext,
    locations: &[NamedLocation],
    config_files: &[PathBuf],
    reporter: &mut ProgressReporter<'_>,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();

    scan_ai_locations(ctx, locations, &mut seen, &mut seen_inodes, &mut out, reporter);
    scan_ai_worktrees(ctx, &mut seen, &mut seen_inodes, &mut out, reporter);
    scan_ai_orphan_configs(ctx, config_files, &mut seen, &mut out, reporter);

    out.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::process::Command;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use tempfile::TempDir;

    use crate::domain::path_guard::PathContext;
    use crate::domain::settings::SettingsV1;
    use crate::domain::types::{ModuleId, OsKind, RiskLevel};
    use crate::infra::scanner::file_mtime_ms;

    fn make_ctx(home: &Path, dev_roots: Vec<PathBuf>, now_ms: i64) -> ScanContext {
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
            now_ms,
            running_procs: Vec::new(),
        }
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(dir)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_AUTHOR_NAME", "Test User")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test User")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .args(args)
            .status()
            .expect("git command should spawn");
        assert!(status.success(), "git {args:?} failed in {dir:?}");
    }

    fn init_repo_with_main(repo: &Path) {
        fs::create_dir_all(repo).unwrap();
        git(repo, &["init", "-b", "main"]);
        fs::write(repo.join("README.md"), b"init\n").unwrap();
        git(repo, &["add", "README.md"]);
        git(repo, &["commit", "-m", "initial"]);
    }

    #[test]
    fn ai_temp_emits_non_protected_items_and_skips_auth_and_db() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let loc_dir = home.join(".codex/tmp");
        fs::create_dir_all(&loc_dir).unwrap();
        fs::write(loc_dir.join("temp-123.log"), vec![b'x'; 4096]).unwrap();
        fs::write(loc_dir.join("auth.json"), b"{\"secret\":true}").unwrap();
        fs::write(loc_dir.join("history.db"), vec![b'd'; 4096]).unwrap();

        let locations = vec![NamedLocation {
            category: "ai_temp",
            label: "Codex tmp".into(),
            path: loc_dir.clone(),
            is_browser_profile_root: false,
        }];
        let ctx = make_ctx(&home, Vec::new(), 1_700_000_000_000);
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Ai, &mut cb);

        let items = scan_ai(&ctx, &locations, &[], &mut reporter);
        assert_eq!(items.len(), 1, "unexpected items: {items:?}");
        let item = &items[0];
        assert_eq!(item.module, ModuleId::Ai);
        assert_eq!(item.category, "ai_temp");
        assert_eq!(item.risk, RiskLevel::Caution);
        assert!(!item.selected);
        assert_eq!(item.read_only, None);
        assert_eq!(item.path, loc_dir.join("temp-123.log").to_string_lossy());
    }

    #[test]
    fn ai_orphan_config_flags_missing_abs_path_only_as_readonly() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let cfg = home.join(".cursor/mcp.json");
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        let existing_bin = tmp.path().join("existing-tool");
        fs::write(&existing_bin, b"ok").unwrap();
        let existing_cmd = existing_bin.to_string_lossy().to_string();
        fs::write(
            &cfg,
            serde_json::json!({
                "mcpServers": {
                    "missing-bin": { "command": "/nonexistent/sweep-test-bin-xyz" },
                    "existing-sh": { "command": existing_cmd },
                    "bare-npx": { "command": "npx" }
                },
                "hooks": {
                    "PreToolUse": [
                        { "command": "/nonexistent/sweep-test-hook-xyz" }
                    ]
                }
            })
            .to_string(),
        )
        .unwrap();

        let ctx = make_ctx(&home, Vec::new(), 1_700_000_000_000);
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Ai, &mut cb);

        let items = scan_ai(&ctx, &[], std::slice::from_ref(&cfg), &mut reporter);
        assert_eq!(items.len(), 2, "unexpected items: {items:?}");
        for item in &items {
            assert_eq!(item.module, ModuleId::Ai);
            assert_eq!(item.category, "ai_orphan_config");
            assert_eq!(item.risk, RiskLevel::Advanced);
            assert!(!item.selected);
            assert_eq!(item.read_only, Some(true));
            assert_eq!(item.path, cfg.to_string_lossy());
            assert_eq!(item.size_bytes, 0);
        }
        assert!(items.iter().any(|i| i.name.contains("missing-bin")));
        assert!(items.iter().any(|i| i.name.contains("PreToolUse")));
    }

    #[test]
    fn git_worktrees_enforce_clean_merged_no_submodule_and_no_cloud_sync() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let projects = home.join("Projects");
        let repo = projects.join("main-repo");
        init_repo_with_main(&repo);

        // 1. Clean & merged worktree (should be emitted)
        let wt_merged = projects.join("wt-merged");
        git(&repo, &["branch", "feat-merged"]);
        git(
            &repo,
            &["worktree", "add", wt_merged.to_str().unwrap(), "feat-merged"],
        );

        // 2. Dirty worktree (untracked file -> skipped)
        let wt_dirty = projects.join("wt-dirty");
        git(&repo, &["branch", "feat-dirty"]);
        git(
            &repo,
            &["worktree", "add", wt_dirty.to_str().unwrap(), "feat-dirty"],
        );
        fs::write(wt_dirty.join("untracked.txt"), b"dirty\n").unwrap();

        // 3. Unmerged worktree (extra commit not on main -> skipped)
        let wt_unmerged = projects.join("wt-unmerged");
        git(&repo, &["branch", "feat-unmerged"]);
        git(
            &repo,
            &["worktree", "add", wt_unmerged.to_str().unwrap(), "feat-unmerged"],
        );
        fs::write(wt_unmerged.join("wip.txt"), b"wip\n").unwrap();
        git(&wt_unmerged, &["add", "wip.txt"]);
        git(&wt_unmerged, &["commit", "-m", "wip commit"]);

        // 4. Worktree with .gitmodules + submodule entry (skipped)
        let sub_repo = projects.join("sub-repo");
        init_repo_with_main(&sub_repo);
        let wt_sub = projects.join("wt-sub");
        git(&repo, &["branch", "feat-sub"]);
        git(
            &repo,
            &["worktree", "add", wt_sub.to_str().unwrap(), "feat-sub"],
        );
        let sub_sha_out = Command::new("git")
            .current_dir(&sub_repo)
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap();
        let sub_sha = String::from_utf8(sub_sha_out.stdout).unwrap();
        let sub_sha = sub_sha.trim();
        let sub_url = sub_repo.to_string_lossy().replace('\\', "/");
        fs::write(
            wt_sub.join(".gitmodules"),
            format!("[submodule \"ext\"]\n\tpath = ext\n\turl = {sub_url}\n"),
        )
        .unwrap();
        fs::create_dir_all(wt_sub.join("ext")).unwrap();
        git(
            &wt_sub,
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("160000,{sub_sha},ext"),
            ],
        );
        git(&wt_sub, &["add", ".gitmodules"]);
        git(&wt_sub, &["commit", "-m", "add submodule"]);
        // Merge feat-sub into main so only the submodule safety check blocks it.
        git(&repo, &["merge", "--ff-only", "feat-sub"]);

        // 5. Clean & merged worktree inside Dropbox (skipped)
        let dropbox_dir = home.join("Dropbox");
        fs::create_dir_all(&dropbox_dir).unwrap();
        let wt_cloud = dropbox_dir.join("wt-cloud");
        git(&repo, &["branch", "feat-cloud"]);
        git(
            &repo,
            &["worktree", "add", wt_cloud.to_str().unwrap(), "feat-cloud"],
        );

        let now_ms = file_mtime_ms(&wt_merged) + 20 * 86_400_000;
        let ctx = make_ctx(&home, vec![projects.clone(), dropbox_dir], now_ms);
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Ai, &mut cb);

        let items = scan_ai(&ctx, &[], &[], &mut reporter);
        assert_eq!(items.len(), 1, "expected only wt-merged, got: {items:?}");
        let item = &items[0];
        assert_eq!(item.module, ModuleId::Ai);
        assert_eq!(item.category, "ai_worktree");
        assert_eq!(item.risk, RiskLevel::Advanced);
        assert!(!item.selected);
        assert_eq!(item.path, wt_merged.to_string_lossy());
        assert!(item.idle_days.unwrap_or(0) >= 14);
        assert_eq!(item.read_only, None);
    }

    #[test]
    fn checked_out_submodule_locked_worktree_and_active_op_are_skipped() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let projects = home.join("Projects");

        // 1. Real checked-out submodule (`.git` points to `../.git/modules/sub-mod`)
        //    with detached HEAD matching its own `origin/HEAD` so only the `/modules/`
        //    check distinguishes it from a clean, merged linked worktree.
        let sub_src = projects.join("sub-src");
        init_repo_with_main(&sub_src);
        let parent_repo = projects.join("parent-repo");
        init_repo_with_main(&parent_repo);
        git(
            &parent_repo,
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                sub_src.to_str().unwrap(),
                "sub-mod",
            ],
        );
        git(&parent_repo, &["commit", "-m", "add checked-out submodule"]);
        let sub_checkout = parent_repo.join("sub-mod");
        // Detach HEAD to match `git submodule update --init` layout so only `/modules/` blocks it.
        git(&sub_checkout, &["checkout", "--detach", "HEAD"]);
        assert!(!is_linked_worktree_candidate(&sub_checkout));

        // Separate repo without submodules so locked/rebase worktrees are tested directly.
        let wt_repo = projects.join("wt-repo");
        init_repo_with_main(&wt_repo);

        // 2. Clean merged but locked worktree (`git worktree lock`)
        let wt_locked = projects.join("wt-locked");
        git(&wt_repo, &["branch", "feat-locked"]);
        git(
            &wt_repo,
            &["worktree", "add", wt_locked.to_str().unwrap(), "feat-locked"],
        );
        git(&wt_repo, &["worktree", "lock", wt_locked.to_str().unwrap()]);

        // 3. Clean merged worktree with an active Git operation marker (`rebase-merge`)
        let wt_rebase = projects.join("wt-rebase");
        git(&wt_repo, &["branch", "feat-rebase"]);
        git(
            &wt_repo,
            &["worktree", "add", wt_rebase.to_str().unwrap(), "feat-rebase"],
        );
        let rebase_marker = wt_repo
            .join(".git/worktrees")
            .join("wt-rebase")
            .join("rebase-merge");
        fs::create_dir_all(&rebase_marker).unwrap();

        // 4. Control: clean merged unlocked worktree (should be emitted)
        let wt_ok = projects.join("wt-ok");
        git(&wt_repo, &["branch", "feat-ok"]);
        git(
            &wt_repo,
            &["worktree", "add", wt_ok.to_str().unwrap(), "feat-ok"],
        );

        let now_ms = file_mtime_ms(&sub_checkout)
            .max(file_mtime_ms(&wt_locked))
            .max(file_mtime_ms(&wt_rebase))
            .max(file_mtime_ms(&wt_ok))
            + 20 * 86_400_000;
        let ctx = make_ctx(&home, vec![projects], now_ms);
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Ai, &mut cb);

        let items = scan_ai(&ctx, &[], &[], &mut reporter);
        assert_eq!(items.len(), 1, "expected only wt-ok, got: {items:?}");
        assert_eq!(items[0].path, wt_ok.to_string_lossy());
    }

    #[test]
    fn worktree_with_hidden_untracked_files_is_skipped() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let projects = home.join("Projects");
        let repo = projects.join("repo");
        init_repo_with_main(&repo);
        git(&repo, &["config", "status.showUntrackedFiles", "no"]);

        let wt = projects.join("wt-hidden-untracked");
        git(&repo, &["branch", "feat-hidden"]);
        git(
            &repo,
            &["worktree", "add", wt.to_str().unwrap(), "feat-hidden"],
        );
        fs::write(wt.join("untracked-wip.txt"), b"must not lose this\n").unwrap();

        let now_ms = file_mtime_ms(&wt) + 20 * 86_400_000;
        let ctx = make_ctx(&home, vec![projects], now_ms);
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Ai, &mut cb);

        let items = scan_ai(&ctx, &[], &[], &mut reporter);
        assert!(
            items.is_empty(),
            "worktree with untracked file hidden by config must be skipped, got: {items:?}"
        );
    }

    #[test]
    fn ai_temp_skips_subdir_containing_nested_protected_name() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        let loc_dir = home.join(".gemini/tmp");
        let safe_sub = loc_dir.join("safe-sub");
        let chats_sub = loc_dir.join("hash-with-chats");
        let db_sub = loc_dir.join("hash-with-db");
        fs::create_dir_all(&safe_sub).unwrap();
        fs::create_dir_all(chats_sub.join("chats")).unwrap();
        fs::create_dir_all(db_sub.join("nested")).unwrap();
        fs::write(safe_sub.join("cache.tmp"), vec![b'a'; 4096]).unwrap();
        fs::write(chats_sub.join("chats/session.json"), vec![b'b'; 4096]).unwrap();
        fs::write(db_sub.join("nested/secret.db"), vec![b'c'; 4096]).unwrap();

        let locations = vec![NamedLocation {
            category: "ai_temp",
            label: "Gemini CLI tmp".into(),
            path: loc_dir,
            is_browser_profile_root: false,
        }];
        let ctx = make_ctx(&home, Vec::new(), 1_700_000_000_000);
        let mut cb = |_, _, _, _, _, _| {};
        let mut reporter = ProgressReporter::new(ModuleId::Ai, &mut cb);

        let items = scan_ai(&ctx, &locations, &[], &mut reporter);
        assert_eq!(items.len(), 1, "expected only safe-sub, got: {items:?}");
        assert_eq!(items[0].path, safe_sub.to_string_lossy());
    }
}
