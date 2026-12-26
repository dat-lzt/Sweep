use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const SAMPLE_BYTES: usize = 64 * 1024;
const FULL_HASH_BUF: usize = 128 * 1024;

#[derive(Debug, Clone)]
pub struct CandidateFile {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_ms: i64,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub group_id: String,
    pub size_bytes: u64,
    pub files: Vec<CandidateFile>,
}

/// Samples up to 64KB from the head and 64KB from the tail using BLAKE3.
pub fn partial_hash_blake3(path: &Path, size_bytes: u64) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; SAMPLE_BYTES];

    let n = file.read(&mut buf)?;
    hasher.update(&buf[..n]);

    if size_bytes > SAMPLE_BYTES as u64 {
        let tail_start = size_bytes.saturating_sub(SAMPLE_BYTES as u64);
        file.seek(SeekFrom::Start(tail_start))?;
        let n2 = file.read(&mut buf)?;
        hasher.update(&buf[..n2]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Streams the full file content through BLAKE3.
pub fn full_hash_blake3(path: &Path, cancel: &AtomicBool) -> std::io::Result<Option<String>> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; FULL_HASH_BUF];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(Some(hasher.finalize().to_hex().to_string()))
}

/// Three-stage duplicate detection:
/// 1) Group by exact byte size (skip zero-byte files and singletons)
/// 2) Group by 64KB head + 64KB tail BLAKE3 hash
/// 3) Group by full-file BLAKE3 hash
pub fn find_duplicate_groups<F>(
    candidates: Vec<CandidateFile>,
    cancel: &AtomicBool,
    mut on_hash_progress: F,
) -> Vec<DuplicateGroup>
where
    F: FnMut(&Path),
{
    let mut by_size: HashMap<u64, Vec<CandidateFile>> = HashMap::new();
    for file in candidates {
        if file.size_bytes == 0 {
            continue;
        }
        by_size.entry(file.size_bytes).or_default().push(file);
    }

    let mut groups: Vec<DuplicateGroup> = Vec::new();
    for (size_bytes, files) in by_size {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if files.len() < 2 {
            continue;
        }

        // Stage 2: partial hash
        let mut by_partial: HashMap<String, Vec<CandidateFile>> = HashMap::new();
        for f in files {
            if cancel.load(Ordering::Relaxed) {
                return groups;
            }
            on_hash_progress(&f.path);
            if let Ok(hash) = partial_hash_blake3(&f.path, size_bytes) {
                by_partial.entry(hash).or_default().push(f);
            }
        }

        for (_partial, partial_files) in by_partial {
            if cancel.load(Ordering::Relaxed) {
                return groups;
            }
            if partial_files.len() < 2 {
                continue;
            }

            // Stage 3: full hash
            let mut by_full: HashMap<String, Vec<CandidateFile>> = HashMap::new();
            for f in partial_files {
                if cancel.load(Ordering::Relaxed) {
                    return groups;
                }
                on_hash_progress(&f.path);
                if let Ok(Some(hash)) = full_hash_blake3(&f.path, cancel) {
                    by_full.entry(hash).or_default().push(f);
                }
            }

            for (hash, full_files) in by_full {
                if full_files.len() >= 2 {
                    groups.push(DuplicateGroup {
                        group_id: hash[..16].to_string(),
                        size_bytes,
                        files: full_files,
                    });
                }
            }
        }
    }

    groups.sort_by(|a, b| {
        let waste_a = a.size_bytes.saturating_mul((a.files.len() - 1) as u64);
        let waste_b = b.size_bytes.saturating_mul((b.files.len() - 1) as u64);
        waste_b.cmp(&waste_a)
    });
    groups
}
