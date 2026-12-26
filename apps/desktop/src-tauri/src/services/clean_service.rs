use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::domain::dedupe::validate_group_selection;
use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::history::{CleanHistoryEntry, CleanHistoryItem};
use crate::domain::path_guard::{
    check_path, is_same_or_child, normalize_path_str, GuardDecision, PathContext,
};
use crate::domain::settings::SettingsV1;
use crate::domain::types::{
    CleanDonePayload, CleanItemResult, CleanItemStatus, CleanProgressPayload, CleanStartRequest,
    DeleteStrategy, Mode, ModuleId, RiskLevel,
};
use crate::infra::fs_safe::{is_symlink, remove_symlink_only, set_low_priority, symlink_target_exists};
use crate::infra::history_store::{self, DEFAULT_MAX_HISTORY};
use crate::infra::logger;
use crate::infra::platform::PlatformAdapter;
use crate::infra::scanner::now_epoch_ms;
use crate::infra::trash_ops::{move_to_trash, remove_permanent_no_follow};
use crate::services::scan_service::ScanSnapshot;

pub struct CleanService {
    tokens: Mutex<HashMap<u64, Arc<AtomicBool>>>,
}

impl Default for CleanService {
    fn default() -> Self {
        Self::new()
    }
}

impl CleanService {
    pub fn new() -> Self {
        Self {
            tokens: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_token(&self, generation_id: u64) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.tokens.lock() {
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

    #[allow(clippy::too_many_arguments)]
    pub fn run_clean_blocking<FP>(
        &self,
        req: CleanStartRequest,
        snapshot: Option<ScanSnapshot>,
        cancel: Arc<AtomicBool>,
        adapter: &dyn PlatformAdapter,
        settings: &SettingsV1,
        running_exes: &[String],
        mut on_progress: FP,
    ) -> CleanDonePayload
    where
        FP: FnMut(CleanProgressPayload),
    {
        set_low_priority();
        let data_dir = adapter.data_dir();
        let effective_strategy = if req.mode == Mode::Quick {
            // Quick mode is hard-locked to Trash regardless of frontend request.
            DeleteStrategy::Trash
        } else {
            req.strategy
        };

        let history_id = format!("clean-{}-{}", now_epoch_ms(), req.generation_id);
        let Some(snap) = snapshot else {
            let _ = history_store::append(
                &data_dir,
                CleanHistoryEntry {
                    id: history_id.clone(),
                    timestamp_ms: now_epoch_ms(),
                    mode: req.mode,
                    strategy: effective_strategy,
                    cancelled: false,
                    reclaimed_bytes: 0,
                    cleaned_count: 0,
                    skipped_count: 0,
                    failed_count: req.item_ids.len(),
                    items: Vec::new(),
                },
                DEFAULT_MAX_HISTORY,
            );
            return CleanDonePayload {
                generation_id: req.generation_id,
                cancelled: false,
                reclaimed_bytes: 0,
                cleaned_count: 0,
                skipped_count: 0,
                failed_count: req.item_ids.len(),
                history_id,
            };
        };

        let guard = PathContext {
            os_kind: adapter.os_kind(),
            home_dir: adapter.home_dir().to_string_lossy().to_string(),
            whitelist: settings.whitelist.clone(),
        };
        let is_win = guard.is_windows();
        let norm_exes: Vec<String> = running_exes
            .iter()
            .map(|exe| normalize_path_str(exe, is_win))
            .collect();

        // Deduplicate requested IDs preserving order.
        let mut selected_ids: HashSet<String> = HashSet::new();
        let mut ordered_ids: Vec<String> = Vec::new();
        for id in &req.item_ids {
            if selected_ids.insert(id.clone()) {
                ordered_ids.push(id.clone());
            }
        }

        // Pre-validate duplicate groups against authoritative server snapshot.
        let mut blocked_duplicate_ids: HashSet<String> = HashSet::new();
        for (group_id, group_ids) in &snap.duplicate_groups {
            if validate_group_selection(group_id, group_ids, &selected_ids).is_err() {
                for gid in group_ids {
                    if selected_ids.contains(gid) {
                        blocked_duplicate_ids.insert(gid.clone());
                    }
                }
            }
        }

        let total = ordered_ids.len();
        let mut reclaimed_bytes = 0u64;
        let mut cleaned_count = 0usize;
        let mut skipped_count = 0usize;
        let mut failed_count = 0usize;
        let mut history_items: Vec<CleanHistoryItem> = Vec::new();

        for (idx, id) in ordered_ids.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let completed = idx + 1;

            let Some(item) = snap.items_by_id.get(&id) else {
                failed_count += 1;
                let res = CleanItemResult {
                    id: id.clone(),
                    module: ModuleId::Junk,
                    path: String::new(),
                    name: id,
                    status: CleanItemStatus::Failed,
                    strategy_used: effective_strategy,
                    reclaimed_bytes: 0,
                    error: Some(SweepError::new(
                        ErrorCode::NotFound,
                        None,
                        Some("snapshot item missing".to_string()),
                        false,
                    )),
                };
                on_progress(CleanProgressPayload {
                    generation_id: req.generation_id,
                    completed,
                    total,
                    reclaimed_bytes,
                    current_path: String::new(),
                    result: res,
                });
                continue;
            };

            let item_strategy = if item.module == ModuleId::Trash {
                // Items already inside Trash/Recycle Bin must be removed directly.
                DeleteStrategy::Permanent
            } else {
                effective_strategy
            };

            let result = if req.mode == Mode::Quick && item.risk != RiskLevel::Safe {
                skipped_count += 1;
                CleanItemResult {
                    id: item.id.clone(),
                    module: item.module,
                    path: item.path.clone(),
                    name: item.name.clone(),
                    status: CleanItemStatus::Skipped,
                    strategy_used: item_strategy,
                    reclaimed_bytes: 0,
                    error: Some(SweepError::protected(Some(item.module), &item.path)),
                }
            } else if blocked_duplicate_ids.contains(&item.id) {
                skipped_count += 1;
                let gid = item.group_id.as_deref().unwrap_or("");
                CleanItemResult {
                    id: item.id.clone(),
                    module: item.module,
                    path: item.path.clone(),
                    name: item.name.clone(),
                    status: CleanItemStatus::Skipped,
                    strategy_used: item_strategy,
                    reclaimed_bytes: 0,
                    error: Some(SweepError::duplicate_keep_required(gid)),
                }
            } else {
                let path = Path::new(&item.path);
                let sym = is_symlink(path);
                let target_ok = symlink_target_exists(path);

                match check_path(&guard, &item.path, item.module, sym, target_ok) {
                    GuardDecision::Blocked(code, detail) => {
                        skipped_count += 1;
                        CleanItemResult {
                            id: item.id.clone(),
                            module: item.module,
                            path: item.path.clone(),
                            name: item.name.clone(),
                            status: CleanItemStatus::Skipped,
                            strategy_used: item_strategy,
                            reclaimed_bytes: 0,
                            error: Some(SweepError::new(code, Some(item.module), Some(detail), false)),
                        }
                    }
                    GuardDecision::Allowed => {
                        let norm_target = normalize_path_str(&item.path, is_win);
                        let in_use = norm_exes
                            .iter()
                            .any(|exe| is_same_or_child(&norm_target, exe, is_win));
                        if in_use {
                            skipped_count += 1;
                            CleanItemResult {
                                id: item.id.clone(),
                                module: item.module,
                                path: item.path.clone(),
                                name: item.name.clone(),
                                status: CleanItemStatus::Skipped,
                                strategy_used: item_strategy,
                                reclaimed_bytes: 0,
                                error: Some(SweepError::in_use(Some(item.module), &item.path)),
                            }
                        } else {
                            let op_res = if sym && item.module == ModuleId::Hygiene {
                                remove_symlink_only(path, item.module)
                            } else if item_strategy == DeleteStrategy::Permanent {
                                remove_permanent_no_follow(path, item.module)
                            } else {
                                move_to_trash(path, item.module)
                            };

                            match op_res {
                                Ok(()) => {
                                    cleaned_count += 1;
                                    reclaimed_bytes = reclaimed_bytes.saturating_add(item.size_bytes);
                                    CleanItemResult {
                                        id: item.id.clone(),
                                        module: item.module,
                                        path: item.path.clone(),
                                        name: item.name.clone(),
                                        status: CleanItemStatus::Cleaned,
                                        strategy_used: item_strategy,
                                        reclaimed_bytes: item.size_bytes,
                                        error: None,
                                    }
                                }
                                Err(err) => {
                                    failed_count += 1;
                                    CleanItemResult {
                                        id: item.id.clone(),
                                        module: item.module,
                                        path: item.path.clone(),
                                        name: item.name.clone(),
                                        status: CleanItemStatus::Failed,
                                        strategy_used: item_strategy,
                                        reclaimed_bytes: 0,
                                        error: Some(err),
                                    }
                                }
                            }
                        }
                    }
                }
            };

            history_items.push(CleanHistoryItem {
                path: result.path.clone(),
                module: result.module,
                status: result.status,
                size_bytes: result.reclaimed_bytes,
                error_code: result.error.as_ref().map(|e| e.code),
            });

            on_progress(CleanProgressPayload {
                generation_id: req.generation_id,
                completed,
                total,
                reclaimed_bytes,
                current_path: item.path.clone(),
                result,
            });
        }

        let cancelled = cancel.load(Ordering::Relaxed);
        let entry = CleanHistoryEntry {
            id: history_id.clone(),
            timestamp_ms: now_epoch_ms(),
            mode: req.mode,
            strategy: effective_strategy,
            cancelled,
            reclaimed_bytes,
            cleaned_count,
            skipped_count,
            failed_count,
            items: history_items,
        };
        let _ = history_store::append(&data_dir, entry, DEFAULT_MAX_HISTORY);

        logger::log_line(
            &data_dir,
            "INFO",
            &format!(
                "clean done gen={} cleaned={} skipped={} failed={} bytes={}",
                req.generation_id, cleaned_count, skipped_count, failed_count, reclaimed_bytes
            ),
        );

        CleanDonePayload {
            generation_id: req.generation_id,
            cancelled,
            reclaimed_bytes,
            cleaned_count,
            skipped_count,
            failed_count,
            history_id,
        }
    }
}
