use std::fs;
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::apps::{AppResidual, InstalledAppEntry};
use crate::domain::capabilities::{
    default_capabilities, CapabilitySupport, PermissionStatus, PrivacyPane,
};
use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::optimize::{OptimizePreflight, OptimizeTaskResult, OptimizeTaskStatus};
use crate::domain::rules::process_locks::RunningProcessInfo;
use crate::domain::rules::uninstall::InstalledApp;
use crate::domain::startup::StartupEntry;
use crate::domain::status::{BatteryMetrics, FanMetrics, GpuMetrics};
use crate::domain::types::OsKind;
use crate::infra::fs_safe::is_symlink;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod linux;

#[derive(Debug, Clone)]
pub struct NamedLocation {
    pub category: &'static str,
    pub label: String,
    pub path: PathBuf,
    pub is_browser_profile_root: bool,
}

pub trait PlatformAdapter: Send + Sync {
    fn os_kind(&self) -> OsKind;
    fn home_dir(&self) -> PathBuf;
    fn data_dir(&self) -> PathBuf;
    fn default_scan_roots(&self) -> Vec<PathBuf>;
    fn default_dev_roots(&self) -> Vec<PathBuf>;
    fn trash_dirs(&self) -> Vec<PathBuf>;
    fn junk_locations(&self) -> Vec<NamedLocation>;
    fn app_updater_cache_locations(&self) -> Vec<NamedLocation> {
        Vec::new()
    }
    fn dev_cache_locations(&self) -> Vec<NamedLocation>;
    /// Returns `(name, path, is_default)` for installed rustup toolchains.
    fn rustup_toolchains(&self) -> Vec<(String, PathBuf, bool)> {
        Vec::new()
    }
    fn ai_locations(&self) -> Vec<NamedLocation> {
        Vec::new()
    }
    fn ai_config_files(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn installed_apps(&self) -> Vec<InstalledApp>;
    fn residual_dirs(&self) -> Vec<PathBuf>;
    fn running_exe_paths(&self) -> Vec<String>;
    fn running_processes(&self) -> Vec<RunningProcessInfo> {
        collect_running_processes()
    }
    fn reveal_path(&self, path: &str) -> Result<(), SweepError>;
    fn open_trash(&self) -> Result<(), SweepError>;
    fn full_disk_access_status(&self) -> PermissionStatus {
        PermissionStatus::NotApplicable
    }
    fn capabilities(&self) -> Vec<CapabilitySupport> {
        default_capabilities(self.os_kind(), self.full_disk_access_status()).capabilities
    }
    fn open_system_settings(&self, _pane: PrivacyPane) -> Result<(), SweepError> {
        Err(SweepError::new(
            ErrorCode::PermissionDenied,
            None,
            Some("unsupported_platform".into()),
            false,
        ))
    }
    fn list_installed_app_entries(
        &self,
        _include_cli: bool,
        _data_dir: &Path,
    ) -> Vec<InstalledAppEntry> {
        Vec::new()
    }
    fn inspect_dropped_apps(&self, _paths: &[String], _data_dir: &Path) -> Vec<InstalledAppEntry> {
        Vec::new()
    }
    fn list_app_residuals(
        &self,
        _app: &InstalledAppEntry,
        _other_apps: &[InstalledAppEntry],
    ) -> Vec<AppResidual> {
        Vec::new()
    }
    fn list_startup_entries(&self) -> Vec<StartupEntry> {
        Vec::new()
    }
    fn set_startup_enabled(
        &self,
        _entry: &StartupEntry,
        _enabled: bool,
    ) -> Result<StartupEntry, SweepError> {
        Err(SweepError::new(
            ErrorCode::PermissionDenied,
            None,
            Some("unsupported_platform".into()),
            false,
        ))
    }
    fn remove_orphan_startup(&self, _entry: &StartupEntry) -> Result<(), SweepError> {
        Err(SweepError::new(
            ErrorCode::PermissionDenied,
            None,
            Some("unsupported_platform".into()),
            false,
        ))
    }
    /// Returns `(used_bytes, total_bytes)` for the filesystem containing `path`.
    fn disk_usage_bytes(&self, _path: &Path) -> (u64, u64) {
        (0, 0)
    }
    fn cpu_p_core_count(&self) -> Option<usize> {
        None
    }
    fn cpu_temp_c(&self) -> Option<f32> {
        None
    }
    fn gpu_metrics(&self) -> Option<GpuMetrics> {
        None
    }
    fn battery_metrics(&self) -> Option<BatteryMetrics> {
        None
    }
    fn fan_metrics(&self) -> Option<FanMetrics> {
        None
    }
    fn is_wifi_interface(&self, _name: &str) -> bool {
        false
    }
    fn sip_status(&self) -> Option<String> {
        None
    }
    fn os_version_string(&self) -> String {
        String::new()
    }
    fn optimize_preflight(&self) -> OptimizePreflight {
        OptimizePreflight::default()
    }
    fn run_optimize_task(&self, task_id: &str) -> OptimizeTaskResult {
        OptimizeTaskResult {
            id: task_id.to_string(),
            status: OptimizeTaskStatus::Skipped,
            reason_key: Some("cap.notSupported".to_string()),
            detail: None,
        }
    }
    fn kill_process(&self, _pid: u32, _force: bool) -> Result<(), SweepError> {
        Err(SweepError::new(
            ErrorCode::PermissionDenied,
            None,
            Some("unsupported_platform".into()),
            false,
        ))
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn stable_prefixed_id(prefix: &str, key: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(prefix.as_bytes());
    hasher.update(b":");
    hasher.update(key.as_bytes());
    hasher.finalize().to_hex()[..16].to_string()
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn system_time_to_ms(t: SystemTime) -> Option<i64> {
    t.duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as i64)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn run_cmd_status_with_timeout(
    cmd: &mut std::process::Command,
    timeout: std::time::Duration,
) -> Option<bool> {
    use std::process::Stdio;
    use std::thread;
    use std::time::{Duration, Instant};

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn run_cmd_output_with_status(
    cmd: &mut std::process::Command,
    timeout: std::time::Duration,
) -> Option<(bool, Vec<u8>)> {
    use std::io::Read;
    use std::process::Stdio;
    use std::thread;
    use std::time::{Duration, Instant};

    const MAX_CAPTURE_BYTES: u64 = 1024 * 1024;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.take(MAX_CAPTURE_BYTES).read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    let succeeded = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return None;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
        }
    };
    let bytes = reader.join().ok()?;
    Some((succeeded, bytes))
}

#[cfg(target_os = "macos")]
pub(crate) fn run_cmd_output_with_timeout(
    cmd: &mut std::process::Command,
    timeout: std::time::Duration,
) -> Option<Vec<u8>> {
    run_cmd_output_with_status(cmd, timeout).and_then(|(ok, bytes)| ok.then_some(bytes))
}

#[cfg(unix)]
pub(crate) fn unix_disk_usage_bytes(path: &Path) -> (u64, u64) {
    use std::ffi::CString;
    use std::mem::MaybeUninit;
    use std::os::unix::ffi::OsStrExt;

    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return (0, 0);
    };
    let mut stat = MaybeUninit::<libc::statvfs>::uninit();
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), stat.as_mut_ptr()) };
    if rc != 0 {
        return (0, 0);
    }
    let stat = unsafe { stat.assume_init() };
    #[allow(clippy::unnecessary_cast)]
    let frsize = stat.f_frsize as u64;
    #[allow(clippy::unnecessary_cast)]
    let total = (stat.f_blocks as u64).saturating_mul(frsize);
    #[allow(clippy::unnecessary_cast)]
    let avail = (stat.f_bavail as u64).saturating_mul(frsize);
    let used = total.saturating_sub(avail);
    (used, total)
}

pub fn collect_running_processes() -> Vec<RunningProcessInfo> {
    use sysinfo::{ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| RunningProcessInfo {
            name: p.name().to_string_lossy().to_string(),
            exe_path: p
                .exe()
                .map(|exe| exe.to_string_lossy().to_string())
                .unwrap_or_default(),
        })
        .collect()
}

pub fn collect_running_exe_paths() -> Vec<String> {
    collect_running_processes()
        .into_iter()
        .filter(|p| !p.exe_path.is_empty())
        .map(|p| p.exe_path)
        .collect()
}

fn parse_rustup_default_toolchain(settings_toml: &str) -> Option<String> {
    for raw_line in settings_toml.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            break;
        }
        let Some(rest) = line.strip_prefix("default_toolchain") else {
            continue;
        };
        let Some(val) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let val = val.trim();
        let unquoted = if let Some(inner) = val.strip_prefix('"') {
            let s = inner.strip_suffix('"')?;
            if s.contains('"') {
                return None;
            }
            s
        } else {
            let inner = val.strip_prefix('\'')?;
            let s = inner.strip_suffix('\'')?;
            if s.contains('\'') {
                return None;
            }
            s
        };
        let unquoted = unquoted.trim();
        return if unquoted.is_empty() {
            None
        } else {
            Some(unquoted.to_string())
        };
    }
    None
}

/// Discovers installed rustup toolchains under `<home_dir>/.rustup/toolchains`.
/// Returns an empty list if `default_toolchain` cannot be parsed from `settings.toml`
/// so the active default toolchain is never mistakenly offered for removal.
pub fn discover_rustup_toolchains(home_dir: &Path) -> Vec<(String, PathBuf, bool)> {
    let rustup_dir = home_dir.join(".rustup");
    let settings_path = rustup_dir.join("settings.toml");
    let Ok(settings_toml) = fs::read_to_string(&settings_path) else {
        return Vec::new();
    };
    let Some(default_tc) = parse_rustup_default_toolchain(&settings_toml) else {
        return Vec::new();
    };
    let toolchains_dir = rustup_dir.join("toolchains");
    if is_symlink(&toolchains_dir) || !toolchains_dir.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(&toolchains_dir) else {
        return Vec::new();
    };
    let default_prefix = format!("{default_tc}-");
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if is_symlink(&p) || !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        let is_default = name == default_tc || name.starts_with(&default_prefix);
        out.push((name, p, is_default));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub fn current_adapter() -> Box<dyn PlatformAdapter> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsAdapter)
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsAdapter)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Box::new(linux::LinuxAdapter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn discover_rustup_toolchains_parses_default_exact_and_prefix() {
        let tmp = TempDir::new().unwrap();
        let rustup = tmp.path().join(".rustup");
        let tc_dir = rustup.join("toolchains");
        fs::create_dir_all(tc_dir.join("stable-aarch64-apple-darwin")).unwrap();
        fs::create_dir_all(tc_dir.join("nightly-aarch64-apple-darwin")).unwrap();
        fs::write(
            rustup.join("settings.toml"),
            "version = \"12\"\ndefault_toolchain = \"stable\"\n",
        )
        .unwrap();

        let found = discover_rustup_toolchains(tmp.path());
        assert_eq!(found.len(), 2);
        let nightly = found.iter().find(|(n, _, _)| n == "nightly-aarch64-apple-darwin").unwrap();
        let stable = found.iter().find(|(n, _, _)| n == "stable-aarch64-apple-darwin").unwrap();
        assert!(!nightly.2);
        assert!(stable.2);

        // Exact match also works.
        fs::write(
            rustup.join("settings.toml"),
            "default_toolchain = 'nightly-aarch64-apple-darwin' # active\n",
        )
        .unwrap();
        let found_exact = discover_rustup_toolchains(tmp.path());
        let nightly = found_exact.iter().find(|(n, _, _)| n == "nightly-aarch64-apple-darwin").unwrap();
        let stable = found_exact.iter().find(|(n, _, _)| n == "stable-aarch64-apple-darwin").unwrap();
        assert!(nightly.2);
        assert!(!stable.2);
    }

    #[test]
    fn discover_rustup_toolchains_returns_empty_when_settings_missing_or_unparseable() {
        let tmp = TempDir::new().unwrap();
        let rustup = tmp.path().join(".rustup");
        let tc_dir = rustup.join("toolchains");
        fs::create_dir_all(tc_dir.join("stable-aarch64-apple-darwin")).unwrap();

        // Missing settings.toml
        assert!(discover_rustup_toolchains(tmp.path()).is_empty());

        // Unparseable / empty default_toolchain
        fs::write(rustup.join("settings.toml"), "version = \"12\"\ndefault_toolchain = \"\"\n")
            .unwrap();
        assert!(discover_rustup_toolchains(tmp.path()).is_empty());

        fs::write(rustup.join("settings.toml"), "not valid toml\n").unwrap();
        assert!(discover_rustup_toolchains(tmp.path()).is_empty());

        // Malformed unquoted default_toolchain must be rejected.
        fs::write(rustup.join("settings.toml"), "default_toolchain = foo bar\n").unwrap();
        assert!(discover_rustup_toolchains(tmp.path()).is_empty());
        assert_eq!(parse_rustup_default_toolchain("default_toolchain = stable\n"), None);
        assert_eq!(parse_rustup_default_toolchain("default_toolchain = foo bar\n"), None);
        assert_eq!(parse_rustup_default_toolchain("default_toolchain = \"a\" \"b\"\n"), None);
        assert_eq!(
            parse_rustup_default_toolchain("default_toolchain = \"\"\ndefault_toolchain = \"stable\"\n"),
            None
        );
        assert_eq!(
            parse_rustup_default_toolchain("default_toolchain = ''\ndefault_toolchain = 'stable'\n"),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn disk_usage_bytes_reports_valid_root_stats() {
        let (used, total) = unix_disk_usage_bytes(Path::new("/"));
        assert!(total > 0);
        assert!(used <= total);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn current_adapter_disk_usage_bytes_reports_valid_root_stats() {
        let (used, total) = current_adapter().disk_usage_bytes(Path::new("/"));
        assert!(total > 0);
        assert!(used <= total);
    }
}
