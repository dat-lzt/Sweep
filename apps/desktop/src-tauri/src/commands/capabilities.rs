use crate::domain::capabilities::{CapabilityReport, PermissionState, PrivacyPane};
use crate::domain::error::SweepError;
use crate::infra::platform::current_adapter;

#[tauri::command]
pub fn get_capabilities() -> Result<CapabilityReport, SweepError> {
    let adapter = current_adapter();
    let full_disk_access = adapter.full_disk_access_status();
    let capabilities = adapter.capabilities();
    Ok(CapabilityReport {
        permissions: PermissionState { full_disk_access },
        capabilities,
    })
}

#[tauri::command]
pub fn open_system_settings(pane: PrivacyPane) -> Result<(), SweepError> {
    let adapter = current_adapter();
    adapter.open_system_settings(pane)
}
