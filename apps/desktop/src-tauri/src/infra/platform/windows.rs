use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::domain::apps::{
    protected_app_reason_key, AppArch, AppSource, InstalledAppEntry,
};
use crate::domain::capabilities::PrivacyPane;
use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::optimize::{OptimizeTaskResult, OptimizeTaskStatus};
use crate::domain::path_guard::{is_same_or_child, normalize_path_str};
use crate::domain::rules::uninstall::InstalledApp;
use crate::domain::startup::{
    can_remove_orphan_startup, can_toggle_startup, classify_startup_control, StartupControl,
    StartupEntry, StartupKind, StartupScope,
};
use crate::domain::types::{ModuleId, OsKind};
use crate::domain::updates::{
    parse_npm_outdated_json, parse_scoop_status, parse_winget_upgrade_table, UpdateEntry,
    UpdateSource, UpdateSourceError,
};
use crate::domain::utilities::{
    is_valid_disk_device_id, parse_windows_removable_volumes_json, ExternalVolume, PrivacyStatus,
};
use crate::infra::fs_safe::is_symlink;
use crate::infra::platform::{
    build_update_command_args, classify_update_error, collect_running_exe_paths,
    discover_rustup_toolchains, run_cmd_output_with_stderr, run_cmd_status_with_timeout,
    stable_prefixed_id, system_time_to_ms, NamedLocation, PlatformAdapter,
};
use crate::infra::scanner::dir_size_stats_no_follow;
use crate::infra::trash_ops::move_to_trash;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct WindowsAdapter;

fn user_startup_folder(home_dir: &Path) -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
    } else {
        home_dir.join("AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup")
    }
}

fn is_user_startup_item(home_dir: &Path, path: &Path) -> bool {
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return false;
    }
    if is_symlink(path) || !path.is_file() {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let expected = user_startup_folder(home_dir);
    let p_norm = normalize_path_str(&parent.to_string_lossy(), true);
    let e_norm = normalize_path_str(&expected.to_string_lossy(), true);
    !p_norm.is_empty() && p_norm == e_norm
}

impl PlatformAdapter for WindowsAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::Windows
    }

    fn home_dir(&self) -> PathBuf {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("C:\\"))
    }

    fn data_dir(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| self.home_dir().join("AppData\\Roaming"))
            .join("Sweep")
    }

    fn default_scan_roots(&self) -> Vec<PathBuf> {
        let dl = self.home_dir().join("Downloads");
        if dl.exists() {
            vec![dl]
        } else {
            Vec::new()
        }
    }

    fn default_dev_roots(&self) -> Vec<PathBuf> {
        let home = self.home_dir();
        ["Projects", "Developer", "Code", "Work", "source\\repos"]
            .iter()
            .map(|name| home.join(name))
            .filter(|p| p.is_dir())
            .collect()
    }

    fn trash_dirs(&self) -> Vec<PathBuf> {
        let rb = PathBuf::from("C:\\$Recycle.Bin");
        if rb.exists() {
            vec![rb]
        } else {
            Vec::new()
        }
    }

    fn junk_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let local = home.join("AppData\\Local");
        let mut out = vec![
            NamedLocation {
                category: "temp",
                label: "User Temp".into(),
                path: local.join("Temp"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "crash_reports",
                label: "Crash Dumps".into(),
                path: local.join("CrashDumps"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "app_cache",
                label: "Windows INetCache".into(),
                path: local.join("Microsoft\\Windows\\INetCache"),
                is_browser_profile_root: false,
            },
        ];

        let browser_profiles = [
            ("Chrome", "Google\\Chrome\\User Data"),
            ("Edge", "Microsoft\\Edge\\User Data"),
            ("Brave", "BraveSoftware\\Brave-Browser\\User Data"),
            ("Firefox", "Mozilla\\Firefox\\Profiles"),
        ];
        for (label, rel) in browser_profiles {
            let p = local.join(rel);
            if p.exists() {
                out.push(NamedLocation {
                    category: "browser_cache",
                    label: label.into(),
                    path: p,
                    is_browser_profile_root: true,
                });
            }
        }
        out
    }

    fn app_updater_cache_locations(&self) -> Vec<NamedLocation> {
        let local = self.home_dir().join("AppData\\Local");
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(local) else {
            return out;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if is_symlink(&dir) || !dir.is_dir() {
                continue;
            }
            let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name.ends_with("-updater") {
                continue;
            }
            let pending = dir.join("pending");
            if is_symlink(&pending) || !pending.is_dir() {
                continue;
            }
            out.push(NamedLocation {
                category: "app_updater_cache",
                label: name.to_string(),
                path: pending,
                is_browser_profile_root: false,
            });
        }
        out
    }

    fn dev_cache_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let local = home.join("AppData\\Local");
        let candidates = [
            ("npm cache", home.join("AppData\\Roaming\\npm-cache")),
            ("pnpm store", local.join("pnpm\\store")),
            ("yarn cache", local.join("Yarn\\Cache")),
            ("pip cache", local.join("pip\\Cache")),
            ("uv cache", local.join("uv\\cache")),
            ("mise cache", local.join("mise\\cache")),
            ("Gradle caches", home.join(".gradle\\caches")),
            ("Cargo cache", home.join(".cargo\\registry\\cache")),
            ("Go module cache", home.join("go\\pkg\\mod\\cache")),
        ];
        candidates
            .into_iter()
            .filter(|(_, p)| p.exists())
            .map(|(label, path)| NamedLocation {
                category: "dev_cache",
                label: label.into(),
                path,
                is_browser_profile_root: false,
            })
            .collect()
    }

    fn rustup_toolchains(&self) -> Vec<(String, PathBuf, bool)> {
        discover_rustup_toolchains(&self.home_dir())
    }

    fn ai_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let local = home.join("AppData\\Local");
        let candidates = [
            ("ai_temp", "Claude Code tmp", home.join(".claude\\tmp")),
            ("ai_temp", "Claude Code debug", home.join(".claude\\debug")),
            ("ai_temp", "Codex tmp", home.join(".codex\\tmp")),
            (
                "ai_temp",
                "Codex crash reports",
                home.join(".codex\\crashes"),
            ),
            (
                "ai_session_archive",
                "Codex archived sessions",
                home.join(".codex\\archived_sessions"),
            ),
            ("ai_temp", "Gemini CLI tmp", home.join(".gemini\\tmp")),
            ("ai_temp", "OpenCode cache", home.join(".cache\\opencode")),
            (
                "ai_temp",
                "OpenCode local cache",
                local.join("opencode\\cache"),
            ),
            ("ai_temp", "Zed cache", local.join("Zed\\cache")),
        ];
        candidates
            .into_iter()
            .filter(|(_, _, p)| p.exists())
            .map(|(category, label, path)| NamedLocation {
                category,
                label: label.into(),
                path,
                is_browser_profile_root: false,
            })
            .collect()
    }

    fn ai_config_files(&self) -> Vec<PathBuf> {
        let home = self.home_dir();
        [
            home.join(".claude\\settings.json"),
            home.join(".claude.json"),
            home.join(".cursor\\mcp.json"),
            home.join(".gemini\\settings.json"),
        ]
        .into_iter()
        .filter(|p| p.is_file())
        .collect()
    }

    fn installed_apps(&self) -> Vec<InstalledApp> {
        let mut apps = Vec::new();
        for root in [
            PathBuf::from("C:\\Program Files"),
            PathBuf::from("C:\\Program Files (x86)"),
            self.home_dir().join("AppData\\Local\\Programs"),
        ] {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if !is_symlink(&p) && p.is_dir() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        apps.push(InstalledApp {
                            name: name.to_string(),
                            bundle_id: None,
                            install_path: p.to_string_lossy().to_string(),
                            version: None,
                        });
                    }
                }
            }
        }
        apps
    }

    fn residual_dirs(&self) -> Vec<PathBuf> {
        let home = self.home_dir();
        [home.join("AppData\\Local"), home.join("AppData\\Roaming")]
            .into_iter()
            .filter(|p| p.is_dir())
            .collect()
    }

    fn orphan_residual_dirs(&self) -> Vec<PathBuf> {
        self.residual_dirs()
    }

    fn running_exe_paths(&self) -> Vec<String> {
        collect_running_exe_paths()
    }

    fn reveal_path(&self, path: &str) -> Result<(), SweepError> {
        let status = Command::new("explorer")
            .arg(format!("/select,{path}"))
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(SweepError::new(
                ErrorCode::NotFound,
                None,
                Some(path.to_string()),
                false,
            ))
        }
    }

    fn open_trash(&self) -> Result<(), SweepError> {
        let status = Command::new("explorer")
            .arg("shell:RecycleBinFolder")
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(SweepError::io(None, "failed to open Recycle Bin"))
        }
    }

    fn open_system_settings(&self, pane: PrivacyPane) -> Result<(), SweepError> {
        let uri = match pane {
            PrivacyPane::FullDiskAccess | PrivacyPane::Privacy => "ms-settings:privacy",
            PrivacyPane::LoginItems => "ms-settings:startupapps",
        };
        Command::new("explorer")
            .arg(uri)
            .spawn()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        Ok(())
    }

    fn list_installed_app_entries(
        &self,
        _include_cli: bool,
        _data_dir: &Path,
    ) -> Vec<InstalledAppEntry> {
        let home_norm = normalize_path_str(&self.home_dir().to_string_lossy(), true);
        let cancel = AtomicBool::new(false);
        let mut seen = HashSet::new();
        let mut out = Vec::new();

        for app in self.installed_apps() {
            let p = Path::new(&app.install_path);
            if is_symlink(p) || !p.is_dir() {
                continue;
            }
            let norm = normalize_path_str(&app.install_path, true);
            if !seen.insert(norm.clone()) {
                continue;
            }
            let mut visited = 0u64;
            let mut seen_inodes = HashSet::new();
            let size_bytes =
                dir_size_stats_no_follow(p, &cancel, &mut visited, &mut seen_inodes)
                    .allocated_bytes;
            let source = if !home_norm.is_empty() && is_same_or_child(&home_norm, &norm, true) {
                AppSource::User
            } else {
                AppSource::System
            };
            let installed_ms = fs::symlink_metadata(p)
                .ok()
                .and_then(|m| m.created().ok().or_else(|| m.modified().ok()))
                .and_then(system_time_to_ms);
            let protected_reason_key = protected_app_reason_key(
                app.bundle_id.as_deref(),
                &app.install_path,
                &app.name,
                true,
            )
            .map(str::to_string);

            out.push(InstalledAppEntry {
                id: stable_prefixed_id("app", &app.install_path),
                name: app.name,
                bundle_id: app.bundle_id,
                version: app.version,
                install_path: app.install_path,
                size_bytes,
                is_lower_bound: false,
                arch: AppArch::Unknown,
                source,
                is_cli: false,
                installed_ms,
                last_used_ms: None,
                icon_path: None,
                residuals: Vec::new(),
                related_startup_ids: Vec::new(),
                protected_reason_key,
            });
        }

        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    fn list_startup_entries(&self) -> Vec<StartupEntry> {
        let dir = user_startup_folder(&self.home_dir());
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if is_symlink(&p) || !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path_str = p.to_string_lossy().to_string();
            let (control, reason_key) = classify_startup_control(
                StartupScope::User,
                StartupKind::StartupFolder,
                name,
                Some(&path_str),
            );
            out.push(StartupEntry {
                id: stable_prefixed_id("startup", &path_str),
                name: name.to_string(),
                app_name: None,
                path: path_str.clone(),
                scope: StartupScope::User,
                kind: StartupKind::StartupFolder,
                control,
                enabled: true,
                orphaned: false,
                program: Some(path_str),
                reason_key: reason_key.map(str::to_string),
            });
        }
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });
        out
    }

    fn set_startup_enabled(
        &self,
        entry: &StartupEntry,
        _enabled: bool,
    ) -> Result<StartupEntry, SweepError> {
        if entry.scope != StartupScope::User || !can_toggle_startup(entry) {
            return Err(SweepError::protected(None, &entry.path));
        }
        Err(SweepError::new(
            ErrorCode::PermissionDenied,
            None,
            Some("unsupported_startup_toggle".into()),
            false,
        ))
    }

    fn remove_orphan_startup(&self, entry: &StartupEntry) -> Result<(), SweepError> {
        if entry.scope != StartupScope::User
            || entry.kind != StartupKind::StartupFolder
            || !can_remove_orphan_startup(entry)
        {
            return Err(SweepError::protected(None, &entry.path));
        }
        let path = Path::new(&entry.path);
        if !is_user_startup_item(&self.home_dir(), path) {
            return Err(SweepError::protected(None, &entry.path));
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            return Err(SweepError::protected(None, &entry.path));
        };
        let (control, _) = classify_startup_control(
            StartupScope::User,
            StartupKind::StartupFolder,
            file_name,
            Some(&entry.path),
        );
        if control != StartupControl::Controllable {
            return Err(SweepError::protected(None, &entry.path));
        }
        move_to_trash(path, ModuleId::Uninstall)
    }

    fn disk_usage_bytes(&self, path: &Path) -> (u64, u64) {
        use sysinfo::Disks;

        let target_norm = normalize_path_str(&path.to_string_lossy(), true);
        if target_norm.is_empty() {
            return (0, 0);
        }
        let disks = Disks::new_with_refreshed_list();
        let best = disks
            .iter()
            .filter_map(|d| {
                let mount = normalize_path_str(&d.mount_point().to_string_lossy(), true);
                if is_same_or_child(&mount, &target_norm, true) {
                    Some((mount.len(), d))
                } else {
                    None
                }
            })
            .max_by_key(|(len, _)| *len);
        let Some((_, disk)) = best else {
            return (0, 0);
        };
        let total = disk.total_space();
        let used = total.saturating_sub(disk.available_space());
        (used, total)
    }

    fn is_wifi_interface(&self, name: &str) -> bool {
        let lower = name.trim().to_ascii_lowercase();
        lower.contains("wi-fi") || lower.contains("wlan") || lower.contains("wireless")
    }

    fn os_version_string(&self) -> String {
        sysinfo::System::long_os_version()
            .or_else(sysinfo::System::os_version)
            .unwrap_or_default()
    }

    fn run_optimize_task(&self, task_id: &str) -> OptimizeTaskResult {
        match task_id {
            "dns_flush" => {
                let mut cmd = Command::new("ipconfig");
                cmd.arg("/flushdns").creation_flags(CREATE_NO_WINDOW);
                let ok = run_cmd_status_with_timeout(&mut cmd, Duration::from_secs(2))
                    .unwrap_or(false);
                OptimizeTaskResult {
                    id: task_id.to_string(),
                    status: if ok {
                        OptimizeTaskStatus::Executed
                    } else {
                        OptimizeTaskStatus::Failed
                    },
                    reason_key: None,
                    detail: if ok {
                        None
                    } else {
                        Some("ipconfig_flushdns_failed".into())
                    },
                }
            }
            "explorer_restart" => {
                let mut kill_cmd = Command::new("taskkill");
                kill_cmd
                    .arg("/F")
                    .arg("/IM")
                    .arg("explorer.exe")
                    .creation_flags(CREATE_NO_WINDOW);
                let killed = run_cmd_status_with_timeout(&mut kill_cmd, Duration::from_secs(2))
                    .unwrap_or(false);
                if !killed {
                    return OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Failed,
                        reason_key: None,
                        detail: Some("explorer_restart_failed".into()),
                    };
                }
                match Command::new("explorer.exe").spawn() {
                    Ok(_) => OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Executed,
                        reason_key: None,
                        detail: None,
                    },
                    Err(_) => OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Failed,
                        reason_key: None,
                        detail: Some("explorer_restart_failed".into()),
                    },
                }
            }
            "thumbnails_clear" | "icon_cache" => {
                let prefix = if task_id == "thumbnails_clear" {
                    "thumbcache_"
                } else {
                    "iconcache_"
                };
                let local_app_data = std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.home_dir().join("AppData\\Local"));
                let explorer_dir = local_app_data.join("Microsoft\\Windows\\Explorer");
                if is_symlink(&explorer_dir) {
                    return OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Skipped,
                        reason_key: Some("errors.SYMLINK_BLOCKED".to_string()),
                        detail: None,
                    };
                }
                let Ok(entries) = fs::read_dir(&explorer_dir) else {
                    return OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Skipped,
                        reason_key: None,
                        detail: Some("cache_dir_missing".into()),
                    };
                };
                let mut removed = 0usize;
                let mut locked = 0usize;
                for entry in entries.flatten() {
                    let p = entry.path();
                    if is_symlink(&p) || !p.is_file() {
                        continue;
                    }
                    let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                        continue;
                    };
                    let lower = name.to_ascii_lowercase();
                    if !lower.starts_with(prefix) || !lower.ends_with(".db") {
                        continue;
                    }
                    match fs::remove_file(&p) {
                        Ok(()) => removed += 1,
                        Err(_) => locked += 1,
                    }
                }
                if removed == 0 && locked > 0 {
                    OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Skipped,
                        reason_key: None,
                        detail: Some(format!("locked:{locked}")),
                    }
                } else {
                    OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Executed,
                        reason_key: None,
                        detail: Some(format!("removed:{removed},locked:{locked}")),
                    }
                }
            }
            _ => OptimizeTaskResult {
                id: task_id.to_string(),
                status: OptimizeTaskStatus::Skipped,
                reason_key: Some("cap.notSupported".to_string()),
                detail: None,
            },
        }
    }

    fn kill_process(&self, pid: u32, force: bool) -> Result<(), SweepError> {
        if pid <= 1 || pid == std::process::id() {
            return Err(SweepError::new(
                ErrorCode::ProtectedPath,
                None,
                Some(format!("pid:{pid}")),
                false,
            ));
        }
        let mut cmd = Command::new("taskkill");
        cmd.arg("/PID").arg(pid.to_string());
        if force {
            cmd.arg("/F");
        }
        cmd.creation_flags(CREATE_NO_WINDOW);
        match run_cmd_status_with_timeout(&mut cmd, Duration::from_secs(2)) {
            Some(true) => Ok(()),
            Some(false) => Err(SweepError::new(
                ErrorCode::PermissionDenied,
                None,
                Some(format!("pid:{pid}")),
                false,
            )),
            None => Err(SweepError::io(None, format!("kill_failed:{pid}"))),
        }
    }

    fn check_updates(&self, include_ai_cli: bool) -> (Vec<UpdateEntry>, Vec<UpdateSourceError>) {
        let mut entries = Vec::new();
        let mut errors = Vec::new();
        let read_timeout = Duration::from_secs(30);

        let mut winget = Command::new("winget");
        winget.args(["upgrade", "--include-unknown", "--accept-source-agreements"]);
        winget.creation_flags(CREATE_NO_WINDOW);
        if let Some((ok, stdout, stderr)) = run_cmd_output_with_stderr(&mut winget, read_timeout) {
            if ok {
                entries.append(&mut parse_winget_upgrade_table(&String::from_utf8_lossy(
                    &stdout,
                )));
            } else if !stderr.is_empty() {
                let err = classify_update_error(
                    UpdateSource::Winget,
                    &String::from_utf8_lossy(&stderr),
                );
                errors.push(UpdateSourceError {
                    source: UpdateSource::Winget,
                    reason_key: "updates.sourceFailed".to_string(),
                    detail: err.detail,
                });
            }
        }

        let mut scoop = Command::new("scoop");
        scoop.arg("status");
        scoop.creation_flags(CREATE_NO_WINDOW);
        if let Some((ok, stdout, _stderr)) = run_cmd_output_with_stderr(&mut scoop, read_timeout) {
            if ok {
                entries.append(&mut parse_scoop_status(&String::from_utf8_lossy(&stdout)));
            }
        }

        if include_ai_cli {
            let mut npm = Command::new("npm.cmd");
            npm.args(["outdated", "-g", "--json"]);
            npm.creation_flags(CREATE_NO_WINDOW);
            if let Some((_ok, stdout, stderr)) = run_cmd_output_with_stderr(&mut npm, read_timeout) {
                let text = String::from_utf8_lossy(&stdout);
                if !text.trim().is_empty() {
                    match parse_npm_outdated_json(&text) {
                        Ok(mut parsed) => entries.append(&mut parsed),
                        Err(detail) => errors.push(UpdateSourceError {
                            source: UpdateSource::AiCli,
                            reason_key: "updates.sourceFailed".to_string(),
                            detail: Some(detail),
                        }),
                    }
                } else if !stderr.is_empty() {
                    let err = classify_update_error(
                        UpdateSource::AiCli,
                        &String::from_utf8_lossy(&stderr),
                    );
                    errors.push(UpdateSourceError {
                        source: UpdateSource::AiCli,
                        reason_key: "updates.sourceFailed".to_string(),
                        detail: err.detail,
                    });
                }
            }
        }

        (entries, errors)
    }

    fn run_update(&self, entry: &UpdateEntry) -> Result<(), SweepError> {
        let args = build_update_command_args(entry)?;
        let bin = match entry.source {
            UpdateSource::Winget => "winget",
            UpdateSource::Scoop => "scoop",
            UpdateSource::AiCli => "npm.cmd",
            _ => {
                return Err(SweepError::new(
                    ErrorCode::PermissionDenied,
                    None,
                    Some("unsupported_platform".into()),
                    false,
                ));
            }
        };
        let mut cmd = Command::new(bin);
        cmd.args(&args);
        cmd.creation_flags(CREATE_NO_WINDOW);
        match run_cmd_output_with_stderr(&mut cmd, Duration::from_secs(180)) {
            Some((true, _, _)) => Ok(()),
            Some((false, stdout, stderr)) => {
                let err_text = if stderr.is_empty() { stdout } else { stderr };
                Err(classify_update_error(
                    entry.source,
                    &String::from_utf8_lossy(&err_text),
                ))
            }
            None => Err(SweepError::new(
                ErrorCode::IoError,
                None,
                Some("update_timeout".into()),
                true,
            )),
        }
    }

    fn list_external_volumes(&self) -> Vec<ExternalVolume> {
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-Volume | Where-Object { $_.DriveType -eq 'Removable' -and $_.DriveLetter } | Select-Object DriveLetter,FileSystemLabel,Size | ConvertTo-Json -Compress",
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let Some((true, stdout, _)) =
            run_cmd_output_with_stderr(&mut cmd, Duration::from_secs(6))
        else {
            return Vec::new();
        };
        parse_windows_removable_volumes_json(&String::from_utf8_lossy(&stdout))
    }

    fn eject_external_volume(&self, device_id: &str) -> Result<(), SweepError> {
        let trimmed = device_id.trim();
        if !is_valid_disk_device_id(OsKind::Windows, trimmed) {
            return Err(SweepError::new(
                ErrorCode::InvalidPath,
                None,
                Some("invalid_device_id".into()),
                false,
            ));
        }
        let letter = trimmed.trim_end_matches(':').to_ascii_uppercase();
        let script = format!(
            "(New-Object -ComObject Shell.Application).NameSpace(17).ParseName('{letter}:').InvokeVerb('Eject')"
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        match run_cmd_output_with_stderr(&mut cmd, Duration::from_secs(12)) {
            Some((true, _, _)) => Ok(()),
            Some((false, _, stderr)) => Err(SweepError::io(
                None,
                String::from_utf8_lossy(&stderr).trim().chars().take(200).collect::<String>(),
            )),
            None => Err(SweepError::io(None, "eject_timeout")),
        }
    }

    fn privacy_status(&self) -> PrivacyStatus {
        PrivacyStatus {
            camera_active: false,
            microphone_active: false,
            supported: false,
            reason_key: Some("utilities.privacyUnsupported".to_string()),
        }
    }
}
