use std::sync::Arc;

use tauri::State;

use crate::domain::doctor::DoctorReport;
use crate::domain::error::SweepError;
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::doctor_service::DoctorService;
use crate::services::status_service::StatusService;

#[tauri::command]
pub async fn doctor_generate_report(
    status_service: State<'_, Arc<StatusService>>,
    doctor_service: State<'_, Arc<DoctorService>>,
) -> Result<DoctorReport, SweepError> {
    let status_service = status_service.inner().clone();
    let doctor_service = doctor_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        doctor_service.generate_report(adapter.as_ref(), status_service.as_ref(), &settings)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}
