use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::domain::capabilities::PermissionStatus;
use crate::domain::status::{HealthGrade, HealthScore};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorCheckItem {
    pub key: String,
    pub status: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorReport {
    pub generated_at_ms: i64,
    pub os: String,
    pub arch: String,
    pub os_version: String,
    pub uptime_secs: u64,
    pub health: HealthScore,
    pub fda_status: PermissionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sip_status: Option<String>,
    pub checks: Vec<DoctorCheckItem>,
    pub recent_logs: Vec<String>,
    pub markdown: String,
}

pub const MAX_DOCTOR_LOG_LINES: usize = 30;
const REDACTED: &[u8] = b"[REDACTED]";

fn health_grade_label(grade: HealthGrade) -> &'static str {
    match grade {
        HealthGrade::Excellent => "excellent",
        HealthGrade::Good => "good",
        HealthGrade::Fair => "fair",
        HealthGrade::Attention => "attention",
    }
}

pub fn permission_status_label(status: PermissionStatus) -> &'static str {
    match status {
        PermissionStatus::Granted => "granted",
        PermissionStatus::Denied => "denied",
        PermissionStatus::NotApplicable => "notApplicable",
        PermissionStatus::Unknown => "unknown",
    }
}

fn escape_md_cell(input: &str) -> String {
    input
        .replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .replace('\\', "\\\\")
        .replace('|', "\\|")
}

fn is_path_prefix_boundary(prev: Option<u8>) -> bool {
    match prev {
        None => true,
        Some(b) => matches!(
            b,
            b' ' | b'\t' | b'"' | b'\'' | b'=' | b':' | b'(' | b'[' | b',' | b';' | b'/'
        ),
    }
}

fn matches_ci_prefix(bytes: &[u8], i: usize, needle: &[u8]) -> bool {
    bytes
        .get(i..i + needle.len())
        .is_some_and(|slice| slice.eq_ignore_ascii_case(needle))
}

fn is_bearer_token_terminator(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'"' | b'\'' | b',' | b';' | b')' | b']' | b'}')
}

fn is_home_name_terminator(b: u8) -> bool {
    matches!(b, b'/' | b'\\' | b'"' | b'\'' | b':' | b',' | b';' | b')' | b']')
        || b.is_ascii_whitespace()
}

fn redact_home_prefix(bytes: &[u8], i: usize, prefix: &[u8]) -> Option<usize> {
    let prev = i.checked_sub(1).map(|idx| bytes[idx]);
    if !is_path_prefix_boundary(prev) || !matches_ci_prefix(bytes, i, prefix) {
        return None;
    }
    let start = i + prefix.len();
    let starts_redacted = bytes.get(start..start + REDACTED.len()) == Some(REDACTED);
    let mut j = if starts_redacted {
        let after = start + REDACTED.len();
        if bytes
            .get(after)
            .is_none_or(|&b| is_home_name_terminator(b))
        {
            return Some(after);
        }
        after
    } else {
        start
    };
    while j < bytes.len() && !is_home_name_terminator(bytes[j]) {
        j += 1;
    }
    (j > start && j - start <= 64).then_some(j)
}

pub fn redact_log_line(line: &str) -> String {
    let single_line = line
        .replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .replace("```", "'''");
    let bytes = single_line.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    'outer: while i < bytes.len() {
        let prev = i.checked_sub(1).map(|idx| bytes[idx]);
        let word_boundary = prev.is_none_or(|b| !b.is_ascii_alphanumeric());

        if word_boundary && matches_ci_prefix(bytes, i, b"bearer") {
            let ws_start = i + 6;
            let mut start = ws_start;
            while start < bytes.len() && matches!(bytes[start], b' ' | b'\t') {
                start += 1;
            }
            if start > ws_start {
                let starts_redacted = bytes.get(start..start + REDACTED.len()) == Some(REDACTED);
                let mut j = if starts_redacted {
                    let after = start + REDACTED.len();
                    if bytes
                        .get(after)
                        .is_none_or(|&b| is_bearer_token_terminator(b))
                    {
                        out.extend_from_slice(&bytes[i..after]);
                        i = after;
                        continue;
                    }
                    after
                } else {
                    start
                };
                while j < bytes.len() && !is_bearer_token_terminator(bytes[j]) {
                    j += 1;
                }
                if j > start {
                    out.extend_from_slice(&bytes[i..start]);
                    out.extend_from_slice(REDACTED);
                    i = j;
                    continue;
                }
            }
        }

        if word_boundary && matches_ci_prefix(bytes, i, b"sk-") {
            let start = i + 3;
            let mut j = start;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'-' | b'_'))
            {
                j += 1;
            }
            if j - start >= 4 {
                out.extend_from_slice(&bytes[i..start]);
                out.extend_from_slice(REDACTED);
                i = j;
                continue;
            }
        }

        for prefix in [b"/users/".as_slice(), b"/home/".as_slice(), b"c:\\users\\".as_slice()] {
            if let Some(end) = redact_home_prefix(bytes, i, prefix) {
                out.extend_from_slice(&bytes[i..i + prefix.len()]);
                out.extend_from_slice(REDACTED);
                i = end;
                continue 'outer;
            }
        }

        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8(out).expect("redaction preserves valid UTF-8")
}

pub fn format_doctor_markdown(report: &DoctorReport) -> String {
    let mut out = String::new();
    let hours = report.uptime_secs / 3600;
    let mins = (report.uptime_secs % 3600) / 60;
    let reasons = if report.health.reason_keys.is_empty() {
        "none".to_string()
    } else {
        report
            .health
            .reason_keys
            .iter()
            .map(|k| escape_md_cell(k))
            .collect::<Vec<_>>()
            .join(", ")
    };

    out.push_str("# Sweep Doctor Report\n\n");
    let _ = writeln!(out, "- **Generated At (ms)**: {}", report.generated_at_ms);
    let _ = writeln!(
        out,
        "- **OS**: {} ({}) {}",
        escape_md_cell(&report.os),
        escape_md_cell(&report.arch),
        escape_md_cell(&report.os_version)
    );
    let _ = writeln!(out, "- **Uptime**: {hours}h {mins}m");
    let _ = writeln!(
        out,
        "- **Health**: {}/100 ({}) - {reasons}",
        report.health.score,
        health_grade_label(report.health.grade)
    );
    let _ = writeln!(
        out,
        "- **Full Disk Access**: {}",
        permission_status_label(report.fda_status)
    );
    if let Some(sip) = report.sip_status.as_deref() {
        let _ = writeln!(out, "- **SIP**: {}", escape_md_cell(sip));
    }

    out.push_str("\n## Checks\n\n");
    out.push_str("| Key | Status | Value |\n");
    out.push_str("| --- | --- | --- |\n");
    for check in &report.checks {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            escape_md_cell(&check.key),
            escape_md_cell(&check.status),
            escape_md_cell(&check.value)
        );
    }

    out.push_str("\n## Recent Logs\n\n```text\n");
    let start = report.recent_logs.len().saturating_sub(MAX_DOCTOR_LOG_LINES);
    for line in &report.recent_logs[start..] {
        out.push_str(&redact_log_line(line));
        out.push('\n');
    }
    out.push_str("```\n");

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_report_roundtrip_and_omits_none_sip() {
        let report = DoctorReport {
            generated_at_ms: 1_700_000_000_000,
            os: "macos".into(),
            arch: "aarch64".into(),
            os_version: "15.0".into(),
            uptime_secs: 7200,
            health: HealthScore {
                score: 90,
                grade: HealthGrade::Excellent,
                reason_keys: vec!["status.reasonHealthy".into()],
            },
            fda_status: PermissionStatus::Granted,
            sip_status: None,
            checks: vec![DoctorCheckItem {
                key: "memory".into(),
                status: "ok".into(),
                value: "42%".into(),
            }],
            recent_logs: vec!["started".into()],
            markdown: "# Doctor".into(),
        };

        let val = serde_json::to_value(&report).unwrap();
        assert_eq!(val["generatedAtMs"], 1_700_000_000_000i64);
        assert_eq!(val["osVersion"], "15.0");
        assert_eq!(val["fdaStatus"], "granted");
        assert!(val.get("sipStatus").is_none());

        let decoded: DoctorReport = serde_json::from_value(val).unwrap();
        assert_eq!(decoded, report);
    }

    #[test]
    fn format_doctor_markdown_escapes_table_redacts_logs_and_caps_30_lines() {
        let mut logs: Vec<String> = (1..=35).map(|i| format!("line-{i}")).collect();
        logs[34] = "auth Bearer secretTok123 key=sk-proj_9876543210 home=/Users/alice/docs win=C:\\Users\\bob\\app disk-usage ok ```end".into();

        let report = DoctorReport {
            generated_at_ms: 1_700_000_000_000,
            os: "macos".into(),
            arch: "aarch64".into(),
            os_version: "15.2".into(),
            uptime_secs: 3 * 3600 + 45 * 60 + 19,
            health: HealthScore {
                score: 82,
                grade: HealthGrade::Good,
                reason_keys: vec!["status.reasonHighCpu".into(), "status.reasonBatteryWear".into()],
            },
            fda_status: PermissionStatus::Denied,
            sip_status: Some("enabled".into()),
            checks: vec![
                DoctorCheckItem {
                    key: "disk|root".into(),
                    status: "warn".into(),
                    value: "line1\nline2|val".into(),
                },
                DoctorCheckItem {
                    key: "esc".into(),
                    status: "ok".into(),
                    value: "a\\|b".into(),
                },
            ],
            recent_logs: logs,
            markdown: String::new(),
        };

        let md = format_doctor_markdown(&report);
        assert!(md.contains("macos"));
        assert!(md.contains("aarch64"));
        assert!(md.contains("15.2"));
        assert!(md.contains("3h 45m"));
        assert!(md.contains("82/100"));
        assert!(md.contains("good"));
        assert!(md.contains("status.reasonHighCpu"));
        assert!(md.contains("status.reasonBatteryWear"));
        assert!(md.contains("denied"));
        assert!(md.contains("enabled"));
        assert!(md.contains("| disk\\|root | warn | line1 line2\\|val |"));
        assert!(md.contains("| esc | ok | a\\\\\\|b |"));
        assert!(!md.contains("\nline-5\n"));
        assert!(md.contains("\nline-6\n"));
        assert!(md.contains("```text\n"));
        assert!(!md.contains("secretTok123"));
        assert!(md.contains("Bearer [REDACTED]"));
        assert!(!md.contains("sk-proj_9876543210"));
        assert!(md.contains("sk-[REDACTED]"));
        assert!(!md.contains("/Users/alice/"));
        assert!(md.contains("/Users/[REDACTED]/docs"));
        assert!(!md.contains("C:\\Users\\bob\\"));
        assert!(md.contains("C:\\Users\\[REDACTED]\\app"));
        assert!(md.contains("disk-usage ok"));
        assert!(!md.contains("```end"));
        // Deterministic output
        assert_eq!(md, format_doctor_markdown(&report));
    }

    #[test]
    fn format_doctor_markdown_omits_sip_when_none() {
        let report = DoctorReport {
            generated_at_ms: 1_700_000_000_000,
            os: "windows".into(),
            arch: "x86_64".into(),
            os_version: "11".into(),
            uptime_secs: 120,
            health: HealthScore {
                score: 95,
                grade: HealthGrade::Excellent,
                reason_keys: vec!["status.reasonHealthy".into()],
            },
            fda_status: PermissionStatus::NotApplicable,
            sip_status: None,
            checks: Vec::new(),
            recent_logs: Vec::new(),
            markdown: String::new(),
        };

        let md = format_doctor_markdown(&report);
        assert!(md.contains("0h 2m"));
        assert!(md.contains("notApplicable"));
        assert!(!md.contains("SIP"));
    }

    #[test]
    fn redact_log_line_preserves_utf8_and_normal_words() {
        assert_eq!(
            redact_log_line("ok disk-usage task-1 sk-a café /home/dev/.cache"),
            "ok disk-usage task-1 sk-a café /home/[REDACTED]/.cache"
        );
        assert_eq!(
            redact_log_line("bearer tok1, sk-abcd_1234; path=/Users/bob/file"),
            "bearer [REDACTED], sk-[REDACTED]; path=/Users/[REDACTED]/file"
        );
        assert_eq!(
            redact_log_line("open file:///Users/alice/secret.txt and file:///home/dev/a"),
            "open file:///Users/[REDACTED]/secret.txt and file:///home/[REDACTED]/a"
        );
        assert_eq!(
            redact_log_line("https://example.com/home/page"),
            "https://example.com/home/page"
        );
        assert_eq!(
            redact_log_line("Bearer\tsecret-tok Bearer   spaced-tok bearer_not_auth"),
            "Bearer\t[REDACTED] Bearer   [REDACTED] bearer_not_auth"
        );
    }

    #[test]
    fn redact_log_line_is_idempotent_and_redacts_home_without_trailing_separator() {
        let once = redact_log_line(
            "auth Bearer secretTok123 sk-proj_987654 home=/Users/alice win=C:\\Users\\bob",
        );
        assert_eq!(
            once,
            "auth Bearer [REDACTED] sk-[REDACTED] home=/Users/[REDACTED] win=C:\\Users\\[REDACTED]"
        );
        assert_eq!(redact_log_line(&once), once);
        assert!(!redact_log_line(&once).contains("[REDACTED]]"));

        let quoted = redact_log_line(
            "\"/Users/alice\" '/home/bob' (C:\\Users\\carol) [/Users/dave] /home/eve, /Users/frank;",
        );
        assert_eq!(
            quoted,
            "\"/Users/[REDACTED]\" '/home/[REDACTED]' (C:\\Users\\[REDACTED]) [/Users/[REDACTED]] /home/[REDACTED], /Users/[REDACTED];"
        );
        assert_eq!(redact_log_line(&quoted), quoted);

        // Real secrets starting with [REDACTED] are still redacted cleanly.
        assert_eq!(
            redact_log_line("Bearer [REDACTED]extra /Users/[REDACTED]extra/file"),
            "Bearer [REDACTED] /Users/[REDACTED]/file"
        );
        // Trailing bare prefix without username is left intact.
        assert_eq!(redact_log_line("dir=/Users/"), "dir=/Users/");
    }
}
