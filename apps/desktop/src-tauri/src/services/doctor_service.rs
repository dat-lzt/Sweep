use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::domain::capabilities::PermissionStatus;
use crate::domain::doctor::{
    format_doctor_markdown, permission_status_label, redact_log_line, DoctorCheckItem,
    DoctorReport, MAX_DOCTOR_LOG_LINES,
};
use crate::domain::settings::SettingsV1;
use crate::domain::status::MemoryPressure;
use crate::infra::fs_safe::is_symlink;
use crate::infra::platform::PlatformAdapter;
use crate::infra::scanner::now_epoch_ms;
use crate::services::status_service::StatusService;

const MAX_LOG_TAIL_BYTES: u64 = 64 * 1024;

#[derive(Debug, Default)]
pub struct DoctorService;

impl DoctorService {
    pub fn new() -> Self {
        Self
    }

    pub fn generate_report(
        &self,
        adapter: &dyn PlatformAdapter,
        status_service: &StatusService,
        settings: &SettingsV1,
    ) -> DoctorReport {
        let snap = status_service.snapshot(adapter, settings.traffic_tracking_enabled);
        let fda_status = adapter.full_disk_access_status();
        let sip_status = adapter.sip_status().map(|s| redact_log_line(&s));
        let os_version = adapter.os_version_string();

        let mut checks = Vec::new();
        checks.push(DoctorCheckItem {
            key: "status.cpuTitle".to_string(),
            status: "ok".to_string(),
            value: format!("{:.1}% ({})", snap.cpu.usage_percent, snap.cpu.brand),
        });

        let mem_pct = if snap.memory.total_bytes > 0 {
            (snap.memory.used_bytes as f64 / snap.memory.total_bytes as f64 * 100.0)
                .clamp(0.0, 100.0)
        } else {
            0.0
        };
        let mem_status = match snap.memory.pressure {
            MemoryPressure::Normal => "ok",
            MemoryPressure::Warn | MemoryPressure::Critical => "warn",
        };
        checks.push(DoctorCheckItem {
            key: "status.memoryTitle".to_string(),
            status: mem_status.to_string(),
            value: format!("{mem_pct:.0}%"),
        });

        let primary_disk = snap
            .disks
            .iter()
            .find(|d| matches!(d.mount.as_str(), "/" | "C:\\" | "c:\\"))
            .or_else(|| snap.disks.first());
        if let Some(disk) = primary_disk {
            let free_pct = if disk.total_bytes > 0 {
                (disk.total_bytes.saturating_sub(disk.used_bytes) as f64
                    / disk.total_bytes as f64
                    * 100.0)
                    .clamp(0.0, 100.0)
            } else {
                100.0
            };
            let disk_status = if disk.total_bytes > 0 && free_pct < 12.0 {
                "warn"
            } else {
                "ok"
            };
            checks.push(DoctorCheckItem {
                key: "status.diskTitle".to_string(),
                status: disk_status.to_string(),
                value: format!("{free_pct:.0}% free"),
            });
        }

        let fda_status_str = match fda_status {
            PermissionStatus::Denied => "warn",
            _ => "ok",
        };
        checks.push(DoctorCheckItem {
            key: "doctor.fdaLabel".to_string(),
            status: fda_status_str.to_string(),
            value: permission_status_label(fda_status).to_string(),
        });

        if let Some(ref sip) = sip_status {
            checks.push(DoctorCheckItem {
                key: "doctor.sipLabel".to_string(),
                status: "ok".to_string(),
                value: sip.clone(),
            });
        }

        if let Some(ref bat) = snap.battery {
            let bat_status = match bat.health_percent {
                Some(h) if h < 85.0 => "warn",
                _ => "ok",
            };
            let bat_value = match bat.health_percent {
                Some(h) => format!("{h:.0}%"),
                None => format!("{:.0}%", bat.percent),
            };
            checks.push(DoctorCheckItem {
                key: "status.batteryTitle".to_string(),
                status: bat_status.to_string(),
                value: bat_value,
            });
        }

        let recent_logs = read_recent_redacted_logs(&adapter.data_dir());

        let mut report = DoctorReport {
            generated_at_ms: now_epoch_ms(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            os_version,
            uptime_secs: snap.uptime_secs,
            health: snap.health,
            fda_status,
            sip_status,
            checks,
            recent_logs,
            markdown: String::new(),
        };
        report.markdown = format_doctor_markdown(&report);
        report
    }
}

fn read_recent_redacted_logs(data_dir: &Path) -> Vec<String> {
    let path = data_dir.join("sweep-debug.log");
    if is_symlink(&path) || !path.is_file() {
        return Vec::new();
    }
    let Ok(mut file) = fs::File::open(&path) else {
        return Vec::new();
    };
    let Ok(len) = file.metadata().map(|m| m.len()) else {
        return Vec::new();
    };
    let start = len.saturating_sub(MAX_LOG_TAIL_BYTES);
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    if file.take(MAX_LOG_TAIL_BYTES).read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = text.lines().collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    let skip = lines.len().saturating_sub(MAX_DOCTOR_LOG_LINES);
    lines[skip..].iter().map(|line| redact_log_line(line)).collect()
}
