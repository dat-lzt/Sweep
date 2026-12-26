use std::path::PathBuf;
use std::process::Command;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::rules::uninstall::InstalledApp;
use crate::domain::types::OsKind;
use crate::infra::platform::{collect_running_exe_paths, NamedLocation, PlatformAdapter};

pub struct WindowsAdapter;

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

    fn dev_cache_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let local = home.join("AppData\\Local");
        let candidates = [
            ("npm cache", home.join("AppData\\Roaming\\npm-cache")),
            ("pnpm store", local.join("pnpm\\store")),
            ("yarn cache", local.join("Yarn\\Cache")),
            ("pip cache", local.join("pip\\Cache")),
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

    fn installed_apps(&self) -> Vec<InstalledApp> {
        let mut apps = Vec::new();
        for root in [
            PathBuf::from("C:\\Program Files"),
            PathBuf::from("C:\\Program Files (x86)"),
            self.home_dir().join("AppData\\Local\\Programs"),
        ] {
            let Ok(entries) = std::fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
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
}
