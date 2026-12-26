use serde::{Deserialize, Serialize};

use crate::domain::error::SweepError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Quick,
    Deep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModuleId {
    Junk,
    Trash,
    Dev,
    Uninstall,
    Large,
    Duplicates,
    Hygiene,
}

impl ModuleId {
    pub const ALL: [ModuleId; 7] = [
        ModuleId::Junk,
        ModuleId::Trash,
        ModuleId::Dev,
        ModuleId::Uninstall,
        ModuleId::Large,
        ModuleId::Duplicates,
        ModuleId::Hygiene,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ModuleId::Junk => "junk",
            ModuleId::Trash => "trash",
            ModuleId::Dev => "dev",
            ModuleId::Uninstall => "uninstall",
            ModuleId::Large => "large",
            ModuleId::Duplicates => "duplicates",
            ModuleId::Hygiene => "hygiene",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    Safe,
    Caution,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeleteStrategy {
    Trash,
    Permanent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchConfidence {
    Exact,
    Fuzzy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeepStrategy {
    Oldest,
    Newest,
    Shallowest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CleanItemStatus {
    Cleaned,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItem {
    pub id: String,
    pub module: ModuleId,
    pub category: String,
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: i64,
    pub risk: RiskLevel,
    pub selected: bool,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub description_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<MatchConfidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_keep_candidate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_days: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleSummary {
    pub module: ModuleId,
    pub item_count: usize,
    pub total_bytes: u64,
    pub selected_count: usize,
    pub selected_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<SweepError>,
}

impl ModuleSummary {
    pub fn from_items(module: ModuleId, items: &[ScanItem], error: Option<SweepError>) -> Self {
        let mut total_bytes = 0u64;
        let mut selected_count = 0usize;
        let mut selected_bytes = 0u64;
        for item in items {
            total_bytes = total_bytes.saturating_add(item.size_bytes);
            if item.selected {
                selected_count += 1;
                selected_bytes = selected_bytes.saturating_add(item.size_bytes);
            }
        }
        Self {
            module,
            item_count: items.len(),
            total_bytes,
            selected_count,
            selected_bytes,
            error,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStartRequest {
    pub generation_id: u64,
    pub mode: Mode,
    pub modules: Vec<ModuleId>,
    #[serde(default)]
    pub roots: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStartResponse {
    pub generation_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgressPayload {
    pub generation_id: u64,
    pub module: ModuleId,
    pub phase: String,
    pub scanned_paths: u64,
    pub found_items: usize,
    pub total_bytes: u64,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItemBatchPayload {
    pub generation_id: u64,
    pub module: ModuleId,
    pub items: Vec<ScanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanDonePayload {
    pub generation_id: u64,
    pub mode: Mode,
    pub cancelled: bool,
    pub duration_ms: u64,
    pub summaries: Vec<ModuleSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<SweepError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanStartRequest {
    pub generation_id: u64,
    pub scan_generation_id: u64,
    pub mode: Mode,
    pub strategy: DeleteStrategy,
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanStartResponse {
    pub generation_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanItemResult {
    pub id: String,
    pub module: ModuleId,
    pub path: String,
    pub name: String,
    pub status: CleanItemStatus,
    pub strategy_used: DeleteStrategy,
    pub reclaimed_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<SweepError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanProgressPayload {
    pub generation_id: u64,
    pub completed: usize,
    pub total: usize,
    pub reclaimed_bytes: u64,
    pub current_path: String,
    pub result: CleanItemResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanDonePayload {
    pub generation_id: u64,
    pub cancelled: bool,
    pub reclaimed_bytes: u64,
    pub cleaned_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub history_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub home_dir: String,
    pub default_scan_roots: Vec<String>,
    pub default_dev_roots: Vec<String>,
    pub protected_summary: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub generated_at_ms: i64,
    pub mode: Mode,
    pub version: String,
    pub os: String,
    pub summaries: Vec<ModuleSummary>,
    pub items: Vec<ScanItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsKind {
    MacOs,
    Windows,
    Linux,
}
