use crate::domain::types::MatchConfidence;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub bundle_id: Option<String>,
    pub install_path: String,
    pub version: Option<String>,
}

const GENERIC_TOKENS: &[&str] = &[
    "app",
    "com",
    "org",
    "net",
    "io",
    "mac",
    "macos",
    "win",
    "windows",
    "desktop",
    "client",
    "helper",
    "updater",
    "service",
    "inc",
    "llc",
    "ltd",
    "the",
    "data",
    "cache",
    "system",
    "apple",
    "microsoft",
    "google",
];

pub const ORPHAN_MIN_IDLE_DAYS: u64 = 7;

const THIRD_PARTY_BUNDLE_PREFIXES: &[&str] = &[
    "com", "org", "net", "io", "app", "dev", "co", "me", "ai", "cn", "jp", "de", "uk", "fr", "us",
    "tv", "cc", "so", "gg", "sh", "notion", "ru", "nl", "se", "ch", "eu", "edu", "gov", "biz",
    "info", "xyz", "pro", "tech", "studio", "cloud", "software", "systems", "design", "labs",
    "tools", "work", "life", "one", "page", "site", "online", "space", "im", "to", "ly", "fm",
    "it", "es", "pl", "cz", "fi", "no", "dk", "au", "ca", "br", "kr", "tw", "hk", "sg", "in",
];

const PROTECTED_ORPHAN_NAMES: &[&str] = &[
    "apple",
    "google",
    "microsoft",
    "mozilla",
    "adobe",
    "jetbrains",
    "oracle",
    "python",
    "node",
    "nodejs",
    "homebrew",
    "crashreporter",
    "addressbook",
    "callhistorydb",
    "callhistorytransactions",
    "cloudkit",
    "clouddocs",
    "coreimage",
    "dock",
    "fileprovider",
    "icdd",
    "knowledge",
    "mobilesync",
    "syncservices",
    "cef",
    "chromium",
    "electron",
    "steam",
    "unity",
    "discord",
    "lark",
    "larkshell",
    "feishu",
    "tencent",
    "wechat",
    "alipay",
    "bytedance",
    "anthropic",
    "openai",
    "cursor",
    "claude",
    "codex",
    "gemini",
    "antigravity",
    "zed",
    "raycast",
    "1password",
    "obsidian",
    "notion",
    "figma",
    "slack",
    "spotify",
    "vlc",
    "docker",
    "kubernetes",
    "aws",
    "gcloud",
    "terraform",
    "config",
    "caches",
    "logs",
    "tmp",
    "temp",
    "default",
    "shared",
    "system",
    "common",
    "data",
    "packages",
    "programs",
    "windows",
    "inetcache",
    "diagnostics",
    "byhost",
    "loginwindow",
    "contextstoreagent",
    "animoji",
    "assistant",
    "biome",
    "callservicesd",
    "controlcenter",
    "differentialprivacy",
    "faceid",
    "facetime",
    "homekit",
    "icloud",
    "itunes",
    "mail",
    "messages",
    "music",
    "notes",
    "photos",
    "podcasts",
    "reminders",
    "safari",
    "siri",
    "spotlight",
    "wallet",
    "weather",
    "windowserver",
    "pnpm",
    "yarn",
    "npm",
    "cargo",
    "rustup",
    "uv",
    "mise",
    "pip",
    "go",
    "gradle",
    "maven",
    "xcode",
    "swiftpm",
    "coresimulator",
    "playwright",
    "puccinialin",
    // macOS private daemons / shared SDKs / generic library dirs
    "identityservicesd",
    "locationaccessstored",
    "networkserviceproxy",
    "videosubscriptionsd",
    "intelligenceflow",
    "categories",
    "sesstorage",
    "gnpdatastore",
    "diskimages",
    "cloudkitsyncdata",
    "bugsnag",
    "sentry",
    "crashlytics",
    "themes",
    "desktop",
    "turborepo",
    "gitkrakencli",
    "bravesoftware",
    "chromium",
    "vivaldi",
    "premiumsoft cybertech",
    "premiumsoftcybertech",
    // Known alias IDs (e.g. Feishu / Lark)
    "com.bytedance.macos.feishu",
    "com.bytedance.macos.feishu.launch-helper",
    // Windows shared / OS dirs
    "connecteddevicesplatform",
    "d3dscache",
    "package cache",
    "publishers",
    "virtualstore",
    "placeholdertilelogofolder",
    "peerdistrepub",
    "squirreltemp",
    "fontconfig",
    "nvidia",
    "amd",
    "intel",
];

fn normalize_token(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn strip_residual_suffix(name: &str) -> (&str, Option<&'static str>) {
    let trimmed = name.trim();
    for (suffix, tag) in [(".savedstate", "savedState"), (".plist", "plist")] {
        let bytes = trimmed.as_bytes();
        let sbytes = suffix.as_bytes();
        if bytes.len() > sbytes.len()
            && bytes[bytes.len() - sbytes.len()..].eq_ignore_ascii_case(sbytes)
        {
            return (&trimmed[..bytes.len() - sbytes.len()], Some(tag));
        }
    }
    (trimmed, None)
}

pub fn is_third_party_bundle_id(candidate: &str) -> bool {
    let lower = candidate.trim().to_ascii_lowercase();
    if lower.is_empty()
        || lower.starts_with("com.apple.")
        || lower.starts_with("group.")
        || lower.starts_with("apple.")
        || lower.starts_with("system.")
        || lower.starts_with("com.microsoft.windows.")
    {
        return false;
    }
    let parts: Vec<&str> = lower.split('.').collect();
    if parts.len() < 3 {
        // Allow well-known 2-segment IDs only if prefix is a known TLD/prefix AND both segments valid.
        if parts.len() != 2 {
            return false;
        }
    }
    if !THIRD_PARTY_BUNDLE_PREFIXES.contains(&parts[0]) {
        return false;
    }
    parts.iter().all(|seg| {
        !seg.is_empty()
            && seg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

pub fn is_protected_orphan_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.len() < 4
        || lower.starts_with('.')
        || lower.starts_with("com.apple.")
        || lower.starts_with("group.")
        || lower.starts_with("apple.")
        || lower.starts_with("system.")
    {
        return true;
    }
    if PROTECTED_ORPHAN_NAMES.contains(&lower.as_str())
        || GENERIC_TOKENS.contains(&lower.as_str())
    {
        return true;
    }
    let norm = normalize_token(&lower);
    if norm.len() < 4 || PROTECTED_ORPHAN_NAMES.contains(&norm.as_str()) {
        return true;
    }
    // Avoid deleting ambiguous macOS daemon / CLI / MCP / user library / sync-store dirs.
    norm.ends_with("library")
        || norm.ends_with("datastore")
        || norm.ends_with("syncdata")
        || norm.ends_with("servicesd")
        || norm.ends_with("stored")
        || norm.ends_with("proxy")
        || norm.ends_with("mcp")
        || norm.ends_with("cli")
}

fn vendor_prefix_two_segments(bundle_id: &str) -> Option<String> {
    let lower = bundle_id.trim().to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('.').collect();
    if parts.len() >= 3 && THIRD_PARTY_BUNDLE_PREFIXES.contains(&parts[0]) {
        Some(format!("{}.{}", parts[0], parts[1]))
    } else {
        None
    }
}

fn matches_installed_app_for_orphan(app: &InstalledApp, base_name: &str) -> bool {
    if match_residual_confidence(app, base_name).is_some() {
        return true;
    }
    let base_lower = base_name.trim().to_ascii_lowercase();
    let base_norm = normalize_token(&base_lower);
    if let Some(ref bid) = app.bundle_id {
        let bid_lower = bid.trim().to_ascii_lowercase();
        let bid_norm = normalize_token(&bid_lower);
        if !bid_lower.is_empty()
            && (bid_lower.starts_with(&format!("{base_lower}."))
                || bid_lower.starts_with(&format!("{base_lower}-")))
        {
            return true;
        }
        // Protect sibling helpers/containers under the same vendor prefix (e.g. com.microsoft.*).
        if let (Some(app_vendor), Some(cand_vendor)) = (
            vendor_prefix_two_segments(&bid_lower),
            vendor_prefix_two_segments(&base_lower),
        ) {
            if app_vendor == cand_vendor {
                return true;
            }
        }
        // Match plain folder names against reverse-DNS segments (e.g. EvkWorld <-> com.evkworld.editor,
        // quark-cloud-drive <-> com.alibaba.quark.clouddrive).
        if base_norm.len() >= 5 && !GENERIC_TOKENS.contains(&base_norm.as_str()) && bid_norm.contains(&base_norm) {
            return true;
        }
        for seg in bid_lower.split('.') {
            let seg_norm = normalize_token(seg);
            if seg_norm.len() >= 5
                && !GENERIC_TOKENS.contains(&seg_norm.as_str())
                && !PROTECTED_ORPHAN_NAMES.contains(&seg_norm.as_str())
                && (base_norm == seg_norm || base_norm.contains(&seg_norm))
            {
                return true;
            }
        }
        if let Some(last_seg) = bid_lower.split('.').next_back() {
            let last_norm = normalize_token(last_seg);
            if last_norm.len() >= 4
                && !GENERIC_TOKENS.contains(&last_norm.as_str())
                && (base_norm == last_norm || base_norm.contains(&last_norm))
            {
                return true;
            }
        }
    }
    let app_norm = normalize_token(&app.name);
    if base_norm.len() >= 5
        && !GENERIC_TOKENS.contains(&base_norm.as_str())
        && app_norm.contains(&base_norm)
    {
        return true;
    }
    // Check significant words inside app display name (e.g. "MWeb" inside "MWeb Pro").
    for word in app.name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let w = normalize_token(word);
        if w.len() >= 4
            && !GENERIC_TOKENS.contains(&w.as_str())
            && !PROTECTED_ORPHAN_NAMES.contains(&w.as_str())
            && (base_norm == w || base_norm.contains(&w))
        {
            return true;
        }
    }
    false
}

fn matches_running_process(base_name: &str, running_exe_paths: &[String]) -> bool {
    let base_norm = normalize_token(base_name);
    if base_norm.len() < 4 {
        return false;
    }
    let last_seg_norm = base_name
        .split('.')
        .next_back()
        .map(normalize_token)
        .unwrap_or_default();

    running_exe_paths.iter().any(|raw| {
        let lower = raw.to_ascii_lowercase();
        let path_norm = normalize_token(&lower);
        if path_norm.contains(&base_norm) {
            return true;
        }
        if last_seg_norm.len() >= 5
            && !GENERIC_TOKENS.contains(&last_seg_norm.as_str())
            && !PROTECTED_ORPHAN_NAMES.contains(&last_seg_norm.as_str())
            && path_norm.contains(&last_seg_norm)
        {
            return true;
        }
        false
    })
}

/// Returns `Some(confidence)` ONLY when `candidate_name` inside `root_name`
/// appears to be an orphaned leftover of an uninstalled third-party app.
/// Never matches Apple/system/shared/CLI/installed/running app data.
pub fn classify_orphan_residual(
    candidate_name: &str,
    root_name: &str,
    installed_apps: &[InstalledApp],
    running_exe_paths: &[String],
    is_macos: bool,
) -> Option<MatchConfidence> {
    let root_lower = root_name.trim().to_ascii_lowercase();
    let (base, suffix) = strip_residual_suffix(candidate_name);

    if is_macos && root_lower == "preferences" && suffix != Some("plist") {
        return None;
    }
    if is_macos && root_lower == "saved application state" && suffix != Some("savedState") {
        return None;
    }
    if is_protected_orphan_name(base) {
        return None;
    }
    if installed_apps
        .iter()
        .any(|app| matches_installed_app_for_orphan(app, base))
    {
        return None;
    }
    if matches_running_process(base, running_exe_paths) {
        return None;
    }

    if is_macos {
        match root_lower.as_str() {
            "containers" | "saved application state" | "preferences" => {
                is_third_party_bundle_id(base).then_some(MatchConfidence::Exact)
            }
            "application support" => {
                if is_third_party_bundle_id(base) {
                    Some(MatchConfidence::Exact)
                } else {
                    Some(MatchConfidence::Fuzzy)
                }
            }
            _ => None,
        }
    } else if is_third_party_bundle_id(base) {
        Some(MatchConfidence::Exact)
    } else {
        Some(MatchConfidence::Fuzzy)
    }
}

pub fn match_residual_confidence(
    app: &InstalledApp,
    candidate_name: &str,
) -> Option<MatchConfidence> {
    let cand_lower = candidate_name.trim().to_ascii_lowercase();
    if cand_lower.len() < 3 {
        return None;
    }

    // Exact bundle ID match (case-insensitive)
    if let Some(ref bid) = app.bundle_id {
        let bid_lower = bid.trim().to_ascii_lowercase();
        if !bid_lower.is_empty()
            && (cand_lower == bid_lower
                || cand_lower.starts_with(&format!("{bid_lower}."))
                || cand_lower.starts_with(&format!("{bid_lower}-")))
        {
            return Some(MatchConfidence::Exact);
        }
    }

    // Fuzzy app display name match (avoids short generic names)
    let app_norm = normalize_token(&app.name);
    let cand_norm = normalize_token(&cand_lower);
    if app_norm.len() >= 4
        && !GENERIC_TOKENS.contains(&app_norm.as_str())
        && (cand_norm == app_norm || cand_norm.contains(&app_norm))
    {
        return Some(MatchConfidence::Fuzzy);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> InstalledApp {
        InstalledApp {
            name: "Notion".into(),
            bundle_id: Some("notion.id".into()),
            install_path: "/Applications/Notion.app".into(),
            version: Some("3.0".into()),
        }
    }

    #[test]
    fn bundle_id_yields_exact_match() {
        let app = sample_app();
        assert_eq!(
            match_residual_confidence(&app, "notion.id"),
            Some(MatchConfidence::Exact)
        );
        assert_eq!(
            match_residual_confidence(&app, "notion.id.savedState"),
            Some(MatchConfidence::Exact)
        );
    }

    #[test]
    fn name_yields_fuzzy_and_rejects_short_generic() {
        let app = sample_app();
        assert_eq!(
            match_residual_confidence(&app, "Notion Desktop"),
            Some(MatchConfidence::Fuzzy)
        );
        assert_eq!(match_residual_confidence(&app, "Slack"), None);

        let generic = InstalledApp {
            name: "App".into(),
            bundle_id: None,
            install_path: "/Applications/App.app".into(),
            version: None,
        };
        assert_eq!(match_residual_confidence(&generic, "Apple"), None);
    }

    #[test]
    fn orphan_classifier_protects_apple_installed_running_and_shared_dirs() {
        let apps = vec![InstalledApp {
            name: "Notion".into(),
            bundle_id: Some("notion.id".into()),
            install_path: "/Applications/Notion.app".into(),
            version: Some("3.0".into()),
        }];
        let running = vec!["/Volumes/Ext/LiveTool.app/Contents/MacOS/LiveTool".to_string()];

        // Apple / group / vendor / CLI protected
        for protected in [
            "com.apple.Safari",
            "group.com.vendor.shared",
            "Google",
            "LarkShell",
            "CrashReporter",
            "Homebrew",
            "Caches",
            "byhost",
        ] {
            assert_eq!(
                classify_orphan_residual(protected, "Application Support", &apps, &running, true),
                None,
                "should protect {protected}"
            );
        }

        // Installed app matched (bundle ID + helper + name + vendor parent)
        for installed in ["notion.id", "notion.id.helper", "Notion Desktop"] {
            assert_eq!(
                classify_orphan_residual(installed, "Application Support", &apps, &running, true),
                None,
                "should exclude installed {installed}"
            );
        }

        // Running app from external volume excluded
        assert_eq!(
            classify_orphan_residual("com.example.LiveTool", "Containers", &apps, &running, true),
            None
        );

        // Non-plist in Preferences / non-savedState in Saved Application State rejected
        assert_eq!(
            classify_orphan_residual("com.removed.App", "Preferences", &apps, &running, true),
            None
        );
        assert_eq!(
            classify_orphan_residual(
                "com.removed.App",
                "Saved Application State",
                &apps,
                &running,
                true
            ),
            None
        );

        // Valid third-party orphaned leftovers
        assert_eq!(
            classify_orphan_residual(
                "com.removed.OldTool.savedState",
                "Saved Application State",
                &apps,
                &running,
                true
            ),
            Some(MatchConfidence::Exact)
        );
        assert_eq!(
            classify_orphan_residual(
                "com.removed.OldTool.plist",
                "Preferences",
                &apps,
                &running,
                true
            ),
            Some(MatchConfidence::Exact)
        );
        assert_eq!(
            classify_orphan_residual(
                "com.removed.OldTool",
                "Containers",
                &apps,
                &running,
                true
            ),
            Some(MatchConfidence::Exact)
        );
        assert_eq!(
            classify_orphan_residual(
                "OldRemovedTool",
                "Application Support",
                &apps,
                &running,
                true
            ),
            Some(MatchConfidence::Fuzzy)
        );
        // Plain non-bundle name in Containers is skipped for safety
        assert_eq!(
            classify_orphan_residual("OldRemovedTool", "Containers", &apps, &running, true),
            None
        );

        // Multi-byte UTF-8 names (e.g. Chinese folder names like "搜索引擎") must never panic
        assert_eq!(strip_residual_suffix("索引引擎数据"), ("索引引擎数据", None));
        assert_eq!(
            strip_residual_suffix("旧应用.savedState"),
            ("旧应用", Some("savedState"))
        );
        assert_eq!(
            strip_residual_suffix("应用配置.PLIST"),
            ("应用配置", Some("plist"))
        );
        let _ = classify_orphan_residual("索引引擎数据", "Application Support", &apps, &running, true);
    }

    #[test]
    fn orphan_classifier_protects_vendor_siblings_bundle_segments_and_daemons() {
        let apps = vec![
            InstalledApp {
                name: "Microsoft Excel".into(),
                bundle_id: Some("com.microsoft.Excel".into()),
                install_path: "/Applications/Microsoft Excel.app".into(),
                version: None,
            },
            InstalledApp {
                name: "QQ".into(),
                bundle_id: Some("com.tencent.qq".into()),
                install_path: "/Applications/QQ.app".into(),
                version: None,
            },
            InstalledApp {
                name: "唤境".into(),
                bundle_id: Some("com.evkworld.editor".into()),
                install_path: "/Applications/唤境引擎.app".into(),
                version: None,
            },
            InstalledApp {
                name: "夸克网盘".into(),
                bundle_id: Some("com.alibaba.quark.clouddrive".into()),
                install_path: "/Applications/夸克网盘.app".into(),
                version: None,
            },
            InstalledApp {
                name: "MWeb Pro".into(),
                bundle_id: Some("com.coderforart.MWeb3".into()),
                install_path: "/Applications/MWeb Pro.app".into(),
                version: None,
            },
        ];

        for should_skip in [
            ("com.microsoft.errorreporting", "Containers"),
            ("com.microsoft.OneDriveLauncher", "Containers"),
            ("com.microsoft.SharePoint-mac", "Application Support"),
            ("com.tencent.WeWork-Helper", "Containers"),
            ("com.bytedance.macos.feishu", "Containers"),
            ("EvkWorld", "Application Support"),
            ("quark-cloud-drive", "Application Support"),
            ("MWebLibrary", "Application Support"),
            ("identityservicesd", "Application Support"),
            ("GNPDataStore", "Application Support"),
            ("dreamina_novel_cli", "Application Support"),
            ("JianyingHubMCP", "Application Support"),
        ] {
            assert_eq!(
                classify_orphan_residual(should_skip.0, should_skip.1, &apps, &[], true),
                None,
                "expected {:?} to be skipped",
                should_skip
            );
        }

        // Genuinely uninstalled third-party app still surfaces as Caution + Exact
        assert_eq!(
            classify_orphan_residual(
                "com.kingsoft.wpsoffice.mac",
                "Containers",
                &apps,
                &[],
                true
            ),
            Some(MatchConfidence::Exact)
        );
    }
}
