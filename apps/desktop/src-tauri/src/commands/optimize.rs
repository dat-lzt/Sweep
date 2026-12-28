use std::sync::Arc;

use tauri::State;

use crate::domain::error::SweepError;
use crate::domain::optimize::{OptimizeRunResult, OptimizeTask};
use crate::infra::platform::current_adapter;
use crate::services::optimize_service::OptimizeService;

#[tauri::command]
pub async fn optimize_list_tasks(
    service: State<'_, Arc<OptimizeService>>,
) -> Result<Vec<OptimizeTask>, SweepError> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.list_tasks(adapter.as_ref())
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub async fn optimize_run(
    service: State<'_, Arc<OptimizeService>>,
    task_ids: Vec<String>,
) -> Result<OptimizeRunResult, SweepError> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.run_tasks(adapter.as_ref(), &task_ids)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}
