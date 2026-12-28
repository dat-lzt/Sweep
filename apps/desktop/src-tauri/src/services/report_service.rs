use std::fmt::Write as _;
use std::path::Path;

use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::types::{Mode, ModuleId, RiskLevel, ScanItem, ScanReport};
use crate::infra::fs_safe::{atomic_write_bytes, atomic_write_json};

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

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 || value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn escape_md_cell(value: &str) -> String {
    value.replace(['\r', '\n'], " ").replace('|', "\\|")
}

fn escape_md_code_span(path: &str) -> String {
    let sanitized = escape_md_cell(path);
    let mut max_run = 0usize;
    let mut current = 0usize;
    for ch in sanitized.chars() {
        if ch == '`' {
            current += 1;
            if current > max_run {
                max_run = current;
            }
        } else {
            current = 0;
        }
    }
    let fence = "`".repeat(max_run + 1);
    if sanitized.starts_with('`') || sanitized.ends_with('`') {
        format!("{fence} {sanitized} {fence}")
    } else {
        format!("{fence}{sanitized}{fence}")
    }
}

fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Quick => "quick",
        Mode::Deep => "deep",
    }
}

fn risk_label(risk: RiskLevel) -> &'static str {
    match risk {
        RiskLevel::Safe => "safe",
        RiskLevel::Caution => "caution",
        RiskLevel::Advanced => "advanced",
    }
}

pub fn format_markdown_report(report: &ScanReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Sweep Scan Report");
    let _ = writeln!(out);
    let _ = writeln!(out, "- **Mode:** {}", mode_label(report.mode));
    let _ = writeln!(out, "- **Version:** {}", escape_md_cell(&report.version));
    let _ = writeln!(out, "- **OS:** {}", escape_md_cell(&report.os));
    let _ = writeln!(out, "- **Generated At (ms):** {}", report.generated_at_ms);
    let _ = writeln!(out);

    let _ = writeln!(out, "## Summary");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| Module | Items | Total Size | Selected Items | Selected Size |"
    );
    let _ = writeln!(out, "| --- | ---: | ---: | ---: | ---: |");
    for s in &report.summaries {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            s.module.as_str(),
            s.item_count,
            format_bytes(s.total_bytes),
            s.selected_count,
            format_bytes(s.selected_bytes),
        );
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "## Items");
    let _ = writeln!(out);
    for module in ModuleId::ALL {
        let module_items: Vec<&ScanItem> = report
            .items
            .iter()
            .filter(|item| item.module == module)
            .collect();
        if module_items.is_empty() {
            continue;
        }
        let _ = writeln!(out, "### {}", module.as_str());
        let _ = writeln!(out);
        let _ = writeln!(out, "| Path | Size | Risk | Lock | Description |");
        let _ = writeln!(out, "| --- | ---: | --- | --- | --- |");
        for item in module_items {
            let mut lock_parts: Vec<String> = item
                .locked_by
                .iter()
                .map(|app| escape_md_cell(app))
                .collect();
            if item.has_active_socket == Some(true) {
                lock_parts.push("active_socket".to_string());
            }
            let lock = if lock_parts.is_empty() {
                "-".to_string()
            } else {
                lock_parts.join(", ")
            };
            let size = match item.logical_size_bytes {
                Some(logical) if logical != item.size_bytes => format!(
                    "{} (logical: {})",
                    format_bytes(item.size_bytes),
                    format_bytes(logical)
                ),
                _ => format_bytes(item.size_bytes),
            };
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                escape_md_code_span(&item.path),
                size,
                risk_label(item.risk),
                lock,
                escape_md_cell(&item.description_key),
            );
        }
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "## Privacy Note");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Sweep runs locally and offline. This report may contain local file paths; review before sharing it."
    );
    out
}

pub fn export_text_file(path: &str, content: &str) -> Result<(), SweepError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(SweepError::new(
            ErrorCode::ExportFailed,
            None,
            Some("empty path".to_string()),
            false,
        ));
    }
    atomic_write_bytes(Path::new(trimmed), content.as_bytes()).map_err(|e| {
        SweepError::new(ErrorCode::ExportFailed, None, e.detail, e.retryable)
    })
}

pub fn export_markdown_report(path: &str, report: &ScanReport) -> Result<(), SweepError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(SweepError::new(
            ErrorCode::ExportFailed,
            None,
            Some("empty path".to_string()),
            false,
        ));
    }
    let markdown = format_markdown_report(report);
    atomic_write_bytes(Path::new(trimmed), markdown.as_bytes()).map_err(|e| {
        SweepError::new(ErrorCode::ExportFailed, None, e.detail, e.retryable)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{Mode, ModuleId, ModuleSummary, RiskLevel, ScanItem};
    use tempfile::TempDir;

    fn sample_report() -> ScanReport {
        let item = ScanItem {
            id: "i1".into(),
            module: ModuleId::Junk,
            category: "browser_cache".into(),
            name: "Chrome Cache".into(),
            path: "/Users/alice/Library/Caches/Google/Chrome".into(),
            size_bytes: 2048,
            modified_ms: 1_700_000_000_000,
            risk: RiskLevel::Safe,
            selected: true,
            is_dir: true,
            is_symlink: false,
            description_key: "desc.browserCache".into(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: None,
            is_keep_candidate: None,
            project_root: None,
            idle_days: None,
            logical_size_bytes: Some(4096),
            locked_by: vec!["Google Chrome".into()],
            has_active_socket: Some(false),
            read_only: None,
            skip_reason_key: None,
        };
        let summary = ModuleSummary::from_items(ModuleId::Junk, std::slice::from_ref(&item), None);
        ScanReport {
            generated_at_ms: 1_700_000_000_000,
            mode: Mode::Deep,
            version: "0.1.0".into(),
            os: "macos".into(),
            summaries: vec![summary],
            items: vec![item],
        }
    }

    #[test]
    fn export_markdown_report_writes_valid_markdown_atomically() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("reports").join("sweep-report.md");
        let report = sample_report();

        export_markdown_report(&target.to_string_lossy(), &report).unwrap();
        let written = std::fs::read_to_string(&target).unwrap();
        assert!(written.starts_with("# Sweep Scan Report"));
        assert!(written.contains("deep"));
        assert!(written.contains("0.1.0"));
        assert!(written.contains("macos"));
        assert!(written.contains("| junk |"));
        assert!(written.contains("/Users/alice/Library/Caches/Google/Chrome"));
        assert!(written.contains("2.0 KB (logical: 4.0 KB)"));
        assert!(written.contains("safe"));
        assert!(written.contains("Google Chrome"));
        assert!(written.contains("desc.browserCache"));
        assert!(written.to_lowercase().contains("privacy"));
        assert!(!tmp.path().join("reports").join("sweep-report.md.sweeptmp").exists());
    }

    #[test]
    fn format_markdown_report_escapes_backticks_pipes_newlines_and_locks() {
        let mut tricky = sample_report().items.into_iter().next().unwrap();
        tricky.id = "i2".into();
        tricky.path = "`/tmp/a`b``|c\nd\re`".into();
        tricky.has_active_socket = Some(true);
        tricky.locked_by = vec!["Google Chrome".into()];

        let mut unlocked = sample_report().items.into_iter().next().unwrap();
        unlocked.id = "i3".into();
        unlocked.path = "/tmp/plain".into();
        unlocked.logical_size_bytes = Some(unlocked.size_bytes);
        unlocked.locked_by = Vec::new();
        unlocked.has_active_socket = Some(false);

        let mut socket_only = sample_report().items.into_iter().next().unwrap();
        socket_only.id = "i4".into();
        socket_only.path = "/tmp/sockdir".into();
        socket_only.logical_size_bytes = None;
        socket_only.locked_by = Vec::new();
        socket_only.has_active_socket = Some(true);

        let items = vec![tricky, unlocked, socket_only];
        let summary = ModuleSummary::from_items(ModuleId::Junk, &items, None);
        let report = ScanReport {
            generated_at_ms: 1_700_000_000_000,
            mode: Mode::Deep,
            version: "0.1.0".into(),
            os: "macos".into(),
            summaries: vec![summary],
            items,
        };

        let md = format_markdown_report(&report);
        let expected_span = "``` `/tmp/a`b``\\|c d e` ```";
        let tricky_line = md
            .lines()
            .find(|line| line.contains("`/tmp/a`b``"))
            .expect("tricky row should exist");
        assert!(tricky_line.contains(&format!("| {expected_span} |")), "{tricky_line}");
        assert!(tricky_line.contains("| Google Chrome, active_socket |"), "{tricky_line}");
        assert!(!tricky_line.contains('\r'));

        let unescaped_pipes = tricky_line
            .as_bytes()
            .windows(2)
            .filter(|w| w[0] != b'\\' && w[1] == b'|')
            .count()
            + usize::from(tricky_line.starts_with('|'));
        assert_eq!(unescaped_pipes, 6, "table row broken: {tricky_line}");

        let unlocked_line = md
            .lines()
            .find(|line| line.contains("/tmp/plain"))
            .expect("unlocked row should exist");
        assert!(unlocked_line.contains("| - |"), "{unlocked_line}");
        assert!(!unlocked_line.contains("(logical:"), "{unlocked_line}");

        let socket_line = md
            .lines()
            .find(|line| line.contains("/tmp/sockdir"))
            .expect("socket row should exist");
        assert!(socket_line.contains("| active_socket |"), "{socket_line}");
    }

    #[test]
    fn export_markdown_report_rejects_empty_path() {
        let report = sample_report();
        let err = export_markdown_report("   ", &report).unwrap_err();
        assert_eq!(err.code, ErrorCode::ExportFailed);
    }

    #[test]
    fn export_text_file_writes_atomically_and_rejects_empty_path() {
        let tmp = TempDir::new().unwrap();
        let target = tmp.path().join("doctor").join("report.md");
        export_text_file(&target.to_string_lossy(), "# Sweep Doctor\n你好\n").unwrap();
        let written = std::fs::read_to_string(&target).unwrap();
        assert_eq!(written, "# Sweep Doctor\n你好\n");
        assert!(!tmp.path().join("doctor").join("report.md.sweeptmp").exists());

        let err = export_text_file("   ", "body").unwrap_err();
        assert_eq!(err.code, ErrorCode::ExportFailed);
    }
}
