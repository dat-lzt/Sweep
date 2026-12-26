use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::domain::error::SweepError;
use crate::domain::types::{ScanStartRequest, ScanStartResponse};
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::scan_service::ScanService;

#[tauri::command]
pub fn scan_start(
    app: AppHandle,
    scan_service: State<'_, Arc<ScanService>>,
    request: ScanStartRequest,
) -> Result<ScanStartResponse, SweepError> {
    let generation_id = request.generation_id;
    let service = scan_service.inner().clone();
    let cancel = service.register_token(generation_id);

    std::thread::spawn(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        let app_prog = app.clone();
        let app_batch = app.clone();

        let done = service.run_scan_blocking(
            request,
            cancel,
            adapter.as_ref(),
            settings,
            move |payload| {
                let _ = app_prog.emit("sweep://scan-progress", payload);
            },
            move |batch| {
                let _ = app_batch.emit("sweep://scan-item-batch", batch);
            },
        );
        service.finish_token(generation_id);
        let _ = app.emit("sweep://scan-done", done);
    });

    Ok(ScanStartResponse { generation_id })
}

#[tauri::command]
pub fn scan_cancel(scan_service: State<'_, Arc<ScanService>>, generation_id: u64) -> Result<(), SweepError> {
    scan_service.cancel(generation_id);
    Ok(())
}
