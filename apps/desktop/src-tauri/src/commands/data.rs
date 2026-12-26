use crate::domain::error::SweepError;
use crate::domain::history::CleanHistoryEntry;
use crate::domain::path_guard::normalize_path_str;
use crate::domain::settings::SettingsV1;
use crate::domain::types::OsKind;
use crate::infra::logger;
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::history_service;

#[tauri::command]
pub fn load_settings() -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let settings = settings_store::load(&adapter.data_dir());
    logger::set_enabled(settings.debug_log);
    Ok(settings)
}

#[tauri::command]
pub fn save_settings(settings: SettingsV1) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let saved = settings_store::save(&adapter.data_dir(), settings)?;
    logger::set_enabled(saved.debug_log);
    Ok(saved)
}

#[tauri::command]
pub fn reset_settings() -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let saved = settings_store::reset(&adapter.data_dir())?;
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
    let normalized = normalize_path_str(&path, is_win);
    if normalized.is_empty() {
        return Err(SweepError::invalid_path(None, "empty whitelist path"));
    }
    let mut settings = settings_store::load(&adapter.data_dir());
    settings.whitelist.push(normalized);
    settings_store::save(&adapter.data_dir(), settings)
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
    settings_store::save(&adapter.data_dir(), settings)
}
