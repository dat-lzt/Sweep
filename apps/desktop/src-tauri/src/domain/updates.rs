use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::domain::rules::process_locks::RunningProcessInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateSource {
    Homebrew,
    Mas,
    Winget,
    Scoop,
    AiCli,
    Sparkle,
    Direct,
}

impl UpdateSource {
    pub const ALL: [UpdateSource; 7] = [
        UpdateSource::Homebrew,
        UpdateSource::Mas,
        UpdateSource::Winget,
        UpdateSource::Scoop,
        UpdateSource::AiCli,
        UpdateSource::Sparkle,
        UpdateSource::Direct,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            UpdateSource::Homebrew => "homebrew",
            UpdateSource::Mas => "mas",
            UpdateSource::Winget => "winget",
            UpdateSource::Scoop => "scoop",
            UpdateSource::AiCli => "aiCli",
            UpdateSource::Sparkle => "sparkle",
            UpdateSource::Direct => "direct",
        }
    }

    pub fn is_manual_only(self) -> bool {
        matches!(self, UpdateSource::Sparkle | UpdateSource::Direct)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateItemStatus {
    Available,
    UpToDate,
    Queued,
    Updating,
    WaitingForExit,
    Updated,
    Ignored,
    ManualOnly,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IgnoredUpdateRule {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEntry {
    pub id: String,
    pub package_id: String,
    pub name: String,
    pub source: UpdateSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_cask: Option<bool>,
    pub current_version: String,
    pub latest_version: String,
    pub can_auto_update: bool,
    pub status: UpdateItemStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSourceError {
    pub source: UpdateSource,
    pub reason_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfUpdateStatus {
    pub enabled: bool,
    pub checked: bool,
    pub current_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_version: Option<String>,
    pub has_update: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub generation_id: u64,
    pub checked_at_ms: i64,
    pub entries: Vec<UpdateEntry>,
    pub source_errors: Vec<UpdateSourceError>,
    pub self_update: SelfUpdateStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRunRequest {
    pub generation_id: u64,
    pub check_generation_id: u64,
    pub item_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_consent: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRunResponse {
    pub generation_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRunProgressPayload {
    pub generation_id: u64,
    pub item_id: String,
    pub status: UpdateItemStatus,
    pub completed: usize,
    pub total: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRunDonePayload {
    pub generation_id: u64,
    pub cancelled: bool,
    pub updated_count: usize,
    pub waiting_count: usize,
    pub failed_count: usize,
    pub skipped_count: usize,
}

pub fn make_update_id(source: UpdateSource, package_id: &str) -> String {
    format!("{}:{}", source.as_str(), package_id.trim().to_ascii_lowercase())
}

pub fn is_valid_package_id(source: UpdateSource, id: &str) -> bool {
    if source.is_manual_only() {
        return false;
    }
    if id.is_empty() || id.len() > 128 || id.starts_with('-') || id.starts_with('.') {
        return false;
    }
    if id.contains("..")
        || id.bytes().any(|b| {
            b.is_ascii_control()
                || b.is_ascii_whitespace()
                || matches!(
                    b,
                    b'\\' | b';' | b'&' | b'|' | b'$' | b'`' | b'<' | b'>' | b'(' | b')' | b'\'' | b'"'
                )
        })
    {
        return false;
    }
    match source {
        UpdateSource::Mas => id.bytes().all(|b| b.is_ascii_digit()),
        UpdateSource::AiCli => {
            if let Some(rest) = id.strip_prefix('@') {
                let mut parts = rest.split('/');
                let (Some(scope), Some(name), None) = (parts.next(), parts.next(), parts.next())
                else {
                    return false;
                };
                is_npm_segment(scope) && is_npm_segment(name)
            } else {
                !id.contains('/') && is_npm_segment(id)
            }
        }
        UpdateSource::Homebrew => {
            let parts: Vec<&str> = id.split('/').collect();
            if parts.len() > 3 || parts.iter().any(|p| p.is_empty() || p.starts_with('-') || p.starts_with('.')) {
                return false;
            }
            parts.iter().all(|seg| {
                seg.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b'+' | b'-')
                })
            })
        }
        UpdateSource::Winget => {
            !id.contains('/')
                && id.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-')
                })
        }
        UpdateSource::Scoop => {
            let parts: Vec<&str> = id.split('/').collect();
            if parts.len() > 2 || parts.iter().any(|p| p.is_empty() || p.starts_with('-') || p.starts_with('.')) {
                return false;
            }
            parts.iter().all(|seg| {
                seg.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            })
        }
        UpdateSource::Sparkle | UpdateSource::Direct => false,
    }
}

fn is_npm_segment(seg: &str) -> bool {
    !seg.is_empty()
        && !seg.starts_with('.')
        && !seg.starts_with('-')
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedVersion {
    core: Vec<u64>,
    prerelease: Vec<String>,
}

fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let no_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = no_v.split('+').next().unwrap_or(no_v);
    let (core_str, pre_str) = match no_build.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (no_build, None),
    };
    if core_str.is_empty() {
        return None;
    }
    let mut core = Vec::new();
    for part in core_str.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        core.push(part.parse::<u64>().ok()?);
    }
    let prerelease = match pre_str {
        Some(p) if !p.is_empty() => p.split('.').map(|s| s.to_string()).collect(),
        Some(_) => return None,
        None => Vec::new(),
    };
    Some(ParsedVersion { core, prerelease })
}

fn cmp_prerelease_ident(a: &str, b: &str) -> Ordering {
    let a_num = !a.is_empty() && a.bytes().all(|c| c.is_ascii_digit());
    let b_num = !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit());
    match (a_num, b_num) {
        (true, true) => match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(na), Ok(nb)) => na.cmp(&nb),
            _ => a.cmp(b),
        },
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.cmp(b),
    }
}

pub fn is_newer_version(current: &str, candidate: &str) -> Option<bool> {
    let cur = parse_version(current)?;
    let cand = parse_version(candidate)?;

    let max_len = cur.core.len().max(cand.core.len());
    for i in 0..max_len {
        let cv = cur.core.get(i).copied().unwrap_or(0);
        let nv = cand.core.get(i).copied().unwrap_or(0);
        match nv.cmp(&cv) {
            Ordering::Equal => continue,
            Ordering::Greater => return Some(true),
            Ordering::Less => return Some(false),
        }
    }

    let cmp = match (cand.prerelease.is_empty(), cur.prerelease.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let mut order = Ordering::Equal;
            for (np, cp) in cand.prerelease.iter().zip(cur.prerelease.iter()) {
                let c = cmp_prerelease_ident(np, cp);
                if c != Ordering::Equal {
                    order = c;
                    break;
                }
            }
            if order == Ordering::Equal {
                cand.prerelease.len().cmp(&cur.prerelease.len())
            } else {
                order
            }
        }
    };
    Some(cmp == Ordering::Greater)
}

pub fn is_ignored_update(rules: &[IgnoredUpdateRule], id: &str, latest_version: &str) -> bool {
    rules.iter().any(|rule| {
        rule.id == id
            && match rule.version.as_deref() {
                None => true,
                Some(v) => v == latest_version,
            }
    })
}

fn normalize_cmp_path(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_ascii_lowercase()
}

fn strip_exe_suffix(name: &str) -> &str {
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
}

pub fn is_entry_running(entry: &UpdateEntry, running: &[RunningProcessInfo]) -> bool {
    if let Some(install_path) = entry.install_path.as_deref() {
        let norm_install = normalize_cmp_path(install_path);
        if !norm_install.is_empty() {
            let prefix = format!("{norm_install}/");
            for proc_info in running {
                let norm_exe = normalize_cmp_path(&proc_info.exe_path);
                if norm_exe == norm_install || norm_exe.starts_with(&prefix) {
                    return true;
                }
            }
        }
    }
    if matches!(entry.source, UpdateSource::Mas | UpdateSource::Winget)
        || (entry.source == UpdateSource::Homebrew && entry.is_cask == Some(true))
    {
        let target = strip_exe_suffix(entry.name.trim()).to_ascii_lowercase();
        if target.len() >= 2 {
            for proc_info in running {
                let pname = strip_exe_suffix(proc_info.name.trim()).to_ascii_lowercase();
                if pname == target {
                    return true;
                }
            }
        }
    }
    false
}

pub fn apply_update_filters(
    entries: Vec<UpdateEntry>,
    rules: &[IgnoredUpdateRule],
    running: &[RunningProcessInfo],
) -> Vec<UpdateEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for mut entry in entries {
        entry.detail = None;
        entry.reason_key = None;
        if entry.source.is_manual_only() {
            entry.can_auto_update = false;
            entry.status = UpdateItemStatus::ManualOnly;
            entry.reason_key = Some("updates.manualUpdateHint".to_string());
        } else if !is_valid_package_id(entry.source, &entry.package_id) {
            entry.can_auto_update = false;
            entry.status = UpdateItemStatus::ManualOnly;
            entry.reason_key = Some("updates.invalidPackageId".to_string());
        } else {
            match is_newer_version(&entry.current_version, &entry.latest_version) {
                None => {
                    entry.can_auto_update = false;
                    entry.status = UpdateItemStatus::ManualOnly;
                    entry.reason_key = Some("updates.versionUncomparable".to_string());
                }
                Some(false) => {
                    entry.can_auto_update = false;
                    entry.status = UpdateItemStatus::UpToDate;
                }
                Some(true) => {
                    entry.can_auto_update = true;
                    entry.status = UpdateItemStatus::Available;
                }
            }
        }

        if is_ignored_update(rules, &entry.id, &entry.latest_version) {
            entry.status = UpdateItemStatus::Ignored;
        } else if entry.can_auto_update && is_entry_running(&entry, running) {
            entry.status = UpdateItemStatus::WaitingForExit;
            entry.reason_key = Some("updates.waitingForExit".to_string());
        }
        out.push(entry);
    }

    out.sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    out
}

fn status_rank(status: UpdateItemStatus) -> u8 {
    match status {
        UpdateItemStatus::Updating => 0,
        UpdateItemStatus::Queued => 1,
        UpdateItemStatus::Available => 2,
        UpdateItemStatus::WaitingForExit => 3,
        UpdateItemStatus::Failed => 4,
        UpdateItemStatus::ManualOnly => 5,
        UpdateItemStatus::Ignored => 6,
        UpdateItemStatus::Updated => 7,
        UpdateItemStatus::Cancelled => 8,
        UpdateItemStatus::UpToDate => 9,
    }
}

pub fn parse_brew_outdated_json(json: &str) -> Result<Vec<UpdateEntry>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("brew_json_invalid:{e}"))?;
    let mut entries = Vec::new();

    if let Some(formulae) = value.get("formulae").and_then(|v| v.as_array()) {
        for item in formulae {
            let Some(name) = item.get("name").and_then(|v| v.as_str()).map(str::trim) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let current = extract_brew_installed_version(item.get("installed_versions"));
            let latest = item
                .get("current_version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if latest.is_empty() {
                continue;
            }
            entries.push(UpdateEntry {
                id: make_update_id(UpdateSource::Homebrew, name),
                package_id: name.to_string(),
                name: name.to_string(),
                source: UpdateSource::Homebrew,
                is_cask: Some(false),
                current_version: current,
                latest_version: latest,
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: None,
                reason_key: None,
                detail: None,
            });
        }
    }

    if let Some(casks) = value.get("casks").and_then(|v| v.as_array()) {
        for item in casks {
            let Some(token) = item.get("name").and_then(|v| v.as_str()).map(str::trim) else {
                continue;
            };
            if token.is_empty() {
                continue;
            }
            let display_name = item
                .get("full_name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(token)
                .to_string();
            let current = extract_brew_installed_version(item.get("installed_versions"));
            let latest = item
                .get("current_version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if latest.is_empty() {
                continue;
            }
            entries.push(UpdateEntry {
                id: make_update_id(UpdateSource::Homebrew, token),
                package_id: token.to_string(),
                name: display_name,
                source: UpdateSource::Homebrew,
                is_cask: Some(true),
                current_version: current,
                latest_version: latest,
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: None,
                reason_key: None,
                detail: None,
            });
        }
    }

    Ok(entries)
}

fn extract_brew_installed_version(val: Option<&serde_json::Value>) -> String {
    match val {
        Some(serde_json::Value::Array(arr)) => arr
            .first()
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        _ => String::new(),
    }
}

pub fn parse_mas_outdated(stdout: &str) -> Vec<UpdateEntry> {
    let mut entries = Vec::new();
    for raw in stdout.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Some((adam_id, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        if adam_id.is_empty() || !adam_id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let rest = rest.trim();
        let Some((name_part, ver_part)) = rest.rsplit_once('(') else {
            continue;
        };
        let Some(ver_inner) = ver_part.strip_suffix(')') else {
            continue;
        };
        let Some((cur, lat)) = ver_inner.split_once("->") else {
            continue;
        };
        let name = name_part.trim();
        let current = cur.trim();
        let latest = lat.trim();
        if name.is_empty() || latest.is_empty() {
            continue;
        }
        entries.push(UpdateEntry {
            id: make_update_id(UpdateSource::Mas, adam_id),
            package_id: adam_id.to_string(),
            name: name.to_string(),
            source: UpdateSource::Mas,
            is_cask: None,
            current_version: current.to_string(),
            latest_version: latest.to_string(),
            can_auto_update: true,
            status: UpdateItemStatus::Available,
            install_path: None,
            reason_key: None,
            detail: None,
        });
    }
    entries
}

pub fn parse_npm_outdated_json(json: &str) -> Result<Vec<UpdateEntry>, String> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| format!("npm_json_invalid:{e}"))?;
    let Some(map) = value.as_object() else {
        return Err("npm_json_invalid:expected_object".to_string());
    };
    let mut entries = Vec::new();
    for (pkg, info) in map {
        let current = info
            .get("current")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let latest = info
            .get("latest")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if latest.is_empty() {
            continue;
        }
        entries.push(UpdateEntry {
            id: make_update_id(UpdateSource::AiCli, pkg),
            package_id: pkg.clone(),
            name: pkg.clone(),
            source: UpdateSource::AiCli,
            is_cask: None,
            current_version: current,
            latest_version: latest,
            can_auto_update: true,
            status: UpdateItemStatus::Available,
            install_path: None,
            reason_key: None,
            detail: None,
        });
    }
    Ok(entries)
}

pub fn parse_winget_upgrade_table(stdout: &str) -> Vec<UpdateEntry> {
    let lines: Vec<&str> = stdout.lines().collect();
    let sep_idx = lines.iter().position(|line| {
        let t = line.trim();
        t.len() >= 10 && t.bytes().all(|b| b == b'-')
    });
    let Some(sep_idx) = sep_idx else {
        return Vec::new();
    };
    if sep_idx == 0 {
        return Vec::new();
    }
    let header = lines[sep_idx - 1];
    let col_positions: Vec<usize> = ["Id", "Version", "Available", "Source"]
        .iter()
        .filter_map(|col| header.find(col))
        .collect();
    if col_positions.len() < 3 {
        return Vec::new();
    }
    let id_col = header.find("Id").unwrap_or(0);
    let ver_col = header.find("Version").unwrap_or(0);
    let avail_col = header.find("Available").unwrap_or(0);
    let src_col = header.find("Source");
    if !(id_col < ver_col && ver_col < avail_col) {
        return Vec::new();
    }

    let mut entries = Vec::new();
    for raw in &lines[sep_idx + 1..] {
        let line = raw.trim_end();
        if line.trim().is_empty() || line.len() <= avail_col {
            continue;
        }
        let lower = line.trim().to_ascii_lowercase();
        if lower.contains("upgrades available") || lower.contains("package(s)") {
            continue;
        }
        let slice_cols = |start: usize, end: Option<usize>| -> String {
            let s = line.get(start..).unwrap_or("");
            let sub = match end {
                Some(e) if e >= start => s.get(..e - start).unwrap_or(s),
                _ => s,
            };
            sub.trim().to_string()
        };
        let name = slice_cols(0, Some(id_col));
        let package_id = slice_cols(id_col, Some(ver_col));
        let current = slice_cols(ver_col, Some(avail_col));
        let latest = slice_cols(avail_col, src_col);
        if name.is_empty() || package_id.is_empty() || latest.is_empty() {
            continue;
        }
        entries.push(UpdateEntry {
            id: make_update_id(UpdateSource::Winget, &package_id),
            package_id,
            name,
            source: UpdateSource::Winget,
            is_cask: None,
            current_version: current,
            latest_version: latest,
            can_auto_update: true,
            status: UpdateItemStatus::Available,
            install_path: None,
            reason_key: None,
            detail: None,
        });
    }
    entries
}

pub fn parse_scoop_status(stdout: &str) -> Vec<UpdateEntry> {
    let lines: Vec<&str> = stdout.lines().collect();
    let sep_idx = lines.iter().position(|line| {
        let t = line.trim();
        t.len() >= 10 && t.bytes().all(|b| b == b'-' || b == b' ') && t.contains("---")
    });
    let Some(sep_idx) = sep_idx else {
        return Vec::new();
    };
    if sep_idx == 0 {
        return Vec::new();
    }
    let header = lines[sep_idx - 1];
    let Some(inst_col) = header.find("Installed") else {
        return Vec::new();
    };
    let Some(lat_col) = header.find("Latest") else {
        return Vec::new();
    };
    let next_col = header
        .find("Missing")
        .or_else(|| header.find("Info"));
    if !(inst_col < lat_col) {
        return Vec::new();
    }

    let mut entries = Vec::new();
    for raw in &lines[sep_idx + 1..] {
        let line = raw.trim_end();
        if line.trim().is_empty() || line.len() <= lat_col {
            continue;
        }
        let slice_cols = |start: usize, end: Option<usize>| -> String {
            let s = line.get(start..).unwrap_or("");
            let sub = match end {
                Some(e) if e >= start => s.get(..e - start).unwrap_or(s),
                _ => s,
            };
            sub.trim().to_string()
        };
        let name = slice_cols(0, Some(inst_col));
        let current = slice_cols(inst_col, Some(lat_col));
        let latest = slice_cols(lat_col, next_col);
        if name.is_empty() || latest.is_empty() {
            continue;
        }
        entries.push(UpdateEntry {
            id: make_update_id(UpdateSource::Scoop, &name),
            package_id: name.clone(),
            name,
            source: UpdateSource::Scoop,
            is_cask: None,
            current_version: current,
            latest_version: latest,
            can_auto_update: true,
            status: UpdateItemStatus::Available,
            install_path: None,
            reason_key: None,
            detail: None,
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_package_ids_strictly() {
        assert!(is_valid_package_id(UpdateSource::Homebrew, "jq"));
        assert!(is_valid_package_id(
            UpdateSource::Homebrew,
            "homebrew/cask/raycast"
        ));
        assert!(is_valid_package_id(UpdateSource::Homebrew, "node@20"));
        assert!(is_valid_package_id(UpdateSource::Mas, "497799835"));
        assert!(is_valid_package_id(UpdateSource::AiCli, "@openai/codex"));
        assert!(is_valid_package_id(UpdateSource::AiCli, "typescript"));
        assert!(is_valid_package_id(
            UpdateSource::Winget,
            "Microsoft.VisualStudioCode"
        ));
        assert!(is_valid_package_id(UpdateSource::Scoop, "extras/fzf"));

        for bad in [
            "",
            "-flag",
            "--force",
            "jq; rm -rf /",
            "../evil",
            "foo bar",
            ".hidden",
            "a\\b",
            "a$(id)",
            "a|b",
        ] {
            assert!(
                !is_valid_package_id(UpdateSource::Homebrew, bad),
                "should reject homebrew id {bad:?}"
            );
            assert!(
                !is_valid_package_id(UpdateSource::AiCli, bad),
                "should reject npm id {bad:?}"
            );
        }
        assert!(!is_valid_package_id(UpdateSource::Mas, "xcode"));
        assert!(!is_valid_package_id(UpdateSource::Sparkle, "com.example.app"));
        assert!(!is_valid_package_id(UpdateSource::Direct, "com.example.app"));
        assert!(!is_valid_package_id(
            UpdateSource::Winget,
            &"a".repeat(129)
        ));
    }

    #[test]
    fn compares_versions_and_blocks_downgrades() {
        assert_eq!(is_newer_version("1.0.0", "1.0.1"), Some(true));
        assert_eq!(is_newer_version("1.2.0", "1.1.9"), Some(false));
        assert_eq!(is_newer_version("v2.0", "2.0.0"), Some(false));
        assert_eq!(is_newer_version("1.0.0-beta.1", "1.0.0"), Some(true));
        assert_eq!(
            is_newer_version("1.0.0-alpha.2", "1.0.0-alpha.10"),
            Some(true)
        );
        assert_eq!(is_newer_version("1.0.0", "1.0.0-rc.1"), Some(false));
        assert_eq!(is_newer_version("unknown", "1.0"), None);
        assert_eq!(is_newer_version("1.2", "latest"), None);
    }

    #[test]
    fn matches_ignore_rules_exact_and_wildcard() {
        let rules = vec![
            IgnoredUpdateRule {
                id: "homebrew:jq".into(),
                version: Some("1.7.1".into()),
            },
            IgnoredUpdateRule {
                id: "mas:497799835".into(),
                version: None,
            },
        ];
        assert!(is_ignored_update(&rules, "homebrew:jq", "1.7.1"));
        assert!(!is_ignored_update(&rules, "homebrew:jq", "1.8.0"));
        assert!(is_ignored_update(&rules, "mas:497799835", "16.0"));
    }

    #[test]
    fn apply_filters_marks_manual_invalid_downgrade_ignored_and_waiting() {
        let entries = vec![
            UpdateEntry {
                id: "sparkle:foo".into(),
                package_id: "com.example.foo".into(),
                name: "Foo".into(),
                source: UpdateSource::Sparkle,
                is_cask: None,
                current_version: "1.0".into(),
                latest_version: "2.0".into(),
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: Some("/Applications/Foo.app".into()),
                reason_key: None,
                detail: None,
            },
            UpdateEntry {
                id: "homebrew:-bad".into(),
                package_id: "-bad".into(),
                name: "Bad".into(),
                source: UpdateSource::Homebrew,
                is_cask: Some(false),
                current_version: "1.0".into(),
                latest_version: "2.0".into(),
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: None,
                reason_key: None,
                detail: None,
            },
            UpdateEntry {
                id: "homebrew:old".into(),
                package_id: "old".into(),
                name: "Old".into(),
                source: UpdateSource::Homebrew,
                is_cask: Some(false),
                current_version: "2.0.0".into(),
                latest_version: "1.9.0".into(),
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: None,
                reason_key: None,
                detail: None,
            },
            UpdateEntry {
                id: "homebrew:mystery".into(),
                package_id: "mystery".into(),
                name: "Mystery".into(),
                source: UpdateSource::Homebrew,
                is_cask: Some(false),
                current_version: "abc".into(),
                latest_version: "1.0".into(),
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: None,
                reason_key: None,
                detail: None,
            },
            UpdateEntry {
                id: "homebrew:raycast".into(),
                package_id: "raycast".into(),
                name: "Raycast".into(),
                source: UpdateSource::Homebrew,
                is_cask: Some(true),
                current_version: "1.0.0".into(),
                latest_version: "1.1.0".into(),
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: Some("/Applications/Raycast.app".into()),
                reason_key: None,
                detail: None,
            },
            UpdateEntry {
                id: "homebrew:jq".into(),
                package_id: "jq".into(),
                name: "jq".into(),
                source: UpdateSource::Homebrew,
                is_cask: Some(false),
                current_version: "1.7.0".into(),
                latest_version: "1.7.1".into(),
                can_auto_update: true,
                status: UpdateItemStatus::Available,
                install_path: None,
                reason_key: None,
                detail: None,
            },
        ];
        let rules = vec![IgnoredUpdateRule {
            id: "homebrew:jq".into(),
            version: Some("1.7.1".into()),
        }];
        let running = vec![RunningProcessInfo {
            name: "Raycast".into(),
            exe_path: "/Applications/Raycast.app/Contents/MacOS/Raycast".into(),
        }];

        let out = apply_update_filters(entries, &rules, &running);
        let find = |id: &str| out.iter().find(|e| e.id == id).unwrap();
        assert_eq!(find("sparkle:foo").status, UpdateItemStatus::ManualOnly);
        assert!(!find("sparkle:foo").can_auto_update);
        assert_eq!(find("homebrew:-bad").status, UpdateItemStatus::ManualOnly);
        assert_eq!(
            find("homebrew:-bad").reason_key.as_deref(),
            Some("updates.invalidPackageId")
        );
        assert_eq!(find("homebrew:old").status, UpdateItemStatus::UpToDate);
        assert!(!find("homebrew:old").can_auto_update);
        assert_eq!(
            find("homebrew:mystery").status,
            UpdateItemStatus::ManualOnly
        );
        assert_eq!(
            find("homebrew:mystery").reason_key.as_deref(),
            Some("updates.versionUncomparable")
        );
        assert_eq!(
            find("homebrew:raycast").status,
            UpdateItemStatus::WaitingForExit
        );
        assert_eq!(find("homebrew:jq").status, UpdateItemStatus::Ignored);
    }

    #[test]
    fn parses_brew_mas_npm_winget_and_scoop_outputs() {
        let brew_json = r#"{
          "formulae": [{"name": "jq", "installed_versions": ["1.7.0"], "current_version": "1.7.1"}],
          "casks": [{"name": "raycast", "full_name": "Raycast", "installed_versions": "1.80.0", "current_version": "1.81.0"}]
        }"#;
        let brew = parse_brew_outdated_json(brew_json).unwrap();
        assert_eq!(brew.len(), 2);
        assert_eq!(brew[0].package_id, "jq");
        assert_eq!(brew[0].is_cask, Some(false));
        assert_eq!(brew[1].name, "Raycast");
        assert_eq!(brew[1].is_cask, Some(true));
        assert_eq!(brew[1].current_version, "1.80.0");
        assert!(parse_brew_outdated_json("{bad").is_err());

        let mas = parse_mas_outdated("497799835 Xcode (15.4 -> 16.0)\ninvalid line\n");
        assert_eq!(mas.len(), 1);
        assert_eq!(mas[0].package_id, "497799835");
        assert_eq!(mas[0].name, "Xcode");
        assert_eq!(mas[0].current_version, "15.4");
        assert_eq!(mas[0].latest_version, "16.0");

        let npm = parse_npm_outdated_json(
            r#"{"@openai/codex": {"current": "0.1.0", "wanted": "0.2.0", "latest": "0.2.1"}}"#,
        )
        .unwrap();
        assert_eq!(npm.len(), 1);
        assert_eq!(npm[0].source, UpdateSource::AiCli);
        assert_eq!(npm[0].latest_version, "0.2.1");
        assert!(parse_npm_outdated_json("").unwrap().is_empty());
        assert!(parse_npm_outdated_json("[]").is_err());

        let winget_out = "\
Name                  Id                         Version  Available Source
--------------------------------------------------------------------------
Visual Studio Code    Microsoft.VisualStudioCode 1.95.0   1.96.2    winget
1 upgrades available.
";
        let winget = parse_winget_upgrade_table(winget_out);
        assert_eq!(winget.len(), 1);
        assert_eq!(winget[0].package_id, "Microsoft.VisualStudioCode");
        assert_eq!(winget[0].latest_version, "1.96.2");

        let scoop_out = "\
Name   Installed Version Latest Version Missing Dependencies Info
----   ----------------- -------------- -------------------- ----
jq     1.7.0             1.7.1
";
        let scoop = parse_scoop_status(scoop_out);
        assert_eq!(scoop.len(), 1);
        assert_eq!(scoop[0].package_id, "jq");
        assert_eq!(scoop[0].latest_version, "1.7.1");
        assert!(parse_scoop_status("Everything is ok!\n").is_empty());
    }
}
