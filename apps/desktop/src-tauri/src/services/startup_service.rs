use std::collections::HashMap;
use std::sync::Mutex;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::startup::{can_remove_orphan_startup, can_toggle_startup, StartupEntry};
use crate::infra::platform::PlatformAdapter;

pub struct StartupService {
    snapshot: Mutex<HashMap<String, StartupEntry>>,
}

impl Default for StartupService {
    fn default() -> Self {
        Self::new()
    }
}

impl StartupService {
    pub fn new() -> Self {
        Self {
            snapshot: Mutex::new(HashMap::new()),
        }
    }

    pub fn list_startup(&self, adapter: &dyn PlatformAdapter) -> Vec<StartupEntry> {
        let entries = adapter.list_startup_entries();
        if let Ok(mut map) = self.snapshot.lock() {
            map.clear();
            for entry in &entries {
                map.insert(entry.id.clone(), entry.clone());
            }
        }
        entries
    }

    pub fn set_enabled(
        &self,
        adapter: &dyn PlatformAdapter,
        id: &str,
        enabled: bool,
    ) -> Result<StartupEntry, SweepError> {
        let entry = self.lookup_entry(id)?;
        if !can_toggle_startup(&entry) {
            return Err(SweepError::protected(None, &entry.path));
        }
        let updated = adapter.set_startup_enabled(&entry, enabled)?;
        if let Ok(mut map) = self.snapshot.lock() {
            map.insert(updated.id.clone(), updated.clone());
        }
        Ok(updated)
    }

    pub fn remove_orphan(&self, adapter: &dyn PlatformAdapter, id: &str) -> Result<(), SweepError> {
        let entry = self.lookup_entry(id)?;
        if !can_remove_orphan_startup(&entry) {
            return Err(SweepError::protected(None, &entry.path));
        }
        adapter.remove_orphan_startup(&entry)?;
        if let Ok(mut map) = self.snapshot.lock() {
            map.remove(id);
        }
        Ok(())
    }

    fn lookup_entry(&self, id: &str) -> Result<StartupEntry, SweepError> {
        let map = self
            .snapshot
            .lock()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        map.get(id).cloned().ok_or_else(|| {
            SweepError::new(ErrorCode::NotFound, None, Some(id.to_string()), false)
        })
    }
}
