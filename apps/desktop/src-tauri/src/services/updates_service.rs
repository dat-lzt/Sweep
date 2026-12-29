use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::settings::SettingsV1;
use crate::domain::updates::{
    apply_update_filters, is_entry_running, is_ignored_update, is_newer_version,
    is_valid_package_id, IgnoredUpdateRule, SelfUpdateStatus, UpdateCheckResult, UpdateEntry,
    UpdateItemStatus, UpdateRunDonePayload, UpdateRunProgressPayload, UpdateRunRequest,
    UpdateRunResponse, UpdateSource,
};
use crate::infra::platform::PlatformAdapter;
use crate::infra::settings_store;

pub const MAX_CONCURRENT_UPDATES: usize = 3;

struct UpdateSnapshot {
    generation_id: u64,
    entries: HashMap<String, UpdateEntry>,
}

#[derive(Default)]
struct RunCounters {
    completed: usize,
    updated: usize,
    waiting: usize,
    failed: usize,
    skipped: usize,
}

pub struct UpdatesService {
    next_check_gen: AtomicU64,
    snapshot: Mutex<Option<UpdateSnapshot>>,
    active_runs: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
    source_locks: Arc<HashMap<UpdateSource, Arc<Mutex<()>>>>,
}

impl Default for UpdatesService {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdatesService {
    pub fn new() -> Self {
        let mut locks = HashMap::new();
        for src in UpdateSource::ALL {
            locks.insert(src, Arc::new(Mutex::new(())));
        }
        Self {
            next_check_gen: AtomicU64::new(1),
            snapshot: Mutex::new(None),
            active_runs: Arc::new(Mutex::new(HashMap::new())),
            source_locks: Arc::new(locks),
        }
    }

    pub fn check_updates(
        &self,
        adapter: &dyn PlatformAdapter,
        settings: &SettingsV1,
        one_time_consent: bool,
    ) -> Result<UpdateCheckResult, SweepError> {
        ensure_network_allowed(settings, one_time_consent)?;
        let (raw_entries, source_errors) = adapter.check_updates(true);
        let running = adapter.running_processes();
        let filtered = apply_update_filters(raw_entries, &settings.ignored_updates, &running);
        let generation_id = self.next_check_gen.fetch_add(1, Ordering::SeqCst);

        let entry_map: HashMap<String, UpdateEntry> = filtered
            .iter()
            .cloned()
            .map(|e| (e.id.clone(), e))
            .collect();
        *self.snapshot.lock().unwrap_or_else(|e| e.into_inner()) = Some(UpdateSnapshot {
            generation_id,
            entries: entry_map,
        });

        let checked_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let self_update = SelfUpdateStatus {
            enabled: settings.self_update_check_enabled,
            checked: false,
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            latest_version: None,
            has_update: false,
            reason_key: Some("updates.selfUpdateNotConfigured".to_string()),
        };

        Ok(UpdateCheckResult {
            generation_id,
            checked_at_ms,
            entries: filtered,
            source_errors,
            self_update,
        })
    }

    pub fn run_updates<FProg, FDone>(
        &self,
        adapter: Arc<dyn PlatformAdapter>,
        settings: SettingsV1,
        request: UpdateRunRequest,
        on_progress: FProg,
        on_done: FDone,
    ) -> Result<UpdateRunResponse, SweepError>
    where
        FProg: Fn(UpdateRunProgressPayload) + Send + Sync + 'static,
        FDone: FnOnce(UpdateRunDonePayload) + Send + 'static,
    {
        ensure_network_allowed(&settings, request.one_time_consent.unwrap_or(false))?;

        let mut seen = HashSet::new();
        let mut selected = Vec::new();
        let mut initial_skipped = 0usize;
        {
            let guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            let Some(snap) = guard.as_ref() else {
                return Err(SweepError::new(
                    ErrorCode::NotFound,
                    None,
                    Some("updates_snapshot_stale".into()),
                    true,
                ));
            };
            if snap.generation_id != request.check_generation_id {
                return Err(SweepError::new(
                    ErrorCode::NotFound,
                    None,
                    Some("updates_snapshot_stale".into()),
                    true,
                ));
            }
            for item_id in &request.item_ids {
                if !seen.insert(item_id.clone()) {
                    continue;
                }
                if let Some(entry) = snap.entries.get(item_id) {
                    selected.push(entry.clone());
                } else {
                    initial_skipped += 1;
                }
            }
        }

        let gen_id = request.generation_id;
        let total = selected.len();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_runs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(gen_id, cancel_flag.clone());

        let active_runs = self.active_runs.clone();
        let source_locks = self.source_locks.clone();
        let on_progress = Arc::new(on_progress);

        thread::spawn(move || {
            let queue = Arc::new(Mutex::new(VecDeque::from(selected)));
            let counters = Arc::new(Mutex::new(RunCounters {
                skipped: initial_skipped,
                ..RunCounters::default()
            }));

            let worker_count = MAX_CONCURRENT_UPDATES.min(total);
            let mut handles = Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                let adapter = adapter.clone();
                let queue = queue.clone();
                let counters = counters.clone();
                let cancel_flag = cancel_flag.clone();
                let source_locks = source_locks.clone();
                let ignored_rules = settings.ignored_updates.clone();
                let on_progress = on_progress.clone();

                handles.push(thread::spawn(move || {
                    loop {
                        let next_item = queue
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .pop_front();
                        let Some(entry) = next_item else {
                            break;
                        };

                        if cancel_flag.load(Ordering::SeqCst) {
                            let completed = {
                                let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                c.completed += 1;
                                c.skipped += 1;
                                c.completed
                            };
                            on_progress(UpdateRunProgressPayload {
                                generation_id: gen_id,
                                item_id: entry.id,
                                status: UpdateItemStatus::Cancelled,
                                completed,
                                total,
                                detail: None,
                                reason_key: None,
                            });
                            continue;
                        }

                        let source_lock = source_locks
                            .get(&entry.source)
                            .cloned()
                            .unwrap_or_else(|| Arc::new(Mutex::new(())));
                        let _src_guard = source_lock.lock().unwrap_or_else(|e| e.into_inner());

                        if cancel_flag.load(Ordering::SeqCst) {
                            let completed = {
                                let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                c.completed += 1;
                                c.skipped += 1;
                                c.completed
                            };
                            on_progress(UpdateRunProgressPayload {
                                generation_id: gen_id,
                                item_id: entry.id,
                                status: UpdateItemStatus::Cancelled,
                                completed,
                                total,
                                detail: None,
                                reason_key: None,
                            });
                            continue;
                        }

                        if entry.source.is_manual_only()
                            || !is_valid_package_id(entry.source, &entry.package_id)
                        {
                            let reason = if entry.source.is_manual_only() {
                                "updates.manualUpdateHint"
                            } else {
                                "updates.invalidPackageId"
                            };
                            let completed = {
                                let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                c.completed += 1;
                                c.skipped += 1;
                                c.completed
                            };
                            on_progress(UpdateRunProgressPayload {
                                generation_id: gen_id,
                                item_id: entry.id,
                                status: UpdateItemStatus::ManualOnly,
                                completed,
                                total,
                                detail: None,
                                reason_key: Some(reason.to_string()),
                            });
                            continue;
                        }

                        match is_newer_version(&entry.current_version, &entry.latest_version) {
                            Some(true) => {}
                            Some(false) => {
                                let completed = {
                                    let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                    c.completed += 1;
                                    c.skipped += 1;
                                    c.completed
                                };
                                on_progress(UpdateRunProgressPayload {
                                    generation_id: gen_id,
                                    item_id: entry.id,
                                    status: UpdateItemStatus::UpToDate,
                                    completed,
                                    total,
                                    detail: None,
                                    reason_key: None,
                                });
                                continue;
                            }
                            None => {
                                let completed = {
                                    let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                    c.completed += 1;
                                    c.skipped += 1;
                                    c.completed
                                };
                                on_progress(UpdateRunProgressPayload {
                                    generation_id: gen_id,
                                    item_id: entry.id,
                                    status: UpdateItemStatus::ManualOnly,
                                    completed,
                                    total,
                                    detail: None,
                                    reason_key: Some("updates.versionUncomparable".to_string()),
                                });
                                continue;
                            }
                        }

                        if is_ignored_update(&ignored_rules, &entry.id, &entry.latest_version) {
                            let completed = {
                                let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                c.completed += 1;
                                c.skipped += 1;
                                c.completed
                            };
                            on_progress(UpdateRunProgressPayload {
                                generation_id: gen_id,
                                item_id: entry.id,
                                status: UpdateItemStatus::Ignored,
                                completed,
                                total,
                                detail: None,
                                reason_key: None,
                            });
                            continue;
                        }

                        let running = adapter.running_processes();
                        if is_entry_running(&entry, &running) {
                            let completed = {
                                let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                c.completed += 1;
                                c.waiting += 1;
                                c.completed
                            };
                            on_progress(UpdateRunProgressPayload {
                                generation_id: gen_id,
                                item_id: entry.id,
                                status: UpdateItemStatus::WaitingForExit,
                                completed,
                                total,
                                detail: None,
                                reason_key: Some("updates.waitingForExit".to_string()),
                            });
                            continue;
                        }

                        let current_completed = counters
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .completed;
                        on_progress(UpdateRunProgressPayload {
                            generation_id: gen_id,
                            item_id: entry.id.clone(),
                            status: UpdateItemStatus::Updating,
                            completed: current_completed,
                            total,
                            detail: None,
                            reason_key: None,
                        });

                        match adapter.run_update(&entry) {
                            Ok(()) => {
                                let completed = {
                                    let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                    c.completed += 1;
                                    c.updated += 1;
                                    c.completed
                                };
                                on_progress(UpdateRunProgressPayload {
                                    generation_id: gen_id,
                                    item_id: entry.id,
                                    status: UpdateItemStatus::Updated,
                                    completed,
                                    total,
                                    detail: None,
                                    reason_key: None,
                                });
                            }
                            Err(err) => {
                                let reason_key = if err.code == ErrorCode::PermissionDenied {
                                    "updates.permissionDenied"
                                } else {
                                    "updates.sourceFailed"
                                };
                                let completed = {
                                    let mut c = counters.lock().unwrap_or_else(|e| e.into_inner());
                                    c.completed += 1;
                                    c.failed += 1;
                                    c.completed
                                };
                                on_progress(UpdateRunProgressPayload {
                                    generation_id: gen_id,
                                    item_id: entry.id,
                                    status: UpdateItemStatus::Failed,
                                    completed,
                                    total,
                                    detail: err.detail,
                                    reason_key: Some(reason_key.to_string()),
                                });
                            }
                        }
                    }
                }));
            }

            for handle in handles {
                let _ = handle.join();
            }

            active_runs
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&gen_id);
            let final_counters = counters.lock().unwrap_or_else(|e| e.into_inner());
            on_done(UpdateRunDonePayload {
                generation_id: gen_id,
                cancelled: cancel_flag.load(Ordering::SeqCst),
                updated_count: final_counters.updated,
                waiting_count: final_counters.waiting,
                failed_count: final_counters.failed,
                skipped_count: final_counters.skipped,
            });
        });

        Ok(UpdateRunResponse {
            generation_id: gen_id,
        })
    }

    pub fn cancel(&self, generation_id: u64) {
        if let Some(flag) = self
            .active_runs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&generation_id)
        {
            flag.store(true, Ordering::SeqCst);
        }
    }

    pub fn ignore_update(
        &self,
        mut settings: SettingsV1,
        id: String,
        version: Option<String>,
        data_dir: &Path,
        is_win: bool,
    ) -> Result<SettingsV1, SweepError> {
        let trimmed_id = id.trim().to_string();
        if trimmed_id.is_empty() {
            return Err(SweepError::new(
                ErrorCode::SettingsInvalid,
                None,
                Some("empty_update_id".into()),
                false,
            ));
        }
        let cleaned_version = version
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        settings.ignored_updates.push(IgnoredUpdateRule {
            id: trimmed_id,
            version: cleaned_version,
        });
        settings_store::save(data_dir, settings, is_win)
    }

    pub fn unignore_update(
        &self,
        mut settings: SettingsV1,
        id: String,
        data_dir: &Path,
        is_win: bool,
    ) -> Result<SettingsV1, SweepError> {
        let trimmed_id = id.trim();
        settings
            .ignored_updates
            .retain(|rule| rule.id != trimmed_id);
        settings_store::save(data_dir, settings, is_win)
    }
}

fn ensure_network_allowed(settings: &SettingsV1, one_time_consent: bool) -> Result<(), SweepError> {
    if settings.updates_network_enabled || one_time_consent {
        Ok(())
    } else {
        Err(SweepError::new(
            ErrorCode::PermissionDenied,
            None,
            Some("updates_network_disabled".into()),
            false,
        ))
    }
}
