use std::cmp::Ordering as CmpOrdering;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::domain::diskmap::{
    classify_file_kind, DiskFileKind, DiskMapProgressPayload, DiskNode, DiskTypeStat,
};
use crate::domain::error::SweepError;
use crate::domain::path_guard::normalize_path_str;
use crate::domain::types::ModuleId;
use crate::infra::fs_safe::stable_item_id;
use crate::infra::scanner::file_size_stats;

const MAX_TREE_DEPTH: usize = 4;
const MAX_ROOT_CHILDREN: usize = 200;
const MAX_CHILDREN_PER_NODE: usize = 64;
const MAX_LARGEST_FILES: usize = 200;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(67);
const OTHER_NODE_ID: &str = "__other__";

#[derive(Debug, Clone)]
pub struct DiskMapScanResult {
    pub root_node: DiskNode,
    pub type_stats: Vec<DiskTypeStat>,
    pub largest_files: Vec<DiskNode>,
    pub is_lower_bound: bool,
    pub cancelled: bool,
}

/// Returns true for pseudo-filesystems, external mount roots, and APFS firmlink
/// duplicates that must be skipped when analyzing `/`.
pub fn should_skip_root_child(parent: &Path, child: &Path) -> bool {
    let parent_norm = normalize_path_str(&parent.to_string_lossy(), false);
    if parent_norm != "/" {
        return false;
    }
    let child_norm = normalize_path_str(&child.to_string_lossy(), false);
    matches!(
        child_norm.as_str(),
        "/dev" | "/proc" | "/sys" | "/net" | "/Volumes" | "/System/Volumes/Data"
    )
}

/// Extracts deduplicated normalized directory paths and their byte sizes from
/// depth `1..=max_depth` below `root_node` for snapshot growth-delta tracking.
pub fn extract_dir_sizes(root_node: &DiskNode, max_depth: usize) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    collect_dir_sizes(root_node, 0, max_depth, &mut seen, &mut out);
    out
}

fn collect_dir_sizes(
    node: &DiskNode,
    depth: usize,
    max_depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<(String, u64)>,
) {
    if depth >= max_depth {
        return;
    }
    for child in &node.children {
        if !child.is_dir || child.id == OTHER_NODE_ID || child.path == OTHER_NODE_ID {
            continue;
        }
        let norm = normalize_path_str(&child.path, cfg!(windows));
        if !norm.is_empty() && seen.insert(norm.clone()) {
            out.push((norm, child.size_bytes));
        }
        collect_dir_sizes(child, depth + 1, max_depth, seen, out);
    }
}

fn kind_rank(kind: DiskFileKind) -> u8 {
    match kind {
        DiskFileKind::Media => 0,
        DiskFileKind::Model => 1,
        DiskFileKind::Archive => 2,
        DiskFileKind::DevBuild => 3,
        DiskFileKind::Document => 4,
        DiskFileKind::App => 5,
        DiskFileKind::Other => 6,
    }
}

fn node_display_name(path: &Path, norm_path: &str) -> String {
    path.file_name()
        .and_then(|n| {
            let s = n.to_string_lossy();
            if s.is_empty() {
                None
            } else {
                Some(s.into_owned())
            }
        })
        .unwrap_or_else(|| norm_path.to_string())
}

fn allocated_file_bytes(
    path: &Path,
    meta: &fs::Metadata,
    seen_inodes: &Mutex<HashSet<(u64, u64)>>,
) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() > 1 {
            let mut guard = seen_inodes
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            return file_size_stats(path, meta, &mut guard).allocated_bytes;
        }
        let mut empty = HashSet::new();
        file_size_stats(path, meta, &mut empty).allocated_bytes
    }

    #[cfg(not(unix))]
    {
        let _ = seen_inodes;
        let mut empty = HashSet::new();
        file_size_stats(path, meta, &mut empty).allocated_bytes
    }
}

#[derive(Debug, Clone)]
struct LargestFileEntry {
    node: DiskNode,
}

impl PartialEq for LargestFileEntry {
    fn eq(&self, other: &Self) -> bool {
        self.node.size_bytes == other.node.size_bytes && self.node.path == other.node.path
    }
}

impl Eq for LargestFileEntry {}

// Ordered so the worst candidate (smallest size, then lexicographically largest path)
// sits at the top of a std `BinaryHeap` for O(log k) eviction.
impl Ord for LargestFileEntry {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        other
            .node
            .size_bytes
            .cmp(&self.node.size_bytes)
            .then_with(|| self.node.path.cmp(&other.node.path))
    }
}

impl PartialOrd for LargestFileEntry {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}

#[derive(Default)]
struct WorkerState {
    type_stats: HashMap<DiskFileKind, (u64, u64)>,
    top_files: BinaryHeap<LargestFileEntry>,
    results: Vec<DiskNode>,
}

impl WorkerState {
    fn record_file(&mut self, node: &DiskNode) {
        let entry = self.type_stats.entry(node.file_kind).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(node.size_bytes);
        entry.1 = entry.1.saturating_add(1);

        if node.size_bytes == 0 {
            return;
        }
        if self.top_files.len() >= MAX_LARGEST_FILES {
            if let Some(worst) = self.top_files.peek() {
                let is_better = node.size_bytes > worst.node.size_bytes
                    || (node.size_bytes == worst.node.size_bytes && node.path < worst.node.path);
                if !is_better {
                    return;
                }
            }
        }
        self.top_files.push(LargestFileEntry { node: node.clone() });
        if self.top_files.len() > MAX_LARGEST_FILES {
            self.top_files.pop();
        }
    }

    fn merge(&mut self, other: WorkerState) {
        for (kind, (bytes, count)) in other.type_stats {
            let entry = self.type_stats.entry(kind).or_insert((0, 0));
            entry.0 = entry.0.saturating_add(bytes);
            entry.1 = entry.1.saturating_add(count);
        }
        for item in other.top_files {
            if self.top_files.len() >= MAX_LARGEST_FILES {
                if let Some(worst) = self.top_files.peek() {
                    if item.cmp(worst) != CmpOrdering::Less {
                        continue;
                    }
                }
            }
            self.top_files.push(item);
            if self.top_files.len() > MAX_LARGEST_FILES {
                self.top_files.pop();
            }
        }
        self.results.extend(other.results);
    }
}

struct ProgressEmitter<F> {
    inner: Mutex<(Option<Instant>, F)>,
}

impl<F: FnMut(DiskMapProgressPayload) + Send> ProgressEmitter<F> {
    fn new(callback: F) -> Self {
        Self {
            inner: Mutex::new((None, callback)),
        }
    }

    fn maybe_emit(&self, payload: DiskMapProgressPayload) {
        let Ok(mut guard) = self.inner.try_lock() else {
            return;
        };
        let now = Instant::now();
        if let Some(prev) = guard.0 {
            if now.duration_since(prev) < PROGRESS_INTERVAL {
                return;
            }
        }
        guard.0 = Some(now);
        (guard.1)(payload);
    }
}

struct ScanCtx<'a, F> {
    generation_id: u64,
    root: &'a Path,
    cancel: &'a AtomicBool,
    is_windows: bool,
    seen_inodes: Mutex<HashSet<(u64, u64)>>,
    estimated_bytes: AtomicU64,
    pending_dirs: AtomicUsize,
    any_lower_bound: AtomicBool,
    progress: ProgressEmitter<F>,
}

impl<'a, F: FnMut(DiskMapProgressPayload) + Send> ScanCtx<'a, F> {
    fn emit_progress(&self, current_path: String) {
        self.progress.maybe_emit(DiskMapProgressPayload {
            generation_id: self.generation_id,
            current_path,
            estimated_bytes: self.estimated_bytes.load(Ordering::Relaxed),
            pending_dirs: self.pending_dirs.load(Ordering::Relaxed),
            is_lower_bound: self.any_lower_bound.load(Ordering::Relaxed),
        });
    }

    fn mark_lower_bound(&self, local: &mut bool) {
        *local = true;
        self.any_lower_bound.store(true, Ordering::Relaxed);
    }
}

fn build_file_node(
    path: &Path,
    meta: &fs::Metadata,
    is_windows: bool,
    seen_inodes: &Mutex<HashSet<(u64, u64)>>,
) -> DiskNode {
    let norm_path = normalize_path_str(&path.to_string_lossy(), is_windows);
    let name = node_display_name(path, &norm_path);
    let size_bytes = allocated_file_bytes(path, meta, seen_inodes);
    DiskNode {
        id: stable_item_id(ModuleId::Large, &norm_path),
        file_kind: classify_file_kind(&name),
        name,
        path: norm_path,
        is_dir: false,
        size_bytes,
        is_lower_bound: false,
        item_count: 1,
        children: Vec::new(),
    }
}

fn cap_children(mut children: Vec<DiskNode>, limit: usize) -> Vec<DiskNode> {
    children.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.path.cmp(&b.path))
    });
    if limit >= 2 && children.len() > limit {
        let tail = children.split_off(limit - 1);
        let mut tail_bytes = 0u64;
        let mut tail_items = 0u64;
        let mut tail_lower_bound = false;
        for node in tail {
            tail_bytes = tail_bytes.saturating_add(node.size_bytes);
            tail_items = tail_items.saturating_add(node.item_count);
            tail_lower_bound |= node.is_lower_bound;
        }
        children.push(DiskNode {
            id: OTHER_NODE_ID.to_string(),
            name: "Other".to_string(),
            path: OTHER_NODE_ID.to_string(),
            is_dir: false,
            size_bytes: tail_bytes,
            is_lower_bound: tail_lower_bound,
            file_kind: DiskFileKind::Other,
            item_count: tail_items,
            children: Vec::new(),
        });
        children.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.path.cmp(&b.path))
        });
    }
    children
}

fn scan_dir<F: FnMut(DiskMapProgressPayload) + Send>(
    ctx: &ScanCtx<'_, F>,
    dir_path: &Path,
    depth: usize,
    worker: &mut WorkerState,
) -> DiskNode {
    let norm_path = normalize_path_str(&dir_path.to_string_lossy(), ctx.is_windows);
    let name = node_display_name(dir_path, &norm_path);
    let retain_children = depth < MAX_TREE_DEPTH;

    ctx.emit_progress(norm_path.clone());

    let mut size_bytes = 0u64;
    let mut item_count = 0u64;
    let mut is_lower_bound = false;
    let mut children = Vec::new();

    if !ctx.cancel.load(Ordering::Relaxed) {
        match fs::read_dir(dir_path) {
            Ok(rd) => {
                for entry_res in rd {
                    if ctx.cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let entry = match entry_res {
                        Ok(e) => e,
                        Err(e) => {
                            if e.kind() == ErrorKind::PermissionDenied {
                                ctx.mark_lower_bound(&mut is_lower_bound);
                            }
                            continue;
                        }
                    };
                    let ft = match entry.file_type() {
                        Ok(t) => t,
                        Err(e) => {
                            if e.kind() == ErrorKind::PermissionDenied {
                                ctx.mark_lower_bound(&mut is_lower_bound);
                            }
                            continue;
                        }
                    };
                    if ft.is_symlink() {
                        continue;
                    }
                    let entry_path = entry.path();
                    if should_skip_root_child(ctx.root, &entry_path) {
                        continue;
                    }
                    if ft.is_dir() {
                        ctx.pending_dirs.fetch_add(1, Ordering::Relaxed);
                        let child_node = scan_dir(ctx, &entry_path, depth + 1, worker);
                        ctx.pending_dirs.fetch_sub(1, Ordering::Relaxed);
                        size_bytes = size_bytes.saturating_add(child_node.size_bytes);
                        item_count = item_count.saturating_add(child_node.item_count);
                        is_lower_bound |= child_node.is_lower_bound;
                        if retain_children {
                            children.push(child_node);
                        }
                    } else if ft.is_file() {
                        let meta = match fs::symlink_metadata(&entry_path) {
                            Ok(m) => m,
                            Err(e) => {
                                if e.kind() == ErrorKind::PermissionDenied {
                                    ctx.mark_lower_bound(&mut is_lower_bound);
                                }
                                continue;
                            }
                        };
                        if meta.file_type().is_symlink() {
                            continue;
                        }
                        let file_node =
                            build_file_node(&entry_path, &meta, ctx.is_windows, &ctx.seen_inodes);
                        ctx.estimated_bytes
                            .fetch_add(file_node.size_bytes, Ordering::Relaxed);
                        worker.record_file(&file_node);
                        size_bytes = size_bytes.saturating_add(file_node.size_bytes);
                        item_count = item_count.saturating_add(1);
                        if retain_children {
                            children.push(file_node);
                        }
                    }
                }
            }
            Err(e) => {
                if e.kind() == ErrorKind::PermissionDenied {
                    ctx.mark_lower_bound(&mut is_lower_bound);
                }
            }
        }
    }

    let final_children = if retain_children {
        cap_children(children, MAX_CHILDREN_PER_NODE)
    } else {
        Vec::new()
    };

    DiskNode {
        id: stable_item_id(ModuleId::Large, &norm_path),
        name,
        path: norm_path,
        is_dir: true,
        size_bytes,
        is_lower_bound,
        file_kind: DiskFileKind::Other,
        item_count,
        children: final_children,
    }
}

fn validate_root(root: &Path) -> Result<(), SweepError> {
    if root.as_os_str().is_empty() || root.to_string_lossy().trim().is_empty() {
        return Err(SweepError::invalid_path(None, "empty root path"));
    }
    let meta = fs::symlink_metadata(root).map_err(|e| match e.kind() {
        ErrorKind::NotFound => SweepError::invalid_path(None, root.to_string_lossy().to_string()),
        ErrorKind::PermissionDenied => {
            SweepError::permission(None, root.to_string_lossy().to_string())
        }
        _ => SweepError::io(None, e.to_string()),
    })?;
    if meta.file_type().is_symlink() {
        return Err(SweepError::symlink_blocked(
            None,
            &root.to_string_lossy(),
        ));
    }
    if !meta.is_dir() {
        return Err(SweepError::invalid_path(
            None,
            root.to_string_lossy().to_string(),
        ));
    }
    Ok(())
}

pub fn scan_diskmap_tree<F>(
    generation_id: u64,
    root: &Path,
    cancel: &AtomicBool,
    is_windows: bool,
    on_progress: F,
) -> Result<DiskMapScanResult, SweepError>
where
    F: FnMut(DiskMapProgressPayload) + Send,
{
    validate_root(root)?;

    let root_norm = normalize_path_str(&root.to_string_lossy(), is_windows);
    let root_name = node_display_name(root, &root_norm);
    let empty_root = || DiskNode {
        id: stable_item_id(ModuleId::Large, &root_norm),
        name: root_name.clone(),
        path: root_norm.clone(),
        is_dir: true,
        size_bytes: 0,
        is_lower_bound: false,
        file_kind: DiskFileKind::Other,
        item_count: 0,
        children: Vec::new(),
    };

    if cancel.load(Ordering::Relaxed) {
        return Ok(DiskMapScanResult {
            root_node: empty_root(),
            type_stats: Vec::new(),
            largest_files: Vec::new(),
            is_lower_bound: false,
            cancelled: true,
        });
    }

    let ctx = ScanCtx {
        generation_id,
        root,
        cancel,
        is_windows,
        seen_inodes: Mutex::new(HashSet::new()),
        estimated_bytes: AtomicU64::new(0),
        pending_dirs: AtomicUsize::new(0),
        any_lower_bound: AtomicBool::new(false),
        progress: ProgressEmitter::new(on_progress),
    };

    let mut root_lower_bound = false;
    let mut merged = WorkerState::default();
    let mut child_dirs: Vec<PathBuf> = Vec::new();
    let mut root_size_bytes = 0u64;
    let mut root_item_count = 0u64;

    ctx.emit_progress(root_norm.clone());

    match fs::read_dir(root) {
        Ok(rd) => {
            for entry_res in rd {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let entry = match entry_res {
                    Ok(e) => e,
                    Err(e) => {
                        if e.kind() == ErrorKind::PermissionDenied {
                            ctx.mark_lower_bound(&mut root_lower_bound);
                        }
                        continue;
                    }
                };
                let ft = match entry.file_type() {
                    Ok(t) => t,
                    Err(e) => {
                        if e.kind() == ErrorKind::PermissionDenied {
                            ctx.mark_lower_bound(&mut root_lower_bound);
                        }
                        continue;
                    }
                };
                if ft.is_symlink() {
                    continue;
                }
                let entry_path = entry.path();
                if should_skip_root_child(root, &entry_path) {
                    continue;
                }
                if ft.is_dir() {
                    child_dirs.push(entry_path);
                } else if ft.is_file() {
                    let meta = match fs::symlink_metadata(&entry_path) {
                        Ok(m) => m,
                        Err(e) => {
                            if e.kind() == ErrorKind::PermissionDenied {
                                ctx.mark_lower_bound(&mut root_lower_bound);
                            }
                            continue;
                        }
                    };
                    if meta.file_type().is_symlink() {
                        continue;
                    }
                    let file_node =
                        build_file_node(&entry_path, &meta, is_windows, &ctx.seen_inodes);
                    ctx.estimated_bytes
                        .fetch_add(file_node.size_bytes, Ordering::Relaxed);
                    merged.record_file(&file_node);
                    root_size_bytes = root_size_bytes.saturating_add(file_node.size_bytes);
                    root_item_count = root_item_count.saturating_add(1);
                    merged.results.push(file_node);
                }
            }
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            ctx.mark_lower_bound(&mut root_lower_bound);
        }
        Err(e) => return Err(SweepError::io(None, e.to_string())),
    }

    if !child_dirs.is_empty() && !cancel.load(Ordering::Relaxed) {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(2)
            .min(child_dirs.len());
        let next_idx = AtomicUsize::new(0);
        ctx.pending_dirs.store(child_dirs.len(), Ordering::Relaxed);

        let worker_outputs: Vec<WorkerState> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    let ctx_ref = &ctx;
                    let dirs_ref = &child_dirs;
                    let idx_ref = &next_idx;
                    scope.spawn(move || {
                        let mut local = WorkerState::default();
                        loop {
                            if ctx_ref.cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            let idx = idx_ref.fetch_add(1, Ordering::Relaxed);
                            let Some(dir_path) = dirs_ref.get(idx) else {
                                break;
                            };
                            let node = scan_dir(ctx_ref, dir_path, 1, &mut local);
                            ctx_ref.pending_dirs.fetch_sub(1, Ordering::Relaxed);
                            local.results.push(node);
                        }
                        local
                    })
                })
                .collect();

            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect()
        });

        for out in worker_outputs {
            merged.merge(out);
        }
    }

    for node in &merged.results {
        if node.is_dir {
            root_size_bytes = root_size_bytes.saturating_add(node.size_bytes);
            root_item_count = root_item_count.saturating_add(node.item_count);
            root_lower_bound |= node.is_lower_bound;
        }
    }

    let mut type_stats: Vec<DiskTypeStat> = merged
        .type_stats
        .into_iter()
        .map(|(kind, (bytes, count))| DiskTypeStat { kind, bytes, count })
        .collect();
    type_stats.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| kind_rank(a.kind).cmp(&kind_rank(b.kind)))
    });

    let mut largest_files: Vec<DiskNode> = merged
        .top_files
        .into_iter()
        .map(|entry| entry.node)
        .collect();
    largest_files.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.path.cmp(&b.path))
    });

    let root_node = DiskNode {
        id: stable_item_id(ModuleId::Large, &root_norm),
        name: root_name,
        path: root_norm,
        is_dir: true,
        size_bytes: root_size_bytes,
        is_lower_bound: root_lower_bound,
        file_kind: DiskFileKind::Other,
        item_count: root_item_count,
        children: cap_children(merged.results, MAX_ROOT_CHILDREN),
    };

    let cancelled = cancel.load(Ordering::Relaxed);
    Ok(DiskMapScanResult {
        is_lower_bound: root_node.is_lower_bound || ctx.any_lower_bound.load(Ordering::Relaxed),
        root_node,
        type_stats,
        largest_files,
        cancelled,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    use tempfile::TempDir;

    use super::*;
    use crate::domain::diskmap::DiskFileKind;
    use crate::domain::error::ErrorCode;

    fn file_alloc_bytes(path: &Path) -> u64 {
        let meta = std::fs::symlink_metadata(path).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            meta.blocks().saturating_mul(512)
        }
        #[cfg(not(unix))]
        {
            meta.len()
        }
    }

    #[test]
    fn scans_nested_dirs_classifies_types_and_sorts_largest_files() {
        let tmp = TempDir::new().unwrap();
        let media_dir = tmp.path().join("media");
        let models_dir = tmp.path().join("models");
        let archive_dir = models_dir.join("archives");
        std::fs::create_dir_all(&media_dir).unwrap();
        std::fs::create_dir_all(&archive_dir).unwrap();

        let video = media_dir.join("clip.mp4");
        let model = models_dir.join("weights.gguf");
        let zip = archive_dir.join("backup.zip");

        std::fs::write(&video, vec![1u8; 4096]).unwrap();
        std::fs::write(&model, vec![2u8; 65_536]).unwrap();
        std::fs::write(&zip, vec![3u8; 16_384]).unwrap();

        let expected_video = file_alloc_bytes(&video);
        let expected_model = file_alloc_bytes(&model);
        let expected_zip = file_alloc_bytes(&zip);
        let expected_total = expected_video + expected_model + expected_zip;

        let cancel = AtomicBool::new(false);
        let progress_events = Arc::new(Mutex::new(Vec::<DiskMapProgressPayload>::new()));
        let events_clone = Arc::clone(&progress_events);

        let res = scan_diskmap_tree(42, tmp.path(), &cancel, false, move |p| {
            events_clone.lock().unwrap().push(p);
        })
        .unwrap();

        assert!(!res.cancelled);
        assert!(!res.is_lower_bound);
        assert_eq!(res.root_node.size_bytes, expected_total);
        assert_eq!(res.root_node.item_count, 3);
        assert!(res.root_node.is_dir);

        let media_stat = res
            .type_stats
            .iter()
            .find(|s| s.kind == DiskFileKind::Media)
            .expect("media stat");
        let model_stat = res
            .type_stats
            .iter()
            .find(|s| s.kind == DiskFileKind::Model)
            .expect("model stat");
        let archive_stat = res
            .type_stats
            .iter()
            .find(|s| s.kind == DiskFileKind::Archive)
            .expect("archive stat");
        assert_eq!(media_stat.bytes, expected_video);
        assert_eq!(media_stat.count, 1);
        assert_eq!(model_stat.bytes, expected_model);
        assert_eq!(model_stat.count, 1);
        assert_eq!(archive_stat.bytes, expected_zip);
        assert_eq!(archive_stat.count, 1);

        // type_stats sorted descending by bytes
        assert!(res
            .type_stats
            .windows(2)
            .all(|w| w[0].bytes >= w[1].bytes));

        // largest_files sorted descending by size_bytes
        assert_eq!(res.largest_files.len(), 3);
        assert_eq!(res.largest_files[0].name, "weights.gguf");
        assert_eq!(res.largest_files[1].name, "backup.zip");
        assert_eq!(res.largest_files[2].name, "clip.mp4");
        assert!(res
            .largest_files
            .windows(2)
            .all(|w| w[0].size_bytes >= w[1].size_bytes));
        assert!(res.largest_files.iter().all(|f| !f.is_dir));

        let events = progress_events.lock().unwrap();
        assert!(!events.is_empty());
        assert!(events.iter().all(|e| e.generation_id == 42));
    }

    #[cfg(unix)]
    #[test]
    fn hardlinks_across_subdirs_are_counted_once() {
        let tmp = TempDir::new().unwrap();
        let d1 = tmp.path().join("dir_a");
        let d2 = tmp.path().join("dir_b");
        std::fs::create_dir_all(&d1).unwrap();
        std::fs::create_dir_all(&d2).unwrap();

        let f1 = d1.join("blob_a.bin");
        let f2 = d2.join("blob_b.bin");
        std::fs::write(&f1, vec![0x5Au8; 65_536]).unwrap();
        std::fs::hard_link(&f1, &f2).unwrap();

        let single_alloc = file_alloc_bytes(&f1);
        let cancel = AtomicBool::new(false);
        let res = scan_diskmap_tree(7, tmp.path(), &cancel, false, |_| {}).unwrap();

        assert_eq!(res.root_node.size_bytes, single_alloc);
        assert_eq!(res.root_node.item_count, 2);
        let total_type_bytes: u64 = res.type_stats.iter().map(|s| s.bytes).sum();
        assert_eq!(total_type_bytes, single_alloc);
        assert_eq!(res.largest_files.len(), 1);
        assert_eq!(res.largest_files[0].size_bytes, single_alloc);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_root_and_skips_symlink_child_dir() {
        use std::os::unix::fs::symlink;

        let external = TempDir::new().unwrap();
        let ext_file = external.path().join("huge.bin");
        std::fs::write(&ext_file, vec![0xAAu8; 65_536]).unwrap();

        let link_root_parent = TempDir::new().unwrap();
        let root_link = link_root_parent.path().join("root_link");
        symlink(external.path(), &root_link).unwrap();

        let cancel = AtomicBool::new(false);
        let err = scan_diskmap_tree(1, &root_link, &cancel, false, |_| {}).unwrap_err();
        assert_eq!(err.code, ErrorCode::SymlinkBlocked);

        let scan_dir = TempDir::new().unwrap();
        let local_file = scan_dir.path().join("local.txt");
        std::fs::write(&local_file, vec![0x11u8; 4096]).unwrap();
        let expected_local = file_alloc_bytes(&local_file);
        symlink(external.path(), scan_dir.path().join("ext_dir_link")).unwrap();

        let res = scan_diskmap_tree(2, scan_dir.path(), &cancel, false, |_| {}).unwrap();
        assert_eq!(res.root_node.size_bytes, expected_local);
        assert_eq!(res.root_node.item_count, 1);
    }

    #[test]
    fn missing_and_empty_roots_return_invalid_path() {
        let cancel = AtomicBool::new(false);
        let err_empty = scan_diskmap_tree(1, Path::new(""), &cancel, false, |_| {}).unwrap_err();
        assert_eq!(err_empty.code, ErrorCode::InvalidPath);

        let err_missing = scan_diskmap_tree(
            1,
            Path::new("/definitely/nonexistent/sweep_diskmap_test_path"),
            &cancel,
            false,
            |_| {},
        )
        .unwrap_err();
        assert_eq!(err_missing.code, ErrorCode::InvalidPath);
    }

    #[test]
    fn preset_cancel_flag_returns_cancelled_promptly() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(tmp.path().join("a.bin"), vec![0u8; 8192]).unwrap();
        let cancel = AtomicBool::new(true);

        let res = scan_diskmap_tree(9, tmp.path(), &cancel, false, |_| {}).unwrap();
        assert!(res.cancelled);
    }

    #[test]
    fn should_skip_root_child_filters_pseudo_and_firmlink_paths() {
        let root = Path::new("/");
        assert!(should_skip_root_child(root, Path::new("/System/Volumes/Data")));
        assert!(should_skip_root_child(root, Path::new("/dev")));
        assert!(should_skip_root_child(root, Path::new("/Volumes")));
        assert!(should_skip_root_child(root, Path::new("/proc")));
        assert!(should_skip_root_child(root, Path::new("/sys")));
        assert!(should_skip_root_child(root, Path::new("/net")));
        assert!(!should_skip_root_child(root, Path::new("/Users")));
        assert!(!should_skip_root_child(root, Path::new("/Applications")));
        assert!(!should_skip_root_child(
            Path::new("/Users/alice"),
            Path::new("/Users/alice/dev")
        ));
    }

    #[test]
    fn extract_dir_sizes_captures_depth_one_and_two_without_duplicates() {
        let dir = |id: &str, path: &str, size: u64, children: Vec<DiskNode>| DiskNode {
            id: id.into(),
            name: id.into(),
            path: path.into(),
            is_dir: true,
            size_bytes: size,
            is_lower_bound: false,
            file_kind: DiskFileKind::Other,
            item_count: 1,
            children,
        };
        let file = |id: &str, path: &str, size: u64| DiskNode {
            id: id.into(),
            name: id.into(),
            path: path.into(),
            is_dir: false,
            size_bytes: size,
            is_lower_bound: false,
            file_kind: DiskFileKind::Other,
            item_count: 1,
            children: Vec::new(),
        };

        let root = dir(
            "root",
            "/root",
            1000,
            vec![
                dir(
                    "d1",
                    "/root/d1/",
                    600,
                    vec![
                        dir(
                            "d1_sub",
                            "/root/d1/sub",
                            400,
                            vec![dir("d1_deep", "/root/d1/sub/deep", 200, Vec::new())],
                        ),
                        dir("d1_dup", "/root/d1/sub/", 400, Vec::new()),
                        file("f1", "/root/d1/file.bin", 200),
                    ],
                ),
                dir("d2", "/root/d2", 400, Vec::new()),
                file("__other__", "__other__", 50),
            ],
        );

        let sizes: Vec<(String, u64)> = extract_dir_sizes(&root, 2)
            .into_iter()
            .map(|(p, s)| (p.replace('\\', "/").trim_start_matches('/').to_string(), s))
            .collect();
        assert_eq!(
            sizes,
            vec![
                ("root/d1".to_string(), 600),
                ("root/d1/sub".to_string(), 400),
                ("root/d2".to_string(), 400),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn permission_denied_marks_dir_and_ancestors_lower_bound() {
        use std::os::unix::fs::PermissionsExt;

        if unsafe { libc::geteuid() } == 0 {
            return;
        }

        struct RestoreMode {
            path: std::path::PathBuf,
        }
        impl Drop for RestoreMode {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o755));
            }
        }

        let tmp = TempDir::new().unwrap();
        let locked_parent = tmp.path().join("parent");
        let locked = locked_parent.join("secret");
        let readable = tmp.path().join("readable");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::create_dir_all(&readable).unwrap();
        std::fs::write(readable.join("ok.txt"), vec![1u8; 4096]).unwrap();

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let _guard = RestoreMode {
            path: locked.clone(),
        };

        let cancel = AtomicBool::new(false);
        let res = scan_diskmap_tree(11, tmp.path(), &cancel, false, |_| {}).unwrap();

        assert!(res.is_lower_bound);
        assert!(res.root_node.is_lower_bound);
        let parent_node = res
            .root_node
            .children
            .iter()
            .find(|c| c.name == "parent")
            .expect("parent node");
        assert!(parent_node.is_lower_bound);
        let secret_node = parent_node
            .children
            .iter()
            .find(|c| c.name == "secret")
            .expect("secret node");
        assert!(secret_node.is_lower_bound);
    }
}
