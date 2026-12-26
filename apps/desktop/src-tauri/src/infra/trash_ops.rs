use std::fs;
use std::path::Path;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::types::ModuleId;
use crate::infra::fs_safe::{is_symlink, remove_symlink_only};

fn map_io_err(module: ModuleId, path: &Path, err: std::io::Error) -> SweepError {
    match err.kind() {
        std::io::ErrorKind::NotFound => SweepError::new(
            ErrorCode::NotFound,
            Some(module),
            Some(path.to_string_lossy().to_string()),
            false,
        ),
        std::io::ErrorKind::PermissionDenied => {
            SweepError::permission(Some(module), path.to_string_lossy().to_string())
        }
        _ => SweepError::io(Some(module), err.to_string()),
    }
}

pub fn move_to_trash(path: &Path, module: ModuleId) -> Result<(), SweepError> {
    if !path.exists() && !is_symlink(path) {
        return Err(SweepError::new(
            ErrorCode::NotFound,
            Some(module),
            Some(path.to_string_lossy().to_string()),
            false,
        ));
    }
    if is_symlink(path) {
        return Err(SweepError::symlink_blocked(
            Some(module),
            &path.to_string_lossy(),
        ));
    }
    trash::delete(path).map_err(|err| {
        let msg = err.to_string();
        if msg.to_ascii_lowercase().contains("permission")
            || msg.to_ascii_lowercase().contains("access is denied")
        {
            SweepError::permission(Some(module), msg)
        } else {
            SweepError::new(ErrorCode::TrashFailed, Some(module), Some(msg), true)
        }
    })
}

/// Permanently removes a file, broken symlink (link only), or directory WITHOUT following symlinks.
pub fn remove_permanent_no_follow(path: &Path, module: ModuleId) -> Result<(), SweepError> {
    let meta = fs::symlink_metadata(path).map_err(|e| map_io_err(module, path, e))?;
    if meta.file_type().is_symlink() {
        return remove_symlink_only(path, module);
    }
    if meta.is_file() {
        return fs::remove_file(path).map_err(|e| map_io_err(module, path, e));
    }
    if meta.is_dir() {
        // Recursive removal that never descends into symlinked directories.
        let entries = fs::read_dir(path).map_err(|e| map_io_err(module, path, e))?;
        for entry_res in entries {
            let entry = entry_res.map_err(|e| map_io_err(module, path, e))?;
            let child = entry.path();
            remove_permanent_no_follow(&child, module)?;
        }
        return fs::remove_dir(path).map_err(|e| map_io_err(module, path, e));
    }
    fs::remove_file(path).map_err(|e| map_io_err(module, path, e))
}
