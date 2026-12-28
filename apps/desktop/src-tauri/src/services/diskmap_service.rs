use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::domain::diskmap::{
    compute_growth_deltas, DiskMapDonePayload, DiskMapProgressPayload, DiskMapScanRequest,
    DiskNode, DiskSnapshot, DEFAULT_GROWTH_DELTA_MIN_BYTES,
};
use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::history::{CleanHistoryEntry, CleanHistoryItem};
use crate::domain::path_guard::{check_path, normalize_path_str, GuardDecision, PathContext};
use crate::domain::settings::SettingsV1;
use crate::domain::types::{
    CleanDonePayload, CleanItemStatus, DeleteStrategy, Mode, ModuleId, OsKind,
};
use crate::infra::diskmap_scanner::{extract_dir_sizes, scan_diskmap_tree};
use crate::infra::diskmap_store::{self, DEFAULT_MAX_DISK_SNAPSHOTS};
use crate::infra::fs_safe::{is_symlink, set_low_priority, symlink_target_exists};
use crate::infra::history_store::{self, DEFAULT_MAX_HISTORY};
use crate::infra::logger;
use crate::infra::platform::PlatformAdapter;
use crate::infra::scanner::now_epoch_ms;
use crate::infra::trash_ops::move_to_trash;

const OTHER_NODE_ID: &str = "__other__";

type TrashOp = Arc<dyn Fn(&Path, ModuleId) -> Result<(), SweepError> + Send + Sync>;

#[derive(Debug, Clone)]
pub struct DiskMapSnapshot {
    pub generation_id: u64,
    pub nodes_by_id: HashMap<String, DiskNode>,
    pub largest_files: Vec<DiskNode>,
}

pub struct DiskMapService {
    tokens: Mutex<HashMap<u64, Arc<AtomicBool>>>,
    snapshot: Mutex<Option<DiskMapSnapshot>>,
    snapshot_write_lock: Mutex<()>,
    trash_op: TrashOp,
}

impl Default for DiskMapService {
    fn default() -> Self {
        Self::new()
    }
}

impl DiskMapService {
    pub fn new() -> Self {
        Self {
            tokens: Mutex::new(HashMap::new()),
            snapshot: Mutex::new(None),
            snapshot_write_lock: Mutex::new(()),
            trash_op: Arc::new(move_to_trash),
        }
    }

    #[doc(hidden)]
    pub fn with_trash_op(trash_op: TrashOp) -> Self {
        Self {
            tokens: Mutex::new(HashMap::new()),
            snapshot: Mutex::new(None),
            snapshot_write_lock: Mutex::new(()),
            trash_op,
        }
    }

    pub fn register_token(&self, generation_id: u64) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.tokens.lock() {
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

    pub fn run_scan_blocking<FP>(
        &self,
        req: DiskMapScanRequest,
        cancel: Arc<AtomicBool>,
        adapter: &dyn PlatformAdapter,
        on_progress: FP,
    ) -> DiskMapDonePayload
    where
        FP: FnMut(DiskMapProgressPayload) + Send,
    {
        set_low_priority();
        let started = Instant::now();
        let data_dir = adapter.data_dir();
        let is_win = adapter.os_kind() == OsKind::Windows;
        let root_norm = normalize_path_str(&req.root, is_win);

        logger::log_line(
            &data_dir,
            "INFO",
            &format!("diskmap scan start gen={} root={}", req.generation_id, root_norm),
        );

        match scan_diskmap_tree(req.generation_id, Path::new(&req.root), &cancel, is_win, on_progress)
        {
            Ok(res) => {
                let mut nodes_by_id = HashMap::new();
                index_node_tree(&res.root_node, &mut nodes_by_id);
                for file in &res.largest_files {
                    if !is_synthetic_other(file) {
                        nodes_by_id.entry(file.id.clone()).or_insert_with(|| {
                            let mut entry = file.clone();
                            entry.children = Vec::new();
                            entry
                        });
                    }
                }

                let prev = diskmap_store::latest_for_root(&data_dir, &root_norm, is_win).map(
                    |mut snap| {
                        snap.root = normalize_path_str(&snap.root, is_win);
                        snap
                    },
                );
                let curr_snap = DiskSnapshot {
                    timestamp_ms: now_epoch_ms(),
                    root: root_norm.clone(),
                    dir_sizes: extract_dir_sizes(&res.root_node, 2),
                };
                let growth_deltas = if res.cancelled {
                    Vec::new()
                } else {
                    prev.as_ref()
                        .map(|p| {
                            compute_growth_deltas(p, &curr_snap, DEFAULT_GROWTH_DELTA_MIN_BYTES)
                        })
                        .unwrap_or_default()
                };

                if !res.cancelled {
                    if let Ok(_write_guard) = self.snapshot_write_lock.lock() {
                        let _ = diskmap_store::save_snapshot(
                            &data_dir,
                            curr_snap,
                            DEFAULT_MAX_DISK_SNAPSHOTS,
                        );
                    }
                }

                let (disk_used_bytes, disk_total_bytes) =
                    adapter.disk_usage_bytes(Path::new(&req.root));
                let total_bytes = res.root_node.size_bytes;
                let cancelled = res.cancelled;
                let is_lower_bound = res.is_lower_bound;
                let largest_files = res.largest_files;

                if !cancelled {
                    if let Ok(mut slot) = self.snapshot.lock() {
                        if slot
                            .as_ref()
                            .is_none_or(|s| req.generation_id >= s.generation_id)
                        {
                            *slot = Some(DiskMapSnapshot {
                                generation_id: req.generation_id,
                                nodes_by_id,
                                largest_files,
                            });
                        }
                    }
                }

                let error = if cancelled {
                    Some(SweepError::new(ErrorCode::Cancelled, None, None, true))
                } else {
                    None
                };

                logger::log_line(
                    &data_dir,
                    "INFO",
                    &format!(
                        "diskmap scan done gen={} cancelled={} bytes={} duration_ms={}",
                        req.generation_id,
                        cancelled,
                        total_bytes,
                        started.elapsed().as_millis()
                    ),
                );

                DiskMapDonePayload {
                    generation_id: req.generation_id,
                    root: root_norm,
                    cancelled,
                    duration_ms: started.elapsed().as_millis() as u64,
                    total_bytes,
                    disk_used_bytes,
                    disk_total_bytes,
                    is_lower_bound,
                    root_node: Some(res.root_node),
                    type_stats: res.type_stats,
                    growth_deltas,
                    error,
                }
            }
            Err(err) => {
                logger::log_line(
                    &data_dir,
                    "WARN",
                    &format!(
                        "diskmap scan error gen={} root={} code={:?}",
                        req.generation_id, root_norm, err.code
                    ),
                );
                DiskMapDonePayload {
                    generation_id: req.generation_id,
                    root: root_norm,
                    cancelled: false,
                    duration_ms: started.elapsed().as_millis() as u64,
                    total_bytes: 0,
                    disk_used_bytes: 0,
                    disk_total_bytes: 0,
                    is_lower_bound: false,
                    root_node: None,
                    type_stats: Vec::new(),
                    growth_deltas: Vec::new(),
                    error: Some(err),
                }
            }
        }
    }

    pub fn largest_files(&self, scan_generation_id: u64, limit: Option<usize>) -> Vec<DiskNode> {
        let max_items = limit.unwrap_or(100).clamp(1, 200);
        let Ok(guard) = self.snapshot.lock() else {
            return Vec::new();
        };
        guard
            .as_ref()
            .filter(|snap| snap.generation_id == scan_generation_id)
            .map(|snap| snap.largest_files.iter().take(max_items).cloned().collect())
            .unwrap_or_default()
    }

    pub fn trash_items(
        &self,
        adapter: &dyn PlatformAdapter,
        scan_generation_id: u64,
        node_ids: &[String],
        settings: &SettingsV1,
    ) -> CleanDonePayload {
        let data_dir = adapter.data_dir();
        let history_id = format!("diskmap-{}-{}", now_epoch_ms(), scan_generation_id);
        let snapshot = self
            .snapshot
            .lock()
            .ok()
            .and_then(|g| g.as_ref().filter(|s| s.generation_id == scan_generation_id).cloned());

        let Some(snap) = snapshot else {
            let _ = history_store::append(
                &data_dir,
                CleanHistoryEntry {
                    id: history_id.clone(),
                    timestamp_ms: now_epoch_ms(),
                    mode: Mode::Deep,
                    strategy: DeleteStrategy::Trash,
                    cancelled: false,
                    reclaimed_bytes: 0,
                    cleaned_count: 0,
                    skipped_count: 0,
                    failed_count: node_ids.len(),
                    items: Vec::new(),
                },
                DEFAULT_MAX_HISTORY,
            );
            return CleanDonePayload {
                generation_id: scan_generation_id,
                cancelled: false,
                reclaimed_bytes: 0,
                cleaned_count: 0,
                skipped_count: 0,
                failed_count: node_ids.len(),
                history_id,
                skipped_by_app: Vec::new(),
            };
        };

        let guard = PathContext {
            os_kind: adapter.os_kind(),
            home_dir: adapter.home_dir().to_string_lossy().to_string(),
            whitelist: settings.whitelist.clone(),
        };

        let mut seen = HashSet::new();
        let mut ordered_ids = Vec::new();
        for id in node_ids {
            if seen.insert(id.clone()) {
                ordered_ids.push(id.clone());
            }
        }

        let mut reclaimed_bytes = 0u64;
        let mut cleaned_count = 0usize;
        let mut skipped_count = 0usize;
        let mut failed_count = 0usize;
        let mut history_items = Vec::with_capacity(ordered_ids.len());

        for id in ordered_ids {
            if id == OTHER_NODE_ID {
                skipped_count += 1;
                history_items.push(CleanHistoryItem {
                    path: id,
                    module: ModuleId::Large,
                    status: CleanItemStatus::Skipped,
                    size_bytes: 0,
                    error_code: Some(ErrorCode::InvalidPath),
                });
                continue;
            }

            let Some(node) = snap.nodes_by_id.get(&id) else {
                failed_count += 1;
                history_items.push(CleanHistoryItem {
                    path: String::new(),
                    module: ModuleId::Large,
                    status: CleanItemStatus::Failed,
                    size_bytes: 0,
                    error_code: Some(ErrorCode::NotFound),
                });
                continue;
            };

            let path = Path::new(&node.path);
            let sym = is_symlink(path);
            let target_ok = symlink_target_exists(path);
            match check_path(&guard, &node.path, ModuleId::Large, sym, target_ok) {
                GuardDecision::Blocked(code, _detail) => {
                    skipped_count += 1;
                    history_items.push(CleanHistoryItem {
                        path: node.path.clone(),
                        module: ModuleId::Large,
                        status: CleanItemStatus::Skipped,
                        size_bytes: 0,
                        error_code: Some(code),
                    });
                }
                GuardDecision::Allowed => match (self.trash_op)(path, ModuleId::Large) {
                    Ok(()) => {
                        cleaned_count += 1;
                        reclaimed_bytes = reclaimed_bytes.saturating_add(node.size_bytes);
                        history_items.push(CleanHistoryItem {
                            path: node.path.clone(),
                            module: ModuleId::Large,
                            status: CleanItemStatus::Cleaned,
                            size_bytes: node.size_bytes,
                            error_code: None,
                        });
                    }
                    Err(err) => {
                        let status = if matches!(
                            err.code,
                            ErrorCode::NotFound | ErrorCode::SymlinkBlocked
                        ) {
                            skipped_count += 1;
                            CleanItemStatus::Skipped
                        } else {
                            failed_count += 1;
                            CleanItemStatus::Failed
                        };
                        history_items.push(CleanHistoryItem {
                            path: node.path.clone(),
                            module: ModuleId::Large,
                            status,
                            size_bytes: 0,
                            error_code: Some(err.code),
                        });
                    }
                },
            }
        }

        let _ = history_store::append(
            &data_dir,
            CleanHistoryEntry {
                id: history_id.clone(),
                timestamp_ms: now_epoch_ms(),
                mode: Mode::Deep,
                strategy: DeleteStrategy::Trash,
                cancelled: false,
                reclaimed_bytes,
                cleaned_count,
                skipped_count,
                failed_count,
                items: history_items,
            },
            DEFAULT_MAX_HISTORY,
        );

        logger::log_line(
            &data_dir,
            "INFO",
            &format!(
                "diskmap trash gen={} cleaned={} skipped={} failed={} bytes={}",
                scan_generation_id, cleaned_count, skipped_count, failed_count, reclaimed_bytes
            ),
        );

        CleanDonePayload {
            generation_id: scan_generation_id,
            cancelled: false,
            reclaimed_bytes,
            cleaned_count,
            skipped_count,
            failed_count,
            history_id,
            skipped_by_app: Vec::new(),
        }
    }
}

fn is_synthetic_other(node: &DiskNode) -> bool {
    node.id == OTHER_NODE_ID || node.path == OTHER_NODE_ID
}

fn index_node_tree(node: &DiskNode, map: &mut HashMap<String, DiskNode>) {
    if is_synthetic_other(node) {
        return;
    }
    let mut entry = node.clone();
    entry.children = Vec::new();
    map.insert(entry.id.clone(), entry);
    for child in &node.children {
        index_node_tree(child, map);
    }
}
