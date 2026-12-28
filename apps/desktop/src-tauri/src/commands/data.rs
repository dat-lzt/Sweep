use tauri::AppHandle;

use crate::domain::error::SweepError;
use crate::domain::history::CleanHistoryEntry;
use crate::domain::path_guard::{expand_tilde, normalize_path_str, validate_whitelist_pattern};
use crate::domain::settings::{normalize_settings, validate_settings, SettingsV1};
use crate::domain::types::OsKind;
use crate::infra::logger;
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::infra::tray;
use crate::services::history_service;

#[tauri::command]
pub fn load_settings() -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let settings = settings_store::load(&adapter.data_dir());
    logger::set_enabled(settings.debug_log);
    Ok(settings)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: SettingsV1) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let prev = settings_store::load(&adapter.data_dir());
    let next = normalize_settings(settings);
    validate_settings(&next, is_win)?;
    tray::apply_tray_config(&app, &next)?;
    let saved = match settings_store::save(&adapter.data_dir(), next, is_win) {
        Ok(saved) => saved,
        Err(err) => {
            let _ = tray::apply_tray_config(&app, &prev);
            return Err(err);
        }
    };
    logger::set_enabled(saved.debug_log);
    Ok(saved)
}

#[tauri::command]
pub fn reset_settings(app: AppHandle) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let prev = settings_store::load(&adapter.data_dir());
    let next = SettingsV1::default();
    tray::apply_tray_config(&app, &next)?;
    let saved = match settings_store::reset(&adapter.data_dir(), is_win) {
        Ok(saved) => saved,
        Err(err) => {
            let _ = tray::apply_tray_config(&app, &prev);
            return Err(err);
        }
    };
    logger::set_enabled(saved.debug_log);
    Ok(saved)
}

#[tauri::command]
pub fn load_history() -> Result<Vec<CleanHistoryEntry>, SweepError> {
    Ok(history_service::load_history())
}

#[tauri::command]
pub fn clear_history() -> Result<(), SweepError> {
    history_service::clear_history()
}

#[tauri::command]
pub fn add_whitelist(path: String) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let home = adapter.home_dir().to_string_lossy().to_string();
    let validated = validate_whitelist_pattern(&path, is_win)?;
    let expanded = expand_tilde(&validated, &home, is_win);
    let normalized = validate_whitelist_pattern(&expanded, is_win)?;
    let mut settings = settings_store::load(&adapter.data_dir());
    settings.whitelist.push(normalized);
    settings_store::save(&adapter.data_dir(), settings, is_win)
}

#[tauri::command]
pub fn remove_whitelist(path: String) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let target = normalize_path_str(&path, is_win);
    let mut settings = settings_store::load(&adapter.data_dir());
    settings
        .whitelist
        .retain(|entry| normalize_path_str(entry, is_win) != target);
    settings_store::save(&adapter.data_dir(), settings, is_win)
}
