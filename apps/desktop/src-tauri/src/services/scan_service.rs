use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::path_guard::PathContext;
use crate::domain::settings::SettingsV1;
use crate::domain::types::{
    Mode, ModuleId, ModuleSummary, RiskLevel, ScanDonePayload, ScanItem, ScanItemBatchPayload,
    ScanProgressPayload, ScanStartRequest,
};
use crate::infra::fs_safe::set_low_priority;
use crate::infra::logger;
use crate::infra::modules::{
    ai, dev, duplicates, hygiene, junk, large, trash, uninstall, ProgressReporter, ScanContext,
};
use crate::infra::platform::{current_adapter, PlatformAdapter};
use crate::infra::scanner::now_epoch_ms;
use crate::infra::settings_store;

#[derive(Debug, Clone)]
pub struct ScanSnapshot {
    pub generation_id: u64,
    pub mode: Mode,
    pub items_by_id: HashMap<String, ScanItem>,
    pub duplicate_groups: HashMap<String, Vec<String>>,
}

impl ScanSnapshot {
    pub fn from_items(generation_id: u64, mode: Mode, items: Vec<ScanItem>) -> Self {
        let mut items_by_id = HashMap::with_capacity(items.len());
        let mut duplicate_groups: HashMap<String, Vec<String>> = HashMap::new();
        for item in items {
            if item.module == ModuleId::Duplicates {
                if let Some(ref gid) = item.group_id {
                    duplicate_groups
                        .entry(gid.clone())
                        .or_default()
                        .push(item.id.clone());
                }
            }
            items_by_id.insert(item.id.clone(), item);
        }
        Self {
            generation_id,
            mode,
            items_by_id,
            duplicate_groups,
        }
    }
}

pub struct ScanService {
    tokens: Mutex<HashMap<u64, Arc<AtomicBool>>>,
    snapshot: Mutex<Option<ScanSnapshot>>,
}

impl Default for ScanService {
    fn default() -> Self {
        Self::new()
    }
}

impl ScanService {
    pub fn new() -> Self {
        Self {
            tokens: Mutex::new(HashMap::new()),
            snapshot: Mutex::new(None),
        }
    }

    pub fn register_token(&self, generation_id: u64) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.tokens.lock() {
            // Cancel any older active scan so generations never fight over disk I/O.
            for (gid, old) in map.iter() {
                if *gid != generation_id {
                    old.store(true, Ordering::Relaxed);
                }
            }
            map.insert(generation_id, token.clone());
        }
        token
    }

    pub fn finish_token(&self, generation_id: u64) {
        if let Ok(mut map) = self.tokens.lock() {
            map.remove(&generation_id);
        }
    }

    pub fn cancel(&self, generation_id: u64) {
        if let Ok(map) = self.tokens.lock() {
            if let Some(token) = map.get(&generation_id) {
                token.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn save_snapshot(&self, snapshot: ScanSnapshot) {
        if let Ok(mut slot) = self.snapshot.lock() {
            *slot = Some(snapshot);
        }
    }

    pub fn get_snapshot(&self, scan_generation_id: u64) -> Option<ScanSnapshot> {
        let guard = self.snapshot.lock().ok()?;
        guard
            .as_ref()
            .filter(|s| s.generation_id == scan_generation_id)
            .cloned()
    }

    pub fn run_scan_blocking<FP, FB>(
        &self,
        req: ScanStartRequest,
        cancel: Arc<AtomicBool>,
        adapter: &dyn PlatformAdapter,
        settings: SettingsV1,
        mut on_progress: FP,
        mut on_batch: FB,
    ) -> ScanDonePayload
    where
        FP: FnMut(ScanProgressPayload),
        FB: FnMut(ScanItemBatchPayload),
    {
        set_low_priority();
        let started = Instant::now();
        let data_dir = adapter.data_dir();
        logger::log_line(
            &data_dir,
            "INFO",
            &format!("scan start gen={} mode={:?}", req.generation_id, req.mode),
        );

        let effective_modules: Vec<ModuleId> = if req.mode == Mode::Quick {
            vec![ModuleId::Junk]
        } else if req.modules.is_empty() {
            ModuleId::ALL.to_vec()
        } else {
            req.modules
        };

        let roots: Vec<PathBuf> = match req.roots {
            Some(ref list) if !list.is_empty() => list.iter().map(PathBuf::from).collect(),
            _ if !settings.scan_roots.is_empty() => {
                settings.scan_roots.iter().map(PathBuf::from).collect()
            }
            _ => adapter.default_scan_roots(),
        };

        let dev_roots: Vec<PathBuf> = if !settings.dev_roots.is_empty() {
            settings.dev_roots.iter().map(PathBuf::from).collect()
        } else {
            adapter.default_dev_roots()
        };

        let running_procs = adapter.running_processes();

        let ctx = ScanContext {
            cancel: cancel.clone(),
            guard: PathContext {
                os_kind: adapter.os_kind(),
                home_dir: adapter.home_dir().to_string_lossy().to_string(),
                whitelist: settings.whitelist.clone(),
            },
            settings,
            roots,
            dev_roots,
            now_ms: now_epoch_ms(),
            running_procs,
        };

        let mut all_items: Vec<ScanItem> = Vec::new();
        let mut summaries: Vec<ModuleSummary> = Vec::new();

        for module in effective_modules {
            if cancel.load(Ordering::Relaxed) {
                break;
            }

            let mut progress_cb = |m: ModuleId,
                                   phase: &'static str,
                                   scanned_paths: u64,
                                   found_items: usize,
                                   total_bytes: u64,
                                   current_path: String| {
                on_progress(ScanProgressPayload {
                    generation_id: req.generation_id,
                    module: m,
                    phase: phase.to_string(),
                    scanned_paths,
                    found_items,
                    total_bytes,
                    current_path,
                });
            };
            let mut reporter = ProgressReporter::new(module, &mut progress_cb);

            let mut mod_items = match module {
                ModuleId::Junk => {
                    let mut locs = adapter.junk_locations();
                    locs.extend(adapter.app_updater_cache_locations());
                    junk::scan_locations(&ctx, &locs, &mut reporter)
                }
                ModuleId::Trash => {
                    let dirs = adapter.trash_dirs();
                    trash::scan_dirs(&ctx, &dirs, &mut reporter)
                }
                ModuleId::Dev => {
                    let caches = adapter.dev_cache_locations();
                    let toolchains = adapter.rustup_toolchains();
                    dev::scan_dev_with_toolchains(&ctx, &caches, &toolchains, &mut reporter)
                }
                ModuleId::Uninstall => {
                    let apps = adapter.known_apps_for_orphan_check();
                    let running = adapter.running_exe_paths();
                    let orphans = adapter.orphan_residual_dirs();
                    uninstall::scan_orphan_residuals(&ctx, &apps, &running, &orphans, &mut reporter)
                }
                ModuleId::Large => large::scan_large(&ctx, &mut reporter),
                ModuleId::Duplicates => duplicates::scan_duplicates(&ctx, &mut reporter),
                ModuleId::Hygiene => hygiene::scan_hygiene(&ctx, &mut reporter),
                ModuleId::Ai => {
                    let locs = adapter.ai_locations();
                    let cfgs = adapter.ai_config_files();
                    ai::scan_ai(&ctx, &locs, &cfgs, &mut reporter)
                }
            };

            // Quick mode strictly enforces Safe-only items.
            if req.mode == Mode::Quick {
                mod_items.retain(|item| item.risk == RiskLevel::Safe);
                for item in &mut mod_items {
                    item.selected =
                        item.locked_by.is_empty() && item.has_active_socket != Some(true);
                }
            }

            emit_batches(req.generation_id, module, &mod_items, &mut on_batch);
            summaries.push(ModuleSummary::from_items(module, &mod_items, None));
            all_items.extend(mod_items);
        }

        let cancelled = cancel.load(Ordering::Relaxed);
        let snapshot = ScanSnapshot::from_items(req.generation_id, req.mode, all_items);
        self.save_snapshot(snapshot);

        let done_err = if cancelled {
            Some(SweepError::new(ErrorCode::Cancelled, None, None, true))
        } else {
            None
        };

        logger::log_line(
            &data_dir,
            "INFO",
            &format!(
                "scan done gen={} cancelled={} duration_ms={}",
                req.generation_id,
                cancelled,
                started.elapsed().as_millis()
            ),
        );

        ScanDonePayload {
            generation_id: req.generation_id,
            mode: req.mode,
            cancelled,
            duration_ms: started.elapsed().as_millis() as u64,
            summaries,
            error: done_err,
        }
    }

    pub fn load_default_settings() -> SettingsV1 {
        let adapter = current_adapter();
        settings_store::load(&adapter.data_dir())
    }
}

fn emit_batches<FB>(
    generation_id: u64,
    module: ModuleId,
    items: &[ScanItem],
    on_batch: &mut FB,
) where
    FB: FnMut(ScanItemBatchPayload),
{
    let mut chunk_start = 0usize;
    let mut last_send = Instant::now();
    while chunk_start < items.len() {
        let mut chunk_end = (chunk_start + 100).min(items.len());
        if chunk_end < items.len() && last_send.elapsed() >= Duration::from_millis(150) {
            chunk_end = chunk_start + 100.min(items.len() - chunk_start);
        }
        on_batch(ScanItemBatchPayload {
            generation_id,
            module,
            items: items[chunk_start..chunk_end].to_vec(),
        });
        chunk_start = chunk_end;
        last_send = Instant::now();
    }
}
