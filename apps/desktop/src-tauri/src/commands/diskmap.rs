use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::domain::diskmap::{DiskMapScanRequest, DiskMapScanStartResponse, DiskNode};
use crate::domain::error::SweepError;
use crate::domain::types::CleanDonePayload;
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::diskmap_service::DiskMapService;

#[tauri::command]
pub fn diskmap_scan_start(
    app: AppHandle,
    diskmap_service: State<'_, Arc<DiskMapService>>,
    request: DiskMapScanRequest,
) -> Result<DiskMapScanStartResponse, SweepError> {
    let generation_id = request.generation_id;
    let service = diskmap_service.inner().clone();
    let cancel = service.register_token(generation_id);

    std::thread::spawn(move || {
        let adapter = current_adapter();
        let app_prog = app.clone();
        let done = service.run_scan_blocking(request, cancel, adapter.as_ref(), move |payload| {
            let _ = app_prog.emit("sweep://diskmap-progress", payload);
        });
        service.finish_token(generation_id);
        let _ = app.emit("sweep://diskmap-done", done);
    });

    Ok(DiskMapScanStartResponse { generation_id })
}

#[tauri::command]
pub fn diskmap_scan_cancel(
    diskmap_service: State<'_, Arc<DiskMapService>>,
    generation_id: u64,
) -> Result<(), SweepError> {
    diskmap_service.cancel(generation_id);
    Ok(())
}

#[tauri::command]
pub async fn diskmap_trash_items(
    diskmap_service: State<'_, Arc<DiskMapService>>,
    scan_generation_id: u64,
    node_ids: Vec<String>,
) -> Result<CleanDonePayload, SweepError> {
    let service = diskmap_service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        service.trash_items(adapter.as_ref(), scan_generation_id, &node_ids, &settings)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub fn diskmap_largest_files(
    diskmap_service: State<'_, Arc<DiskMapService>>,
    scan_generation_id: u64,
    limit: Option<usize>,
) -> Result<Vec<DiskNode>, SweepError> {
    Ok(diskmap_service.largest_files(scan_generation_id, limit))
}
