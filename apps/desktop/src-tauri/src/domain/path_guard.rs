use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::rules::junk::is_sensitive_browser_relpath;
use crate::domain::types::{ModuleId, OsKind};

#[derive(Debug, Clone)]
pub struct PathContext {
    pub os_kind: OsKind,
    pub home_dir: String,
    pub whitelist: Vec<String>,
}

impl PathContext {
    pub fn is_windows(&self) -> bool {
        self.os_kind == OsKind::Windows
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardDecision {
    Allowed,
    Blocked(ErrorCode, String),
}

/// Normalize path separators, strip redundant slashes, resolve `.` and `..`,
/// and lowercase on Windows for case-insensitive boundary comparisons.
pub fn normalize_path_str(raw: &str, is_windows: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let replaced = if is_windows {
        trimmed.replace('/', "\\")
    } else {
        trimmed.replace('\\', "/")
    };

    let sep = if is_windows { '\\' } else { '/' };

    let (prefix, rest) = if is_windows {
        let bytes = replaced.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            let drive = (bytes[0] as char).to_ascii_lowercase();
            let after = replaced[2..].trim_start_matches('\\');
            (format!("{drive}:\\"), after)
        } else if let Some(after) = replaced.strip_prefix("\\\\") {
            ("\\\\".to_string(), after)
        } else {
            (String::new(), replaced.as_str())
        }
    } else if let Some(after) = replaced.strip_prefix('/') {
        ("/".to_string(), after)
    } else {
        (String::new(), replaced.as_str())
    };

    let is_abs = !prefix.is_empty();
    let mut parts: Vec<&str> = Vec::new();
    for seg in rest.split(sep) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if let Some(last) = parts.last() {
                if *last != ".." {
                    parts.pop();
                    continue;
                }
            }
            if !is_abs {
                parts.push("..");
            }
        } else {
            parts.push(seg);
        }
    }

    let mut out = if parts.is_empty() {
        if is_abs {
            prefix
        } else {
            ".".to_string()
        }
    } else {
        let joined = parts.join(if is_windows { "\\" } else { "/" });
        format!("{prefix}{joined}")
    };

    if is_windows {
        out = out.to_ascii_lowercase();
    }

    // Strip trailing separator unless path is root itself ("/" or "c:\")
    if is_windows {
        if out.len() > 3 && out.ends_with('\\') {
            out.pop();
        }
    } else if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }

    out
}

/// Checks whether `target` equals `prefix` or is nested strictly inside `prefix`
/// on a segment boundary (e.g., `/Users/a/foo` does NOT match `/Users/a/foobar`).
pub fn is_same_or_child(prefix_norm: &str, target_norm: &str, is_windows: bool) -> bool {
    if prefix_norm.is_empty() || target_norm.is_empty() {
        return false;
    }
    if target_norm == prefix_norm {
        return true;
    }
    let sep = if is_windows { '\\' } else { '/' };
    if prefix_norm.ends_with(sep) {
        return target_norm.starts_with(prefix_norm);
    }
    if !target_norm.starts_with(prefix_norm) {
        return false;
    }
    target_norm.as_bytes().get(prefix_norm.len()) == Some(&(sep as u8))
}

fn split_root_and_segments(norm: &str, is_windows: bool) -> (&str, Vec<&str>) {
    let sep = if is_windows { '\\' } else { '/' };
    let (root, rest) = if is_windows {
        let bytes = norm.as_bytes();
        if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\'
        {
            (&norm[..3], &norm[3..])
        } else if let Some(after) = norm.strip_prefix("\\\\") {
            (&norm[..2], after)
        } else {
            ("", norm)
        }
    } else if let Some(after) = norm.strip_prefix('/') {
        (&norm[..1], after)
    } else {
        ("", norm)
    };
    let segs = rest.split(sep).filter(|s| !s.is_empty()).collect();
    (root, segs)
}

fn direct_child_segment<'a>(
    base_norm: &str,
    target_norm: &'a str,
    is_windows: bool,
) -> Option<&'a str> {
    if !is_same_or_child(base_norm, target_norm, is_windows) || target_norm == base_norm {
        return None;
    }
    let sep = if is_windows { '\\' } else { '/' };
    let rest = if base_norm.ends_with(sep) {
        &target_norm[base_norm.len()..]
    } else {
        &target_norm[base_norm.len() + 1..]
    };
    rest.split(sep).next().filter(|s| !s.is_empty())
}

fn segment_matches_glob(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    let mut dp = vec![vec![false; txt.len() + 1]; pat.len() + 1];
    dp[0][0] = true;
    for i in 1..=pat.len() {
        if pat[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }
    }
    for i in 1..=pat.len() {
        for j in 1..=txt.len() {
            dp[i][j] = match pat[i - 1] {
                '*' => dp[i - 1][j] || dp[i][j - 1],
                '?' => dp[i - 1][j - 1],
                ch => dp[i - 1][j - 1] && ch == txt[j - 1],
            };
        }
    }
    dp[pat.len()][txt.len()]
}

fn path_matches_glob(pat_segs: &[&str], target_segs: &[&str]) -> bool {
    let m = pat_segs.len();
    let n = target_segs.len();
    let mut dp = vec![vec![false; n + 1]; m + 1];
    dp[0][0] = true;
    for i in 1..=m {
        if pat_segs[i - 1] == "**" {
            dp[i][0] = dp[i - 1][0];
        }
    }
    for i in 1..=m {
        let p = pat_segs[i - 1];
        for j in 1..=n {
            dp[i][j] = if p == "**" {
                dp[i - 1][j] || dp[i][j - 1]
            } else {
                dp[i - 1][j - 1] && segment_matches_glob(p, target_segs[j - 1])
            };
        }
    }
    (0..=n).any(|j| dp[m][j])
}

fn is_tilde_path(trimmed: &str, is_windows: bool) -> bool {
    trimmed == "~"
        || trimmed.starts_with("~/")
        || (is_windows && trimmed.starts_with("~\\"))
}

pub fn expand_tilde(raw: &str, home_dir: &str, is_windows: bool) -> String {
    let trimmed = raw.trim();
    let home = home_dir.trim();
    if home.is_empty() {
        return raw.to_string();
    }
    if trimmed == "~" {
        return home.to_string();
    }
    let rest = if let Some(r) = trimmed.strip_prefix("~/") {
        Some(r)
    } else if is_windows {
        trimmed.strip_prefix("~\\")
    } else {
        None
    };
    let Some(rest) = rest else {
        return raw.to_string();
    };
    let sep = if is_windows { '\\' } else { '/' };
    let home_clean = home.trim_end_matches(['/', '\\']);
    let rest_clean = rest.trim_start_matches(['/', '\\']);
    if rest_clean.is_empty() {
        if home_clean.is_empty() {
            sep.to_string()
        } else {
            home.to_string()
        }
    } else if home_clean.is_empty() {
        format!("{sep}{rest_clean}")
    } else {
        format!("{home_clean}{sep}{rest_clean}")
    }
}

pub fn validate_whitelist_pattern(raw: &str, is_windows: bool) -> Result<String, SweepError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SweepError::invalid_path(None, "empty whitelist path"));
    }
    let normalized = normalize_path_str(trimmed, is_windows);
    if normalized.is_empty() {
        return Err(SweepError::invalid_path(None, "empty whitelist path"));
    }
    let (_root, mut segs) = split_root_and_segments(&normalized, is_windows);
    if segs.first() == Some(&"~") {
        segs.remove(0);
    }
    let all_wild = segs
        .iter()
        .all(|seg| seg.chars().all(|c| c == '*' || c == '?'));
    if segs.is_empty() || all_wild {
        return Err(SweepError::new(
            ErrorCode::SettingsInvalid,
            None,
            Some("wildcard_too_broad".to_string()),
            false,
        ));
    }
    Ok(normalized)
}

pub fn is_whitelisted(whitelist: &[String], path: &str, is_windows: bool) -> bool {
    is_whitelisted_with_home(whitelist, path, "", is_windows)
}

pub fn is_whitelisted_with_home(
    whitelist: &[String],
    path: &str,
    home_dir: &str,
    is_windows: bool,
) -> bool {
    let target = normalize_path_str(path, is_windows);
    if target.is_empty() {
        return false;
    }
    let (target_root, target_segs) = split_root_and_segments(&target, is_windows);
    whitelist.iter().any(|entry| {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            return false;
        }
        if is_tilde_path(trimmed, is_windows)
            && (home_dir.trim().is_empty()
                || validate_whitelist_pattern(trimmed, is_windows).is_err())
        {
            return false;
        }
        let expanded = expand_tilde(trimmed, home_dir, is_windows);
        let rule = normalize_path_str(&expanded, is_windows);
        if rule.is_empty() {
            return false;
        }
        if rule.contains('*') || rule.contains('?') {
            let Ok(valid) = validate_whitelist_pattern(&expanded, is_windows) else {
                return false;
            };
            let (pat_root, pat_segs) = split_root_and_segments(&valid, is_windows);
            if pat_root != target_root {
                return false;
            }
            path_matches_glob(&pat_segs, &target_segs)
        } else {
            is_same_or_child(&rule, &target, is_windows)
        }
    })
}

pub fn is_cloud_sync_path(ctx: &PathContext, path: &str) -> bool {
    let is_win = ctx.is_windows();
    let home = normalize_path_str(&ctx.home_dir, is_win);
    if home.is_empty() {
        return false;
    }
    let target = normalize_path_str(path, is_win);
    if target.is_empty() {
        return false;
    }
    match ctx.os_kind {
        OsKind::MacOs => {
            for sub in ["Library/Mobile Documents", "Dropbox", "Library/CloudStorage"] {
                let p = join_norm(&home, sub, false);
                if is_same_or_child(&p, &target, false) {
                    return true;
                }
            }
            false
        }
        OsKind::Windows => {
            for sub in ["Dropbox", "Google Drive", "Box"] {
                let p = join_norm(&home, sub, true);
                if is_same_or_child(&p, &target, true) {
                    return true;
                }
            }
            if let Some(seg) = direct_child_segment(&home, &target, true) {
                if seg == "onedrive" || seg.starts_with("onedrive - ") {
                    return true;
                }
            }
            false
        }
        OsKind::Linux => {
            let p = join_norm(&home, "Dropbox", false);
            is_same_or_child(&p, &target, false)
        }
    }
}

fn join_norm(base: &str, sub: &str, is_windows: bool) -> String {
    let sep = if is_windows { '\\' } else { '/' };
    normalize_path_str(&format!("{base}{sep}{sub}"), is_windows)
}

pub fn is_protected_path(ctx: &PathContext, path: &str, module: ModuleId) -> bool {
    let is_win = ctx.is_windows();
    let target = normalize_path_str(path, is_win);
    if target.is_empty() {
        return true;
    }

    // Filesystem roots
    if !is_win && target == "/" {
        return true;
    }
    if is_win {
        let bytes = target.as_bytes();
        if bytes.len() == 3 && bytes[1] == b':' && bytes[2] == b'\\' {
            return true;
        }
        if target == "\\\\" {
            return true;
        }
    }

    let home = normalize_path_str(&ctx.home_dir, is_win);
    if !home.is_empty() {
        // Home directory itself
        if target == home {
            return true;
        }

        // Sensitive user credential directories (always protected)
        for cred in [".ssh", ".gnupg", ".aws", ".kube"] {
            let p = join_norm(&home, cred, is_win);
            if is_same_or_child(&p, &target, is_win) {
                return true;
            }
        }

        // Top-level personal folders themselves cannot be deleted wholesale
        for personal in ["Desktop", "Documents", "Pictures", "Downloads", "Music", "Movies", "Videos"] {
            let p = join_norm(&home, personal, is_win);
            if target == p {
                return true;
            }
            // Junk/Trash rules must never target personal user folders directly
            if matches!(module, ModuleId::Junk | ModuleId::Trash) && is_same_or_child(&p, &target, is_win) {
                return true;
            }
        }
    }

    // Browser sensitive data files/directories (always protected in all modules)
    if is_sensitive_browser_relpath(&target) {
        return true;
    }

    match ctx.os_kind {
        OsKind::MacOs | OsKind::Linux => {
            for sys_root in ["/System", "/usr", "/bin", "/sbin", "/lib", "/etc", "/var/db"] {
                let p = normalize_path_str(sys_root, false);
                if is_same_or_child(&p, &target, false) {
                    return true;
                }
            }
            let sys_keychains = normalize_path_str("/Library/Keychains", false);
            if is_same_or_child(&sys_keychains, &target, false) {
                return true;
            }
            if !home.is_empty() {
                for user_priv in [
                    "Library/Keychains",
                    "Library/Mail",
                    "Library/Messages",
                    "Library/Photos",
                    "Library/Contacts",
                    "Library/Calendars",
                    "Library/Safari/Bookmarks.plist",
                    "Library/Safari/History.db",
                ] {
                    let p = join_norm(&home, user_priv, false);
                    if is_same_or_child(&p, &target, false) {
                        return true;
                    }
                }
                if ctx.os_kind == OsKind::MacOs {
                    for mac_priv in [
                        "Library/IntelligencePlatform",
                        "Library/Passwords",
                        "Library/Application Support/com.apple.TCC",
                        "Library/Accounts",
                        "Library/Cookies",
                    ] {
                        let p = join_norm(&home, mac_priv, false);
                        if is_same_or_child(&p, &target, false) {
                            return true;
                        }
                    }
                    let group_containers = join_norm(&home, "Library/Group Containers", false);
                    if let Some(seg) = direct_child_segment(&group_containers, &target, false) {
                        let seg_lower = seg.to_ascii_lowercase();
                        if seg_lower.starts_with("group.com.apple.siri") {
                            return true;
                        }
                    }
                }
            }
        }
        OsKind::Windows => {
            let win_root = normalize_path_str("C:\\Windows", true);
            if is_same_or_child(&win_root, &target, true) {
                return true;
            }
            // Program Files protected except explicit Uninstall items
            if module != ModuleId::Uninstall {
                for pf in ["C:\\Program Files", "C:\\Program Files (x86)"] {
                    let p = normalize_path_str(pf, true);
                    if is_same_or_child(&p, &target, true) {
                        return true;
                    }
                }
            }
            if !home.is_empty() {
                for win_priv in [
                    "AppData\\Local\\Microsoft\\Credentials",
                    "AppData\\Roaming\\Microsoft\\Credentials",
                    "AppData\\Roaming\\Microsoft\\Protect",
                    "AppData\\Roaming\\Microsoft\\Crypto",
                    "AppData\\Local\\Microsoft\\Vault",
                ] {
                    let p = join_norm(&home, win_priv, true);
                    if is_same_or_child(&p, &target, true) {
                        return true;
                    }
                }
                let packages = join_norm(&home, "AppData\\Local\\Packages", true);
                if let Some(seg) = direct_child_segment(&packages, &target, true) {
                    if seg.starts_with("microsoft.windows.cloudexperiencehost") {
                        return true;
                    }
                }
            }
        }
    }

    false
}

pub fn check_path(
    ctx: &PathContext,
    path: &str,
    module: ModuleId,
    is_symlink: bool,
    target_exists: bool,
) -> GuardDecision {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return GuardDecision::Blocked(ErrorCode::InvalidPath, "empty path".to_string());
    }
    if is_protected_path(ctx, trimmed, module) {
        return GuardDecision::Blocked(ErrorCode::ProtectedPath, trimmed.to_string());
    }
    if is_whitelisted_with_home(&ctx.whitelist, trimmed, &ctx.home_dir, ctx.is_windows()) {
        return GuardDecision::Blocked(ErrorCode::WhitelistedPath, trimmed.to_string());
    }
    // Outside Hygiene, reject symlinks so deletion never follows links into external dirs.
    // Inside Hygiene, broken symlinks are explicitly allowed (and unlinked with remove_file).
    if is_symlink && !(module == ModuleId::Hygiene && !target_exists) {
        return GuardDecision::Blocked(ErrorCode::SymlinkBlocked, trimmed.to_string());
    }
    GuardDecision::Allowed
}

pub fn protected_summary(os_kind: OsKind) -> Vec<String> {
    match os_kind {
        OsKind::MacOs => vec![
            "/System, /usr, /bin, /sbin, /lib, /etc, /var/db".into(),
            "~/, ~/.ssh, ~/.gnupg, ~/.aws, ~/.kube".into(),
            "~/Library/Keychains, Mail, Messages, Photos, Contacts".into(),
            "Browser Bookmarks, Cookies, Login Data, History, key4.db, logins.json".into(),
        ],
        OsKind::Windows => vec![
            "C:\\Windows, Program Files (except explicit uninstall)".into(),
            "%USERPROFILE%, .ssh, .gnupg, .aws, .kube".into(),
            "Microsoft\\Credentials, Microsoft\\Protect".into(),
            "Browser Bookmarks, Cookies, Login Data, History, key4.db, logins.json".into(),
        ],
        OsKind::Linux => vec![
            "/System, /usr, /bin, /sbin, /lib, /etc, /var/db".into(),
            "~/, ~/.ssh, ~/.gnupg, ~/.aws, ~/.kube".into(),
            "Browser Bookmarks, Cookies, Login Data, History, key4.db, logins.json".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac_ctx() -> PathContext {
        PathContext {
            os_kind: OsKind::MacOs,
            home_dir: "/Users/alice".to_string(),
            whitelist: vec!["/Users/alice/Projects/keep".to_string()],
        }
    }

    fn win_ctx() -> PathContext {
        PathContext {
            os_kind: OsKind::Windows,
            home_dir: "C:\\Users\\Alice".to_string(),
            whitelist: vec!["C:\\Users\\Alice\\Work\\keep".to_string()],
        }
    }

    #[test]
    fn blocks_system_and_home_and_credentials_macos() {
        let ctx = mac_ctx();
        for p in [
            "/",
            "/System/Library/CoreServices",
            "/usr/local/bin/foo",
            "/Library/Keychains/System.keychain",
            "/Users/alice",
            "/Users/alice/.ssh/id_rsa",
            "/Users/alice/.gnupg/pubring.kbx",
            "/Users/alice/.aws/credentials",
            "/Users/alice/.kube/config",
            "/Users/alice/Library/Keychains/login.keychain-db",
            "/Users/alice/Library/Mail/V10",
            "/Users/alice/Library/Messages/chat.db",
            "/Users/alice/Desktop",
            "/Users/alice/Documents",
        ] {
            assert!(is_protected_path(&ctx, p, ModuleId::Junk), "should protect {p}");
        }
    }

    #[test]
    fn blocks_personal_dirs_in_junk_but_allows_subfiles_in_large() {
        let ctx = mac_ctx();
        let file = "/Users/alice/Downloads/movie.iso";
        assert!(is_protected_path(&ctx, file, ModuleId::Junk));
        assert!(!is_protected_path(&ctx, file, ModuleId::Large));
        assert!(is_protected_path(&ctx, "/Users/alice/Downloads", ModuleId::Large));
    }

    #[test]
    fn segment_boundary_prevents_prefix_false_positive() {
        let ctx = mac_ctx();
        assert!(is_whitelisted(&ctx.whitelist, "/Users/alice/Projects/keep", false));
        assert!(is_whitelisted(
            &ctx.whitelist,
            "/Users/alice/Projects/keep/node_modules",
            false
        ));
        assert!(!is_whitelisted(
            &ctx.whitelist,
            "/Users/alice/Projects/keep-other/node_modules",
            false
        ));
    }

    #[test]
    fn windows_case_insensitive_and_program_files_rule() {
        let ctx = win_ctx();
        assert!(is_protected_path(&ctx, "c:\\windows\\system32\\kernel32.dll", ModuleId::Junk));
        assert!(is_protected_path(
            &ctx,
            "C:\\Program Files\\MyApp\\app.exe",
            ModuleId::Junk
        ));
        assert!(!is_protected_path(
            &ctx,
            "C:\\Program Files\\MyApp",
            ModuleId::Uninstall
        ));
        assert!(is_protected_path(
            &ctx,
            "c:\\users\\alice\\appdata\\local\\microsoft\\credentials\\cred",
            ModuleId::Junk
        ));
        assert!(is_whitelisted(
            &ctx.whitelist,
            "c:/users/alice/work/keep/sub",
            true
        ));
    }

    #[test]
    fn normalizes_parent_traversal() {
        let norm = normalize_path_str("/Users/alice/Library/Caches/../../.ssh/id_rsa", false);
        assert_eq!(norm, "/Users/alice/.ssh/id_rsa");
        assert!(is_protected_path(
            &mac_ctx(),
            "/Users/alice/Library/Caches/../../.ssh/id_rsa",
            ModuleId::Junk
        ));
    }

    #[test]
    fn blocks_browser_sensitive_files_everywhere() {
        let ctx = mac_ctx();
        for p in [
            "/Users/alice/Library/Application Support/Google/Chrome/Default/Bookmarks",
            "/Users/alice/Library/Application Support/Google/Chrome/Default/Cookies",
            "/Users/alice/Library/Application Support/Google/Chrome/Default/Login Data",
            "/Users/alice/Library/Application Support/Google/Chrome/Default/History",
            "/Users/alice/Library/Application Support/Firefox/Profiles/abc/key4.db",
            "/Users/alice/Library/Application Support/Firefox/Profiles/abc/logins.json",
        ] {
            assert_eq!(
                check_path(&ctx, p, ModuleId::Junk, false, true),
                GuardDecision::Blocked(ErrorCode::ProtectedPath, p.to_string())
            );
            assert_eq!(
                check_path(&ctx, p, ModuleId::Large, false, true),
                GuardDecision::Blocked(ErrorCode::ProtectedPath, p.to_string())
            );
        }
    }

    #[test]
    fn symlink_policy_allows_only_broken_symlinks_in_hygiene() {
        let ctx = mac_ctx();
        let cache_link = "/Users/alice/Library/Caches/link";
        let dl_link = "/Users/alice/Downloads/link";
        assert_eq!(
            check_path(&ctx, cache_link, ModuleId::Junk, true, true),
            GuardDecision::Blocked(ErrorCode::SymlinkBlocked, cache_link.to_string())
        );
        assert_eq!(
            check_path(&ctx, dl_link, ModuleId::Large, true, true),
            GuardDecision::Blocked(ErrorCode::SymlinkBlocked, dl_link.to_string())
        );
        assert_eq!(
            check_path(&ctx, dl_link, ModuleId::Hygiene, true, true),
            GuardDecision::Blocked(ErrorCode::SymlinkBlocked, dl_link.to_string())
        );
        assert_eq!(
            check_path(&ctx, dl_link, ModuleId::Hygiene, true, false),
            GuardDecision::Allowed
        );
    }

    #[test]
    fn validate_whitelist_pattern_rejects_too_broad_and_accepts_scoped() {
        for bad_unix in ["*", "**", "/*", "/*/*", "/*/?", "/", ""] {
            let err = validate_whitelist_pattern(bad_unix, false).unwrap_err();
            let expected = if bad_unix.is_empty() {
                ErrorCode::InvalidPath
            } else {
                ErrorCode::SettingsInvalid
            };
            assert_eq!(err.code, expected, "unix pattern {bad_unix:?}");
        }
        for bad_win in ["C:\\*", "C:\\**", "C:\\", ""] {
            let err = validate_whitelist_pattern(bad_win, true).unwrap_err();
            let expected = if bad_win.is_empty() {
                ErrorCode::InvalidPath
            } else {
                ErrorCode::SettingsInvalid
            };
            assert_eq!(err.code, expected, "win pattern {bad_win:?}");
        }
        assert_eq!(
            validate_whitelist_pattern("  /Users/alice/Projects/*/target/ ", false).unwrap(),
            "/Users/alice/Projects/*/target"
        );
        assert_eq!(
            validate_whitelist_pattern("/Users/alice/Work/**/fixtures", false).unwrap(),
            "/Users/alice/Work/**/fixtures"
        );
        assert_eq!(
            validate_whitelist_pattern("C:\\Users\\Alice\\Work\\*\\build", true).unwrap(),
            "c:\\users\\alice\\work\\*\\build"
        );
    }

    #[test]
    fn wildcard_whitelist_matches_globs_safely() {
        let unix_rules = vec![
            "*".to_string(),
            "/*".to_string(),
            "/Users/alice/Projects/*/target".to_string(),
            "/Users/alice/Work/**/fixtures".to_string(),
            "/Users/alice/Apps/app?".to_string(),
        ];
        // Defensively ignore bare/too-broad wildcards
        assert!(!is_whitelisted(&unix_rules, "/Users/alice/Downloads/movie.iso", false));
        // `*` matches a single segment and descendants under the matched directory
        assert!(is_whitelisted(
            &unix_rules,
            "/Users/alice/Projects/sweep/target",
            false
        ));
        assert!(is_whitelisted(
            &unix_rules,
            "/Users/alice/Projects/sweep/target/debug/bin",
            false
        ));
        assert!(is_whitelisted(
            &unix_rules,
            "/Users/alice/Projects/[id]/target/cache",
            false
        ));
        assert!(!is_whitelisted(
            &unix_rules,
            "/Users/alice/Projects/a/b/target",
            false
        ));
        assert!(!is_whitelisted(
            &unix_rules,
            "/Users/alice/Projects/sweep/target2",
            false
        ));
        // `**` matches 0+ segments
        assert!(is_whitelisted(
            &unix_rules,
            "/Users/alice/Work/fixtures",
            false
        ));
        assert!(is_whitelisted(
            &unix_rules,
            "/Users/alice/Work/a/b/fixtures/sample.json",
            false
        ));
        assert!(!is_whitelisted(
            &unix_rules,
            "/Users/alice/Work/a/b/fixtures-other",
            false
        ));
        // `?` matches exactly one char
        assert!(is_whitelisted(&unix_rules, "/Users/alice/Apps/app1/cache", false));
        assert!(!is_whitelisted(&unix_rules, "/Users/alice/Apps/app12/cache", false));
        // Root mismatch (absolute vs relative)
        assert!(!is_whitelisted(&unix_rules, "Users/alice/Work/fixtures", false));
        // Normalizes `..` traversal before matching
        assert!(is_whitelisted(
            &unix_rules,
            "/Users/alice/Projects/foo/../bar/target/tmp",
            false
        ));

        // Windows drive boundary isolation
        let win_rules = vec!["C:\\Users\\Alice\\Work\\*\\build".to_string()];
        assert!(is_whitelisted(
            &win_rules,
            "c:/users/alice/work/app/build/out",
            true
        ));
        assert!(!is_whitelisted(
            &win_rules,
            "D:\\Users\\Alice\\Work\\app\\build\\out",
            true
        ));
    }

    #[test]
    fn cloud_sync_path_detection_macos_windows_linux() {
        let mac = mac_ctx();
        for p in [
            "/Users/alice/Library/Mobile Documents",
            "/Users/alice/Library/Mobile Documents/com~apple~CloudDocs/doc.pdf",
            "/Users/alice/Dropbox",
            "/Users/alice/Dropbox/notes.md",
            "/Users/alice/Library/CloudStorage",
            "/Users/alice/Library/CloudStorage/OneDrive-Personal/file",
            "/Users/alice/Library/CloudStorage/GoogleDrive-alice@example.com/file",
        ] {
            assert!(is_cloud_sync_path(&mac, p), "mac should detect cloud sync: {p}");
        }
        for p in [
            "/Users/alice/Projects/dropbox-clone",
            "/Users/alice/Dropbox-backup",
            "/Users/alice/onedrive-notes",
        ] {
            assert!(!is_cloud_sync_path(&mac, p), "mac should not detect: {p}");
        }

        let win = win_ctx();
        for p in [
            "C:\\Users\\Alice\\Dropbox\\a.txt",
            "c:\\users\\alice\\onedrive",
            "C:\\Users\\Alice\\OneDrive\\docs\\a.txt",
            "C:\\Users\\Alice\\OneDrive - Corp\\docs\\b.txt",
            "C:\\Users\\Alice\\Google Drive\\sheet",
            "C:\\Users\\Alice\\Box\\archive.zip",
        ] {
            assert!(is_cloud_sync_path(&win, p), "win should detect cloud sync: {p}");
        }
        for p in [
            "C:\\Users\\Alice\\Projects\\dropbox-clone",
            "C:\\Users\\Alice\\onedrive-notes",
            "C:\\Users\\Alice\\Boxed",
        ] {
            assert!(!is_cloud_sync_path(&win, p), "win should not detect: {p}");
        }

        let linux = PathContext {
            os_kind: OsKind::Linux,
            home_dir: "/home/alice".to_string(),
            whitelist: Vec::new(),
        };
        assert!(is_cloud_sync_path(&linux, "/home/alice/Dropbox/file"));
        assert!(!is_cloud_sync_path(
            &linux,
            "/home/alice/Library/CloudStorage/OneDrive-Personal"
        ));

        let empty_home = PathContext {
            os_kind: OsKind::MacOs,
            home_dir: String::new(),
            whitelist: Vec::new(),
        };
        assert!(!is_cloud_sync_path(&empty_home, "/Users/alice/Dropbox/file"));
    }

    #[test]
    fn protects_extended_macos_and_windows_privacy_paths_and_allows_brackets() {
        let mac = mac_ctx();
        for p in [
            "/Users/alice/Library/IntelligencePlatform/data",
            "/Users/alice/Library/Passwords/db",
            "/Users/alice/Library/Application Support/com.apple.TCC/TCC.db",
            "/Users/alice/Library/Accounts/Accounts4.sqlite",
            "/Users/alice/Library/Cookies/Cookies.binarycookies",
            "/Users/alice/Library/Group Containers/group.com.apple.siri/data",
            "/Users/alice/Library/Group Containers/group.com.apple.siri.shortcuts/db",
            "/Users/alice/Library/Group Containers/group.com.apple.SiriTTSTrainingAgent/x",
        ] {
            assert!(
                is_protected_path(&mac, p, ModuleId::Junk),
                "mac should protect {p}"
            );
        }
        assert!(!is_protected_path(
            &mac,
            "/Users/alice/Library/Group Containers/group.com.example.foo/cache",
            ModuleId::Junk
        ));
        assert!(!is_protected_path(
            &mac,
            "/Users/alice/Projects/[id]/cache",
            ModuleId::Dev
        ));
        assert_eq!(
            check_path(&mac, "/Users/alice/Projects/[id]/cache", ModuleId::Dev, false, true),
            GuardDecision::Allowed
        );

        let win = win_ctx();
        for p in [
            "C:\\Users\\Alice\\AppData\\Roaming\\Microsoft\\Crypto\\RSA",
            "C:\\Users\\Alice\\AppData\\Local\\Microsoft\\Vault\\entry",
            "C:\\Users\\Alice\\AppData\\Local\\Packages\\Microsoft.Windows.CloudExperienceHost_cw5n1h2txyewy\\Settings",
        ] {
            assert!(
                is_protected_path(&win, p, ModuleId::Junk),
                "win should protect {p}"
            );
        }
        assert!(!is_protected_path(
            &win,
            "C:\\Users\\Alice\\AppData\\Local\\Packages\\SomeOther.App_123\\LocalCache",
            ModuleId::Junk
        ));
    }

    #[test]
    fn tilde_whitelist_validation_and_matching_with_home() {
        // Valid scoped tilde patterns
        assert_eq!(
            validate_whitelist_pattern("~/Projects/*/target", false).unwrap(),
            "~/Projects/*/target"
        );
        assert_eq!(
            validate_whitelist_pattern("~\\Work\\*\\build", true).unwrap(),
            "~\\work\\*\\build"
        );

        // Too-broad tilde patterns must be rejected as SettingsInvalid / wildcard_too_broad
        for bad_unix in ["~", "~/", "~/*", "~/**", "~/*/*"] {
            let err = validate_whitelist_pattern(bad_unix, false).unwrap_err();
            assert_eq!(err.code, ErrorCode::SettingsInvalid, "unix {bad_unix:?}");
            assert_eq!(
                err.detail.as_deref(),
                Some("wildcard_too_broad"),
                "unix {bad_unix:?}"
            );
        }
        for bad_win in ["~", "~\\", "~\\*", "~\\**"] {
            let err = validate_whitelist_pattern(bad_win, true).unwrap_err();
            assert_eq!(err.code, ErrorCode::SettingsInvalid, "win {bad_win:?}");
            assert_eq!(
                err.detail.as_deref(),
                Some("wildcard_too_broad"),
                "win {bad_win:?}"
            );
        }

        // check_path expands leading ~/ against ctx.home_dir and blocks hand-edited broad ~/*
        let mac = PathContext {
            os_kind: OsKind::MacOs,
            home_dir: "/Users/alice".to_string(),
            whitelist: vec!["~/Projects/*/target".to_string(), "~/*".to_string()],
        };
        assert_eq!(
            check_path(
                &mac,
                "/Users/alice/Projects/app/target",
                ModuleId::Dev,
                false,
                true
            ),
            GuardDecision::Blocked(
                ErrorCode::WhitelistedPath,
                "/Users/alice/Projects/app/target".to_string()
            )
        );
        assert_eq!(
            check_path(
                &mac,
                "/Users/alice/Downloads/movie.iso",
                ModuleId::Large,
                false,
                true
            ),
            GuardDecision::Allowed
        );

        // Windows ~\ expansion and matching
        let win = PathContext {
            os_kind: OsKind::Windows,
            home_dir: "C:\\Users\\Alice".to_string(),
            whitelist: vec!["~\\Work\\*\\build".to_string()],
        };
        assert_eq!(
            check_path(
                &win,
                "C:\\Users\\Alice\\Work\\proj\\build",
                ModuleId::Dev,
                false,
                true
            ),
            GuardDecision::Blocked(
                ErrorCode::WhitelistedPath,
                "C:\\Users\\Alice\\Work\\proj\\build".to_string()
            )
        );
    }
}
