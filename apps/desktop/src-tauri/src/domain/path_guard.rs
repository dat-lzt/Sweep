use crate::domain::error::ErrorCode;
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

pub fn is_whitelisted(whitelist: &[String], path: &str, is_windows: bool) -> bool {
    let target = normalize_path_str(path, is_windows);
    if target.is_empty() {
        return false;
    }
    whitelist.iter().any(|entry| {
        let rule = normalize_path_str(entry, is_windows);
        is_same_or_child(&rule, &target, is_windows)
    })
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
                ] {
                    let p = join_norm(&home, win_priv, true);
                    if is_same_or_child(&p, &target, true) {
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
    if is_whitelisted(&ctx.whitelist, trimmed, ctx.is_windows()) {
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
}
