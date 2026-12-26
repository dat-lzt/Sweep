use std::path::PathBuf;

use crate::domain::error::SweepError;
use crate::domain::rules::uninstall::InstalledApp;
use crate::domain::types::OsKind;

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
    fn dev_cache_locations(&self) -> Vec<NamedLocation>;
    fn installed_apps(&self) -> Vec<InstalledApp>;
    fn residual_dirs(&self) -> Vec<PathBuf>;
    fn running_exe_paths(&self) -> Vec<String>;
    fn reveal_path(&self, path: &str) -> Result<(), SweepError>;
    fn open_trash(&self) -> Result<(), SweepError>;
}

pub fn collect_running_exe_paths() -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .filter_map(|p| p.exe())
        .map(|p| p.to_string_lossy().to_string())
        .collect()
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
