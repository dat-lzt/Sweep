use std::sync::Arc;

use tauri::State;

use crate::domain::error::SweepError;
use crate::domain::startup::StartupEntry;
use crate::infra::platform::current_adapter;
use crate::services::startup_service::StartupService;

#[tauri::command]
pub async fn startup_list(
    startup_service: State<'_, Arc<StartupService>>,
) -> Result<Vec<StartupEntry>, SweepError> {
    let service = startup_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.list_startup(adapter.as_ref())
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub async fn startup_set_enabled(
    startup_service: State<'_, Arc<StartupService>>,
    id: String,
    enabled: bool,
) -> Result<StartupEntry, SweepError> {
    let service = startup_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.set_enabled(adapter.as_ref(), &id, enabled)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))?
}

#[tauri::command]
pub async fn startup_remove_orphan(
    startup_service: State<'_, Arc<StartupService>>,
    id: String,
) -> Result<(), SweepError> {
    let service = startup_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.remove_orphan(adapter.as_ref(), &id)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))?
}
