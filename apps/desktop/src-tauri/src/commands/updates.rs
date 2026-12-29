use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::domain::error::SweepError;
use crate::domain::settings::SettingsV1;
use crate::domain::types::OsKind;
use crate::domain::updates::{UpdateCheckResult, UpdateRunRequest, UpdateRunResponse};
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::updates_service::UpdatesService;

#[tauri::command]
pub async fn updates_check(
    updates_service: State<'_, Arc<UpdatesService>>,
    one_time_consent: Option<bool>,
) -> Result<UpdateCheckResult, SweepError> {
    let service = updates_service.inner().clone();
    let consent = one_time_consent.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        service.check_updates(adapter.as_ref(), &settings, consent)
    })
    .await
    .map_err(|e| SweepError::io(None, format!("updates_check_join:{e}")))?
}

#[tauri::command]
pub async fn updates_run(
    app: AppHandle,
    updates_service: State<'_, Arc<UpdatesService>>,
    request: UpdateRunRequest,
) -> Result<UpdateRunResponse, SweepError> {
    let adapter: Arc<dyn crate::infra::platform::PlatformAdapter> = Arc::from(current_adapter());
    let settings = settings_store::load(&adapter.data_dir());
    let app_prog = app.clone();
    let app_done = app.clone();
    updates_service.run_updates(
        adapter,
        settings,
        request,
        move |payload| {
            let _ = app_prog.emit("sweep://updates-progress", payload);
        },
        move |payload| {
            let _ = app_done.emit("sweep://updates-done", payload);
        },
    )
}

#[tauri::command]
pub fn updates_cancel(
    updates_service: State<'_, Arc<UpdatesService>>,
    generation_id: u64,
) {
    updates_service.cancel(generation_id);
}

#[tauri::command]
pub fn updates_ignore(
    updates_service: State<'_, Arc<UpdatesService>>,
    id: String,
    version: Option<String>,
) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let data_dir = adapter.data_dir();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let settings = settings_store::load(&data_dir);
    updates_service.ignore_update(settings, id, version, &data_dir, is_win)
}

#[tauri::command]
pub fn updates_unignore(
    updates_service: State<'_, Arc<UpdatesService>>,
    id: String,
) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let data_dir = adapter.data_dir();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let settings = settings_store::load(&data_dir);
    updates_service.unignore_update(settings, id, &data_dir, is_win)
}
