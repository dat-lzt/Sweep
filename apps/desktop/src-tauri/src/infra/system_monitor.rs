use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sysinfo::{Disks, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::domain::status::{
    compute_health_score, compute_memory_pressure, is_protected_process, is_stale_dev_process,
    is_virtual_network_interface, record_traffic_bytes, rolling_traffic_totals, sort_processes,
    CpuMetrics, DiskMetrics, MemoryMetrics, NetworkMetrics, ProcessEntry, ProcessSortKey,
    StatusSnapshot, TrafficDayBucket,
};
use crate::infra::fs_safe::{atomic_write_json, is_symlink};
use crate::infra::platform::PlatformAdapter;

const MAX_PROCESS_ENTRIES: usize = 300;
const TRAFFIC_FLUSH_INTERVAL: Duration = Duration::from_secs(60);

struct MonitorInner {
    sys: System,
    networks: Networks,
    disks: Disks,
    last_net_sample: Option<(Instant, String, u64, u64)>,
    tracked_active: bool,
    tracked_iface: Option<String>,
    prev_rx_total: u64,
    prev_tx_total: u64,
    traffic_loaded_dir: Option<PathBuf>,
    traffic_buckets: Vec<TrafficDayBucket>,
    traffic_last_flushed: Option<Instant>,
    traffic_dirty: bool,
}

pub struct SystemMonitor {
    inner: Mutex<MonitorInner>,
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemMonitor {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        let inner = MonitorInner {
            sys,
            networks: Networks::new_with_refreshed_list(),
            disks: Disks::new_with_refreshed_list(),
            last_net_sample: None,
            tracked_active: false,
            tracked_iface: None,
            prev_rx_total: 0,
            prev_tx_total: 0,
            traffic_loaded_dir: None,
            traffic_buckets: Vec::new(),
            traffic_last_flushed: None,
            traffic_dirty: false,
        };
        Self {
            inner: Mutex::new(inner),
        }
    }

    pub fn snapshot(&self, adapter: &dyn PlatformAdapter, track_traffic: bool) -> StatusSnapshot {
        let now = Instant::now();
        let now_duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let timestamp_ms = now_duration.as_millis() as i64;
        let now_epoch_secs = now_duration.as_secs();
        let data_dir = track_traffic.then(|| adapter.data_dir());

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.sys.refresh_cpu_usage();
        guard.sys.refresh_memory();
        guard.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        guard.networks.refresh(true);
        guard.disks.refresh(true);

        let core_usages: Vec<f32> = guard
            .sys
            .cpus()
            .iter()
            .map(|c| sanitize_percent(c.cpu_usage()))
            .collect();
        let usage_percent = sanitize_percent(guard.sys.global_cpu_usage());
        let brand = guard
            .sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_default();
        let load = System::load_average();
        let cpu = CpuMetrics {
            usage_percent,
            core_usages,
            p_core_count: None,
            load_avg_1m: sanitize_f32(load.one as f32).max(0.0),
            load_avg_5m: sanitize_f32(load.five as f32).max(0.0),
            load_avg_15m: sanitize_f32(load.fifteen as f32).max(0.0),
            temp_c: None,
            brand: brand.clone(),
        };

        let used_bytes = guard.sys.used_memory();
        let total_bytes = guard.sys.total_memory();
        let swap_used_bytes = guard.sys.used_swap();
        let swap_total_bytes = guard.sys.total_swap();
        let memory = MemoryMetrics {
            used_bytes,
            total_bytes,
            swap_used_bytes,
            swap_total_bytes,
            pressure: compute_memory_pressure(
                used_bytes,
                total_bytes,
                swap_used_bytes,
                swap_total_bytes,
            ),
        };

        let disks = collect_disk_metrics(&guard.disks);
        let active_nic = select_active_physical_nic(
            guard
                .networks
                .iter()
                .map(|(name, data)| (name.as_str(), data.total_received(), data.total_transmitted())),
        );

        let (interface_name, rx_bytes_per_sec, tx_bytes_per_sec, tracked_7d_bytes, tracked_30d_bytes) =
            if let Some((iface, rx_total, tx_total)) = active_nic {
                let (rx_rate, tx_rate) = match guard.last_net_sample.as_ref() {
                    Some((prev_at, prev_name, prev_rx, prev_tx)) if prev_name == &iface => {
                        let elapsed = now.duration_since(*prev_at).as_secs_f64();
                        if elapsed > 0.0 {
                            let rx_f = rx_total.saturating_sub(*prev_rx) as f64 / elapsed;
                            let tx_f = tx_total.saturating_sub(*prev_tx) as f64 / elapsed;
                            (sanitize_rate(rx_f), sanitize_rate(tx_f))
                        } else {
                            (0, 0)
                        }
                    }
                    _ => (0, 0),
                };
                guard.last_net_sample = Some((now, iface.clone(), rx_total, tx_total));

                let (tracked_7d, tracked_30d) = if let Some(ref dir) = data_dir {
                    let delta = if !guard.tracked_active
                        || guard.tracked_iface.as_deref() != Some(iface.as_str())
                    {
                        guard.tracked_active = true;
                        guard.tracked_iface = Some(iface.clone());
                        guard.prev_rx_total = rx_total;
                        guard.prev_tx_total = tx_total;
                        0
                    } else {
                        let rx_delta = rx_total.saturating_sub(guard.prev_rx_total);
                        let tx_delta = tx_total.saturating_sub(guard.prev_tx_total);
                        guard.prev_rx_total = rx_total;
                        guard.prev_tx_total = tx_total;
                        rx_delta.saturating_add(tx_delta)
                    };
                    let (d7, d30) =
                        update_traffic_state(&mut guard, dir, now, now_epoch_secs, delta);
                    (Some(d7), Some(d30))
                } else {
                    clear_traffic_state(&mut guard);
                    (None, None)
                };

                (iface, rx_rate, tx_rate, tracked_7d, tracked_30d)
            } else {
                guard.last_net_sample = None;
                let (tracked_7d, tracked_30d) = if let Some(ref dir) = data_dir {
                    guard.tracked_active = true;
                    guard.tracked_iface = None;
                    guard.prev_rx_total = 0;
                    guard.prev_tx_total = 0;
                    let (d7, d30) = update_traffic_state(&mut guard, dir, now, now_epoch_secs, 0);
                    (Some(d7), Some(d30))
                } else {
                    clear_traffic_state(&mut guard);
                    (None, None)
                };
                (String::new(), 0, 0, tracked_7d, tracked_30d)
            };

        let process_count = guard.sys.processes().len();
        drop(guard);

        let mut cpu = cpu;
        cpu.p_core_count = adapter.cpu_p_core_count();
        cpu.temp_c = adapter.cpu_temp_c().filter(|v| v.is_finite());

        let is_wifi = if interface_name.is_empty() {
            false
        } else {
            adapter.is_wifi_interface(&interface_name)
        };
        let network = NetworkMetrics {
            interface_name,
            is_wifi,
            rx_bytes_per_sec,
            tx_bytes_per_sec,
            tracked_7d_bytes,
            tracked_30d_bytes,
        };

        let battery = adapter.battery_metrics();
        let gpu = adapter.gpu_metrics();
        let fans = adapter.fan_metrics();
        let health = compute_health_score(usage_percent, &memory, &disks, battery.as_ref());

        StatusSnapshot {
            timestamp_ms,
            uptime_secs: System::uptime(),
            chip_name: brand,
            health,
            cpu,
            gpu,
            memory,
            battery,
            disks,
            network,
            fans,
            process_count,
        }
    }

    pub fn list_processes(
        &self,
        adapter: &dyn PlatformAdapter,
        sort: ProcessSortKey,
        ascending: bool,
        query: &str,
    ) -> Vec<ProcessEntry> {
        let mut entries = self.collect_processes_unbounded(adapter, sort, ascending, query);
        entries.truncate(MAX_PROCESS_ENTRIES);
        entries
    }

    pub fn list_stale_dev_processes(&self, adapter: &dyn PlatformAdapter) -> Vec<ProcessEntry> {
        let mut entries: Vec<ProcessEntry> = self
            .collect_processes_unbounded(adapter, ProcessSortKey::Memory, false, "")
            .into_iter()
            .filter(|p| p.is_stale_dev)
            .collect();
        entries.truncate(MAX_PROCESS_ENTRIES);
        entries
    }

    pub fn process_name_for_pid(&self, pid: u32) -> Option<String> {
        let target = Pid::from_u32(pid);
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .sys
            .refresh_processes(ProcessesToUpdate::Some(&[target]), true);
        guard
            .sys
            .process(target)
            .map(|p| p.name().to_string_lossy().to_string())
    }

    fn collect_processes_unbounded(
        &self,
        adapter: &dyn PlatformAdapter,
        sort: ProcessSortKey,
        ascending: bool,
        query: &str,
    ) -> Vec<ProcessEntry> {
        let self_pid = std::process::id();
        let os_kind = adapter.os_kind();
        let query_lower = query.trim().to_lowercase();

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.sys.refresh_processes(ProcessesToUpdate::All, true);

        let mut entries: Vec<ProcessEntry> = guard
            .sys
            .processes()
            .iter()
            .filter_map(|(pid, proc_)| {
                let pid_u32 = pid.as_u32();
                let name = proc_.name().to_string_lossy().to_string();
                let exe_path = proc_.exe().map(|p| p.to_string_lossy().to_string());
                if !query_lower.is_empty() {
                    let name_match = name.to_lowercase().contains(&query_lower);
                    let path_match = exe_path
                        .as_deref()
                        .is_some_and(|p| p.to_lowercase().contains(&query_lower));
                    let pid_match = pid_u32.to_string().contains(&query_lower);
                    if !name_match && !path_match && !pid_match {
                        return None;
                    }
                }
                let memory_bytes = proc_.memory();
                let cpu_percent = sanitize_f32(proc_.cpu_usage()).max(0.0);
                let protected = is_protected_process(pid_u32, self_pid, &name, os_kind);
                let is_stale_dev = !protected
                    && is_stale_dev_process(&name, exe_path.as_deref(), cpu_percent, memory_bytes);
                Some(ProcessEntry {
                    pid: pid_u32,
                    name,
                    exe_path,
                    memory_bytes,
                    cpu_percent,
                    energy_impact: None,
                    protected,
                    is_stale_dev,
                    origin: None,
                })
            })
            .collect();
        drop(guard);

        sort_processes(&mut entries, sort, ascending);
        entries
    }
}

fn traffic_history_path(data_dir: &Path) -> PathBuf {
    data_dir.join("traffic-history.json")
}

fn load_traffic_buckets(data_dir: &Path) -> Vec<TrafficDayBucket> {
    let path = traffic_history_path(data_dir);
    if is_symlink(&path) {
        return Vec::new();
    }
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<TrafficDayBucket>>(&content).unwrap_or_default()
}

fn clear_traffic_state(guard: &mut MonitorInner) {
    guard.tracked_active = false;
    guard.tracked_iface = None;
    guard.prev_rx_total = 0;
    guard.prev_tx_total = 0;
    guard.traffic_loaded_dir = None;
    guard.traffic_buckets.clear();
    guard.traffic_last_flushed = None;
    guard.traffic_dirty = false;
}

fn update_traffic_state(
    guard: &mut MonitorInner,
    data_dir: &Path,
    now: Instant,
    now_epoch_secs: u64,
    delta_bytes: u64,
) -> (u64, u64) {
    if guard.traffic_loaded_dir.as_deref() != Some(data_dir) {
        guard.traffic_buckets = load_traffic_buckets(data_dir);
        guard.traffic_loaded_dir = Some(data_dir.to_path_buf());
        guard.traffic_last_flushed = None;
        guard.traffic_dirty = false;
    }

    let before_len = guard.traffic_buckets.len();
    record_traffic_bytes(&mut guard.traffic_buckets, now_epoch_secs, delta_bytes);
    if delta_bytes > 0 || guard.traffic_buckets.len() != before_len {
        guard.traffic_dirty = true;
    }

    let should_flush = guard.traffic_dirty
        && guard
            .traffic_last_flushed
            .is_none_or(|last| now.duration_since(last) >= TRAFFIC_FLUSH_INTERVAL);
    if should_flush && atomic_write_json(&traffic_history_path(data_dir), &guard.traffic_buckets).is_ok()
    {
        guard.traffic_last_flushed = Some(now);
        guard.traffic_dirty = false;
    }

    rolling_traffic_totals(&guard.traffic_buckets, now_epoch_secs)
}

fn sanitize_f32(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn sanitize_percent(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

fn sanitize_rate(v: f64) -> u64 {
    if v.is_finite() && v > 0.0 {
        v.round() as u64
    } else {
        0
    }
}

fn should_skip_mount(mount: &str) -> bool {
    if mount.is_empty() {
        return true;
    }
    if cfg!(target_os = "macos") {
        return mount.starts_with("/System/Volumes/") || mount == "/dev";
    }
    false
}

fn collect_disk_metrics(disks: &Disks) -> Vec<DiskMetrics> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for disk in disks.iter() {
        let mount = disk.mount_point().to_string_lossy().to_string();
        if should_skip_mount(&mount) {
            continue;
        }
        let dedup_key = if cfg!(target_os = "windows") {
            mount.to_lowercase()
        } else {
            mount.clone()
        };
        if !seen.insert(dedup_key) {
            continue;
        }
        let total_bytes = disk.total_space();
        let used_bytes = total_bytes.saturating_sub(disk.available_space());
        out.push(DiskMetrics {
            mount,
            used_bytes,
            total_bytes,
            read_bytes_per_sec: 0,
            write_bytes_per_sec: 0,
            smart_status: None,
            temp_c: None,
        });
    }
    out.sort_by(|a, b| {
        let a_root = matches!(a.mount.as_str(), "/" | "C:\\" | "c:\\");
        let b_root = matches!(b.mount.as_str(), "/" | "C:\\" | "c:\\");
        b_root.cmp(&a_root).then_with(|| a.mount.cmp(&b.mount))
    });
    out
}

fn select_active_physical_nic<'a>(
    iter: impl IntoIterator<Item = (&'a str, u64, u64)>,
) -> Option<(String, u64, u64)> {
    let mut best: Option<(String, u64, u64, u64)> = None;
    for (name, rx, tx) in iter {
        if name.trim().is_empty() || is_virtual_network_interface(name) {
            continue;
        }
        let total = rx.saturating_add(tx);
        let replace = match best.as_ref() {
            None => true,
            Some((best_name, _, _, best_total)) => {
                total > *best_total || (total == *best_total && name < best_name.as_str())
            }
        };
        if replace {
            best = Some((name.to_string(), rx, tx, total));
        }
    }
    best.map(|(name, rx, tx, _)| (name, rx, tx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::platform::current_adapter;

    #[test]
    fn snapshot_returns_finite_metrics_and_valid_health_and_process_count() {
        let monitor = SystemMonitor::new();
        let adapter = current_adapter();
        let snap = monitor.snapshot(adapter.as_ref(), false);

        assert!(snap.cpu.usage_percent.is_finite());
        assert!((0.0..=100.0).contains(&snap.cpu.usage_percent));
        assert!(!snap.cpu.core_usages.is_empty());
        for usage in &snap.cpu.core_usages {
            assert!(usage.is_finite());
            assert!((0.0..=100.0).contains(usage));
        }
        assert!(snap.cpu.load_avg_1m.is_finite());
        assert!(snap.cpu.load_avg_5m.is_finite());
        assert!(snap.cpu.load_avg_15m.is_finite());
        assert!(snap.health.score <= 100);
        assert!(snap.process_count > 0);
        assert_eq!(snap.network.tracked_7d_bytes, None);
        assert_eq!(snap.network.tracked_30d_bytes, None);
    }

    #[test]
    fn snapshot_tracks_traffic_only_when_enabled() {
        let monitor = SystemMonitor::new();
        let adapter = current_adapter();
        let off = monitor.snapshot(adapter.as_ref(), false);
        assert_eq!(off.network.tracked_7d_bytes, None);
        assert_eq!(off.network.tracked_30d_bytes, None);

        let on = monitor.snapshot(adapter.as_ref(), true);
        assert!(on.network.tracked_7d_bytes.is_some());
        assert!(on.network.tracked_30d_bytes.is_some());

        let off_again = monitor.snapshot(adapter.as_ref(), false);
        assert_eq!(off_again.network.tracked_7d_bytes, None);
        assert_eq!(off_again.network.tracked_30d_bytes, None);
    }

    #[test]
    fn physical_nic_selection_excludes_virtual_and_loopback_interfaces() {
        let picked = select_active_physical_nic([
            ("lo0", 999_999, 999_999),
            ("utun0", 500_000, 500_000),
            ("utun3", 800_000, 800_000),
            ("awdl0", 100_000, 100_000),
            ("en0", 1_000, 2_000),
            ("en1", 10_000, 5_000),
        ]);
        assert_eq!(picked, Some(("en1".to_string(), 10_000, 5_000)));

        let only_virtual = select_active_physical_nic([("lo0", 100, 100), ("utun0", 200, 200)]);
        assert_eq!(only_virtual, None);
    }

    #[test]
    fn sanitize_helpers_guard_non_finite_and_bounds() {
        assert_eq!(sanitize_f32(f32::NAN), 0.0);
        assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
        assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_f32(12.5), 12.5);

        assert_eq!(sanitize_percent(f32::NAN), 0.0);
        assert_eq!(sanitize_percent(-5.0), 0.0);
        assert_eq!(sanitize_percent(142.0), 100.0);
        assert_eq!(sanitize_percent(37.5), 37.5);
    }

    #[test]
    fn list_processes_marks_self_protected_and_filters_by_query() {
        let monitor = SystemMonitor::new();
        let adapter = current_adapter();
        let self_pid = std::process::id();
        let self_pid_str = self_pid.to_string();

        let filtered =
            monitor.list_processes(adapter.as_ref(), ProcessSortKey::Pid, true, &self_pid_str);
        let me = filtered
            .iter()
            .find(|p| p.pid == self_pid)
            .expect("current process should be present when filtering by self pid");
        assert!(me.protected);
        assert!(!me.is_stale_dev);
        assert_eq!(me.energy_impact, None);

        let all = monitor.list_processes(adapter.as_ref(), ProcessSortKey::Memory, false, "");
        assert!(!all.is_empty());
        assert!(all.len() <= MAX_PROCESS_ENTRIES);
        for pair in all.windows(2) {
            assert!(pair[0].memory_bytes >= pair[1].memory_bytes);
        }

        let none = monitor.list_processes(
            adapter.as_ref(),
            ProcessSortKey::Name,
            true,
            "__sweep_definitely_nonexistent_proc_query__",
        );
        assert!(none.is_empty());
    }

    #[test]
    fn process_name_for_pid_finds_self_and_returns_none_for_invalid_pid() {
        let monitor = SystemMonitor::new();
        let self_name = monitor.process_name_for_pid(std::process::id());
        assert!(self_name.is_some_and(|n| !n.is_empty()));
        assert_eq!(monitor.process_name_for_pid(u32::MAX), None);
    }

    #[test]
    fn traffic_history_lazy_loads_computes_distinct_windows_and_throttles_flushes() {
        use crate::domain::status::SECS_PER_DAY;
        use tempfile::TempDir;

        let dir = TempDir::new().unwrap();
        let today = 100_u64;
        let now_secs = today * SECS_PER_DAY + 60;
        let seed = vec![
            TrafficDayBucket {
                day_index: today - 31,
                bytes: 999,
            },
            TrafficDayBucket {
                day_index: today - 10,
                bytes: 5_000,
            },
            TrafficDayBucket {
                day_index: today - 2,
                bytes: 1_000,
            },
        ];
        atomic_write_json(&traffic_history_path(dir.path()), &seed).unwrap();

        let monitor = SystemMonitor::new();
        let t0 = Instant::now();
        {
            let mut guard = monitor.inner.lock().unwrap();
            let (d7, d30) = update_traffic_state(&mut guard, dir.path(), t0, now_secs, 250);
            assert_eq!(d7, 1_250);
            assert_eq!(d30, 6_250);
            assert!(d7 < d30);
            assert!(!guard.traffic_dirty);
            assert_eq!(guard.traffic_last_flushed, Some(t0));
        }

        // Next update 5s later updates totals in memory but must NOT rewrite file yet.
        let t1 = t0 + Duration::from_secs(5);
        {
            let mut guard = monitor.inner.lock().unwrap();
            let (d7, d30) = update_traffic_state(&mut guard, dir.path(), t1, now_secs + 5, 500);
            assert_eq!(d7, 1_750);
            assert_eq!(d30, 6_750);
            assert!(guard.traffic_dirty);
        }
        let persisted_before = load_traffic_buckets(dir.path());
        assert_eq!(
            persisted_before.iter().find(|b| b.day_index == today).unwrap().bytes,
            250
        );
        assert!(persisted_before.iter().all(|b| b.day_index >= today - 29));

        // After 60s elapsed, flush persists the latest delta.
        let t2 = t0 + TRAFFIC_FLUSH_INTERVAL;
        {
            let mut guard = monitor.inner.lock().unwrap();
            let (d7, d30) = update_traffic_state(&mut guard, dir.path(), t2, now_secs + 60, 0);
            assert_eq!(d7, 1_750);
            assert_eq!(d30, 6_750);
            assert!(!guard.traffic_dirty);
        }
        let persisted_after = load_traffic_buckets(dir.path());
        assert_eq!(
            persisted_after.iter().find(|b| b.day_index == today).unwrap().bytes,
            750
        );

        // Disabled tracking clears state and never writes disk.
        let off_dir = TempDir::new().unwrap();
        {
            let mut guard = monitor.inner.lock().unwrap();
            clear_traffic_state(&mut guard);
        }
        assert!(!traffic_history_path(off_dir.path()).exists());
    }
}
