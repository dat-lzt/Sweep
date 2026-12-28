use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::domain::error::SweepError;
use crate::domain::types::{CleanStartRequest, CleanStartResponse};
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::services::clean_service::CleanService;
use crate::services::scan_service::ScanService;

#[tauri::command]
pub fn clean_start(
    app: AppHandle,
    clean_service: State<'_, Arc<CleanService>>,
    scan_service: State<'_, Arc<ScanService>>,
    request: CleanStartRequest,
) -> Result<CleanStartResponse, SweepError> {
    let generation_id = request.generation_id;
    let snapshot = scan_service.get_snapshot(request.scan_generation_id);
    let service = clean_service.inner().clone();
    let cancel = service.register_token(generation_id);

    std::thread::spawn(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        let running_procs = adapter.running_processes();
        let app_prog = app.clone();

        let done = service.run_clean_blocking(
            request,
            snapshot,
            cancel,
            adapter.as_ref(),
            &settings,
            &running_procs,
            move |payload| {
                let _ = app_prog.emit("sweep://clean-progress", payload);
            },
        );
        service.finish_token(generation_id);
        let _ = app.emit("sweep://clean-done", done);
    });

    Ok(CleanStartResponse { generation_id })
}

#[tauri::command]
pub fn clean_cancel(
    clean_service: State<'_, Arc<CleanService>>,
    generation_id: u64,
) -> Result<(), SweepError> {
    clean_service.cancel(generation_id);
    Ok(())
}
