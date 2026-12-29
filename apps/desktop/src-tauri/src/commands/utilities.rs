use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::domain::error::SweepError;
use crate::domain::utilities::{ExternalVolume, KeepAwakeMode, KeepAwakeStatus, PrivacyStatus};
use crate::infra::platform::current_adapter;
use crate::infra::tray;
use crate::services::utilities_service::UtilitiesService;

#[tauri::command]
pub fn utilities_get_keep_awake(
    utilities_service: State<'_, Arc<UtilitiesService>>,
) -> KeepAwakeStatus {
    utilities_service.get_keep_awake()
}

#[tauri::command]
pub fn utilities_set_keep_awake(
    utilities_service: State<'_, Arc<UtilitiesService>>,
    mode: KeepAwakeMode,
) -> Result<KeepAwakeStatus, SweepError> {
    utilities_service.set_keep_awake(mode)
}

#[tauri::command]
pub async fn utilities_list_volumes(
    utilities_service: State<'_, Arc<UtilitiesService>>,
) -> Result<Vec<ExternalVolume>, SweepError> {
    let service = utilities_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.list_volumes(adapter.as_ref())
    })
    .await
    .map_err(|e| SweepError::io(None, format!("volumes_list_join:{e}")))
}

#[tauri::command]
pub async fn utilities_eject_volume(
    utilities_service: State<'_, Arc<UtilitiesService>>,
    device_id: String,
) -> Result<(), SweepError> {
    let service = utilities_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.eject_volume(adapter.as_ref(), &device_id)
    })
    .await
    .map_err(|e| SweepError::io(None, format!("volume_eject_join:{e}")))?
}

#[tauri::command]
pub async fn utilities_privacy_status(
    utilities_service: State<'_, Arc<UtilitiesService>>,
) -> Result<PrivacyStatus, SweepError> {
    let service = utilities_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.privacy_status(adapter.as_ref())
    })
    .await
    .map_err(|e| SweepError::io(None, format!("privacy_status_join:{e}")))
}

#[tauri::command]
pub fn utilities_toggle_tray_popover(app: AppHandle, action: Option<String>) -> Result<(), SweepError> {
    match action.as_deref() {
        Some("openMain") => {
            tray::restore_main_window(&app);
            Ok(())
        }
        Some("openCleanScreen") => {
            tray::restore_main_window(&app);
            let _ = app.emit("sweep://open-clean-screen", ());
            Ok(())
        }
        Some("quit") => {
            app.exit(0);
            Ok(())
        }
        _ => tray::toggle_tray_popover(&app),
    }
}
