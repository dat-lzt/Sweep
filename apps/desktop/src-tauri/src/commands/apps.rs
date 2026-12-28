use std::sync::Arc;

use tauri::State;

use crate::domain::apps::{AppResidual, InstalledAppEntry, UninstallRequest, UninstallResult};
use crate::domain::error::SweepError;
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::apps_service::AppsService;

#[tauri::command]
pub async fn apps_list(
    apps_service: State<'_, Arc<AppsService>>,
    include_cli: Option<bool>,
) -> Result<Vec<InstalledAppEntry>, SweepError> {
    let service = apps_service.inner().clone();
    let include = include_cli.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        service.list_apps(adapter.as_ref(), include, &settings)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub async fn apps_inspect_drop(
    apps_service: State<'_, Arc<AppsService>>,
    paths: Vec<String>,
) -> Result<Vec<InstalledAppEntry>, SweepError> {
    let service = apps_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.inspect_dropped_apps(adapter.as_ref(), &paths)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub async fn apps_residuals(
    apps_service: State<'_, Arc<AppsService>>,
    app_id: String,
) -> Result<Vec<AppResidual>, SweepError> {
    let service = apps_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        service.list_residuals(adapter.as_ref(), &app_id, &settings)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))?
}

#[tauri::command]
pub async fn apps_uninstall(
    apps_service: State<'_, Arc<AppsService>>,
    request: UninstallRequest,
) -> Result<UninstallResult, SweepError> {
    let service = apps_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        service.uninstall(adapter.as_ref(), request, &settings)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))?
}
