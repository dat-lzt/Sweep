use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
use std::fs;
#[cfg(target_os = "macos")]
use std::process::Command;
#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(target_os = "macos")]
use std::time::{Duration, UNIX_EPOCH};

#[cfg(target_os = "macos")]
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn cache_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("icon-cache")
}

#[cfg(target_os = "macos")]
fn icon_cache_key(app_path: &Path, len: u64, mtime_ms: i64) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(app_path.to_string_lossy().as_bytes());
    hasher.update(b"|");
    hasher.update(&len.to_le_bytes());
    hasher.update(b"|");
    hasher.update(&mtime_ms.to_le_bytes());
    hasher.finalize().to_hex()[..32].to_string()
}

/// Converts a macOS bundle `.icns` icon into a cached 64×64 PNG thumbnail.
/// Returns `None` gracefully on non-macOS, missing/symlinked `.icns`, or conversion failure.
pub fn macos_bundle_icon_path(
    data_dir: &Path,
    app_path: &Path,
    icns_path: &Path,
) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        use crate::infra::platform::run_cmd_status_with_timeout;

        let meta = fs::symlink_metadata(icns_path).ok()?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return None;
        }
        let mtime_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let key = icon_cache_key(app_path, meta.len(), mtime_ms);
        let dir = cache_dir(data_dir);
        let out_path = dir.join(format!("{key}.png"));
        if fs::symlink_metadata(&out_path)
            .map(|m| m.is_file() && !m.file_type().is_symlink())
            .unwrap_or(false)
        {
            return Some(out_path);
        }

        fs::create_dir_all(&dir).ok()?;
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp_path = dir.join(format!("{key}.{}.{seq}.tmp.png", std::process::id()));

        let mut cmd = Command::new("/usr/bin/sips");
        cmd.arg("-s")
            .arg("format")
            .arg("png")
            .arg("-z")
            .arg("64")
            .arg("64")
            .arg(icns_path)
            .arg("--out")
            .arg(&tmp_path);

        let ok = run_cmd_status_with_timeout(&mut cmd, Duration::from_secs(2)).unwrap_or(false);
        if !ok {
            let _ = fs::remove_file(&tmp_path);
            return None;
        }
        let valid = fs::symlink_metadata(&tmp_path)
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false);
        if !valid {
            let _ = fs::remove_file(&tmp_path);
            return None;
        }
        if fs::rename(&tmp_path, &out_path).is_err() {
            let _ = fs::remove_file(&tmp_path);
            return None;
        }
        Some(out_path)
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (data_dir, app_path, icns_path);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn cache_dir_uses_icon_cache_subdir() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(cache_dir(tmp.path()), tmp.path().join("icon-cache"));
    }

    #[test]
    fn missing_icns_returns_none_without_panicking() {
        let tmp = TempDir::new().unwrap();
        let app = tmp.path().join("Demo.app");
        let icns = app.join("Contents/Resources/AppIcon.icns");
        assert_eq!(macos_bundle_icon_path(tmp.path(), &app, &icns), None);
        assert_eq!(macos_bundle_icon_path(tmp.path(), &app, &icns), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn invalid_icns_fails_gracefully_without_leaving_tmp_file() {
        let tmp = TempDir::new().unwrap();
        let app = tmp.path().join("Broken.app");
        let res = app.join("Contents/Resources");
        fs::create_dir_all(&res).unwrap();
        let icns = res.join("AppIcon.icns");
        fs::write(&icns, b"not a valid icns").unwrap();
        assert_eq!(macos_bundle_icon_path(tmp.path(), &app, &icns), None);
        let dir = cache_dir(tmp.path());
        if dir.is_dir() {
            let entries: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
            assert!(entries.is_empty(), "expected no leftover tmp files");
        }
    }
}
