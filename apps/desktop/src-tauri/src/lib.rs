use std::sync::Arc;

use tauri::Manager;

use crate::services::apps_service::AppsService;
use crate::services::clean_service::CleanService;
use crate::services::diskmap_service::DiskMapService;
use crate::services::doctor_service::DoctorService;
use crate::services::optimize_service::OptimizeService;
use crate::services::scan_service::ScanService;
use crate::services::startup_service::StartupService;
use crate::services::status_service::StatusService;
use crate::services::updates_service::UpdatesService;
use crate::services::utilities_service::UtilitiesService;

pub mod commands;
pub mod domain;
pub mod infra;
pub mod services;

#[cfg(target_os = "macos")]
fn set_dock_icon() {
    let path = std::env::temp_dir().join("sweep-dock-icon.png");
    if std::fs::write(&path, include_bytes!("../icons/icon.png")).is_err() {
        return;
    }
    let Some(marker) = objc2::MainThreadMarker::new() else {
        return;
    };
    use objc2::AnyThread;
    let ns_path = objc2_foundation::NSString::from_str(&path.to_string_lossy());
    let Some(image) = objc2_app_kit::NSImage::initWithContentsOfFile(
        objc2_app_kit::NSImage::alloc(),
        &ns_path,
    ) else {
        return;
    };
    // Ensure dev binary displays the Sweep icon in the Dock.
    unsafe {
        objc2_app_kit::NSApplication::sharedApplication(marker)
            .setApplicationIconImage(Some(&image));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let scan_service = Arc::new(ScanService::new());
    let clean_service = Arc::new(CleanService::new());
    let apps_service = Arc::new(AppsService::new());
    let startup_service = Arc::new(StartupService::new());
    let diskmap_service = Arc::new(DiskMapService::new());
    let optimize_service = Arc::new(OptimizeService::new());
    let status_service = Arc::new(StatusService::new());
    let doctor_service = Arc::new(DoctorService::new());
    let updates_service = Arc::new(UpdatesService::new());
    let utilities_service = Arc::new(UtilitiesService::new());
    let tray_state = infra::tray::TrayState::default();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(scan_service)
        .manage(clean_service)
        .manage(apps_service)
        .manage(startup_service)
        .manage(diskmap_service)
        .manage(optimize_service)
        .manage(status_service)
        .manage(doctor_service)
        .manage(updates_service)
        .manage(utilities_service)
        .manage(tray_state)
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let keep_resident = window
                        .app_handle()
                        .try_state::<infra::tray::TrayState>()
                        .is_some_and(|state| infra::tray::should_hide_on_close(state.is_enabled()));
                    if keep_resident {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .setup(|app| {
            #[cfg(target_os = "macos")]
            set_dock_icon();
            let adapter = infra::platform::current_adapter();
            let settings = infra::settings_store::load(&adapter.data_dir());
            if settings.tray_enabled {
                let _ = infra::tray::apply_tray_config(app.handle(), &settings);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::scan::scan_start,
            commands::scan::scan_cancel,
            commands::clean::clean_start,
            commands::clean::clean_cancel,
            commands::data::load_settings,
            commands::data::save_settings,
            commands::data::reset_settings,
            commands::data::load_history,
            commands::data::clear_history,
            commands::data::add_whitelist,
            commands::data::remove_whitelist,
            commands::system::reveal_path,
            commands::system::open_trash,
            commands::system::export_report,
            commands::system::export_markdown_report,
            commands::system::export_text_file,
            commands::system::system_info,
            commands::capabilities::get_capabilities,
            commands::capabilities::open_system_settings,
            commands::apps::apps_list,
            commands::apps::apps_inspect_drop,
            commands::apps::apps_residuals,
            commands::apps::apps_uninstall,
            commands::startup::startup_list,
            commands::startup::startup_set_enabled,
            commands::startup::startup_remove_orphan,
            commands::diskmap::diskmap_scan_start,
            commands::diskmap::diskmap_scan_cancel,
            commands::diskmap::diskmap_trash_items,
            commands::diskmap::diskmap_largest_files,
            commands::optimize::optimize_list_tasks,
            commands::optimize::optimize_run,
            commands::status::status_snapshot,
            commands::status::status_list_processes,
            commands::status::status_list_stale_dev_processes,
            commands::status::status_kill_process,
            commands::status::tray_set_config,
            commands::doctor::doctor_generate_report,
            commands::updates::updates_check,
            commands::updates::updates_run,
            commands::updates::updates_cancel,
            commands::updates::updates_ignore,
            commands::updates::updates_unignore,
            commands::utilities::utilities_get_keep_awake,
            commands::utilities::utilities_set_keep_awake,
            commands::utilities::utilities_list_volumes,
            commands::utilities::utilities_eject_volume,
            commands::utilities::utilities_privacy_status,
            commands::utilities::utilities_toggle_tray_popover,
        ])
        .run(tauri::generate_context!())
        .expect("Failed to run Sweep application");
}
