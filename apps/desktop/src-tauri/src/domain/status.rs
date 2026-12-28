use serde::{Deserialize, Serialize};

use crate::domain::types::OsKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthGrade {
    Excellent,
    Good,
    Fair,
    Attention,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthScore {
    pub score: u8,
    pub grade: HealthGrade,
    pub reason_keys: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryPressure {
    Normal,
    Warn,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProcessSortKey {
    Memory,
    Cpu,
    Name,
    Pid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuMetrics {
    pub usage_percent: f32,
    pub core_usages: Vec<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p_core_count: Option<usize>,
    pub load_avg_1m: f32,
    pub load_avg_5m: f32,
    pub load_avg_15m: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_c: Option<f32>,
    pub brand: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuMetrics {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_percent: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_c: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryMetrics {
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub pressure: MemoryPressure,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryMetrics {
    pub percent: f32,
    pub charging: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_watts: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_percent: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_remaining_mins: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMetrics {
    pub mount: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
    pub read_bytes_per_sec: u64,
    pub write_bytes_per_sec: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temp_c: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkMetrics {
    pub interface_name: String,
    pub is_wifi: bool,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracked_7d_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracked_30d_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FanMetrics {
    pub rpm: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rpm: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub timestamp_ms: i64,
    pub uptime_secs: u64,
    pub chip_name: String,
    pub health: HealthScore,
    pub cpu: CpuMetrics,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu: Option<GpuMetrics>,
    pub memory: MemoryMetrics,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery: Option<BatteryMetrics>,
    pub disks: Vec<DiskMetrics>,
    pub network: NetworkMetrics,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fans: Option<FanMetrics>,
    pub process_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe_path: Option<String>,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_impact: Option<f32>,
    pub protected: bool,
    pub is_stale_dev: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayConfig {
    pub tray_enabled: bool,
    pub tray_show_metrics: bool,
    pub tray_hide_dock_icon: bool,
    pub traffic_tracking_enabled: bool,
}

pub const SECS_PER_DAY: u64 = 86_400;
pub const MAX_TRAFFIC_DAYS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficDayBucket {
    pub day_index: u64,
    pub bytes: u64,
}

pub fn record_traffic_bytes(
    buckets: &mut Vec<TrafficDayBucket>,
    now_epoch_secs: u64,
    delta_bytes: u64,
) {
    let today = now_epoch_secs / SECS_PER_DAY;
    let cutoff = today.saturating_sub(MAX_TRAFFIC_DAYS - 1);
    buckets.retain(|b| b.day_index >= cutoff && b.day_index <= today);
    if delta_bytes > 0 {
        if let Some(existing) = buckets.iter_mut().find(|b| b.day_index == today) {
            existing.bytes = existing.bytes.saturating_add(delta_bytes);
        } else {
            buckets.push(TrafficDayBucket {
                day_index: today,
                bytes: delta_bytes,
            });
            buckets.sort_by_key(|b| b.day_index);
        }
    }
    if buckets.len() > MAX_TRAFFIC_DAYS as usize {
        let excess = buckets.len() - MAX_TRAFFIC_DAYS as usize;
        buckets.drain(0..excess);
    }
}

pub fn rolling_traffic_totals(buckets: &[TrafficDayBucket], now_epoch_secs: u64) -> (u64, u64) {
    let today = now_epoch_secs / SECS_PER_DAY;
    let cutoff_7d = today.saturating_sub(6);
    let cutoff_30d = today.saturating_sub(MAX_TRAFFIC_DAYS - 1);
    let mut total_7d: u64 = 0;
    let mut total_30d: u64 = 0;
    for b in buckets {
        if b.day_index > today {
            continue;
        }
        if b.day_index >= cutoff_30d {
            total_30d = total_30d.saturating_add(b.bytes);
            if b.day_index >= cutoff_7d {
                total_7d = total_7d.saturating_add(b.bytes);
            }
        }
    }
    (total_7d, total_30d)
}

const VIRTUAL_NIC_PREFIXES: &[&str] = &[
    "utun",
    "tun",
    "tap",
    "ppp",
    "wg",
    "ipsec",
    "awdl",
    "llw",
    "anpi",
    "bridge",
    "gif",
    "stf",
    "docker",
    "veth",
    "vmnet",
    "vboxnet",
    "tailscale",
    "zerotier",
    "clash",
    "mihomo",
    "surge",
    "npcap",
    "wintun",
    "teredo",
    "isatap",
];

const UNIX_PROTECTED_PROCESSES: &[&str] = &[
    "kernel_task",
    "launchd",
    "windowserver",
    "loginwindow",
    "syslogd",
    "notifyd",
    "cfprefsd",
    "coreaudiod",
    "securityd",
    "opendirectoryd",
    "mds",
    "diskarbitrationd",
    "systemd",
    "dbus-daemon",
    "sweep",
];

const WINDOWS_PROTECTED_PROCESSES: &[&str] = &[
    "system",
    "system idle process",
    "idle",
    "csrss",
    "smss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "svchost",
    "dwm",
    "registry",
    "memory compression",
    "sweep",
];

const STALE_DEV_MIN_MEMORY_BYTES: u64 = 50 * 1024 * 1024;

const STALE_DEV_PROCESS_NAMES: &[&str] = &[
    "node",
    "vite",
    "esbuild",
    "webpack",
    "next-server",
    "tsx",
    "chrome-headless-shell",
    "headless_shell",
    "chromium",
    "playwright",
    "chromedriver",
    "geckodriver",
    "gradle",
    "kotlin-daemon",
    "rustc",
    "sccache",
    "tsc",
];

const STALE_DEV_PATH_MARKERS: &[&str] = &[
    "/playwright/",
    "/ms-playwright/",
    "/.cache/puppeteer/",
];

pub fn compute_memory_pressure(
    used_bytes: u64,
    total_bytes: u64,
    swap_used_bytes: u64,
    swap_total_bytes: u64,
) -> MemoryPressure {
    if total_bytes == 0 {
        return MemoryPressure::Normal;
    }
    let mem_ratio = used_bytes as f64 / total_bytes as f64;
    let swap_ratio = if swap_total_bytes > 0 {
        swap_used_bytes as f64 / swap_total_bytes as f64
    } else {
        0.0
    };
    if mem_ratio >= 0.90 || swap_ratio >= 0.75 {
        MemoryPressure::Critical
    } else if mem_ratio >= 0.78 || swap_ratio >= 0.40 {
        MemoryPressure::Warn
    } else {
        MemoryPressure::Normal
    }
}

pub fn compute_health_score(
    cpu_percent: f32,
    memory: &MemoryMetrics,
    disks: &[DiskMetrics],
    battery: Option<&BatteryMetrics>,
) -> HealthScore {
    let mut score: i32 = 100;
    let mut reason_keys: Vec<String> = Vec::new();

    if cpu_percent >= 85.0 {
        score -= 20;
        reason_keys.push("status.reasonHighCpu".to_string());
    } else if cpu_percent >= 65.0 {
        score -= 10;
        reason_keys.push("status.reasonHighCpu".to_string());
    }

    match memory.pressure {
        MemoryPressure::Critical => {
            score -= 22;
            reason_keys.push("status.reasonHighMem".to_string());
        }
        MemoryPressure::Warn => {
            score -= 12;
            reason_keys.push("status.reasonHighMem".to_string());
        }
        MemoryPressure::Normal => {}
    }

    if memory.swap_total_bytes > 0
        && memory.swap_used_bytes as f64 / memory.swap_total_bytes as f64 >= 0.50
    {
        score -= 10;
        reason_keys.push("status.reasonHighSwap".to_string());
    }

    let primary_disk = disks
        .iter()
        .find(|d| matches!(d.mount.as_str(), "/" | "C:\\" | "c:\\"))
        .or_else(|| disks.first());
    if let Some(disk) = primary_disk {
        if disk.total_bytes > 0 {
            let free_ratio =
                (disk.total_bytes.saturating_sub(disk.used_bytes)) as f64 / disk.total_bytes as f64;
            if free_ratio < 0.05 {
                score -= 25;
                reason_keys.push("status.reasonLowDisk".to_string());
            } else if free_ratio < 0.12 {
                score -= 12;
                reason_keys.push("status.reasonLowDisk".to_string());
            }
        }
    }

    if let Some(health_percent) = battery.and_then(|b| b.health_percent) {
        if health_percent < 75.0 {
            score -= 15;
            reason_keys.push("status.reasonBatteryWear".to_string());
        } else if health_percent < 85.0 {
            score -= 8;
            reason_keys.push("status.reasonBatteryWear".to_string());
        }
    }

    let score = score.clamp(0, 100) as u8;
    let grade = if score >= 85 {
        HealthGrade::Excellent
    } else if score >= 70 {
        HealthGrade::Good
    } else if score >= 50 {
        HealthGrade::Fair
    } else {
        HealthGrade::Attention
    };

    if reason_keys.is_empty() {
        reason_keys.push("status.reasonHealthy".to_string());
    }

    HealthScore {
        score,
        grade,
        reason_keys,
    }
}

pub fn is_virtual_network_interface(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    if lower.is_empty() {
        return false;
    }
    if lower == "lo"
        || lower.starts_with("loopback")
        || lower
            .strip_prefix("lo")
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    {
        return true;
    }
    VIRTUAL_NIC_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

pub fn is_protected_process(pid: u32, self_pid: u32, name: &str, os_kind: OsKind) -> bool {
    if pid <= 1 || pid == self_pid {
        return true;
    }
    let normalized = name.trim().to_lowercase();
    match os_kind {
        OsKind::MacOs | OsKind::Linux => UNIX_PROTECTED_PROCESSES.contains(&normalized.as_str()),
        OsKind::Windows => {
            let base = normalized.strip_suffix(".exe").unwrap_or(&normalized);
            WINDOWS_PROTECTED_PROCESSES.contains(&base)
        }
    }
}

pub fn is_stale_dev_process(
    name: &str,
    exe_path: Option<&str>,
    cpu_percent: f32,
    memory_bytes: u64,
) -> bool {
    if !cpu_percent.is_finite() || cpu_percent >= 2.0 || memory_bytes < STALE_DEV_MIN_MEMORY_BYTES {
        return false;
    }
    let normalized = name.trim().to_lowercase();
    let base = normalized.strip_suffix(".exe").unwrap_or(&normalized);
    if STALE_DEV_PROCESS_NAMES.contains(&base) {
        return true;
    }
    exe_path.is_some_and(|path| {
        let norm_path = path.to_lowercase().replace('\\', "/");
        STALE_DEV_PATH_MARKERS
            .iter()
            .any(|marker| norm_path.contains(marker))
    })
}

pub fn sort_processes(procs: &mut [ProcessEntry], key: ProcessSortKey, ascending: bool) {
    procs.sort_by(|a, b| {
        let primary = match key {
            ProcessSortKey::Memory => a.memory_bytes.cmp(&b.memory_bytes),
            ProcessSortKey::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
            ProcessSortKey::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name)),
            ProcessSortKey::Pid => a.pid.cmp(&b.pid),
        };
        let ordered = if ascending {
            primary
        } else {
            primary.reverse()
        };
        ordered.then_with(|| a.pid.cmp(&b.pid))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_enums_serialize_camelcase() {
        assert_eq!(
            serde_json::to_string(&HealthGrade::Excellent).unwrap(),
            "\"excellent\""
        );
        assert_eq!(
            serde_json::to_string(&MemoryPressure::Critical).unwrap(),
            "\"critical\""
        );
        assert_eq!(
            serde_json::from_str::<ProcessSortKey>("\"memory\"").unwrap(),
            ProcessSortKey::Memory
        );
        assert_eq!(
            serde_json::to_string(&ProcessSortKey::Pid).unwrap(),
            "\"pid\""
        );
    }

    #[test]
    fn status_snapshot_roundtrip_and_exact_field_names() {
        let snapshot = StatusSnapshot {
            timestamp_ms: 1_700_000_000_000,
            uptime_secs: 3600,
            chip_name: "Apple M3".into(),
            health: HealthScore {
                score: 92,
                grade: HealthGrade::Excellent,
                reason_keys: vec!["status.reasonHealthy".into()],
            },
            cpu: CpuMetrics {
                usage_percent: 18.5,
                core_usages: vec![10.0, 27.0],
                p_core_count: Some(4),
                load_avg_1m: 1.25,
                load_avg_5m: 1.5,
                load_avg_15m: 1.75,
                temp_c: None,
                brand: "Apple M3".into(),
            },
            gpu: None,
            memory: MemoryMetrics {
                used_bytes: 8_000_000_000,
                total_bytes: 16_000_000_000,
                swap_used_bytes: 0,
                swap_total_bytes: 1_000_000_000,
                pressure: MemoryPressure::Normal,
            },
            battery: Some(BatteryMetrics {
                percent: 80.0,
                charging: false,
                power_watts: Some(6.5),
                cycle_count: Some(120),
                health_percent: Some(96.0),
                time_remaining_mins: None,
            }),
            disks: vec![DiskMetrics {
                mount: "/".into(),
                used_bytes: 100_000,
                total_bytes: 500_000,
                read_bytes_per_sec: 1024,
                write_bytes_per_sec: 2048,
                smart_status: Some("Verified".into()),
                temp_c: None,
            }],
            network: NetworkMetrics {
                interface_name: "en0".into(),
                is_wifi: true,
                rx_bytes_per_sec: 512,
                tx_bytes_per_sec: 256,
                tracked_7d_bytes: Some(10_000),
                tracked_30d_bytes: Some(40_000),
            },
            fans: None,
            process_count: 250,
        };

        let val = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(val["cpu"]["pCoreCount"], 4);
        assert_eq!(val["cpu"]["loadAvg1m"], 1.25);
        assert_eq!(val["cpu"]["loadAvg5m"], 1.5);
        assert_eq!(val["cpu"]["loadAvg15m"], 1.75);
        assert!(val["cpu"].get("tempC").is_none());
        assert!(val.get("gpu").is_none());
        assert!(val.get("fans").is_none());
        assert_eq!(val["network"]["tracked7dBytes"], 10_000);
        assert_eq!(val["network"]["tracked30dBytes"], 40_000);

        let decoded: StatusSnapshot = serde_json::from_value(val).unwrap();
        assert_eq!(decoded, snapshot);
    }

    #[test]
    fn process_entry_and_tray_config_roundtrip() {
        let entry = ProcessEntry {
            pid: 1234,
            name: "node".into(),
            exe_path: None,
            memory_bytes: 524_288_000,
            cpu_percent: 3.5,
            energy_impact: None,
            protected: false,
            is_stale_dev: true,
            origin: Some("vite".into()),
        };
        let val = serde_json::to_value(&entry).unwrap();
        assert!(val.get("exePath").is_none());
        assert!(val.get("energyImpact").is_none());
        assert_eq!(val["isStaleDev"], true);
        assert_eq!(
            serde_json::from_value::<ProcessEntry>(val).unwrap(),
            entry
        );

        let cfg = TrayConfig::default();
        assert!(!cfg.tray_enabled);
        assert!(!cfg.tray_show_metrics);
        assert!(!cfg.tray_hide_dock_icon);
        assert!(!cfg.traffic_tracking_enabled);
        let cfg_val = serde_json::to_value(cfg).unwrap();
        assert_eq!(cfg_val["trayEnabled"], false);
        assert_eq!(cfg_val["trayShowMetrics"], false);
        assert_eq!(cfg_val["trayHideDockIcon"], false);
        assert_eq!(cfg_val["trafficTrackingEnabled"], false);
    }

    fn make_memory(used: u64, total: u64, swap_used: u64, swap_total: u64) -> MemoryMetrics {
        MemoryMetrics {
            used_bytes: used,
            total_bytes: total,
            swap_used_bytes: swap_used,
            swap_total_bytes: swap_total,
            pressure: compute_memory_pressure(used, total, swap_used, swap_total),
        }
    }

    fn make_disk(mount: &str, used: u64, total: u64) -> DiskMetrics {
        DiskMetrics {
            mount: mount.into(),
            used_bytes: used,
            total_bytes: total,
            read_bytes_per_sec: 0,
            write_bytes_per_sec: 0,
            smart_status: None,
            temp_c: None,
        }
    }

    fn make_battery(health_percent: Option<f32>) -> BatteryMetrics {
        BatteryMetrics {
            percent: 80.0,
            charging: false,
            power_watts: None,
            cycle_count: None,
            health_percent,
            time_remaining_mins: None,
        }
    }

    fn make_proc(pid: u32, name: &str, cpu: f32, mem: u64) -> ProcessEntry {
        ProcessEntry {
            pid,
            name: name.into(),
            exe_path: None,
            memory_bytes: mem,
            cpu_percent: cpu,
            energy_impact: None,
            protected: false,
            is_stale_dev: false,
            origin: None,
        }
    }

    #[test]
    fn memory_pressure_thresholds() {
        assert_eq!(
            compute_memory_pressure(0, 0, 100, 100),
            MemoryPressure::Normal
        );
        assert_eq!(
            compute_memory_pressure(77, 100, 39, 100),
            MemoryPressure::Normal
        );
        assert_eq!(
            compute_memory_pressure(78, 100, 0, 0),
            MemoryPressure::Warn
        );
        assert_eq!(
            compute_memory_pressure(50, 100, 40, 100),
            MemoryPressure::Warn
        );
        assert_eq!(
            compute_memory_pressure(89, 100, 74, 100),
            MemoryPressure::Warn
        );
        assert_eq!(
            compute_memory_pressure(90, 100, 0, 0),
            MemoryPressure::Critical
        );
        assert_eq!(
            compute_memory_pressure(10, 100, 75, 100),
            MemoryPressure::Critical
        );
    }

    #[test]
    fn health_score_grades_reasons_and_primary_disk() {
        let healthy = compute_health_score(
            15.0,
            &make_memory(40, 100, 0, 100),
            &[make_disk("/", 50, 100)],
            Some(&make_battery(Some(96.0))),
        );
        assert_eq!(healthy.score, 100);
        assert_eq!(healthy.grade, HealthGrade::Excellent);
        assert_eq!(healthy.reason_keys, vec!["status.reasonHealthy"]);

        // Mild penalties: CPU 65 (-10), Mem Warn (-12), Disk 10% free (-12), Battery 80 (-8) => 58 Fair
        let fair = compute_health_score(
            65.0,
            &make_memory(78, 100, 0, 100),
            &[make_disk("C:\\", 90, 100)],
            Some(&make_battery(Some(80.0))),
        );
        assert_eq!(fair.score, 58);
        assert_eq!(fair.grade, HealthGrade::Fair);
        assert_eq!(
            fair.reason_keys,
            vec![
                "status.reasonHighCpu",
                "status.reasonHighMem",
                "status.reasonLowDisk",
                "status.reasonBatteryWear",
            ]
        );

        // Good boundary: CPU 65 (-10), Battery 80 (-8) => 82 Good
        let good = compute_health_score(
            65.0,
            &make_memory(50, 100, 0, 0),
            &[make_disk("/", 50, 100)],
            Some(&make_battery(Some(80.0))),
        );
        assert_eq!(good.score, 82);
        assert_eq!(good.grade, HealthGrade::Good);

        // Severe penalties: CPU 90 (-20), Mem Critical (-22), Swap 50% (-10),
        // Disk 3% free (-25), Battery 70 (-15) => 8 Attention
        let attention = compute_health_score(
            90.0,
            &make_memory(92, 100, 50, 100),
            &[
                make_disk("/Volumes/Data", 10, 100),
                make_disk("c:\\", 97, 100),
            ],
            Some(&make_battery(Some(70.0))),
        );
        assert_eq!(attention.score, 8);
        assert_eq!(attention.grade, HealthGrade::Attention);
        assert_eq!(
            attention.reason_keys,
            vec![
                "status.reasonHighCpu",
                "status.reasonHighMem",
                "status.reasonHighSwap",
                "status.reasonLowDisk",
                "status.reasonBatteryWear",
            ]
        );

        // Fallback to first disk when no root mount exists; skip zero-sized disk.
        let fallback = compute_health_score(
            10.0,
            &make_memory(10, 100, 0, 0),
            &[make_disk("/data", 96, 100)],
            None,
        );
        assert_eq!(fallback.score, 75);
        assert_eq!(fallback.grade, HealthGrade::Good);
        assert_eq!(fallback.reason_keys, vec!["status.reasonLowDisk"]);

        // Zero-sized disk is ignored; battery health None gives no wear penalty.
        let zero_disk = compute_health_score(
            10.0,
            &make_memory(10, 100, 0, 0),
            &[make_disk("/", 0, 0)],
            Some(&make_battery(None)),
        );
        assert_eq!(zero_disk.score, 100);
        assert_eq!(zero_disk.grade, HealthGrade::Excellent);

        // Exact grade boundary tests and empty disk list.
        // 85 Excellent: battery wear < 75 (-15) => 85
        let exact_85 = compute_health_score(
            10.0,
            &make_memory(10, 100, 0, 0),
            &[],
            Some(&make_battery(Some(70.0))),
        );
        assert_eq!(exact_85.score, 85);
        assert_eq!(exact_85.grade, HealthGrade::Excellent);

        // 70 Good: CPU 65 (-10), Mem Warn (-12), battery wear 80 (-8) => 70
        let exact_70 = compute_health_score(
            65.0,
            &make_memory(78, 100, 0, 0),
            &[],
            Some(&make_battery(Some(80.0))),
        );
        assert_eq!(exact_70.score, 70);
        assert_eq!(exact_70.grade, HealthGrade::Good);

        // 68 Fair: CPU 90 (-20), Mem Warn (-12) => 68
        let fair_68 = compute_health_score(
            90.0,
            &make_memory(78, 100, 0, 0),
            &[],
            None,
        );
        assert_eq!(fair_68.score, 68);
        assert_eq!(fair_68.grade, HealthGrade::Fair);

        // 50 Fair: CPU 85 (-20), Mem Critical (-22), battery wear 80 (-8) => 50
        let exact_50 = compute_health_score(
            85.0,
            &make_memory(90, 100, 0, 0),
            &[],
            Some(&make_battery(Some(80.0))),
        );
        assert_eq!(exact_50.score, 50);
        assert_eq!(exact_50.grade, HealthGrade::Fair);

        // 48 Attention: Mem Warn (-12), Disk 3% free (-25), battery wear 70 (-15) => 48
        let below_50 = compute_health_score(
            10.0,
            &make_memory(78, 100, 0, 0),
            &[make_disk("/", 97, 100)],
            Some(&make_battery(Some(70.0))),
        );
        assert_eq!(below_50.score, 48);
        assert_eq!(below_50.grade, HealthGrade::Attention);
    }

    #[test]
    fn virtual_vs_physical_network_interfaces() {
        for nic in [
            "lo",
            "lo0",
            "LO1",
            "  utun3 ",
            "tun0",
            "tap0",
            "ppp0",
            "wg0",
            "ipsec0",
            "awdl0",
            "llw0",
            "anpi0",
            "bridge0",
            "gif0",
            "stf0",
            "docker0",
            "vethabc123",
            "vmnet8",
            "vboxnet0",
            "tailscale0",
            "zerotier",
            "clash-meta",
            "mihomo",
            "surge0",
            "Npcap Loopback Adapter",
            "Wintun Userspace Tunnel",
            "Teredo Tunneling",
            "isatap.local",
            "Loopback Pseudo-Interface 1",
        ] {
            assert!(is_virtual_network_interface(nic), "expected virtual: {nic}");
        }

        for nic in [
            "",
            "   ",
            "en0",
            "en1",
            "eth0",
            "wlan0",
            "Wi-Fi",
            "Ethernet",
            "Local Area Connection",
            "wlp3s0",
        ] {
            assert!(
                !is_virtual_network_interface(nic),
                "expected physical: {nic}"
            );
        }
    }

    #[test]
    fn protected_processes_across_oses() {
        assert!(is_protected_process(0, 500, "node", OsKind::MacOs));
        assert!(is_protected_process(1, 500, "node", OsKind::Linux));
        assert!(is_protected_process(500, 500, "node", OsKind::Windows));

        for name in [
            "kernel_task",
            "launchd",
            "WindowServer",
            "loginwindow",
            "syslogd",
            "notifyd",
            "cfprefsd",
            "coreaudiod",
            "securityd",
            "opendirectoryd",
            "mds",
            "diskarbitrationd",
            "systemd",
            "dbus-daemon",
            "Sweep",
        ] {
            assert!(
                is_protected_process(999, 500, name, OsKind::MacOs),
                "expected macOS protected: {name}"
            );
            assert!(
                is_protected_process(999, 500, name, OsKind::Linux),
                "expected Linux protected: {name}"
            );
        }
        assert!(!is_protected_process(
            999,
            500,
            "svchost.exe",
            OsKind::MacOs
        ));
        assert!(!is_protected_process(999, 500, "node", OsKind::MacOs));

        for name in [
            "System",
            "System Idle Process",
            "idle",
            "csrss.exe",
            "SMSS.EXE",
            "wininit",
            "winlogon.exe",
            "services",
            "lsass.exe",
            "svchost.exe",
            "dwm.exe",
            "Registry",
            "Memory Compression",
            "Sweep.exe",
        ] {
            assert!(
                is_protected_process(999, 500, name, OsKind::Windows),
                "expected Windows protected: {name}"
            );
        }
        assert!(!is_protected_process(
            999,
            500,
            "launchd",
            OsKind::Windows
        ));
        assert!(!is_protected_process(
            999,
            500,
            "node.exe",
            OsKind::Windows
        ));
    }

    #[test]
    fn stale_dev_process_rules_and_thresholds() {
        let min_mem = 50 * 1024 * 1024;
        assert!(is_stale_dev_process("node", None, 0.5, min_mem));
        assert!(is_stale_dev_process("VITE.EXE", None, 1.99, min_mem + 1024));
        assert!(is_stale_dev_process("next-server", None, 0.0, min_mem));
        assert!(is_stale_dev_process(
            "chrome-headless-shell",
            None,
            0.1,
            min_mem
        ));
        assert!(is_stale_dev_process("kotlin-daemon", None, 0.1, min_mem));
        assert!(is_stale_dev_process("sccache", None, 0.0, min_mem));
        assert!(is_stale_dev_process("tsc", None, 0.0, min_mem));
        assert!(is_stale_dev_process(
            "custom-bin",
            Some("/Users/dev/Library/Caches/ms-playwright/chromium/chrome"),
            0.2,
            min_mem
        ));
        assert!(is_stale_dev_process(
            "custom-bin",
            Some("/tmp/playwright/runner"),
            0.2,
            min_mem
        ));
        assert!(is_stale_dev_process(
            "custom-bin",
            Some("C:\\Users\\dev\\.cache\\puppeteer\\chrome.exe"),
            0.2,
            min_mem
        ));

        // Too busy or too small or unrecognized
        assert!(!is_stale_dev_process("node", None, 2.0, min_mem));
        assert!(!is_stale_dev_process("node", None, 0.1, min_mem - 1));
        assert!(!is_stale_dev_process("node", None, f32::NAN, min_mem));
        assert!(!is_stale_dev_process("safari", None, 0.1, min_mem * 4));
    }

    #[test]
    fn sort_processes_orders_and_tie_breaks_by_pid_ascending() {
        let mut procs = vec![
            make_proc(30, "beta", 5.0, 200),
            make_proc(10, "Alpha", 5.0, 200),
            make_proc(20, "alpha", 12.0, 500),
            make_proc(5, "gamma", 1.0, 50),
        ];

        sort_processes(&mut procs, ProcessSortKey::Memory, false);
        let mem_desc_pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(mem_desc_pids, vec![20, 10, 30, 5]);

        sort_processes(&mut procs, ProcessSortKey::Memory, true);
        let mem_asc_pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(mem_asc_pids, vec![5, 10, 30, 20]);

        sort_processes(&mut procs, ProcessSortKey::Cpu, false);
        let cpu_desc_pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(cpu_desc_pids, vec![20, 10, 30, 5]);

        sort_processes(&mut procs, ProcessSortKey::Name, true);
        let name_asc_pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(name_asc_pids, vec![10, 20, 30, 5]);

        sort_processes(&mut procs, ProcessSortKey::Pid, false);
        let pid_desc: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(pid_desc, vec![30, 20, 10, 5]);

        sort_processes(&mut procs, ProcessSortKey::Pid, true);
        let pid_asc: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(pid_asc, vec![5, 10, 20, 30]);
    }

    #[test]
    fn rolling_traffic_buckets_compute_distinct_7d_and_30d_and_prune_old_days() {
        let mut buckets: Vec<TrafficDayBucket> = (69..=100_u64)
            .map(|day| TrafficDayBucket {
                day_index: day,
                bytes: 100,
            })
            .collect();
        // Future bucket should also be ignored/pruned.
        buckets.push(TrafficDayBucket {
            day_index: 101,
            bytes: 9_999,
        });

        let now_secs = 100 * SECS_PER_DAY + 3600;
        record_traffic_bytes(&mut buckets, now_secs, 50);

        // Days 71..=100 kept (30 days); day 69, 70 (>= 30 days old) and 101 (future) pruned.
        assert_eq!(buckets.len(), 30);
        assert_eq!(buckets.first().unwrap().day_index, 71);
        assert_eq!(buckets.last().unwrap().day_index, 100);
        assert_eq!(buckets.last().unwrap().bytes, 150);

        let (total_7d, total_30d) = rolling_traffic_totals(&buckets, now_secs);
        // 7d = days 94..=100 = 6 * 100 + 150 = 750; 30d = days 71..=100 = 29 * 100 + 150 = 3050.
        assert_eq!(total_7d, 750);
        assert_eq!(total_30d, 3_050);
        assert!(total_7d < total_30d);

        // Advancing by 1 day prunes day 71 without adding an empty day bucket when delta == 0.
        let next_day_secs = 101 * SECS_PER_DAY;
        record_traffic_bytes(&mut buckets, next_day_secs, 0);
        assert_eq!(buckets.first().unwrap().day_index, 72);
        assert_eq!(buckets.last().unwrap().day_index, 100);
        let (next_7d, next_30d) = rolling_traffic_totals(&buckets, next_day_secs);
        assert_eq!(next_7d, 650);
        assert_eq!(next_30d, 2_950);
    }

    #[test]
    fn traffic_day_bucket_roundtrips_camelcase() {
        let bucket = TrafficDayBucket {
            day_index: 20_000,
            bytes: 42_000,
        };
        let val = serde_json::to_value(bucket).unwrap();
        assert_eq!(val["dayIndex"], 20_000);
        assert_eq!(val["bytes"], 42_000);
        assert_eq!(serde_json::from_value::<TrafficDayBucket>(val).unwrap(), bucket);
    }
}
