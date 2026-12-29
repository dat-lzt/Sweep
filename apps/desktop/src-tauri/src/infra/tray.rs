use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::domain::error::SweepError;
use crate::domain::settings::SettingsV1;

pub const TRAY_ID: &str = "sweep-tray";
pub const TRAY_POPOVER_LABEL: &str = "tray-popover";
const MENU_OPEN_ID: &str = "open";
const MENU_QUIT_ID: &str = "quit";

#[derive(Clone, Debug, Default)]
pub struct TrayState {
    enabled: Arc<AtomicBool>,
    show_metrics: Arc<AtomicBool>,
    hide_dock_icon: Arc<AtomicBool>,
}

impl TrayState {
    pub fn new(settings: &SettingsV1) -> Self {
        let state = Self::default();
        state.set_from_settings(settings);
        state
    }

    pub fn set_from_settings(&self, settings: &SettingsV1) {
        let enabled = settings.tray_enabled;
        self.enabled.store(enabled, Ordering::Release);
        self.show_metrics
            .store(enabled && settings.tray_show_metrics, Ordering::Release);
        self.hide_dock_icon
            .store(enabled && settings.tray_hide_dock_icon, Ordering::Release);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    pub fn shows_metrics(&self) -> bool {
        self.is_enabled() && self.show_metrics.load(Ordering::Acquire)
    }

    pub fn hides_dock_icon(&self) -> bool {
        self.is_enabled() && self.hide_dock_icon.load(Ordering::Acquire)
    }
}

pub fn should_hide_on_close(tray_enabled: bool) -> bool {
    tray_enabled
}

pub fn memory_percent(used_bytes: u64, total_bytes: u64) -> f32 {
    if total_bytes == 0 {
        return 0.0;
    }
    ((used_bytes as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32
}

pub fn format_tray_title(cpu_percent: f32, mem_percent: f32) -> String {
    let cpu = if cpu_percent.is_finite() {
        cpu_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let mem = if mem_percent.is_finite() {
        mem_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("CPU {cpu:.0}% · MEM {mem:.0}%")
}

pub fn restore_main_window(app: &AppHandle) {
    if let Some(pop) = app.get_webview_window(TRAY_POPOVER_LABEL) {
        let _ = pop.hide();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn toggle_tray_popover(app: &AppHandle) -> Result<(), SweepError> {
    if let Some(win) = app.get_webview_window(TRAY_POPOVER_LABEL) {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.set_focus();
        }
        return Ok(());
    }
    let builder = WebviewWindowBuilder::new(
        app,
        TRAY_POPOVER_LABEL,
        WebviewUrl::App("index.html?view=tray".into()),
    )
    .title("Sweep")
    .inner_size(360.0, 520.0)
    .resizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(true);
    let win = builder
        .build()
        .map_err(|e| SweepError::io(None, format!("tray_popover_build:{e}")))?;
    let win_blur = win.clone();
    win.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Focused(false)) {
            let _ = win_blur.hide();
        }
    });
    Ok(())
}

pub fn apply_tray_config(app: &AppHandle, settings: &SettingsV1) -> Result<(), SweepError> {
    if !settings.tray_enabled {
        let _ = app.remove_tray_by_id(TRAY_ID);
        #[cfg(target_os = "macos")]
        {
            let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        }
        if let Some(state) = app.try_state::<TrayState>() {
            state.set_from_settings(settings);
        }
        return Ok(());
    }

    if app.tray_by_id(TRAY_ID).is_none() {
        let open_item = MenuItem::with_id(app, MENU_OPEN_ID, "Open Sweep", true, None::<&str>)
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        let quit_item = MenuItem::with_id(app, MENU_QUIT_ID, "Quit Sweep", true, None::<&str>)
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        let menu = Menu::with_items(app, &[&open_item, &quit_item])
            .map_err(|e| SweepError::io(None, e.to_string()))?;

        let mut builder = TrayIconBuilder::with_id(TRAY_ID)
            .menu(&menu)
            .tooltip("Sweep")
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id.as_ref() {
                MENU_OPEN_ID => restore_main_window(app),
                MENU_QUIT_ID => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let _ = toggle_tray_popover(tray.app_handle());
                }
            });

        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }

        builder
            .build(app)
            .map_err(|e| SweepError::io(None, e.to_string()))?;
    }

    if !settings.tray_show_metrics {
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            let _ = tray.set_title(None::<&str>);
        }
    }

    #[cfg(target_os = "macos")]
    {
        let policy = if settings.tray_hide_dock_icon {
            tauri::ActivationPolicy::Accessory
        } else {
            tauri::ActivationPolicy::Regular
        };
        let _ = app.set_activation_policy(policy);
    }

    // Flip live TrayState only after the tray icon exists so CloseRequested never hides without a tray.
    if let Some(state) = app.try_state::<TrayState>() {
        state.set_from_settings(settings);
    }
    Ok(())
}

pub fn update_tray_title(app: &AppHandle, cpu_percent: f32, mem_percent: f32) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let title = format_tray_title(cpu_percent, mem_percent);
        let _ = tray.set_title(Some(title.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_state_gates_metrics_and_dock_icon_on_enabled() {
        let mut settings = SettingsV1 {
            tray_show_metrics: true,
            tray_hide_dock_icon: true,
            ..Default::default()
        };

        let state = TrayState::new(&settings);
        assert!(!state.is_enabled());
        assert!(!state.shows_metrics());
        assert!(!state.hides_dock_icon());
        assert!(!should_hide_on_close(state.is_enabled()));

        settings.tray_enabled = true;
        state.set_from_settings(&settings);
        assert!(state.is_enabled());
        assert!(state.shows_metrics());
        assert!(state.hides_dock_icon());
        assert!(should_hide_on_close(state.is_enabled()));

        settings.tray_enabled = false;
        state.set_from_settings(&settings);
        assert!(!state.is_enabled());
        assert!(!state.shows_metrics());
        assert!(!state.hides_dock_icon());
    }

    #[test]
    fn format_tray_title_and_memory_percent_clamp_values() {
        assert_eq!(memory_percent(0, 0), 0.0);
        assert_eq!(memory_percent(500, 1000), 50.0);
        assert_eq!(memory_percent(2000, 1000), 100.0);
        assert_eq!(format_tray_title(23.4, 67.8), "CPU 23% · MEM 68%");
        assert_eq!(format_tray_title(-5.0, 150.0), "CPU 0% · MEM 100%");
        assert_eq!(format_tray_title(f32::NAN, f32::INFINITY), "CPU 0% · MEM 0%");
    }
}
