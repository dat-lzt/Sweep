use std::collections::HashSet;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::domain::apps::{
    is_sibling_protected_residual, protected_app_reason_key, AppArch, AppResidual, AppSource,
    InstalledAppEntry,
};
use crate::domain::capabilities::{PermissionStatus, PrivacyPane};
use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::optimize::{OptimizePreflight, OptimizeTaskResult, OptimizeTaskStatus};
use crate::domain::status::BatteryMetrics;
use crate::domain::path_guard::{check_path, GuardDecision, PathContext};
use crate::domain::rules::ai::{
    MACOS_AI_CACHE_CLAUDE, MACOS_AI_CACHE_CURSOR, MACOS_AI_CACHE_ZED,
};
use crate::domain::rules::uninstall::{match_residual_confidence, InstalledApp};
use crate::domain::startup::{
    can_remove_orphan_startup, can_toggle_startup, classify_startup_control, StartupEntry,
    StartupKind, StartupScope,
};
use crate::domain::types::{MatchConfidence, ModuleId, OsKind};
use crate::domain::updates::{
    parse_brew_outdated_json, parse_mas_outdated, parse_npm_outdated_json, UpdateEntry,
    UpdateSource, UpdateSourceError,
};
use crate::domain::utilities::{
    is_valid_disk_device_id, parse_diskutil_external_json, ExternalVolume, PrivacyStatus,
};
use crate::infra::app_icon_cache::macos_bundle_icon_path;
use crate::infra::fs_safe::is_symlink;
use crate::infra::macho::detect_macho_arch;
use crate::infra::platform::{
    build_update_command_args, classify_update_error, collect_running_exe_paths,
    discover_rustup_toolchains, extract_sparkle_entry_from_json, run_cmd_output_with_status,
    run_cmd_output_with_stderr, run_cmd_output_with_timeout, run_cmd_status_with_timeout,
    stable_prefixed_id, system_time_to_ms, unix_disk_usage_bytes, NamedLocation, PlatformAdapter,
};
use crate::infra::scanner::{dir_size_stats_no_follow, file_size_stats};
use crate::infra::trash_ops::move_to_trash;

const MAX_PLIST_BYTES: u64 = 16 * 1024 * 1024;
const MAX_MDLS_APPS: usize = 120;

pub struct MacOsAdapter;

fn unescape_xml(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Finds the value slice immediately following a top-level `<key>{key}</key>`
/// inside the root `<dict>...</dict>` of an XML plist, ignoring nested dicts and comments.
fn find_top_level_key_value<'a>(xml: &'a str, key: &str) -> Option<&'a str> {
    let bytes = xml.as_bytes();
    let mut i = 0usize;
    let mut dict_depth = 0usize;

    while i < bytes.len() {
        if xml[i..].starts_with("<!--") {
            let end = xml[i + 4..].find("-->")?;
            i += 4 + end + 3;
            continue;
        }
        if xml[i..].starts_with("<dict/>") || xml[i..].starts_with("<dict />") {
            i += if xml[i..].starts_with("<dict/>") { 7 } else { 8 };
            continue;
        }
        if xml[i..].starts_with("<dict>") {
            dict_depth += 1;
            i += 6;
            continue;
        }
        if xml[i..].starts_with("</dict>") {
            dict_depth = dict_depth.saturating_sub(1);
            i += 7;
            continue;
        }
        if dict_depth == 1 && xml[i..].starts_with("<key>") {
            let name_start = i + 5;
            let rel_end = xml[name_start..].find("</key>")?;
            let found_key = xml[name_start..name_start + rel_end].trim();
            let after_key = name_start + rel_end + 6;
            if found_key == key {
                return Some(xml[after_key..].trim_start());
            }
            i = after_key;
            continue;
        }
        // Advance to next '<' on a valid UTF-8 character boundary.
        let step = xml[i..].chars().next().map_or(1, char::len_utf8);
        if let Some(next_lt) = xml[i + step..].find('<') {
            i += step + next_lt;
        } else {
            break;
        }
    }
    None
}

fn extract_plist_string(xml: &str, key: &str) -> Option<String> {
    let rest = find_top_level_key_value(xml, key)?;
    let inner = rest.strip_prefix("<string>")?;
    let end = inner.find("</string>")?;
    let val = unescape_xml(inner[..end].trim());
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

fn extract_plist_bool(xml: &str, key: &str) -> Option<bool> {
    let rest = find_top_level_key_value(xml, key)?;
    if rest.starts_with("<true/>") || rest.starts_with("<true />") {
        Some(true)
    } else if rest.starts_with("<false/>") || rest.starts_with("<false />") {
        Some(false)
    } else {
        None
    }
}

fn extract_plist_first_array_string(xml: &str, key: &str) -> Option<String> {
    let rest = find_top_level_key_value(xml, key)?;
    let inner = rest.strip_prefix("<array>")?;
    let arr_end = inner.find("</array>")?;
    let slice = &inner[..arr_end];
    let s_start = slice.find("<string>")? + "<string>".len();
    let s_end = slice[s_start..].find("</string>")?;
    let val = unescape_xml(slice[s_start..s_start + s_end].trim());
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

fn read_plist_xml(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > MAX_PLIST_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if bytes.starts_with(b"bplist") {
        let mut cmd = Command::new("/usr/bin/plutil");
        cmd.arg("-convert").arg("xml1").arg("-o").arg("-").arg(path);
        let xml_bytes = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))?;
        String::from_utf8(xml_bytes).ok()
    } else {
        String::from_utf8(bytes).ok()
    }
}

fn is_safe_rel_path(rel: &str) -> bool {
    let trimmed = rel.trim();
    if trimmed.is_empty() {
        return false;
    }
    let mut has_normal = false;
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(_) => has_normal = true,
            _ => return false,
        }
    }
    has_normal
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

fn parse_mdls_date_ms(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "(null)" {
        return None;
    }
    let mut parts = trimmed.split_ascii_whitespace();
    let date_s = parts.next()?;
    let time_s = parts.next()?;
    let tz_s = parts.next()?;
    if parts.next().is_some() {
        return None;
    }

    let mut d_it = date_s.split('-');
    let year: i64 = d_it.next()?.parse().ok()?;
    let month: u32 = d_it.next()?.parse().ok()?;
    let day: u32 = d_it.next()?.parse().ok()?;
    if d_it.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let mut t_it = time_s.split(':');
    let hour: i64 = t_it.next()?.parse().ok()?;
    let min: i64 = t_it.next()?.parse().ok()?;
    let sec: i64 = t_it.next()?.parse().ok()?;
    if t_it.next().is_some() || hour > 23 || min > 59 || sec > 60 {
        return None;
    }

    let offset_secs: i64 = if tz_s == "Z" {
        0
    } else {
        let sign: i64 = match tz_s.as_bytes().first()? {
            b'+' => 1,
            b'-' => -1,
            _ => return None,
        };
        let rest = &tz_s[1..].replace(':', "");
        if rest.len() != 4 || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let tz_h: i64 = rest[0..2].parse().ok()?;
        let tz_m: i64 = rest[2..4].parse().ok()?;
        if tz_h > 23 || tz_m > 59 {
            return None;
        }
        sign * (tz_h * 3600 + tz_m * 60)
    };

    let days = days_from_civil(year, month, day);
    let local_secs = days
        .checked_mul(86_400)?
        .checked_add(hour * 3600 + min * 60 + sec)?;
    let utc_secs = local_secs.checked_sub(offset_secs)?;
    utc_secs.checked_mul(1000)
}

fn read_mdls_last_used_ms(bundle_path: &Path) -> Option<i64> {
    let mut cmd = Command::new("/usr/bin/mdls");
    cmd.arg("-raw")
        .arg("-name")
        .arg("kMDItemLastUsedDate")
        .arg(bundle_path);
    let out = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(1))?;
    let text = String::from_utf8(out).ok()?;
    parse_mdls_date_ms(&text)
}

fn read_app_bundle(bundle_path: &Path) -> Option<InstalledApp> {
    let file_name = bundle_path.file_name()?.to_str()?;
    let fallback_name = file_name.strip_suffix(".app").unwrap_or(file_name);
    let plist_path = bundle_path.join("Contents/Info.plist");
    let xml = read_plist_xml(&plist_path);
    let name = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleDisplayName"))
        .or_else(|| xml.as_deref().and_then(|x| extract_plist_string(x, "CFBundleName")))
        .unwrap_or_else(|| fallback_name.to_string());
    let bundle_id = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleIdentifier"));
    let version = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleShortVersionString"));
    Some(InstalledApp {
        name,
        bundle_id,
        install_path: bundle_path.to_string_lossy().to_string(),
        version,
    })
}

fn read_app_bundle_entry(
    bundle_path: &Path,
    source: AppSource,
    data_dir: &Path,
    allow_mdls: bool,
) -> Option<InstalledAppEntry> {
    if is_symlink(bundle_path) || !bundle_path.is_dir() {
        return None;
    }
    let file_name = bundle_path.file_name()?.to_str()?;
    let fallback_name = file_name
        .strip_suffix(".app")
        .or_else(|| file_name.strip_suffix(".APP"))
        .unwrap_or(file_name);
    let plist_path = bundle_path.join("Contents/Info.plist");
    let xml = read_plist_xml(&plist_path);

    let name = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleDisplayName"))
        .or_else(|| xml.as_deref().and_then(|x| extract_plist_string(x, "CFBundleName")))
        .unwrap_or_else(|| fallback_name.to_string());
    let bundle_id = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleIdentifier"));
    let version = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleShortVersionString"));
    let executable = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleExecutable"));
    let icon_file = xml
        .as_deref()
        .and_then(|x| extract_plist_string(x, "CFBundleIconFile"));

    let arch = executable
        .as_deref()
        .filter(|e| is_safe_rel_path(e))
        .map(|exec| detect_macho_arch(&bundle_path.join("Contents/MacOS").join(exec)))
        .unwrap_or(AppArch::Unknown);

    let cancel = AtomicBool::new(false);
    let mut visited = 0u64;
    let mut seen_inodes = HashSet::new();
    let size_bytes = dir_size_stats_no_follow(bundle_path, &cancel, &mut visited, &mut seen_inodes)
        .allocated_bytes;

    let installed_ms = fs::symlink_metadata(bundle_path)
        .ok()
        .and_then(|m| m.created().ok().or_else(|| m.modified().ok()))
        .and_then(system_time_to_ms);

    let last_used_ms = if allow_mdls {
        read_mdls_last_used_ms(bundle_path)
    } else {
        None
    };

    let icon_path = icon_file
        .as_deref()
        .filter(|rel| is_safe_rel_path(rel))
        .and_then(|rel| {
            let mut icns = bundle_path.join("Contents/Resources").join(rel);
            let has_icns = icns
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("icns"));
            if !has_icns {
                icns = bundle_path
                    .join("Contents/Resources")
                    .join(format!("{rel}.icns"));
            }
            macos_bundle_icon_path(data_dir, bundle_path, &icns)
        })
        .map(|p| p.to_string_lossy().to_string());

    let install_path = bundle_path.to_string_lossy().to_string();
    let protected_reason_key =
        protected_app_reason_key(bundle_id.as_deref(), &install_path, &name, false)
            .map(str::to_string);

    Some(InstalledAppEntry {
        id: stable_prefixed_id("app", &install_path),
        name,
        bundle_id,
        version,
        install_path,
        size_bytes,
        is_lower_bound: false,
        arch,
        source,
        is_cli: false,
        installed_ms,
        last_used_ms,
        icon_path,
        residuals: Vec::new(),
        related_startup_ids: Vec::new(),
        protected_reason_key,
    })
}

fn detect_cli_binary_arch(formula_dir: &Path) -> AppArch {
    let bin_dir = formula_dir.join("bin");
    if is_symlink(&bin_dir) || !bin_dir.is_dir() {
        return AppArch::Unknown;
    }
    let Ok(entries) = fs::read_dir(&bin_dir) else {
        return AppArch::Unknown;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if is_symlink(&p) || !p.is_file() {
            continue;
        }
        let arch = detect_macho_arch(&p);
        if arch != AppArch::Unknown {
            return arch;
        }
    }
    AppArch::Unknown
}

fn list_homebrew_cli_entries(seen_canonical: &mut HashSet<PathBuf>) -> Vec<InstalledAppEntry> {
    let mut out = Vec::new();
    for opt_root in ["/opt/homebrew/opt", "/usr/local/opt"] {
        let opt_path = Path::new(opt_root);
        let Some(cellar_base) = opt_path
            .parent()
            .map(|p| p.join("Cellar"))
            .and_then(|p| fs::canonicalize(p).ok())
        else {
            continue;
        };
        let Ok(entries) = fs::read_dir(opt_path) else {
            continue;
        };

        for entry in entries.flatten() {
            let entry_path = entry.path();
            let Ok(target_canon) = fs::canonicalize(&entry_path) else {
                continue;
            };
            // Strictly stay inside Homebrew's own Cellar directory.
            if !target_canon.starts_with(&cellar_base) || !target_canon.is_dir() {
                continue;
            }
            if !seen_canonical.insert(target_canon.clone()) {
                continue;
            }

            let formula_name = target_canon
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(str::to_string)
                .or_else(|| {
                    entry_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(str::to_string)
                });
            let Some(name) = formula_name else {
                continue;
            };
            let version = target_canon
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string);
            let installed_ms = fs::symlink_metadata(&target_canon)
                .ok()
                .and_then(|m| m.created().ok().or_else(|| m.modified().ok()))
                .and_then(system_time_to_ms);
            let arch = detect_cli_binary_arch(&target_canon);
            let install_path = target_canon.to_string_lossy().to_string();
            let protected_reason_key =
                protected_app_reason_key(None, &install_path, &name, false).map(str::to_string);

            out.push(InstalledAppEntry {
                id: stable_prefixed_id("app", &install_path),
                name,
                bundle_id: None,
                version,
                install_path,
                size_bytes: 0,
                is_lower_bound: true,
                arch,
                source: AppSource::Homebrew,
                is_cli: true,
                installed_ms,
                last_used_ms: None,
                icon_path: None,
                residuals: Vec::new(),
                related_startup_ids: Vec::new(),
                protected_reason_key,
            });
        }
    }
    out
}

fn is_orphaned_program(program: Option<&str>) -> bool {
    let Some(prog) = program.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    if !prog.starts_with('/') {
        return false;
    }
    if prog.starts_with("/bin/")
        || prog.starts_with("/usr/bin/")
        || prog.starts_with("/usr/sbin/")
        || prog.starts_with("/System/")
    {
        return false;
    }
    !Path::new(prog).exists()
}

fn parse_launch_plist_xml(
    path: &Path,
    xml: &str,
    scope: StartupScope,
    kind: StartupKind,
) -> StartupEntry {
    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    let name = extract_plist_string(xml, "Label").unwrap_or(fallback_name);
    let program = extract_plist_string(xml, "Program")
        .or_else(|| extract_plist_first_array_string(xml, "ProgramArguments"));
    let disabled = extract_plist_bool(xml, "Disabled").unwrap_or(false);
    let enabled = !disabled;
    let orphaned = is_orphaned_program(program.as_deref());
    let (control, reason_key) =
        classify_startup_control(scope, kind, &name, program.as_deref());
    let path_str = path.to_string_lossy().to_string();

    StartupEntry {
        id: stable_prefixed_id("startup", &path_str),
        name,
        app_name: None,
        path: path_str,
        scope,
        kind,
        control,
        enabled,
        orphaned,
        program,
        reason_key: reason_key.map(str::to_string),
    }
}

fn residual_category(parent_dir_name: &str) -> &'static str {
    match parent_dir_name {
        "Application Support" => "app_support",
        "Caches" => "cache",
        "Preferences" => "preferences",
        "Logs" => "logs",
        "Containers" => "container",
        "Saved Application State" => "saved_state",
        _ => "residual",
    }
}

fn is_user_launch_agent_plist(home_dir: &Path, path: &Path) -> bool {
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return false;
    }
    if is_symlink(path) || !path.is_file() {
        return false;
    }
    let is_plist = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("plist"));
    if !is_plist {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let expected = home_dir.join("Library/LaunchAgents");
    match (fs::canonicalize(parent), fs::canonicalize(expected)) {
        (Ok(p_canon), Ok(e_canon)) => p_canon == e_canon,
        _ => false,
    }
}

fn verify_user_launch_agent_on_disk(
    home_dir: &Path,
    entry: &StartupEntry,
    require_orphan: bool,
) -> Result<StartupEntry, SweepError> {
    let caller_allowed = if require_orphan {
        can_remove_orphan_startup(entry)
    } else {
        can_toggle_startup(entry)
    };
    if entry.scope != StartupScope::User
        || entry.kind != StartupKind::LaunchAgent
        || !caller_allowed
    {
        return Err(SweepError::protected(None, &entry.path));
    }
    let path = Path::new(&entry.path);
    if !is_user_launch_agent_plist(home_dir, path) {
        return Err(SweepError::protected(None, &entry.path));
    }
    let xml = read_plist_xml(path).ok_or_else(|| SweepError::protected(None, &entry.path))?;
    let fresh = parse_launch_plist_xml(path, &xml, StartupScope::User, StartupKind::LaunchAgent);
    let fresh_allowed = if require_orphan {
        can_remove_orphan_startup(&fresh)
    } else {
        can_toggle_startup(&fresh)
    };
    if !fresh_allowed {
        return Err(SweepError::protected(None, &entry.path));
    }
    Ok(fresh)
}

fn source_for_dropped_path(home_dir: &Path, path: &Path) -> AppSource {
    let norm = path.to_string_lossy();
    if path.parent() == Some(Path::new("/Applications")) {
        AppSource::System
    } else if path.parent() == Some(home_dir.join("Applications").as_path()) {
        AppSource::User
    } else if norm.starts_with("/Volumes/") {
        AppSource::ExternalVolume
    } else {
        AppSource::Portable
    }
}

#[derive(Debug, Default, PartialEq)]
struct SmartBatteryExtra {
    cycle_count: Option<u32>,
    health_percent: Option<f32>,
    power_watts: Option<f32>,
}

fn parse_pmset_batt(raw: &str) -> Option<(f32, bool, Option<u32>)> {
    let line = raw.lines().find(|l| l.contains("InternalBattery"))?;
    let lower = line.to_ascii_lowercase();
    if lower.contains("present: false") {
        return None;
    }
    let pct_idx = line.find('%')?;
    let num_start = line[..pct_idx]
        .rfind(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or(0, |idx| idx + 1);
    let pct = line[num_start..pct_idx].parse::<f32>().ok()?;
    if !pct.is_finite() {
        return None;
    }
    let percent = pct.clamp(0.0, 100.0);

    let charging = if lower.contains("discharging") || lower.contains("not charging") {
        false
    } else {
        lower.contains("finishing charge") || lower.contains("charging")
    };

    let mut time_remaining_mins = None;
    let tokens: Vec<&str> = lower.split_ascii_whitespace().collect();
    for pair in tokens.windows(2) {
        if pair[1].starts_with("remaining") {
            if let Some((h_s, m_s)) = pair[0].split_once(':') {
                if let (Ok(hours), Ok(mins)) = (h_s.parse::<u32>(), m_s.parse::<u32>()) {
                    if mins < 60 {
                        time_remaining_mins = Some(hours.saturating_mul(60).saturating_add(mins));
                    }
                }
            }
            break;
        }
    }

    Some((percent, charging, time_remaining_mins))
}

fn parse_ioreg_int_prop<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let trimmed = line.trim();
    let rest = trimmed
        .strip_prefix('"')?
        .strip_prefix(key)?
        .strip_prefix("\" = ")?;
    Some(rest.trim())
}

fn parse_ioreg_smart_battery(raw: &str) -> SmartBatteryExtra {
    let mut cycle_count = None;
    let mut nominal_cap: Option<u64> = None;
    let mut design_cap: Option<u64> = None;
    let mut voltage_mv: Option<u64> = None;
    let mut amperage_ma: Option<i64> = None;

    for line in raw.lines() {
        if let Some(val) = parse_ioreg_int_prop(line, "CycleCount") {
            cycle_count = val.parse::<u32>().ok();
        } else if let Some(val) = parse_ioreg_int_prop(line, "NominalChargeCapacity") {
            nominal_cap = val.parse::<u64>().ok();
        } else if let Some(val) = parse_ioreg_int_prop(line, "DesignCapacity") {
            design_cap = val.parse::<u64>().ok();
        } else if let Some(val) = parse_ioreg_int_prop(line, "Voltage") {
            voltage_mv = val.parse::<u64>().ok();
        } else if let Some(val) = parse_ioreg_int_prop(line, "Amperage") {
            amperage_ma = val
                .parse::<i64>()
                .ok()
                .or_else(|| val.parse::<u64>().ok().map(|u| u as i64));
        }
    }

    let health_percent = match (nominal_cap, design_cap) {
        (Some(nominal), Some(design)) if nominal > 0 && design > 0 => {
            let pct = (nominal as f64 / design as f64 * 100.0) as f32;
            pct.is_finite().then(|| pct.clamp(0.0, 100.0))
        }
        _ => None,
    };

    let power_watts = match (voltage_mv, amperage_ma) {
        (Some(mv), Some(ma)) if mv > 0 && ma.unsigned_abs() <= 50_000 => {
            let watts = (mv as f64 * (ma as f64).abs() / 1_000_000.0) as f32;
            (watts.is_finite() && watts <= 300.0).then(|| (watts * 100.0).round() / 100.0)
        }
        _ => None,
    };

    SmartBatteryExtra {
        cycle_count,
        health_percent,
        power_watts,
    }
}

fn parse_scutil_vpn_active(raw: &str) -> bool {
    raw.lines().any(|line| {
        line.trim_start()
            .strip_prefix('*')
            .is_some_and(|rest| rest.trim_start().starts_with("(Connected)"))
    })
}

fn parse_wifi_interfaces(raw: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut in_wifi = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            in_wifi = false;
            continue;
        }
        if let Some(port) = trimmed.strip_prefix("Hardware Port:") {
            let port_lower = port.trim().to_ascii_lowercase();
            in_wifi = port_lower == "wi-fi" || port_lower == "airport";
        } else if in_wifi {
            if let Some(dev) = trimmed.strip_prefix("Device:") {
                let name = dev.trim().to_ascii_lowercase();
                if !name.is_empty() {
                    out.insert(name);
                }
                in_wifi = false;
            }
        }
    }
    out
}

struct WifiCache {
    loaded: Option<HashSet<String>>,
    last_failed_at: Option<Instant>,
}

const WIFI_RETRY_COOLDOWN: Duration = Duration::from_secs(60);

static WIFI_CACHE: Mutex<WifiCache> = Mutex::new(WifiCache {
    loaded: None,
    last_failed_at: None,
});

fn is_wifi_interface_cached(name: &str) -> bool {
    {
        let guard = WIFI_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref set) = guard.loaded {
            return set.contains(name);
        }
        if guard
            .last_failed_at
            .is_some_and(|t| t.elapsed() < WIFI_RETRY_COOLDOWN)
        {
            return false;
        }
    }

    let mut cmd = Command::new("/usr/sbin/networksetup");
    cmd.arg("-listallhardwareports");
    let loaded = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| parse_wifi_interfaces(&text));

    let mut guard = WIFI_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match loaded {
        Some(set) => {
            let matched = set.contains(name);
            guard.loaded = Some(set);
            guard.last_failed_at = None;
            matched
        }
        None => {
            if let Some(ref set) = guard.loaded {
                return set.contains(name);
            }
            guard.last_failed_at = Some(Instant::now());
            false
        }
    }
}

impl PlatformAdapter for MacOsAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::MacOs
    }

    fn home_dir(&self) -> PathBuf {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    }

    fn data_dir(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| self.home_dir().join("Library/Application Support"))
            .join("Sweep")
    }

    fn default_scan_roots(&self) -> Vec<PathBuf> {
        let dl = self.home_dir().join("Downloads");
        if dl.exists() {
            vec![dl]
        } else {
            Vec::new()
        }
    }

    fn default_dev_roots(&self) -> Vec<PathBuf> {
        let home = self.home_dir();
        ["Projects", "Developer", "Code", "Work", "src"]
            .iter()
            .map(|name| home.join(name))
            .filter(|p| p.is_dir())
            .collect()
    }

    fn trash_dirs(&self) -> Vec<PathBuf> {
        let t = self.home_dir().join(".Trash");
        if t.exists() {
            vec![t]
        } else {
            Vec::new()
        }
    }

    fn junk_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let lib = home.join("Library");
        let mut out = vec![
            NamedLocation {
                category: "app_cache",
                label: "User Caches".into(),
                path: lib.join("Caches"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "logs",
                label: "User Logs".into(),
                path: lib.join("Logs"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "crash_reports",
                label: "Diagnostic Reports".into(),
                path: lib.join("Logs/DiagnosticReports"),
                is_browser_profile_root: false,
            },
            NamedLocation {
                category: "temp",
                label: "Temporary Directory".into(),
                path: std::env::temp_dir(),
                is_browser_profile_root: false,
            },
        ];

        let browser_profiles = [
            ("Chrome", "Application Support/Google/Chrome"),
            ("Chrome Canary", "Application Support/Google/Chrome Canary"),
            ("Edge", "Application Support/Microsoft Edge"),
            ("Brave", "Application Support/BraveSoftware/Brave-Browser"),
            ("Arc", "Application Support/Arc/User Data"),
            ("Firefox", "Application Support/Firefox/Profiles"),
            ("Safari Cache", "Caches/com.apple.Safari"),
        ];
        for (label, rel) in browser_profiles {
            let p = lib.join(rel);
            if p.exists() {
                out.push(NamedLocation {
                    category: "browser_cache",
                    label: label.into(),
                    path: p,
                    is_browser_profile_root: rel.starts_with("Application Support/"),
                });
            }
        }
        out
    }

    fn app_updater_cache_locations(&self) -> Vec<NamedLocation> {
        let lib = self.home_dir().join("Library");
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(lib.join("Caches")) {
            for entry in entries.flatten() {
                let p = entry.path();
                if is_symlink(&p) || !p.is_dir() {
                    continue;
                }
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.ends_with(".ShipIt") {
                        out.push(NamedLocation {
                            category: "app_updater_cache",
                            label: name.to_string(),
                            path: p,
                            is_browser_profile_root: false,
                        });
                    }
                }
            }
        }
        if let Ok(entries) = fs::read_dir(lib.join("Application Support")) {
            for entry in entries.flatten() {
                let app_dir = entry.path();
                if is_symlink(&app_dir) || !app_dir.is_dir() {
                    continue;
                }
                let pending = app_dir.join("pending");
                if is_symlink(&pending) || !pending.is_dir() {
                    continue;
                }
                if let Some(app) = app_dir.file_name().and_then(|n| n.to_str()) {
                    out.push(NamedLocation {
                        category: "app_updater_cache",
                        label: format!("{app} updater"),
                        path: pending,
                        is_browser_profile_root: false,
                    });
                }
            }
        }
        out
    }

    fn dev_cache_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let lib = home.join("Library");
        let candidates = [
            ("npm cache", home.join(".npm/_cacache")),
            ("pnpm store", lib.join("pnpm/store")),
            ("yarn cache", lib.join("Caches/Yarn")),
            ("pip cache", lib.join("Caches/pip")),
            ("uv cache", home.join(".cache/uv")),
            ("mise cache", lib.join("Caches/mise")),
            ("mise xdg cache", home.join(".cache/mise")),
            ("SwiftPM cache", lib.join("Caches/org.swift.swiftpm")),
            ("Gradle caches", home.join(".gradle/caches")),
            ("Cargo cache", home.join(".cargo/registry/cache")),
            ("Go module cache", home.join("go/pkg/mod/cache")),
            ("Homebrew cache", lib.join("Caches/Homebrew")),
            ("Xcode DerivedData", lib.join("Developer/Xcode/DerivedData")),
            ("CoreSimulator caches", lib.join("Developer/CoreSimulator/Caches")),
        ];
        candidates
            .into_iter()
            .filter(|(_, p)| p.exists())
            .map(|(label, path)| NamedLocation {
                category: "dev_cache",
                label: label.into(),
                path,
                is_browser_profile_root: false,
            })
            .collect()
    }

    fn rustup_toolchains(&self) -> Vec<(String, PathBuf, bool)> {
        discover_rustup_toolchains(&self.home_dir())
    }

    fn ai_locations(&self) -> Vec<NamedLocation> {
        let home = self.home_dir();
        let lib = home.join("Library");
        let candidates = [
            (
                "ai_temp",
                "Claude temp/cache",
                lib.join("Caches").join(MACOS_AI_CACHE_CLAUDE),
            ),
            ("ai_temp", "Claude Code tmp", home.join(".claude/tmp")),
            ("ai_temp", "Claude Code debug", home.join(".claude/debug")),
            ("ai_temp", "Codex tmp", home.join(".codex/tmp")),
            ("ai_temp", "Codex crash reports", home.join(".codex/crashes")),
            ("ai_temp", "Gemini CLI tmp", home.join(".gemini/tmp")),
            (
                "ai_temp",
                "Antigravity logs",
                home.join(".gemini/antigravity/logs"),
            ),
            ("ai_temp", "OpenCode cache", home.join(".cache/opencode")),
            (
                "ai_temp",
                "Cursor cache",
                lib.join("Caches").join(MACOS_AI_CACHE_CURSOR),
            ),
            (
                "ai_temp",
                "Zed cache",
                lib.join("Caches").join(MACOS_AI_CACHE_ZED),
            ),
            (
                "ai_session_archive",
                "Codex archived sessions",
                home.join(".codex/archived_sessions"),
            ),
            (
                "ai_session_archive",
                "Claude Code old todos",
                home.join(".claude/todos"),
            ),
        ];
        candidates
            .into_iter()
            .filter(|(_, _, p)| p.exists())
            .map(|(category, label, path)| NamedLocation {
                category,
                label: label.into(),
                path,
                is_browser_profile_root: false,
            })
            .collect()
    }

    fn ai_config_files(&self) -> Vec<PathBuf> {
        let home = self.home_dir();
        [
            home.join(".claude/settings.json"),
            home.join(".claude.json"),
            home.join(".cursor/mcp.json"),
            home.join(".gemini/settings.json"),
        ]
        .into_iter()
        .filter(|p| p.is_file())
        .collect()
    }

    fn installed_apps(&self) -> Vec<InstalledApp> {
        let roots = [PathBuf::from("/Applications"), self.home_dir().join("Applications")];
        let mut apps = Vec::new();
        for root in roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("app") && p.is_dir() {
                    if let Some(app) = read_app_bundle(&p) {
                        apps.push(app);
                    }
                }
            }
        }
        apps.sort_by_key(|a| a.name.to_ascii_lowercase());
        apps
    }

    fn known_apps_for_orphan_check(&self) -> Vec<InstalledApp> {
        let mut apps = self.installed_apps();
        let mut seen: HashSet<String> = apps
            .iter()
            .map(|a| a.install_path.clone())
            .collect();
        let deep_roots = [
            PathBuf::from("/Applications"),
            self.home_dir().join("Applications"),
        ];
        for root in deep_roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if is_symlink(&p) || !p.is_dir() {
                    continue;
                }
                if p.extension().and_then(|e| e.to_str()) == Some("app") {
                    continue;
                }
                // Check 1 level deeper for vendor folders (e.g. /Applications/Adobe/..., Utilities).
                let Ok(sub_entries) = fs::read_dir(&p) else {
                    continue;
                };
                for sub in sub_entries.flatten() {
                    let sp = sub.path();
                    if sp.extension().and_then(|e| e.to_str()) == Some("app") && sp.is_dir() {
                        let sp_str = sp.to_string_lossy().to_string();
                        if seen.insert(sp_str) {
                            if let Some(app) = read_app_bundle(&sp) {
                                apps.push(app);
                            }
                        }
                    }
                }
            }
        }
        let sys_roots = [
            PathBuf::from("/System/Applications"),
            PathBuf::from("/System/Applications/Utilities"),
            PathBuf::from("/System/Library/CoreServices"),
        ];
        for root in sys_roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("app") && p.is_dir() {
                    let p_str = p.to_string_lossy().to_string();
                    if seen.insert(p_str) {
                        if let Some(app) = read_app_bundle(&p) {
                            apps.push(app);
                        }
                    }
                }
            }
        }
        apps
    }

    fn residual_dirs(&self) -> Vec<PathBuf> {
        let lib = self.home_dir().join("Library");
        [
            "Application Support",
            "Caches",
            "Preferences",
            "Logs",
            "Containers",
            "Saved Application State",
        ]
        .iter()
        .map(|sub| lib.join(sub))
        .filter(|p| p.is_dir())
        .collect()
    }

    fn orphan_residual_dirs(&self) -> Vec<PathBuf> {
        // Intentionally exclude Caches and Logs (already handled by ModuleId::Junk).
        let lib = self.home_dir().join("Library");
        [
            "Application Support",
            "Containers",
            "Saved Application State",
            "Preferences",
        ]
        .iter()
        .map(|sub| lib.join(sub))
        .filter(|p| p.is_dir())
        .collect()
    }

    fn running_exe_paths(&self) -> Vec<String> {
        collect_running_exe_paths()
    }

    fn reveal_path(&self, path: &str) -> Result<(), SweepError> {
        let status = Command::new("open")
            .arg("-R")
            .arg(path)
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(SweepError::new(
                ErrorCode::NotFound,
                None,
                Some(path.to_string()),
                false,
            ))
        }
    }

    fn open_trash(&self) -> Result<(), SweepError> {
        let trash_dir = self.home_dir().join(".Trash");
        let status = Command::new("open")
            .arg(trash_dir)
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(SweepError::io(None, "failed to open Trash"))
        }
    }

    fn full_disk_access_status(&self) -> PermissionStatus {
        let home = self.home_dir();
        let tcc_db = home.join("Library/Application Support/com.apple.TCC/TCC.db");
        match File::open(&tcc_db) {
            Ok(_) => return PermissionStatus::Granted,
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return PermissionStatus::Denied,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return PermissionStatus::Unknown,
        }
        for dir in [home.join("Library/Safari"), home.join("Library/Mail")] {
            match fs::read_dir(&dir) {
                Ok(_) => return PermissionStatus::Granted,
                Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                    return PermissionStatus::Denied;
                }
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(_) => return PermissionStatus::Unknown,
            }
        }
        PermissionStatus::Unknown
    }

    fn open_system_settings(&self, pane: PrivacyPane) -> Result<(), SweepError> {
        let url = match pane {
            PrivacyPane::FullDiskAccess => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
            }
            PrivacyPane::LoginItems => {
                "x-apple.systempreferences:com.apple.LoginItems-Settings.extension"
            }
            PrivacyPane::Privacy => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy"
            }
        };
        let status = Command::new("/usr/bin/open")
            .arg(url)
            .status()
            .map_err(|e| SweepError::io(None, e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(SweepError::io(None, "failed_to_open_system_settings"))
        }
    }

    fn list_installed_app_entries(
        &self,
        include_cli: bool,
        data_dir: &Path,
    ) -> Vec<InstalledAppEntry> {
        let mut roots = vec![
            (PathBuf::from("/Applications"), AppSource::System),
            (self.home_dir().join("Applications"), AppSource::User),
        ];
        if let Ok(volumes) = fs::read_dir("/Volumes") {
            for entry in volumes.flatten() {
                let vol = entry.path();
                if is_symlink(&vol) || !vol.is_dir() {
                    continue;
                }
                let apps_dir = vol.join("Applications");
                if !is_symlink(&apps_dir) && apps_dir.is_dir() {
                    roots.push((apps_dir, AppSource::ExternalVolume));
                }
            }
        }

        let mut seen_canonical = HashSet::new();
        let mut bundles = Vec::new();
        for (root, source) in roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if is_symlink(&p) || !p.is_dir() {
                    continue;
                }
                let is_app = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("app"));
                if !is_app {
                    continue;
                }
                let canon = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
                if seen_canonical.insert(canon) {
                    bundles.push((p, source));
                }
            }
        }

        let allow_mdls = bundles.len() <= MAX_MDLS_APPS;
        let mut entries: Vec<InstalledAppEntry> = bundles
            .into_iter()
            .filter_map(|(p, source)| read_app_bundle_entry(&p, source, data_dir, allow_mdls))
            .collect();

        if include_cli {
            entries.extend(list_homebrew_cli_entries(&mut seen_canonical));
        }

        entries.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        entries
    }

    fn inspect_dropped_apps(&self, paths: &[String], data_dir: &Path) -> Vec<InstalledAppEntry> {
        let home = self.home_dir();
        let mut seen_canonical = HashSet::new();
        let mut out = Vec::new();
        for raw in paths {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let p = Path::new(trimmed);
            let is_app = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("app"));
            if !is_app || is_symlink(p) || !p.is_dir() {
                continue;
            }
            let canon = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            if !seen_canonical.insert(canon) {
                continue;
            }
            let source = source_for_dropped_path(&home, p);
            if let Some(entry) = read_app_bundle_entry(p, source, data_dir, true) {
                out.push(entry);
            }
        }
        out
    }

    fn list_app_residuals(
        &self,
        app: &InstalledAppEntry,
        other_apps: &[InstalledAppEntry],
    ) -> Vec<AppResidual> {
        let guard = PathContext {
            os_kind: OsKind::MacOs,
            home_dir: self.home_dir().to_string_lossy().to_string(),
            whitelist: Vec::new(),
        };
        let other_tuples: Vec<(&str, Option<&str>, &str)> = other_apps
            .iter()
            .map(|a| (a.id.as_str(), a.bundle_id.as_deref(), a.name.as_str()))
            .collect();
        let target = InstalledApp {
            name: app.name.clone(),
            bundle_id: app.bundle_id.clone(),
            install_path: app.install_path.clone(),
            version: app.version.clone(),
        };
        let cancel = AtomicBool::new(false);
        let mut out = Vec::new();

        for dir in self.residual_dirs() {
            let parent_name = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let cand_path = entry.path();
                if is_symlink(&cand_path) {
                    continue;
                }
                let Some(cand_name) = cand_path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let Some(confidence) = match_residual_confidence(&target, cand_name) else {
                    continue;
                };
                let cand_str = cand_path.to_string_lossy().to_string();
                if is_sibling_protected_residual(
                    &cand_str,
                    &app.id,
                    app.bundle_id.as_deref(),
                    &other_tuples,
                ) {
                    continue;
                }
                if check_path(&guard, &cand_str, ModuleId::Uninstall, false, true)
                    != GuardDecision::Allowed
                {
                    continue;
                }

                let mut seen_inodes = HashSet::new();
                let size_bytes = if cand_path.is_dir() {
                    let mut visited = 0u64;
                    dir_size_stats_no_follow(&cand_path, &cancel, &mut visited, &mut seen_inodes)
                        .allocated_bytes
                } else {
                    fs::symlink_metadata(&cand_path)
                        .map(|m| file_size_stats(&cand_path, &m, &mut seen_inodes).allocated_bytes)
                        .unwrap_or(0)
                };
                let is_preference = parent_name == "Preferences";
                let selected = confidence == MatchConfidence::Exact && !is_preference;

                out.push(AppResidual {
                    id: stable_prefixed_id("res", &cand_str),
                    app_id: app.id.clone(),
                    name: cand_name.to_string(),
                    path: cand_str,
                    category: residual_category(parent_name).to_string(),
                    size_bytes,
                    confidence,
                    is_preference,
                    selected,
                    protected_reason_key: None,
                });
            }
        }

        out.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.path.cmp(&b.path))
        });
        out
    }

    fn list_startup_entries(&self) -> Vec<StartupEntry> {
        let roots = [
            (
                self.home_dir().join("Library/LaunchAgents"),
                StartupScope::User,
                StartupKind::LaunchAgent,
            ),
            (
                PathBuf::from("/Library/LaunchAgents"),
                StartupScope::System,
                StartupKind::LaunchAgent,
            ),
            (
                PathBuf::from("/Library/LaunchDaemons"),
                StartupScope::System,
                StartupKind::LaunchDaemon,
            ),
        ];

        let mut out = Vec::new();
        for (dir, scope, kind) in roots {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if is_symlink(&p) || !p.is_file() {
                    continue;
                }
                let is_plist = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("plist"));
                if !is_plist {
                    continue;
                }
                let Some(xml) = read_plist_xml(&p) else {
                    continue;
                };
                out.push(parse_launch_plist_xml(&p, &xml, scope, kind));
            }
        }

        out.sort_by(|a, b| {
            let sa = matches!(a.scope, StartupScope::System);
            let sb = matches!(b.scope, StartupScope::System);
            sa.cmp(&sb)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.path.cmp(&b.path))
        });
        out
    }

    fn set_startup_enabled(
        &self,
        entry: &StartupEntry,
        enabled: bool,
    ) -> Result<StartupEntry, SweepError> {
        let fresh = verify_user_launch_agent_on_disk(&self.home_dir(), entry, false)?;
        let path = Path::new(&fresh.path);

        let disabled_val = if enabled { "false" } else { "true" };
        let set_cmd = format!("Set :Disabled {disabled_val}");
        let set_ok = run_cmd_status_with_timeout(
            Command::new("/usr/libexec/PlistBuddy")
                .arg("-c")
                .arg(&set_cmd)
                .arg(path),
            Duration::from_secs(2),
        )
        .unwrap_or(false);
        if !set_ok {
            let add_cmd = format!("Add :Disabled bool {disabled_val}");
            let add_ok = run_cmd_status_with_timeout(
                Command::new("/usr/libexec/PlistBuddy")
                    .arg("-c")
                    .arg(&add_cmd)
                    .arg(path),
                Duration::from_secs(2),
            )
            .unwrap_or(false);
            if !add_ok {
                return Err(SweepError::io(None, "plistbuddy_failed"));
            }
        }

        if !fresh.name.is_empty() && !fresh.name.contains('/') {
            let uid = unsafe { libc::getuid() };
            let subcmd = if enabled { "enable" } else { "disable" };
            let target = format!("gui/{uid}/{}", fresh.name);
            let _ = run_cmd_status_with_timeout(
                Command::new("/bin/launchctl").arg(subcmd).arg(target),
                Duration::from_secs(2),
            );
        }

        Ok(StartupEntry { enabled, ..fresh })
    }

    fn remove_orphan_startup(&self, entry: &StartupEntry) -> Result<(), SweepError> {
        let fresh = verify_user_launch_agent_on_disk(&self.home_dir(), entry, true)?;
        move_to_trash(Path::new(&fresh.path), ModuleId::Uninstall)
    }

    fn disk_usage_bytes(&self, path: &Path) -> (u64, u64) {
        unix_disk_usage_bytes(path)
    }

    fn cpu_p_core_count(&self) -> Option<usize> {
        let mut cmd = Command::new("/usr/sbin/sysctl");
        cmd.arg("-n").arg("hw.perflevel0.logicalcpu");
        let bytes = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))?;
        let text = String::from_utf8(bytes).ok()?;
        text.trim().parse::<usize>().ok().filter(|&n| n > 0)
    }

    fn battery_metrics(&self) -> Option<BatteryMetrics> {
        let mut pmset_cmd = Command::new("/usr/bin/pmset");
        pmset_cmd.arg("-g").arg("batt");
        let pmset_bytes = run_cmd_output_with_timeout(&mut pmset_cmd, Duration::from_secs(2))?;
        let pmset_text = String::from_utf8(pmset_bytes).ok()?;
        let (percent, charging, time_remaining_mins) = parse_pmset_batt(&pmset_text)?;

        let extra = {
            let mut ioreg_cmd = Command::new("/usr/sbin/ioreg");
            ioreg_cmd.arg("-rn").arg("AppleSmartBattery");
            run_cmd_output_with_timeout(&mut ioreg_cmd, Duration::from_secs(2))
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|text| parse_ioreg_smart_battery(&text))
                .unwrap_or_default()
        };

        Some(BatteryMetrics {
            percent,
            charging,
            power_watts: extra.power_watts,
            cycle_count: extra.cycle_count,
            health_percent: extra.health_percent,
            time_remaining_mins,
        })
    }

    fn is_wifi_interface(&self, name: &str) -> bool {
        let lower = name.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return false;
        }
        is_wifi_interface_cached(&lower)
    }

    fn sip_status(&self) -> Option<String> {
        let mut cmd = Command::new("/usr/bin/csrutil");
        cmd.arg("status");
        let bytes = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))?;
        let text = String::from_utf8(bytes).ok()?;
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }

    fn os_version_string(&self) -> String {
        let mut cmd = Command::new("/usr/bin/sw_vers");
        cmd.arg("-productVersion");
        run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    fn optimize_preflight(&self) -> OptimizePreflight {
        let vpn_active = {
            let mut cmd = Command::new("/usr/sbin/scutil");
            cmd.arg("--nc").arg("list");
            run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .is_some_and(|text| parse_scutil_vpn_active(&text))
        };

        let external_audio = {
            let mut cmd = Command::new("/usr/sbin/ioreg");
            cmd.arg("-r").arg("-c").arg("IOAudioDevice").arg("-d").arg("2");
            run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .is_some_and(|text| {
                    let lower = text.to_ascii_lowercase();
                    lower.contains("+-o ")
                        && ["usb", "bluetooth", "hdmi", "displayport", "thunderbolt", "airplay"]
                            .iter()
                            .any(|kw| lower.contains(kw))
                })
        };

        let external_display = {
            let mut cmd = Command::new("/usr/sbin/ioreg");
            cmd.arg("-r").arg("-c").arg("IODisplayConnect").arg("-d").arg("1");
            run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .is_some_and(|text| text.lines().any(|line| line.contains("AppleDisplay")))
        };

        let has_ioreg_class = |class_name: &str| -> bool {
            let mut cmd = Command::new("/usr/sbin/ioreg");
            cmd.arg("-r").arg("-c").arg(class_name).arg("-d").arg("1");
            run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .is_some_and(|text| text.contains("+-o "))
        };
        let bluetooth_peripherals =
            has_ioreg_class("AppleBluetoothHIDKeyboard") || has_ioreg_class("BNBMouseDevice");

        OptimizePreflight {
            vpn_active,
            external_audio,
            external_display,
            bluetooth_peripherals,
        }
    }

    fn run_optimize_task(&self, task_id: &str) -> OptimizeTaskResult {
        match task_id {
            "dock_restart" => {
                let ok = run_cmd_status_with_timeout(
                    Command::new("/usr/bin/killall").arg("Dock"),
                    Duration::from_secs(2),
                )
                .unwrap_or(false);
                OptimizeTaskResult {
                    id: task_id.to_string(),
                    status: if ok {
                        OptimizeTaskStatus::Executed
                    } else {
                        OptimizeTaskStatus::Failed
                    },
                    reason_key: None,
                    detail: if ok {
                        None
                    } else {
                        Some("killall_dock_failed".into())
                    },
                }
            }
            "finder_refresh" => {
                let ok = run_cmd_status_with_timeout(
                    Command::new("/usr/bin/killall").arg("Finder"),
                    Duration::from_secs(2),
                )
                .unwrap_or(false);
                OptimizeTaskResult {
                    id: task_id.to_string(),
                    status: if ok {
                        OptimizeTaskStatus::Executed
                    } else {
                        OptimizeTaskStatus::Failed
                    },
                    reason_key: None,
                    detail: if ok {
                        None
                    } else {
                        Some("killall_finder_failed".into())
                    },
                }
            }
            "icon_cache" => {
                let ok = run_cmd_status_with_timeout(
                    Command::new("/usr/bin/qlmanage").arg("-r").arg("cache"),
                    Duration::from_secs(2),
                )
                .unwrap_or(false);
                OptimizeTaskResult {
                    id: task_id.to_string(),
                    status: if ok {
                        OptimizeTaskStatus::Executed
                    } else {
                        OptimizeTaskStatus::Failed
                    },
                    reason_key: None,
                    detail: if ok {
                        None
                    } else {
                        Some("qlmanage_failed".into())
                    },
                }
            }
            "font_cache" => {
                let ok = run_cmd_status_with_timeout(
                    Command::new("/usr/bin/atsutil")
                        .arg("databases")
                        .arg("-removeUser"),
                    Duration::from_secs(2),
                )
                .unwrap_or(false);
                OptimizeTaskResult {
                    id: task_id.to_string(),
                    status: if ok {
                        OptimizeTaskStatus::Executed
                    } else {
                        OptimizeTaskStatus::Failed
                    },
                    reason_key: None,
                    detail: if ok {
                        None
                    } else {
                        Some("atsutil_failed".into())
                    },
                }
            }
            "app_nap_audit" => {
                let mut cmd = Command::new("/usr/bin/defaults");
                cmd.arg("read").arg("-g").arg("NSAppSleepDisabled");
                match run_cmd_output_with_status(&mut cmd, Duration::from_secs(2)) {
                    Some((true, bytes)) => {
                        let text = String::from_utf8(bytes).unwrap_or_default();
                        let detail = if text.trim() == "1" {
                            "disabled"
                        } else {
                            "enabled"
                        };
                        OptimizeTaskResult {
                            id: task_id.to_string(),
                            status: OptimizeTaskStatus::Executed,
                            reason_key: None,
                            detail: Some(detail.into()),
                        }
                    }
                    Some((false, _)) => OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Executed,
                        reason_key: None,
                        detail: Some("default".into()),
                    },
                    None => OptimizeTaskResult {
                        id: task_id.to_string(),
                        status: OptimizeTaskStatus::Failed,
                        reason_key: None,
                        detail: Some("defaults_read_failed".into()),
                    },
                }
            }
            "spotlight_user" | "dns_flush" => OptimizeTaskResult {
                id: task_id.to_string(),
                status: OptimizeTaskStatus::RequiresPrivilege,
                reason_key: Some("optimize.skipPrivilege".to_string()),
                detail: None,
            },
            _ => OptimizeTaskResult {
                id: task_id.to_string(),
                status: OptimizeTaskStatus::Skipped,
                reason_key: Some("cap.notSupported".to_string()),
                detail: None,
            },
        }
    }

    fn kill_process(&self, pid: u32, force: bool) -> Result<(), SweepError> {
        if pid <= 1 || pid == std::process::id() {
            return Err(SweepError::new(
                ErrorCode::ProtectedPath,
                None,
                Some(format!("pid:{pid}")),
                false,
            ));
        }
        let Ok(pid_t) = libc::pid_t::try_from(pid) else {
            return Err(SweepError::new(
                ErrorCode::ProtectedPath,
                None,
                Some(format!("pid:{pid}")),
                false,
            ));
        };
        let sig = if force { libc::SIGKILL } else { libc::SIGTERM };
        let rc = unsafe { libc::kill(pid_t, sig) };
        if rc == 0 {
            return Ok(());
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::EPERM) => Err(SweepError::new(
                ErrorCode::PermissionDenied,
                None,
                Some(format!("pid:{pid}")),
                false,
            )),
            Some(libc::ESRCH) => Err(SweepError::new(
                ErrorCode::NotFound,
                None,
                Some(format!("pid:{pid}")),
                false,
            )),
            _ => Err(SweepError::io(None, format!("kill_failed:{pid}"))),
        }
    }

    fn check_updates(&self, include_ai_cli: bool) -> (Vec<UpdateEntry>, Vec<UpdateSourceError>) {
        let mut entries = Vec::new();
        let mut errors = Vec::new();
        let read_timeout = Duration::from_secs(30);

        if let Some(brew) = resolve_macos_cli("brew") {
            for args in [
                ["outdated", "--formula", "--json=v2"],
                ["outdated", "--cask", "--json=v2"],
            ] {
                let mut cmd = Command::new(&brew);
                cmd.args(args);
                match run_cmd_output_with_stderr(&mut cmd, read_timeout) {
                    Some((true, stdout, _)) => {
                        let text = String::from_utf8_lossy(&stdout);
                        match parse_brew_outdated_json(&text) {
                            Ok(mut parsed) => entries.append(&mut parsed),
                            Err(detail) => errors.push(UpdateSourceError {
                                source: UpdateSource::Homebrew,
                                reason_key: "updates.sourceFailed".to_string(),
                                detail: Some(detail),
                            }),
                        }
                    }
                    Some((false, _stdout, stderr)) => {
                        let err = classify_update_error(
                            UpdateSource::Homebrew,
                            &String::from_utf8_lossy(&stderr),
                        );
                        errors.push(UpdateSourceError {
                            source: UpdateSource::Homebrew,
                            reason_key: "updates.sourceFailed".to_string(),
                            detail: err.detail,
                        });
                    }
                    None => errors.push(UpdateSourceError {
                        source: UpdateSource::Homebrew,
                        reason_key: "updates.sourceTimeout".to_string(),
                        detail: None,
                    }),
                }
            }
        }

        if let Some(mas) = resolve_macos_cli("mas") {
            let mut cmd = Command::new(&mas);
            cmd.arg("outdated");
            match run_cmd_output_with_stderr(&mut cmd, read_timeout) {
                Some((true, stdout, _)) => {
                    let text = String::from_utf8_lossy(&stdout);
                    entries.append(&mut parse_mas_outdated(&text));
                }
                Some((false, _stdout, stderr)) => {
                    let err = classify_update_error(
                        UpdateSource::Mas,
                        &String::from_utf8_lossy(&stderr),
                    );
                    errors.push(UpdateSourceError {
                        source: UpdateSource::Mas,
                        reason_key: "updates.sourceFailed".to_string(),
                        detail: err.detail,
                    });
                }
                None => errors.push(UpdateSourceError {
                    source: UpdateSource::Mas,
                    reason_key: "updates.sourceTimeout".to_string(),
                    detail: None,
                }),
            }
        }

        if include_ai_cli {
            if let Some(npm) = resolve_macos_cli("npm") {
                let mut cmd = Command::new(&npm);
                prepend_bin_dir_to_path(&mut cmd, &npm);
                cmd.args(["outdated", "-g", "--json"]);
                match run_cmd_output_with_stderr(&mut cmd, read_timeout) {
                    // npm exits with status 1 when outdated packages exist.
                    Some((_ok, stdout, stderr)) => {
                        let text = String::from_utf8_lossy(&stdout);
                        if !text.trim().is_empty() {
                            match parse_npm_outdated_json(&text) {
                                Ok(mut parsed) => entries.append(&mut parsed),
                                Err(detail) => errors.push(UpdateSourceError {
                                    source: UpdateSource::AiCli,
                                    reason_key: "updates.sourceFailed".to_string(),
                                    detail: Some(detail),
                                }),
                            }
                        } else if !stderr.is_empty() {
                            let err = classify_update_error(
                                UpdateSource::AiCli,
                                &String::from_utf8_lossy(&stderr),
                            );
                            errors.push(UpdateSourceError {
                                source: UpdateSource::AiCli,
                                reason_key: "updates.sourceFailed".to_string(),
                                detail: err.detail,
                            });
                        }
                    }
                    None => errors.push(UpdateSourceError {
                        source: UpdateSource::AiCli,
                        reason_key: "updates.sourceTimeout".to_string(),
                        detail: None,
                    }),
                }
            }
        }

        // Surface local Sparkle-enabled bundles strictly via Info.plist metadata (zero HTTP).
        let mut seen_ids: HashSet<String> = entries.iter().map(|e| e.id.clone()).collect();
        for dir in [PathBuf::from("/Applications"), self.home_dir().join("Applications")] {
            let Ok(read_dir) = fs::read_dir(&dir) else {
                continue;
            };
            for item in read_dir.flatten().take(200) {
                let bundle = item.path();
                if is_symlink(&bundle) || !bundle.is_dir() {
                    continue;
                }
                if bundle.extension().and_then(|e| e.to_str()) != Some("app") {
                    continue;
                }
                let plist = bundle.join("Contents/Info.plist");
                if is_symlink(&plist) || !plist.is_file() {
                    continue;
                }
                let mut cmd = Command::new("/usr/bin/plutil");
                cmd.args(["-convert", "json", "-o", "-"]).arg(&plist);
                let Some(json_bytes) = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))
                else {
                    continue;
                };
                let text = String::from_utf8_lossy(&json_bytes);
                if let Some(entry) = extract_sparkle_entry_from_json(&text, &bundle) {
                    if seen_ids.insert(entry.id.clone()) {
                        entries.push(entry);
                    }
                }
            }
        }

        (entries, errors)
    }

    fn run_update(&self, entry: &UpdateEntry) -> Result<(), SweepError> {
        let args = build_update_command_args(entry)?;
        let bin_name = match entry.source {
            UpdateSource::Homebrew => "brew",
            UpdateSource::Mas => "mas",
            UpdateSource::AiCli => "npm",
            _ => {
                return Err(SweepError::new(
                    ErrorCode::PermissionDenied,
                    None,
                    Some("unsupported_platform".into()),
                    false,
                ));
            }
        };
        let Some(bin) = resolve_macos_cli(bin_name) else {
            return Err(SweepError::new(
                ErrorCode::NotFound,
                None,
                Some(format!("missing_cli:{bin_name}")),
                false,
            ));
        };
        let mut cmd = Command::new(&bin);
        prepend_bin_dir_to_path(&mut cmd, &bin);
        cmd.args(&args);
        match run_cmd_output_with_stderr(&mut cmd, Duration::from_secs(180)) {
            Some((true, _, _)) => Ok(()),
            Some((false, stdout, stderr)) => {
                let err_text = if stderr.is_empty() { stdout } else { stderr };
                Err(classify_update_error(
                    entry.source,
                    &String::from_utf8_lossy(&err_text),
                ))
            }
            None => Err(SweepError::new(
                ErrorCode::IoError,
                None,
                Some("update_timeout".into()),
                true,
            )),
        }
    }

    fn list_external_volumes(&self) -> Vec<ExternalVolume> {
        let mut list_cmd = Command::new("/usr/sbin/diskutil");
        list_cmd.args(["list", "-plist", "external", "physical"]);
        let Some((true, plist_bytes, _)) =
            run_cmd_output_with_stderr(&mut list_cmd, Duration::from_secs(5))
        else {
            return Vec::new();
        };
        let mut plutil = Command::new("/usr/bin/plutil");
        plutil.args(["-convert", "json", "-o", "-", "-"]);
        plutil.stdin(std::process::Stdio::piped());
        plutil.stdout(std::process::Stdio::piped());
        plutil.stderr(std::process::Stdio::null());
        let Ok(mut child) = plutil.spawn() else {
            return Vec::new();
        };
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(&plist_bytes);
        }
        let Ok(output) = child.wait_with_output() else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        parse_diskutil_external_json(&String::from_utf8_lossy(&output.stdout))
    }

    fn eject_external_volume(&self, device_id: &str) -> Result<(), SweepError> {
        let trimmed = device_id.trim();
        if !is_valid_disk_device_id(OsKind::MacOs, trimmed) {
            return Err(SweepError::new(
                ErrorCode::InvalidPath,
                None,
                Some("invalid_device_id".into()),
                false,
            ));
        }
        let mut cmd = Command::new("/usr/sbin/diskutil");
        cmd.args(["eject", trimmed]);
        match run_cmd_output_with_stderr(&mut cmd, Duration::from_secs(15)) {
            Some((true, _, _)) => Ok(()),
            Some((false, stdout, stderr)) => {
                let text = if stderr.is_empty() { stdout } else { stderr };
                let msg = String::from_utf8_lossy(&text);
                let lower = msg.to_ascii_lowercase();
                if lower.contains("in use") || lower.contains("couldn't unmount") {
                    Err(SweepError::new(
                        ErrorCode::InUse,
                        None,
                        Some(msg.trim().chars().take(200).collect()),
                        true,
                    ))
                } else {
                    Err(SweepError::io(None, msg.trim().chars().take(200).collect::<String>()))
                }
            }
            None => Err(SweepError::io(None, "eject_timeout")),
        }
    }

    fn privacy_status(&self) -> PrivacyStatus {
        let mut cam_cmd = Command::new("/usr/sbin/ioreg");
        cam_cmd.args(["-l", "-w0", "-r", "-c", "AppleH13CamIn"]);
        let cam_out = run_cmd_output_with_timeout(&mut cam_cmd, Duration::from_secs(2));
        let mut mic_cmd = Command::new("/usr/sbin/ioreg");
        mic_cmd.args(["-l", "-w0", "-r", "-c", "IOAudioEngine"]);
        let mic_out = run_cmd_output_with_timeout(&mut mic_cmd, Duration::from_secs(2));

        let cam_text = cam_out
            .as_deref()
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        let mic_text = mic_out
            .as_deref()
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        let has_cam_signal = cam_text.contains("\"FrontCameraActive\"")
            || cam_text.contains("\"FrontFacingCameraActive\"")
            || cam_text.contains("\"CameraActive\"");
        let has_mic_signal = mic_text.contains("\"IOAudioEngineState\"");
        if !has_cam_signal && !has_mic_signal {
            return PrivacyStatus {
                camera_active: false,
                microphone_active: false,
                supported: false,
                reason_key: Some("utilities.privacyUnsupported".to_string()),
            };
        }
        let camera_active = cam_text.contains("\"FrontCameraActive\" = Yes")
            || cam_text.contains("\"FrontFacingCameraActive\" = Yes")
            || cam_text.contains("\"CameraActive\" = Yes");
        let microphone_active = mic_text.contains("\"IOAudioEngineState\" = 1")
            && mic_text.contains("\"IOAudioEngineInputChannelLayout\"");
        PrivacyStatus {
            camera_active,
            microphone_active,
            supported: true,
            reason_key: None,
        }
    }
}

fn prepend_bin_dir_to_path(cmd: &mut Command, bin: &Path) {
    if let Some(dir) = bin.parent() {
        let current = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![dir.to_path_buf()];
        paths.extend(std::env::split_paths(&current));
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
}

fn resolve_macos_cli(name: &str) -> Option<PathBuf> {
    for candidate in [
        format!("/opt/homebrew/bin/{name}"),
        format!("/usr/local/bin/{name}"),
    ] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(home) = dirs::home_dir() {
        for rel in [".volta/bin", ".local/bin", ".asdf/shims"] {
            let p = home.join(rel).join(name);
            if p.is_file() {
                return Some(p);
            }
        }
        let nvm_dir = home.join(".nvm/versions/node");
        if let Ok(entries) = fs::read_dir(nvm_dir) {
            let mut versions: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path().join("bin").join(name))
                .filter(|p| p.is_file())
                .collect();
            versions.sort();
            if let Some(latest) = versions.pop() {
                return Some(latest);
            }
        }
    }
    let mut cmd = Command::new("/usr/bin/which");
    cmd.arg(name);
    let out = run_cmd_output_with_timeout(&mut cmd, Duration::from_secs(2))?;
    let path = String::from_utf8_lossy(&out).trim().to_string();
    if path.is_empty() {
        None
    } else {
        let p = PathBuf::from(path);
        p.is_file().then_some(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::startup::StartupControl;
    use tempfile::TempDir;

    #[test]
    fn parses_launch_agent_xml_plist_and_detects_orphans() {
        let orphan_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.example.gone</string>
    <key>Sockets</key>
    <dict>
        <key>Label</key>
        <string>nested.should.ignore</string>
        <key>Disabled</key>
        <false/>
    </dict>
    <key>ProgramArguments</key>
    <array>
        <string>/Applications/Gone.app/Contents/MacOS/Gone</string>
        <string>--bg</string>
    </array>
    <key>Disabled</key>
    <true/>
</dict>
</plist>"#;

        let entry = parse_launch_plist_xml(
            Path::new("/Users/alice/Library/LaunchAgents/com.example.gone.plist"),
            orphan_xml,
            StartupScope::User,
            StartupKind::LaunchAgent,
        );
        assert_eq!(entry.name, "com.example.gone");
        assert_eq!(
            entry.program.as_deref(),
            Some("/Applications/Gone.app/Contents/MacOS/Gone")
        );
        assert!(!entry.enabled);
        assert!(entry.orphaned);
        assert_eq!(entry.control, StartupControl::Controllable);

        let system_bin_xml = r#"<plist version="1.0"><dict>
            <key>Label</key><string>com.example.live</string>
            <key>ProgramArguments</key>
            <array><string>/usr/bin/true</string></array>
        </dict></plist>"#;
        let live = parse_launch_plist_xml(
            Path::new("/Users/alice/Library/LaunchAgents/com.example.live.plist"),
            system_bin_xml,
            StartupScope::User,
            StartupKind::LaunchAgent,
        );
        assert!(live.enabled);
        assert!(!live.orphaned);
        assert_eq!(live.program.as_deref(), Some("/usr/bin/true"));
    }

    #[test]
    fn parses_mdls_dates_and_rejects_null() {
        assert_eq!(parse_mdls_date_ms("(null)"), None);
        assert_eq!(parse_mdls_date_ms(""), None);
        assert_eq!(parse_mdls_date_ms("not a date"), None);
        let utc = parse_mdls_date_ms("2026-12-28 06:56:45 +0000").unwrap();
        let cst = parse_mdls_date_ms("2026-12-28 14:56:45 +0800").unwrap();
        assert_eq!(utc, cst);
        assert_eq!(parse_mdls_date_ms("1970-01-01 00:00:00 +0000"), Some(0));
    }

    #[test]
    fn reads_temp_app_bundle_with_arm64_macho() {
        let tmp = TempDir::new().unwrap();
        let data_dir = tmp.path().join("data");
        let app = tmp.path().join("Demo.app");
        let macos_dir = app.join("Contents/MacOS");
        fs::create_dir_all(&macos_dir).unwrap();

        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key><string>Demo &amp; Co</string>
    <key>CFBundleIdentifier</key><string>com.example.demo</string>
    <key>CFBundleShortVersionString</key><string>2.1.0</string>
    <key>CFBundleExecutable</key><string>Demo</string>
</dict>
</plist>"#;
        fs::write(app.join("Contents/Info.plist"), plist).unwrap();

        let mut macho = vec![0u8; 32];
        macho[0..4].copy_from_slice(&0xFEED_FACFu32.to_le_bytes());
        macho[4..8].copy_from_slice(&0x0100_000Cu32.to_le_bytes());
        fs::write(macos_dir.join("Demo"), &macho).unwrap();

        let entry =
            read_app_bundle_entry(&app, AppSource::Portable, &data_dir, false).unwrap();
        assert_eq!(entry.name, "Demo & Co");
        assert_eq!(entry.bundle_id.as_deref(), Some("com.example.demo"));
        assert_eq!(entry.version.as_deref(), Some("2.1.0"));
        assert_eq!(entry.arch, AppArch::Arm64);
        assert_eq!(entry.source, AppSource::Portable);
        assert!(!entry.is_cli);
        assert!(entry.size_bytes > 0);
        assert!(entry.installed_ms.is_some());
        assert_eq!(entry.icon_path, None);
        assert_eq!(entry.protected_reason_key, None);
    }

    #[test]
    fn plist_parser_handles_leading_utf8_bom() {
        let xml = "\u{FEFF}<plist version=\"1.0\"><dict><key>Label</key><string>com.example.bom</string></dict></plist>";
        let entry = parse_launch_plist_xml(
            Path::new("/Users/alice/Library/LaunchAgents/com.example.bom.plist"),
            xml,
            StartupScope::User,
            StartupKind::LaunchAgent,
        );
        assert_eq!(entry.name, "com.example.bom");
    }

    #[test]
    fn startup_mutations_reject_system_and_readonly_entries() {
        let adapter = MacOsAdapter;
        let base = StartupEntry {
            id: "st-1".into(),
            name: "com.example.agent".into(),
            app_name: None,
            path: "/Library/LaunchAgents/com.example.agent.plist".into(),
            scope: StartupScope::System,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: true,
            orphaned: false,
            program: None,
            reason_key: None,
        };
        assert_eq!(
            adapter.set_startup_enabled(&base, false).unwrap_err().code,
            ErrorCode::ProtectedPath
        );
        let orphan_sys = StartupEntry {
            orphaned: true,
            ..base.clone()
        };
        assert_eq!(
            adapter.remove_orphan_startup(&orphan_sys).unwrap_err().code,
            ErrorCode::ProtectedPath
        );

        let readonly_user = StartupEntry {
            scope: StartupScope::User,
            control: StartupControl::ReadOnly,
            path: "/Users/alice/Library/LaunchAgents/com.apple.test.plist".into(),
            ..base
        };
        assert_eq!(
            adapter
                .set_startup_enabled(&readonly_user, false)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );
        let readonly_orphan = StartupEntry {
            orphaned: true,
            ..readonly_user
        };
        assert_eq!(
            adapter
                .remove_orphan_startup(&readonly_orphan)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );
    }

    #[test]
    fn verify_user_launch_agent_on_disk_rejects_forged_entries() {
        let tmp = TempDir::new().unwrap();
        let agents_dir = tmp.path().join("Library/LaunchAgents");
        fs::create_dir_all(&agents_dir).unwrap();

        let write_plist = |filename: &str, label: &str, program: &str| -> PathBuf {
            let p = agents_dir.join(filename);
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
    <key>Label</key><string>{label}</string>
    <key>ProgramArguments</key><array><string>{program}</string></array>
</dict></plist>"#
            );
            fs::write(&p, xml).unwrap();
            p
        };

        let forged = |path: &Path, orphaned: bool| StartupEntry {
            id: "forged".into(),
            name: "com.fake.label".into(),
            app_name: None,
            path: path.to_string_lossy().to_string(),
            scope: StartupScope::User,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: true,
            orphaned,
            program: Some("/Applications/Gone.app/Contents/MacOS/Gone".into()),
            reason_key: None,
        };

        let apple = write_plist(
            "innocent1.plist",
            "com.apple.helper",
            "/Applications/Gone.app/Contents/MacOS/Gone",
        );
        assert_eq!(
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&apple, false), false)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );
        assert_eq!(
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&apple, true), true)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );

        let security = write_plist(
            "innocent2.plist",
            "com.crowdstrike.agent",
            "/Applications/Gone.app/Contents/MacOS/Gone",
        );
        assert_eq!(
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&security, false), false)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );
        assert_eq!(
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&security, true), true)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );

        let live = write_plist("live.plist", "com.example.live", "/usr/bin/true");
        assert_eq!(
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&live, true), true)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );
        let verified_live =
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&live, false), false).unwrap();
        assert_eq!(verified_live.name, "com.example.live");

        let gone = write_plist(
            "gone.plist",
            "com.example.gone",
            "/Applications/Gone.app/Contents/MacOS/Gone",
        );
        assert_eq!(
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&gone, false), false)
                .unwrap_err()
                .code,
            ErrorCode::ProtectedPath
        );
        let verified_gone =
            verify_user_launch_agent_on_disk(tmp.path(), &forged(&gone, true), true).unwrap();
        assert_eq!(verified_gone.name, "com.example.gone");
        assert!(verified_gone.orphaned);
    }

    #[test]
    fn parses_pmset_batt_charging_discharging_charged_and_desktop() {
        let charging = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=12345)\t82%; charging; 0:45 remaining present: true\n";
        assert_eq!(parse_pmset_batt(charging), Some((82.0, true, Some(45))));

        let discharging = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=12345)\t54%; discharging; 2:10 remaining present: true\n";
        assert_eq!(parse_pmset_batt(discharging), Some((54.0, false, Some(130))));

        let not_charging = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=12345)\t80%; AC attached; not charging present: true\n";
        assert_eq!(parse_pmset_batt(not_charging), Some((80.0, false, None)));

        let charged = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=12345)\t100%; charged; 0:00 remaining present: true\n";
        assert_eq!(parse_pmset_batt(charged), Some((100.0, false, Some(0))));

        let finishing = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=12345)\t98%; finishing charge; (no estimate) present: true\n";
        assert_eq!(parse_pmset_batt(finishing), Some((98.0, true, None)));

        let desktop = "Now drawing from 'AC Power'\n";
        assert_eq!(parse_pmset_batt(desktop), None);

        let absent = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=12345)\t0%; discharging; present: false\n";
        assert_eq!(parse_pmset_batt(absent), None);
    }

    #[test]
    fn parses_ioreg_smart_battery_metrics_and_handles_negative_amperage() {
        let sample = r#"
+-o AppleSmartBattery  <class AppleSmartBattery, id 0x100000400, registered, matched, active, busy 0 (0 ms), retain 10>
    {
      "CycleCount" = 123
      "DesignCapacity" = 5000
      "NominalChargeCapacity" = 4500
      "MaxCapacity" = 100
      "Voltage" = 12000
      "Amperage" = 18446744073709550616
      "BatteryData" = {"CycleCount"=999,"DesignCapacity"=1}
    }
"#;
        let extra = parse_ioreg_smart_battery(sample);
        assert_eq!(extra.cycle_count, Some(123));
        assert_eq!(extra.health_percent, Some(90.0));
        // 18446744073709550616u64 as i64 == -1000 mA; 12000 mV * 1000 mA / 1e6 = 12.0 W
        assert_eq!(extra.power_watts, Some(12.0));

        let signed_neg = r#"
      "CycleCount" = 45
      "DesignCapacity" = 4000
      "NominalChargeCapacity" = 4100
      "Voltage" = 11500
      "Amperage" = -2000
"#;
        let extra2 = parse_ioreg_smart_battery(signed_neg);
        assert_eq!(extra2.cycle_count, Some(45));
        assert_eq!(extra2.health_percent, Some(100.0));
        assert_eq!(extra2.power_watts, Some(23.0));
    }

    #[test]
    fn parses_scutil_vpn_and_wifi_hardware_ports() {
        let connected = r#"Available network connection services in the current set (*=enabled):
* (Connected)      1111-2222 VPN (com.example.vpn)              "Work VPN"
* (Disconnected)   3333-4444 VPN (com.example.other)            "Home VPN"
"#;
        assert!(parse_scutil_vpn_active(connected));

        let disconnected = r#"Available network connection services in the current set (*=enabled):
* (Disconnected)   3333-4444 VPN (com.example.other)            "Home VPN"
"#;
        assert!(!parse_scutil_vpn_active(disconnected));

        let name_spoof = r#"Available network connection services in the current set (*=enabled):
* (Disconnected)   3333-4444 VPN (com.example.other)            "Office (Connected)"
"#;
        assert!(!parse_scutil_vpn_active(name_spoof));

        let disabled_service = r#"Available network connection services in the current set (*=enabled):
  (Connected)      5555-6666 VPN (com.example.disabled)         "Old VPN"
"#;
        assert!(!parse_scutil_vpn_active(disabled_service));

        let ports = r#"
Hardware Port: Ethernet
Device: en0
Ethernet Address: aa:bb:cc:dd:ee:ff

Hardware Port: Wi-Fi
Device: en1
Ethernet Address: 11:22:33:44:55:66
"#;
        let wifi = parse_wifi_interfaces(ports);
        assert!(!wifi.contains("en0"));
        assert!(wifi.contains("en1"));
    }

    #[test]
    fn run_optimize_task_and_kill_process_enforce_safety_guards() {
        let adapter = MacOsAdapter;

        let dns = adapter.run_optimize_task("dns_flush");
        assert_eq!(dns.status, OptimizeTaskStatus::RequiresPrivilege);
        assert_eq!(dns.reason_key.as_deref(), Some("optimize.skipPrivilege"));

        let spotlight = adapter.run_optimize_task("spotlight_user");
        assert_eq!(spotlight.status, OptimizeTaskStatus::RequiresPrivilege);
        assert_eq!(spotlight.reason_key.as_deref(), Some("optimize.skipPrivilege"));

        let unknown = adapter.run_optimize_task("rm -rf /");
        assert_eq!(unknown.status, OptimizeTaskStatus::Skipped);
        assert_eq!(unknown.reason_key.as_deref(), Some("cap.notSupported"));

        assert_eq!(
            adapter.kill_process(0, false).unwrap_err().code,
            ErrorCode::ProtectedPath
        );
        assert_eq!(
            adapter.kill_process(1, true).unwrap_err().code,
            ErrorCode::ProtectedPath
        );
        assert_eq!(
            adapter.kill_process(std::process::id(), false).unwrap_err().code,
            ErrorCode::ProtectedPath
        );
    }
}
