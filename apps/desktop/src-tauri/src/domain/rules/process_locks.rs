use std::collections::HashSet;

use crate::domain::path_guard::normalize_path_str;
use crate::domain::types::ModuleId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningProcessInfo {
    pub name: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppLockRule {
    pub app_label: &'static str,
    pub match_exe_names: &'static [&'static str],
    pub path_markers: &'static [&'static str],
    pub modules: &'static [ModuleId],
}

pub const APP_LOCK_RULES: &[AppLockRule] = &[
    // Browsers (Junk)
    AppLockRule {
        app_label: "Chrome Canary",
        match_exe_names: &["google chrome canary", "chrome canary"],
        path_markers: &["/google/chrome canary/", "\\google\\chrome canary\\"],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Chrome",
        match_exe_names: &[
            "google chrome",
            "chrome",
            "chrome.exe",
            "google chrome helper",
        ],
        path_markers: &["/google/chrome/", "\\google\\chrome\\"],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Chrome Headless",
        match_exe_names: &["chrome-headless-shell", "chrome-headless-shell.exe"],
        path_markers: &["/google/chrome-headless/", "\\google\\chrome-headless\\"],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Lark / Feishu",
        match_exe_names: &[
            "feishu",
            "feishu.exe",
            "lark",
            "lark.exe",
            "lark helper",
            "feishu helper",
        ],
        path_markers: &[
            "/larkshell/",
            "/com.bytedance.macos.feishu/",
            "/com.electron.lark/",
            "\\lark\\",
            "\\feishu\\",
            "\\larkshell\\",
        ],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Edge",
        match_exe_names: &[
            "microsoft edge",
            "msedge",
            "msedge.exe",
            "microsoft edge helper",
        ],
        path_markers: &["/microsoft edge/", "\\microsoft\\edge\\"],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Brave",
        match_exe_names: &[
            "brave browser",
            "brave",
            "brave.exe",
            "brave browser helper",
        ],
        path_markers: &[
            "/bravesoftware/brave-browser/",
            "\\bravesoftware\\brave-browser\\",
        ],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Arc",
        match_exe_names: &["arc", "arc helper"],
        path_markers: &["/arc/user data/"],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Firefox",
        match_exe_names: &["firefox", "firefox.exe", "firefox-bin"],
        path_markers: &["/firefox/profiles/", "\\mozilla\\firefox\\"],
        modules: &[ModuleId::Junk],
    },
    AppLockRule {
        app_label: "Safari",
        match_exe_names: &["safari", "com.apple.webkit.webcontent"],
        path_markers: &["/com.apple.safari/"],
        modules: &[ModuleId::Junk],
    },
    // Dev tools / package managers (Dev)
    AppLockRule {
        app_label: "Cargo",
        match_exe_names: &["cargo", "cargo.exe", "rustc", "rustc.exe"],
        path_markers: &["/.cargo/", "\\.cargo\\", "/target"],
        modules: &[ModuleId::Dev],
    },
    AppLockRule {
        app_label: "Rust toolchain",
        match_exe_names: &[
            "cargo",
            "cargo.exe",
            "rustc",
            "rustc.exe",
            "rustup",
            "rustup.exe",
        ],
        path_markers: &["/puccinialin/"],
        modules: &[ModuleId::Junk, ModuleId::Dev],
    },
    AppLockRule {
        app_label: "rustup",
        match_exe_names: &["rustup", "rustup.exe"],
        path_markers: &["/.rustup/", "\\.rustup\\"],
        modules: &[ModuleId::Dev],
    },
    AppLockRule {
        app_label: "pnpm",
        match_exe_names: &["pnpm", "pnpm.exe"],
        path_markers: &["/pnpm/store", "\\pnpm\\store"],
        modules: &[ModuleId::Dev],
    },
    AppLockRule {
        app_label: "Yarn",
        match_exe_names: &["yarn", "yarn.exe"],
        path_markers: &["/caches/yarn", "\\yarn\\cache"],
        modules: &[ModuleId::Dev],
    },
    AppLockRule {
        app_label: "npm",
        match_exe_names: &["npm", "npm.exe"],
        path_markers: &["/.npm/", "\\npm-cache"],
        modules: &[ModuleId::Dev],
    },
    AppLockRule {
        app_label: "mise",
        match_exe_names: &["mise", "mise.exe"],
        path_markers: &["/mise/", "\\mise\\"],
        modules: &[ModuleId::Dev],
    },
    AppLockRule {
        app_label: "uv",
        match_exe_names: &["uv", "uv.exe"],
        path_markers: &["/uv/", "\\uv\\cache"],
        modules: &[ModuleId::Dev],
    },
    // Editors & AI tools (Junk, Ai)
    AppLockRule {
        app_label: "VS Code",
        match_exe_names: &["code", "code.exe", "code helper"],
        path_markers: &[
            "/application support/code/",
            "/caches/com.microsoft.vscode/",
            "\\code\\cache",
        ],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "Cursor",
        match_exe_names: &["cursor", "cursor.exe", "cursor helper"],
        path_markers: &[
            "/application support/cursor/",
            "/com.todesktop.230313mzl4w4u92/",
            "/.cursor/",
            "\\cursor\\",
        ],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "Claude",
        match_exe_names: &["claude", "claude.exe", "claude helper"],
        path_markers: &[
            "/application support/claude/",
            "/com.anthropic.claudefordesktop/",
            "/.claude/",
            "\\claude\\",
        ],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "Antigravity",
        match_exe_names: &[
            "antigravity",
            "antigravity.exe",
            "antigravity helper",
            "antigravity helper (renderer)",
        ],
        path_markers: &[
            "/com.google.antigravity/",
            "/application support/antigravity/",
            "\\antigravity\\",
        ],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "Codex",
        match_exe_names: &["codex", "codex.exe"],
        path_markers: &[
            "/.codex/",
            "\\.codex\\",
            "/caches/codex/",
            "/application support/codex/",
        ],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "Gemini CLI",
        match_exe_names: &["gemini", "gemini.exe"],
        path_markers: &["/.gemini/", "\\.gemini\\"],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "OpenCode",
        match_exe_names: &["opencode", "opencode.exe"],
        path_markers: &["/opencode/", "\\opencode\\"],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
    AppLockRule {
        app_label: "Zed",
        match_exe_names: &["zed", "zed-editor"],
        path_markers: &["/zed/", "/.config/zed/", "/dev.zed.zed/"],
        modules: &[ModuleId::Junk, ModuleId::Ai],
    },
];

fn collect_exe_tokens(procs: &[RunningProcessInfo]) -> HashSet<String> {
    let mut tokens = HashSet::new();
    for proc in procs {
        let name = proc.name.trim().to_lowercase();
        if !name.is_empty() {
            tokens.insert(name);
        }
        if let Some(base) = proc
            .exe_path
            .trim()
            .split(['/', '\\'])
            .rfind(|seg| !seg.is_empty())
        {
            tokens.insert(base.to_lowercase());
        }
    }
    tokens
}

fn normalize_path_for_match(path: &str, is_windows: bool) -> String {
    let norm = normalize_path_str(path, is_windows);
    if norm.is_empty() {
        return String::new();
    }
    let unified = norm.replace('\\', "/").to_lowercase();
    format!("{}/", unified.trim_end_matches('/'))
}

fn marker_matches(path_cmp: &str, marker: &str) -> bool {
    let unified = marker.trim().replace('\\', "/").to_lowercase();
    let trimmed = unified.trim_matches('/');
    if trimmed.is_empty() {
        return false;
    }
    let needle = format!("/{trimmed}/");
    path_cmp.contains(&needle)
}

pub fn match_locked_apps(
    path: &str,
    procs: &[RunningProcessInfo],
    module: ModuleId,
    is_windows: bool,
) -> Vec<&'static str> {
    if procs.is_empty() {
        return Vec::new();
    }
    let path_cmp = normalize_path_for_match(path, is_windows);
    if path_cmp.is_empty() {
        return Vec::new();
    }
    let active_exes = collect_exe_tokens(procs);
    if active_exes.is_empty() {
        return Vec::new();
    }

    let mut matched = Vec::new();
    for rule in APP_LOCK_RULES {
        if !rule.modules.contains(&module) {
            continue;
        }
        if !rule
            .path_markers
            .iter()
            .any(|marker| marker_matches(&path_cmp, marker))
        {
            continue;
        }
        if !rule
            .match_exe_names
            .iter()
            .any(|exe| active_exes.contains(*exe))
        {
            continue;
        }
        if !matched.contains(&rule.app_label) {
            matched.push(rule.app_label);
        }
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc_info(name: &str, exe_path: &str) -> RunningProcessInfo {
        RunningProcessInfo {
            name: name.to_string(),
            exe_path: exe_path.to_string(),
        }
    }

    #[test]
    fn chrome_and_chrome_canary_do_not_collide() {
        let chrome_only = vec![proc_info(
            "Google Chrome",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        )];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Application Support/Google/Chrome/Default/Cache",
                &chrome_only,
                ModuleId::Junk,
                false
            ),
            vec!["Chrome"]
        );
        assert!(match_locked_apps(
            "/Users/alice/Library/Application Support/Google/Chrome Canary/Default/Cache",
            &chrome_only,
            ModuleId::Junk,
            false
        )
        .is_empty());

        let canary_only = vec![proc_info(
            "Google Chrome Canary",
            "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary",
        )];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Application Support/Google/Chrome Canary/Default/Cache",
                &canary_only,
                ModuleId::Junk,
                false
            ),
            vec!["Chrome Canary"]
        );
        assert!(match_locked_apps(
            "/Users/alice/Library/Application Support/Google/Chrome/Default/Cache",
            &canary_only,
            ModuleId::Junk,
            false
        )
        .is_empty());
    }

    #[test]
    fn exact_exe_matching_avoids_substring_false_positives() {
        let unrelated = vec![
            proc_info("Xcode", "/Applications/Xcode.app/Contents/MacOS/Xcode"),
            proc_info(
                "searchd",
                "/System/Library/PrivateFrameworks/CoreSuggestions.framework/searchd",
            ),
        ];
        assert!(match_locked_apps(
            "/Users/alice/Library/Application Support/Code/Cache",
            &unrelated,
            ModuleId::Junk,
            false
        )
        .is_empty());
        assert!(match_locked_apps(
            "/Users/alice/Library/Application Support/Arc/User Data/Default/Cache",
            &unrelated,
            ModuleId::Junk,
            false
        )
        .is_empty());

        let vscode = vec![proc_info(
            "Code",
            "/Applications/Visual Studio Code.app/Contents/MacOS/Code",
        )];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Application Support/Code/Cache",
                &vscode,
                ModuleId::Junk,
                false
            ),
            vec!["VS Code"]
        );
    }

    #[test]
    fn cargo_and_rustc_match_target_boundaries_and_deduplicate() {
        let procs = vec![
            proc_info("cargo", "/Users/alice/.cargo/bin/cargo"),
            proc_info("rustc", "/Users/alice/.rustup/toolchains/stable/bin/rustc"),
        ];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/.cargo/registry/cache",
                &procs,
                ModuleId::Dev,
                false
            ),
            vec!["Cargo"]
        );
        assert_eq!(
            match_locked_apps("/Users/alice/proj/target", &procs, ModuleId::Dev, false),
            vec!["Cargo"]
        );
        assert_eq!(
            match_locked_apps(
                "/Users/alice/proj/target/debug",
                &procs,
                ModuleId::Dev,
                false
            ),
            vec!["Cargo"]
        );
        assert!(match_locked_apps(
            "/Users/alice/proj/my-target",
            &procs,
            ModuleId::Dev,
            false
        )
        .is_empty());
        assert!(match_locked_apps(
            "/Users/alice/proj/target-backup",
            &procs,
            ModuleId::Dev,
            false
        )
        .is_empty());
    }

    #[test]
    fn dev_package_managers_lock_their_dev_caches() {
        let procs = vec![
            proc_info("pnpm", "/opt/homebrew/bin/pnpm"),
            proc_info("yarn", "/opt/homebrew/bin/yarn"),
            proc_info("mise", "/opt/homebrew/bin/mise"),
            proc_info("uv", "/opt/homebrew/bin/uv"),
        ];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/pnpm/store/v3",
                &procs,
                ModuleId::Dev,
                false
            ),
            vec!["pnpm"]
        );
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Caches/Yarn/v6",
                &procs,
                ModuleId::Dev,
                false
            ),
            vec!["Yarn"]
        );
        assert_eq!(
            match_locked_apps(
                "/Users/alice/.local/share/mise/installs",
                &procs,
                ModuleId::Dev,
                false
            ),
            vec!["mise"]
        );
        assert_eq!(
            match_locked_apps(
                "/Users/alice/.cache/uv/archive-v0",
                &procs,
                ModuleId::Dev,
                false
            ),
            vec!["uv"]
        );
    }

    #[test]
    fn ai_tools_match_ai_module_only_and_not_large() {
        let procs = vec![
            proc_info("claude", "/opt/homebrew/bin/claude"),
            proc_info("codex", "/opt/homebrew/bin/codex"),
            proc_info("gemini", "/opt/homebrew/bin/gemini"),
        ];
        assert_eq!(
            match_locked_apps("/Users/alice/.claude/tmp", &procs, ModuleId::Ai, false),
            vec!["Claude"]
        );
        assert_eq!(
            match_locked_apps("/Users/alice/.codex/sessions", &procs, ModuleId::Ai, false),
            vec!["Codex"]
        );
        assert_eq!(
            match_locked_apps("/Users/alice/.gemini/cache", &procs, ModuleId::Ai, false),
            vec!["Gemini CLI"]
        );
        assert!(match_locked_apps("/Users/alice/.claude/tmp", &procs, ModuleId::Large, false)
            .is_empty());
        assert!(match_locked_apps("/Users/alice/.codex/sessions", &procs, ModuleId::Large, false)
            .is_empty());
        assert!(match_locked_apps("/Users/alice/.gemini/cache", &procs, ModuleId::Large, false)
            .is_empty());
    }

    #[test]
    fn windows_path_casing_and_separators_match() {
        let procs = vec![proc_info(
            "chrome.exe",
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
        )];
        assert_eq!(
            match_locked_apps(
                "C:\\Users\\Alice\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache",
                &procs,
                ModuleId::Junk,
                true
            ),
            vec!["Chrome"]
        );
    }

    #[test]
    fn macos_ai_cache_bundle_ids_lock_in_ai_and_junk_modules() {
        let procs = vec![
            proc_info(
                "Claude",
                "/Applications/Claude.app/Contents/MacOS/Claude",
            ),
            proc_info(
                "Cursor",
                "/Applications/Cursor.app/Contents/MacOS/Cursor",
            ),
            proc_info("zed", "/Applications/Zed.app/Contents/MacOS/zed"),
        ];

        for (path, expected) in [
            (
                "/Users/alice/Library/Caches/com.anthropic.claudefordesktop/Cache",
                "Claude",
            ),
            (
                "/Users/alice/Library/Caches/com.todesktop.230313mzl4w4u92/ShipIt",
                "Cursor",
            ),
            ("/Users/alice/Library/Caches/dev.zed.Zed/http_cache", "Zed"),
        ] {
            for module in [ModuleId::Ai, ModuleId::Junk] {
                assert_eq!(
                    match_locked_apps(path, &procs, module, false),
                    vec![expected],
                    "expected {expected} to lock {path} in {module:?}"
                );
            }
        }
    }

    #[test]
    fn feishu_and_lark_lock_larkshell_cache() {
        let feishu = vec![proc_info("Feishu", "/Applications/Lark.app/Contents/MacOS/Feishu")];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Caches/LarkShell",
                &feishu,
                ModuleId::Junk,
                false
            ),
            vec!["Lark / Feishu"]
        );
        let lark_helper = vec![proc_info(
            "Lark Helper",
            "/Applications/Lark.app/Contents/Frameworks/Lark Helper",
        )];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Caches/LarkShell",
                &lark_helper,
                ModuleId::Junk,
                false
            ),
            vec!["Lark / Feishu"]
        );
    }

    #[test]
    fn antigravity_codex_puccinialin_and_chrome_headless_lock_properly() {
        let ag = vec![proc_info(
            "Antigravity",
            "/Applications/Antigravity.app/Contents/MacOS/Antigravity",
        )];
        for module in [ModuleId::Junk, ModuleId::Ai] {
            assert_eq!(
                match_locked_apps(
                    "/Users/alice/Library/Caches/com.google.antigravity",
                    &ag,
                    module,
                    false
                ),
                vec!["Antigravity"]
            );
        }

        let codex = vec![proc_info("codex", "/opt/homebrew/bin/codex")];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Caches/Codex",
                &codex,
                ModuleId::Junk,
                false
            ),
            vec!["Codex"]
        );

        let cargo = vec![proc_info("cargo", "/Users/alice/.cargo/bin/cargo")];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Caches/puccinialin",
                &cargo,
                ModuleId::Junk,
                false
            ),
            vec!["Rust toolchain"]
        );

        let chrome_only = vec![proc_info(
            "Google Chrome",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        )];
        assert!(match_locked_apps(
            "/Users/alice/Library/Caches/Google/Chrome-headless",
            &chrome_only,
            ModuleId::Junk,
            false
        )
        .is_empty());

        let headless = vec![proc_info(
            "chrome-headless-shell",
            "/Users/alice/Library/Caches/ms-playwright/chrome-headless-shell",
        )];
        assert_eq!(
            match_locked_apps(
                "/Users/alice/Library/Caches/Google/Chrome-headless",
                &headless,
                ModuleId::Junk,
                false
            ),
            vec!["Chrome Headless"]
        );
    }
}
