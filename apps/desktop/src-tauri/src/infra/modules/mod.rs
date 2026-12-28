pub mod ai;
pub mod dev;
pub mod duplicates;
pub mod hygiene;
pub mod junk;
pub mod large;
pub mod trash;
pub mod uninstall;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::domain::path_guard::PathContext;
use crate::domain::rules::process_locks::RunningProcessInfo;
use crate::domain::settings::SettingsV1;
use crate::domain::types::ModuleId;

pub struct ProgressReporter<'a> {
    module: ModuleId,
    last_emit: Instant,
    scanned_paths: u64,
    found_items: usize,
    total_bytes: u64,
    callback: &'a mut dyn FnMut(ModuleId, &'static str, u64, usize, u64, String),
}

impl<'a> ProgressReporter<'a> {
    pub fn new(
        module: ModuleId,
        callback: &'a mut dyn FnMut(ModuleId, &'static str, u64, usize, u64, String),
    ) -> Self {
        Self {
            module,
            // Subtract interval so the very first tick emits immediately.
            last_emit: Instant::now() - Duration::from_secs(1),
            scanned_paths: 0,
            found_items: 0,
            total_bytes: 0,
            callback,
        }
    }

    pub fn tick(&mut self, phase: &'static str, current_path: &str, force: bool) {
        self.scanned_paths = self.scanned_paths.saturating_add(1);
        if force || self.last_emit.elapsed() >= Duration::from_millis(67) {
            self.last_emit = Instant::now();
            (self.callback)(
                self.module,
                phase,
                self.scanned_paths,
                self.found_items,
                self.total_bytes,
                current_path.to_string(),
            );
        }
    }

    pub fn record_item(&mut self, size_bytes: u64) {
        self.found_items += 1;
        self.total_bytes = self.total_bytes.saturating_add(size_bytes);
    }
}

pub struct ScanContext {
    pub cancel: Arc<AtomicBool>,
    pub guard: PathContext,
    pub settings: SettingsV1,
    pub roots: Vec<PathBuf>,
    pub dev_roots: Vec<PathBuf>,
    pub now_ms: i64,
    pub running_procs: Vec<RunningProcessInfo>,
}
