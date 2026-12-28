use crate::domain::error::SweepError;
use crate::domain::path_guard::protected_summary;
use crate::domain::types::{ScanReport, SystemInfo};
use crate::infra::platform::current_adapter;
use crate::services::report_service;

#[tauri::command]
pub fn system_info() -> Result<SystemInfo, SweepError> {
    let adapter = current_adapter();
    let os_kind = adapter.os_kind();
    Ok(SystemInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        home_dir: adapter.home_dir().to_string_lossy().to_string(),
        default_scan_roots: adapter
            .default_scan_roots()
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        default_dev_roots: adapter
            .default_dev_roots()
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        protected_summary: protected_summary(os_kind),
    })
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), SweepError> {
    let adapter = current_adapter();
    adapter.reveal_path(&path)
}

#[tauri::command]
pub fn open_trash() -> Result<(), SweepError> {
    let adapter = current_adapter();
    adapter.open_trash()
}

#[tauri::command]
pub fn export_report(path: String, report: ScanReport) -> Result<(), SweepError> {
    report_service::export_report(&path, &report)
}

#[tauri::command]
pub fn export_markdown_report(path: String, report: ScanReport) -> Result<(), SweepError> {
    report_service::export_markdown_report(&path, &report)
}

#[tauri::command]
pub fn export_text_file(path: String, content: String) -> Result<(), SweepError> {
    report_service::export_text_file(&path, &content)
}
