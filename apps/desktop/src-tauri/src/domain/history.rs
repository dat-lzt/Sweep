use serde::{Deserialize, Serialize};

use crate::domain::error::ErrorCode;
use crate::domain::types::{CleanItemStatus, DeleteStrategy, Mode, ModuleId};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanHistoryItem {
    pub path: String,
    pub module: ModuleId,
    pub status: CleanItemStatus,
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<ErrorCode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanHistoryEntry {
    pub id: String,
    pub timestamp_ms: i64,
    pub mode: Mode,
    pub strategy: DeleteStrategy,
    pub cancelled: bool,
    pub reclaimed_bytes: u64,
    pub cleaned_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub items: Vec<CleanHistoryItem>,
}

pub fn trim_history(mut entries: Vec<CleanHistoryEntry>, max_entries: usize) -> Vec<CleanHistoryEntry> {
    if entries.len() > max_entries {
        entries.truncate(max_entries);
    }
    entries
}
