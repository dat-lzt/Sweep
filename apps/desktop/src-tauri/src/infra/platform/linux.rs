use std::path::PathBuf;
use std::process::Command;

use crate::domain::error::SweepError;
use crate::domain::rules::uninstall::InstalledApp;
use crate::domain::types::OsKind;
use crate::infra::platform::{collect_running_exe_paths, NamedLocation, PlatformAdapter};

pub struct LinuxAdapter;

impl PlatformAdapter for LinuxAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::Linux
    }

    fn home_dir(&self) -> PathBuf {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    }

    fn data_dir(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| self.home_dir().join(".config"))
            .join("sweep")
    }

    fn default_scan_roots(&self) -> Vec<PathBuf> {
        let dl = self.home_dir().join("Downloads");
        if dl.exists() { vec![dl] } else { Vec::new() }
    }

    fn default_dev_roots(&self) -> Vec<PathBuf> {
        let home = self.home_dir();
        ["Projects", "Code", "Developer"]
            .iter()
            .map(|n| home.join(n))
            .filter(|p| p.is_dir())
            .collect()
    }

    fn trash_dirs(&self) -> Vec<PathBuf> {
        let p = self.home_dir().join(".local/share/Trash/files");
        if p.exists() { vec![p] } else { Vec::new() }
    }

    fn junk_locations(&self) -> Vec<NamedLocation> {
        vec![NamedLocation {
            category: "app_cache",
            label: "User Cache".into(),
            path: self.home_dir().join(".cache"),
            is_browser_profile_root: false,
        }]
    }

    fn dev_cache_locations(&self) -> Vec<NamedLocation> {
        Vec::new()
    }

    fn installed_apps(&self) -> Vec<InstalledApp> {
        Vec::new()
    }

    fn residual_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn running_exe_paths(&self) -> Vec<String> {
        collect_running_exe_paths()
    }

    fn reveal_path(&self, path: &str) -> Result<(), SweepError> {
        let parent = PathBuf::from(path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(path));
        Command::new("xdg-open")
            .arg(parent)
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        Ok(())
    }

    fn open_trash(&self) -> Result<(), SweepError> {
        Command::new("xdg-open")
            .arg("trash:///")
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        Ok(())
    }
}
