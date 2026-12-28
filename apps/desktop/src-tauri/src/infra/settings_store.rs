use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::error::SweepError;
use crate::domain::settings::{normalize_settings, validate_settings, SettingsV1};
use crate::infra::fs_safe::atomic_write_json;

pub fn settings_path(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
}

pub fn load(data_dir: &Path) -> SettingsV1 {
    let path = settings_path(data_dir);
    let Ok(content) = fs::read_to_string(&path) else {
        return SettingsV1::default();
    };
    let Ok(parsed) = serde_json::from_str::<SettingsV1>(&content) else {
        return SettingsV1::default();
    };
    normalize_settings(parsed)
}

pub fn save(
    data_dir: &Path,
    settings: SettingsV1,
    is_windows: bool,
) -> Result<SettingsV1, SweepError> {
    let normalized = normalize_settings(settings);
    validate_settings(&normalized, is_windows)?;
    let path = settings_path(data_dir);
    atomic_write_json(&path, &normalized)?;
    Ok(normalized)
}

pub fn reset(data_dir: &Path, is_windows: bool) -> Result<SettingsV1, SweepError> {
    save(data_dir, SettingsV1::default(), is_windows)
}
