use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use walkdir::WalkDir;

pub fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn file_mtime_ms(path: &Path) -> i64 {
    std::fs::symlink_metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn days_since(modified_ms: i64, now_ms: i64) -> u64 {
    if modified_ms <= 0 || now_ms <= modified_ms {
        return 0;
    }
    ((now_ms - modified_ms) / 86_400_000) as u64
}

/// Computes recursive byte size without ever following symbolic links.
pub fn dir_size_no_follow(path: &Path, cancel: &AtomicBool, visited: &mut u64) -> u64 {
    let mut total = 0u64;
    for entry in WalkDir::new(path).follow_links(false).into_iter().flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        *visited = visited.saturating_add(1);
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

/// Walks files under `root` without following symlinks, calling `cb` on each file.
pub fn walk_files_no_follow<F>(root: &Path, cancel: &AtomicBool, mut cb: F)
where
    F: FnMut(&Path, u64, i64),
{
    for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        cb(entry.path(), meta.len(), modified_ms);
    }
}
