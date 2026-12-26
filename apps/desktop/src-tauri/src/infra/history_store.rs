use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::error::SweepError;
use crate::domain::history::{trim_history, CleanHistoryEntry};
use crate::infra::fs_safe::atomic_write_json;

pub const DEFAULT_MAX_HISTORY: usize = 200;

pub fn history_path(data_dir: &Path) -> PathBuf {
    data_dir.join("history.json")
}

pub fn load(data_dir: &Path) -> Vec<CleanHistoryEntry> {
    let path = history_path(data_dir);
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<CleanHistoryEntry>>(&content).unwrap_or_default()
}

pub fn append(
    data_dir: &Path,
    entry: CleanHistoryEntry,
    max_entries: usize,
) -> Result<Vec<CleanHistoryEntry>, SweepError> {
    let mut entries = load(data_dir);
    entries.insert(0, entry);
    let trimmed = trim_history(entries, max_entries);
    atomic_write_json(&history_path(data_dir), &trimmed)?;
    Ok(trimmed)
}

pub fn clear(data_dir: &Path) -> Result<(), SweepError> {
    let empty: Vec<CleanHistoryEntry> = Vec::new();
    atomic_write_json(&history_path(data_dir), &empty)
}
