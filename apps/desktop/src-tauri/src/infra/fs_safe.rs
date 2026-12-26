use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::types::ModuleId;

pub fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

pub fn symlink_target_exists(path: &Path) -> bool {
    fs::metadata(path).is_ok()
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), SweepError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| SweepError::io(None, format!("create_dir_all failed: {e}")))?;
    }
    let tmp_name = match path.file_name().and_then(|n| n.to_str()) {
        Some(name) => format!("{name}.sweeptmp"),
        None => {
            return Err(SweepError::invalid_path(
                None,
                path.to_string_lossy().to_string(),
            ))
        }
    };
    let tmp_path = path.with_file_name(tmp_name);
    {
        let mut file = File::create(&tmp_path)
            .map_err(|e| SweepError::io(None, format!("create temp file failed: {e}")))?;
        file.write_all(bytes)
            .map_err(|e| SweepError::io(None, format!("write temp file failed: {e}")))?;
        let _ = file.sync_all();
    }
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        SweepError::io(None, format!("atomic rename failed: {e}"))
    })?;
    Ok(())
}

pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), SweepError> {
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| SweepError::new(ErrorCode::SettingsInvalid, None, Some(e.to_string()), false))?;
    atomic_write_bytes(path, &bytes)
}

/// Removes a symlink itself without ever touching or traversing its target.
pub fn remove_symlink_only(path: &Path, module: ModuleId) -> Result<(), SweepError> {
    let meta = fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            SweepError::new(
                ErrorCode::NotFound,
                Some(module),
                Some(path.to_string_lossy().to_string()),
                false,
            )
        } else if e.kind() == std::io::ErrorKind::PermissionDenied {
            SweepError::permission(Some(module), path.to_string_lossy().to_string())
        } else {
            SweepError::io(Some(module), e.to_string())
        }
    })?;

    if !meta.file_type().is_symlink() {
        return Err(SweepError::invalid_path(
            Some(module),
            path.to_string_lossy().to_string(),
        ));
    }

    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) => {
            #[cfg(windows)]
            {
                if fs::remove_dir(path).is_ok() {
                    return Ok(());
                }
            }
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                Err(SweepError::permission(
                    Some(module),
                    path.to_string_lossy().to_string(),
                ))
            } else {
                Err(SweepError::io(Some(module), e.to_string()))
            }
        }
    }
}

pub fn set_low_priority() {
    #[cfg(unix)]
    unsafe {
        let _ = libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS,
        };
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    }
}

pub fn stable_item_id(module: ModuleId, path: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(module.as_str().as_bytes());
    hasher.update(b":");
    hasher.update(path.as_bytes());
    hasher.finalize().to_hex()[..16].to_string()
}
