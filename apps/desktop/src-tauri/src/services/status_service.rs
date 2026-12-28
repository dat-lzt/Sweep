use crate::domain::error::SweepError;
use crate::domain::status::{
    is_protected_process, ProcessEntry, ProcessSortKey, StatusSnapshot,
};
use crate::infra::platform::PlatformAdapter;
use crate::infra::system_monitor::SystemMonitor;

pub struct StatusService {
    monitor: SystemMonitor,
}

impl Default for StatusService {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusService {
    pub fn new() -> Self {
        Self {
            monitor: SystemMonitor::new(),
        }
    }

    pub fn snapshot(&self, adapter: &dyn PlatformAdapter, track_traffic: bool) -> StatusSnapshot {
        self.monitor.snapshot(adapter, track_traffic)
    }

    pub fn list_processes(
        &self,
        adapter: &dyn PlatformAdapter,
        sort: ProcessSortKey,
        ascending: bool,
        query: &str,
    ) -> Vec<ProcessEntry> {
        self.monitor.list_processes(adapter, sort, ascending, query)
    }

    pub fn list_stale_dev_processes(&self, adapter: &dyn PlatformAdapter) -> Vec<ProcessEntry> {
        self.monitor.list_stale_dev_processes(adapter)
    }

    pub fn kill_process(
        &self,
        adapter: &dyn PlatformAdapter,
        pid: u32,
        force: bool,
    ) -> Result<(), SweepError> {
        let self_pid = std::process::id();
        if pid <= 1 || pid == self_pid {
            return Err(SweepError::protected(None, &pid.to_string()));
        }
        if let Some(name) = self.monitor.process_name_for_pid(pid) {
            if is_protected_process(pid, self_pid, &name, adapter.os_kind()) {
                return Err(SweepError::protected(None, &name));
            }
        }
        adapter.kill_process(pid, force)
    }
}
