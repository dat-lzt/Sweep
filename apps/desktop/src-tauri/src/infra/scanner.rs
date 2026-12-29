use std::collections::HashSet;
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SizeStats {
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
}

#[cfg(windows)]
fn windows_compressed_size(path: &Path) -> Option<u64> {
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{GetLastError, SetLastError, NO_ERROR};
    use windows_sys::Win32::Storage::FileSystem::{GetCompressedFileSizeW, INVALID_FILE_SIZE};

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(once(0)).collect();
    let mut high: u32 = 0;
    let low = unsafe {
        SetLastError(NO_ERROR);
        GetCompressedFileSizeW(wide.as_ptr(), &mut high)
    };
    if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != NO_ERROR {
        return None;
    }
    Some(((high as u64) << 32) | (low as u64))
}

/// Computes allocated and logical byte sizes for a single file, deduplicating
/// Unix hardlinks via `(dev, ino)` in `seen_inodes`.
pub fn file_size_stats(
    path: &Path,
    meta: &std::fs::Metadata,
    seen_inodes: &mut HashSet<(u64, u64)>,
) -> SizeStats {
    let logical = meta.len();

    #[cfg(unix)]
    {
        let _ = path;
        use std::os::unix::fs::MetadataExt;
        let alloc = meta.blocks().saturating_mul(512);
        if meta.nlink() > 1 && !seen_inodes.insert((meta.dev(), meta.ino())) {
            return SizeStats {
                allocated_bytes: 0,
                logical_bytes: logical,
            };
        }
        SizeStats {
            allocated_bytes: alloc,
            logical_bytes: logical,
        }
    }

    #[cfg(windows)]
    {
        // Windows currently falls back to GetCompressedFileSizeW without opening
        // extra file handles (avoids sharing-violation errors on in-use files).
        let _ = seen_inodes;
        if meta.file_type().is_symlink() {
            return SizeStats::default();
        }
        let alloc = windows_compressed_size(path).unwrap_or(logical);
        SizeStats {
            allocated_bytes: alloc,
            logical_bytes: logical,
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, seen_inodes);
        SizeStats {
            allocated_bytes: logical,
            logical_bytes: logical,
        }
    }
}

/// Computes recursive allocated and logical byte sizes without ever following symbolic links.
pub fn dir_size_stats_no_follow(
    path: &Path,
    cancel: &AtomicBool,
    visited: &mut u64,
    seen_inodes: &mut HashSet<(u64, u64)>,
) -> SizeStats {
    let mut total = SizeStats::default();
    for entry in WalkDir::new(path)
        .follow_links(false)
        .follow_root_links(false)
        .into_iter()
        .flatten()
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        *visited = visited.saturating_add(1);
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                let stats = file_size_stats(entry.path(), &meta, seen_inodes);
                total.allocated_bytes = total.allocated_bytes.saturating_add(stats.allocated_bytes);
                total.logical_bytes = total.logical_bytes.saturating_add(stats.logical_bytes);
            }
        }
    }
    total
}

/// Computes recursive allocated byte size without ever following symbolic links.
pub fn dir_size_no_follow(path: &Path, cancel: &AtomicBool, visited: &mut u64) -> u64 {
    dir_size_stats_no_follow(path, cancel, visited, &mut HashSet::new()).allocated_bytes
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

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    #[test]
    fn hardlink_dedup_within_same_dir() {
        use std::os::unix::fs::MetadataExt;
        use tempfile::TempDir;

        let tmp = TempDir::new().unwrap();
        let file_a = tmp.path().join("a.bin");
        let file_b = tmp.path().join("b.bin");
        std::fs::write(&file_a, vec![0x42u8; 8192]).unwrap();
        std::fs::hard_link(&file_a, &file_b).unwrap();

        let single_alloc = std::fs::symlink_metadata(&file_a)
            .unwrap()
            .blocks()
            .saturating_mul(512);

        let cancel = AtomicBool::new(false);
        let mut visited = 0u64;
        let mut seen = HashSet::new();
        let stats = dir_size_stats_no_follow(tmp.path(), &cancel, &mut visited, &mut seen);

        assert_eq!(stats.logical_bytes, 16_384);
        assert_eq!(stats.allocated_bytes, single_alloc);
        assert!(stats.allocated_bytes < stats.logical_bytes);

        let mut visited_compat = 0u64;
        assert_eq!(
            dir_size_no_follow(tmp.path(), &cancel, &mut visited_compat),
            single_alloc
        );
    }

    #[cfg(unix)]
    #[test]
    fn hardlink_dedup_across_directories() {
        use std::os::unix::fs::MetadataExt;
        use tempfile::TempDir;

        let tmp = TempDir::new().unwrap();
        let dir1 = tmp.path().join("dir1");
        let dir2 = tmp.path().join("dir2");
        std::fs::create_dir_all(&dir1).unwrap();
        std::fs::create_dir_all(&dir2).unwrap();

        let file_a = dir1.join("a.bin");
        let file_b = dir2.join("b.bin");
        std::fs::write(&file_a, vec![0x24u8; 8192]).unwrap();
        std::fs::hard_link(&file_a, &file_b).unwrap();

        let single_alloc = std::fs::symlink_metadata(&file_a)
            .unwrap()
            .blocks()
            .saturating_mul(512);

        let cancel = AtomicBool::new(false);
        let mut visited = 0u64;
        let mut seen = HashSet::new();
        let stats1 = dir_size_stats_no_follow(&dir1, &cancel, &mut visited, &mut seen);
        let stats2 = dir_size_stats_no_follow(&dir2, &cancel, &mut visited, &mut seen);

        assert_eq!(stats1.logical_bytes, 8192);
        assert_eq!(stats1.allocated_bytes, single_alloc);
        assert_eq!(stats2.allocated_bytes, 0);
        assert_eq!(stats2.logical_bytes, 8192);
    }

    #[cfg(unix)]
    #[test]
    fn sparse_file_reports_allocated_less_than_logical() {
        use std::os::unix::fs::MetadataExt;
        use tempfile::TempDir;

        let tmp = TempDir::new().unwrap();
        let sparse = tmp.path().join("sparse.bin");
        let expected_logical = 10 * 1024 * 1024;
        let file = std::fs::File::create(&sparse).unwrap();
        file.set_len(expected_logical).unwrap();
        drop(file);

        let meta = std::fs::symlink_metadata(&sparse).unwrap();
        let expected_alloc = meta.blocks().saturating_mul(512);

        let cancel = AtomicBool::new(false);
        let mut visited = 0u64;
        let mut seen = HashSet::new();
        let stats = dir_size_stats_no_follow(tmp.path(), &cancel, &mut visited, &mut seen);

        assert_eq!(stats.logical_bytes, expected_logical);
        if expected_alloc < meta.len() {
            assert_eq!(stats.allocated_bytes, expected_alloc);
            assert!(stats.allocated_bytes < stats.logical_bytes);
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_external_file_is_not_followed() {
        use std::os::unix::fs::symlink;
        use tempfile::TempDir;

        let external = TempDir::new().unwrap();
        let ext_file = external.path().join("ext.bin");
        std::fs::write(&ext_file, vec![0x99u8; 8192]).unwrap();

        let scan_dir = TempDir::new().unwrap();
        let link = scan_dir.path().join("link.bin");
        symlink(&ext_file, &link).unwrap();

        let cancel = AtomicBool::new(false);
        let mut visited = 0u64;
        let mut seen = HashSet::new();
        let stats = dir_size_stats_no_follow(scan_dir.path(), &cancel, &mut visited, &mut seen);

        assert_eq!(stats.logical_bytes, 0);
        assert_eq!(stats.allocated_bytes, 0);
    }
}
