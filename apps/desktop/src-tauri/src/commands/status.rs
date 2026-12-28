use std::sync::Arc;

use tauri::State;

use crate::domain::error::SweepError;
use crate::domain::settings::{normalize_settings, validate_settings, SettingsV1};
use crate::domain::status::{ProcessEntry, ProcessSortKey, StatusSnapshot, TrayConfig};
use crate::domain::types::OsKind;
use crate::infra::platform::current_adapter;
use crate::infra::settings_store;
use crate::infra::tray;
use crate::services::status_service::StatusService;

fn merge_tray_config(mut settings: SettingsV1, config: TrayConfig) -> SettingsV1 {
    settings.tray_enabled = config.tray_enabled;
    settings.tray_show_metrics = config.tray_show_metrics;
    settings.tray_hide_dock_icon = if config.tray_enabled {
        config.tray_hide_dock_icon
    } else {
        false
    };
    settings.traffic_tracking_enabled = config.traffic_tracking_enabled;
    settings
}

#[tauri::command]
pub async fn status_snapshot(
    app: tauri::AppHandle,
    service: State<'_, Arc<StatusService>>,
    tray_state: State<'_, tray::TrayState>,
) -> Result<StatusSnapshot, SweepError> {
    let service = service.inner().clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        let settings = settings_store::load(&adapter.data_dir());
        service.snapshot(adapter.as_ref(), settings.traffic_tracking_enabled)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))?;

    if tray_state.shows_metrics() {
        let mem_pct = tray::memory_percent(snapshot.memory.used_bytes, snapshot.memory.total_bytes);
        tray::update_tray_title(&app, snapshot.cpu.usage_percent, mem_pct);
    }

    Ok(snapshot)
}

#[tauri::command]
pub async fn status_list_processes(
    service: State<'_, Arc<StatusService>>,
    sort: ProcessSortKey,
    ascending: bool,
    query: String,
) -> Result<Vec<ProcessEntry>, SweepError> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.list_processes(adapter.as_ref(), sort, ascending, &query)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub async fn status_list_stale_dev_processes(
    service: State<'_, Arc<StatusService>>,
) -> Result<Vec<ProcessEntry>, SweepError> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.list_stale_dev_processes(adapter.as_ref())
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))
}

#[tauri::command]
pub async fn status_kill_process(
    service: State<'_, Arc<StatusService>>,
    pid: u32,
    force: bool,
) -> Result<(), SweepError> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let adapter = current_adapter();
        service.kill_process(adapter.as_ref(), pid, force)
    })
    .await
    .map_err(|e| SweepError::io(None, e.to_string()))?
}

#[tauri::command]
pub fn tray_set_config(
    app: tauri::AppHandle,
    config: TrayConfig,
) -> Result<SettingsV1, SweepError> {
    let adapter = current_adapter();
    let is_win = adapter.os_kind() == OsKind::Windows;
    let prev = settings_store::load(&adapter.data_dir());
    let next = normalize_settings(merge_tray_config(prev.clone(), config));
    validate_settings(&next, is_win)?;
    tray::apply_tray_config(&app, &next)?;
    match settings_store::save(&adapter.data_dir(), next, is_win) {
        Ok(saved) => Ok(saved),
        Err(err) => {
            let _ = tray::apply_tray_config(&app, &prev);
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_tray_config_forces_dock_icon_visible_when_tray_disabled() {
        let disabled = merge_tray_config(
            SettingsV1::default(),
            TrayConfig {
                tray_enabled: false,
                tray_show_metrics: true,
                tray_hide_dock_icon: true,
                traffic_tracking_enabled: true,
            },
        );
        assert!(!disabled.tray_enabled);
        assert!(disabled.tray_show_metrics);
        assert!(!disabled.tray_hide_dock_icon);
        assert!(disabled.traffic_tracking_enabled);

        let enabled = merge_tray_config(
            SettingsV1::default(),
            TrayConfig {
                tray_enabled: true,
                tray_show_metrics: true,
                tray_hide_dock_icon: true,
                traffic_tracking_enabled: false,
            },
        );
        assert!(enabled.tray_enabled);
        assert!(enabled.tray_hide_dock_icon);
        assert!(!enabled.traffic_tracking_enabled);
    }
}
