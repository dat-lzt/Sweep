use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::rules::uninstall::InstalledApp;
use crate::domain::types::OsKind;
use crate::infra::platform::{collect_running_exe_paths, NamedLocation, PlatformAdapter};

pub struct MacOsAdapter;

fn extract_plist_string(xml: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let start = xml.find(&needle)? + needle.len();
    let rest = &xml[start..];
    let s_start = rest.find("<string>")? + "<string>".len();
    let s_end = rest[s_start..].find("</string>")?;
    let val = rest[s_start..s_start + s_end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

fn read_app_bundle(bundle_path: &Path) -> Option<InstalledApp> {
    let file_name = bundle_path.file_name()?.to_str()?;
    let fallback_name = file_name.strip_suffix(".app").unwrap_or(file_name);
    let plist_path = bundle_path.join("Contents/Info.plist");
    let xml = fs::read_to_string(&plist_path).ok();
    let name = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleDisplayName"))
        .or_else(|| xml.as_deref().and_then(|x| extract_plist_string(x, "CFBundleName")))
        .unwrap_or_else(|| fallback_name.to_string());
    let bundle_id = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleIdentifier"));
    let version = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleShortVersionString"));
    Some(InstalledApp {
        name,
        bundle_id,
        install_path: bundle_path.to_string_lossy().to_string(),
        version,
    })
}

impl PlatformAdapter for MacOsAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::MacOs
    }

    fn home_dir(&self) -> PathBuf {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    }

    fn data_dir(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| self.home_dir().join("Library/Application Support"))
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
        ["Projects", "Developer", "Code", "Work", "src"]
            .iter()
            .map(|name| home.join(name))
            .filter(|p| p.is_dir())
            .collect()
    }

    fn trash_dirs(&self) -> Vec<PathBuf> {
        let t = self.home_dir().join(".Trash");
        if t.exists() {
            vec![t]
        } else {
            Vec::new()
        }
    }

    fn junk_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let lib = home.join("Library");
        let mut out = vec![
            NamedLocation {
                category: "app_cache",
                label: "User Caches".into(),
                path: lib.join("Caches"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "logs",
                label: "User Logs".into(),
                path: lib.join("Logs"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "crash_reports",
                label: "Diagnostic Reports".into(),
                path: lib.join("Logs/DiagnosticReports"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "temp",
                label: "Temporary Directory".into(),
                path: std::env::temp_dir(),
                is_browser_profile_root: false,
            },
        ];

        let browser_profiles = [
            ("Chrome", "Application Support/Google/Chrome"),
            ("Chrome Canary", "Application Support/Google/Chrome Canary"),
            ("Edge", "Application Support/Microsoft Edge"),
            ("Brave", "Application Support/BraveSoftware/Brave-Browser"),
            ("Arc", "Application Support/Arc/User Data"),
            ("Firefox", "Application Support/Firefox/Profiles"),
            ("Safari Cache", "Caches/com.apple.Safari"),
        ];
        for (label, rel) in browser_profiles {
            let p = lib.join(rel);
            if p.exists() {
                out.push(NamedLocation {
                    category: "browser_cache",
                    label: label.into(),
                    path: p,
                    is_browser_profile_root: rel.starts_with("Application Support/"),
                });
            }
        }
        out
    }

    fn dev_cache_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let lib = home.join("Library");
        let candidates = [
            ("npm cache", home.join(".npm/_cacache")),
            ("pnpm store", lib.join("pnpm/store")),
            ("yarn cache", lib.join("Caches/Yarn")),
            ("pip cache", lib.join("Caches/pip")),
            ("Cargo cache", home.join(".cargo/registry/cache")),
            ("Go module cache", home.join("go/pkg/mod/cache")),
            ("Homebrew cache", lib.join("Caches/Homebrew")),
            ("Xcode DerivedData", lib.join("Developer/Xcode/DerivedData")),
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
        let roots = [PathBuf::from("/Applications"), self.home_dir().join("Applications")];
        let mut apps = Vec::new();
        for root in roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("app") && p.is_dir() {
                    if let Some(app) = read_app_bundle(&p) {
                        apps.push(app);
                    }
                }
            }
        }
        apps.sort_by_key(|a| a.name.to_ascii_lowercase());
        apps
    }

    fn residual_dirs(&self) -> Vec<PathBuf> {
        let lib = self.home_dir().join("Library");
        [
            "Application Support",
            "Caches",
            "Preferences",
            "Logs",
            "Containers",
            "Saved Application State",
        ]
        .iter()
        .map(|sub| lib.join(sub))
        .filter(|p| p.is_dir())
        .collect()
    }

    fn running_exe_paths(&self) -> Vec<String> {
        collect_running_exe_paths()
    }

    fn reveal_path(&self, path: &str) -> Result<(), SweepError> {
        let status = Command::new("open")
            .arg("-R")
            .arg(path)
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
        let trash_dir = self.home_dir().join(".Trash");
        let status = Command::new("open")
            .arg(trash_dir)
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(SweepError::io(None, "failed to open Trash"))
        }
    }
}
