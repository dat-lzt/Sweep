use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::infra::scanner::now_epoch_ms;

static DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(enabled: bool) {
    DEBUG_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_enabled() -> bool {
    DEBUG_ENABLED.load(Ordering::Relaxed)
}

pub fn log_line(data_dir: &Path, level: &str, message: &str) {
    if !is_enabled() {
        return;
    }
    if fs::create_dir_all(data_dir).is_err() {
        return;
    }
    let path = data_dir.join("sweep-debug.log");
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let ts = now_epoch_ms();
    let _ = writeln!(file, "[{ts}] [{level}] {message}");
}
