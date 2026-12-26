use std::path::Path;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::types::ScanReport;
use crate::infra::fs_safe::atomic_write_json;

pub fn export_report(path: &str, report: &ScanReport) -> Result<(), SweepError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(SweepError::new(
            ErrorCode::ExportFailed,
            None,
            Some("empty path".to_string()),
            false,
        ));
    }
    atomic_write_json(Path::new(trimmed), report).map_err(|e| {
        SweepError::new(ErrorCode::ExportFailed, None, e.detail, e.retryable)
    })
}
