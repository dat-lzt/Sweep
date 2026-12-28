use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::diskmap::DiskSnapshot;
use crate::domain::error::SweepError;
use crate::domain::path_guard::normalize_path_str;
use crate::infra::fs_safe::atomic_write_json;

pub const DEFAULT_MAX_DISK_SNAPSHOTS: usize = 10;

pub fn snapshots_path(data_dir: &Path) -> PathBuf {
    data_dir.join("diskmap-snapshots.json")
}

pub fn load_snapshots(data_dir: &Path) -> Vec<DiskSnapshot> {
    let path = snapshots_path(data_dir);
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<DiskSnapshot>>(&content).unwrap_or_default()
}

pub fn save_snapshot(
    data_dir: &Path,
    snap: DiskSnapshot,
    max_entries: usize,
) -> Result<(), SweepError> {
    let mut entries = load_snapshots(data_dir);
    if max_entries == 0 {
        entries.clear();
    } else {
        entries.push(snap);
        if entries.len() > max_entries {
            let excess = entries.len() - max_entries;
            entries.drain(0..excess);
        }
    }
    atomic_write_json(&snapshots_path(data_dir), &entries)
}

pub fn latest_for_root(
    data_dir: &Path,
    root_norm: &str,
    is_windows: bool,
) -> Option<DiskSnapshot> {
    let target = normalize_path_str(root_norm, is_windows);
    if target.is_empty() {
        return None;
    }
    load_snapshots(data_dir)
        .into_iter()
        .rev()
        .find(|snap| normalize_path_str(&snap.root, is_windows) == target)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn make_snap(timestamp_ms: i64, root: &str, bytes: u64) -> DiskSnapshot {
        DiskSnapshot {
            timestamp_ms,
            root: root.to_string(),
            dir_sizes: vec![(format!("{root}/sub"), bytes)],
        }
    }

    #[test]
    fn roundtrip_save_and_load_snapshots() {
        let dir = TempDir::new().unwrap();
        assert!(load_snapshots(dir.path()).is_empty());

        let s1 = make_snap(1000, "/Users/alice", 4096);
        let s2 = make_snap(2000, "/Users/alice", 8192);
        save_snapshot(dir.path(), s1.clone(), DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();
        save_snapshot(dir.path(), s2.clone(), DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();

        let loaded = load_snapshots(dir.path());
        assert_eq!(loaded, vec![s1, s2]);
        assert!(snapshots_path(dir.path()).exists());
    }

    #[test]
    fn max_ten_snapshots_cap_trims_oldest() {
        let dir = TempDir::new().unwrap();
        for i in 0..12_i64 {
            let snap = make_snap(i * 1000, "/Users/alice", i as u64 * 100);
            save_snapshot(dir.path(), snap, DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();
        }
        let loaded = load_snapshots(dir.path());
        assert_eq!(loaded.len(), DEFAULT_MAX_DISK_SNAPSHOTS);
        assert_eq!(loaded.first().unwrap().timestamp_ms, 2000);
        assert_eq!(loaded.last().unwrap().timestamp_ms, 11_000);
    }

    #[test]
    fn zero_max_entries_stores_empty_vec() {
        let dir = TempDir::new().unwrap();
        save_snapshot(dir.path(), make_snap(1000, "/Users/alice", 10), 0).unwrap();
        assert!(load_snapshots(dir.path()).is_empty());
    }

    #[test]
    fn corrupt_json_recovers_to_empty_vec() {
        let dir = TempDir::new().unwrap();
        std::fs::write(snapshots_path(dir.path()), "{not valid json").unwrap();
        assert!(load_snapshots(dir.path()).is_empty());

        let snap = make_snap(5000, "/Users/alice", 512);
        save_snapshot(dir.path(), snap.clone(), DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();
        assert_eq!(load_snapshots(dir.path()), vec![snap]);
    }

    #[test]
    fn latest_for_root_matches_trailing_slash_variations() {
        let dir = TempDir::new().unwrap();
        let old_mac = make_snap(1000, "/Users/alice/", 100);
        let other = make_snap(1500, "/Users/bob", 200);
        let newest_mac = make_snap(2000, "/Users/alice///", 300);

        save_snapshot(dir.path(), old_mac, DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();
        save_snapshot(dir.path(), other, DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();
        save_snapshot(dir.path(), newest_mac.clone(), DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();

        let matched = latest_for_root(dir.path(), "/Users/alice", false).expect("matched snapshot");
        assert_eq!(matched, newest_mac);

        let matched_slash =
            latest_for_root(dir.path(), "/Users/alice/", false).expect("matched snapshot");
        assert_eq!(matched_slash, newest_mac);

        assert!(latest_for_root(dir.path(), "/Users/carol", false).is_none());

        let win_snap = make_snap(3000, "C:\\Users\\Alice\\", 900);
        save_snapshot(dir.path(), win_snap.clone(), DEFAULT_MAX_DISK_SNAPSHOTS).unwrap();
        let matched_win =
            latest_for_root(dir.path(), "c:/users/alice", true).expect("matched win snapshot");
        assert_eq!(matched_win, win_snap);
    }
}
