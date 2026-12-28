use serde_json::Value;

use crate::domain::types::RiskLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiRule {
    pub category: &'static str,
    pub description_key: &'static str,
    pub risk: RiskLevel,
    pub read_only: bool,
}

pub const AI_WORKTREE_MIN_IDLE_DAYS: u64 = 14;

pub const MACOS_AI_CACHE_CLAUDE: &str = "com.anthropic.claudefordesktop";
pub const MACOS_AI_CACHE_CURSOR: &str = "com.todesktop.230313mzl4w4u92";
pub const MACOS_AI_CACHE_ZED: &str = "dev.zed.Zed";

pub const MACOS_AI_CACHE_DIR_NAMES: &[&str] = &[
    MACOS_AI_CACHE_CLAUDE,
    MACOS_AI_CACHE_CURSOR,
    MACOS_AI_CACHE_ZED,
];

pub fn rule_for_ai_category(category: &str) -> AiRule {
    match category {
        "ai_session_archive" => AiRule {
            category: "ai_session_archive",
            description_key: "desc.aiSessionArchive",
            risk: RiskLevel::Advanced,
            read_only: false,
        },
        "ai_worktree" => AiRule {
            category: "ai_worktree",
            description_key: "desc.aiWorktree",
            risk: RiskLevel::Advanced,
            read_only: false,
        },
        "ai_orphan_config" => AiRule {
            category: "ai_orphan_config",
            description_key: "desc.aiOrphanConfig",
            risk: RiskLevel::Advanced,
            read_only: true,
        },
        _ => AiRule {
            category: "ai_temp",
            description_key: "desc.aiTemp",
            risk: RiskLevel::Caution,
            read_only: false,
        },
    }
}

pub fn is_protected_ai_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    if matches!(
        lower.as_str(),
        "auth.json"
            | "credentials"
            | "credentials.json"
            | "settings.json"
            | "settings.local.json"
            | "mcp.json"
            | "config.json"
            | "config.toml"
            | ".env"
            | "models"
            | "sessions"
            | "conversations"
            | "chats"
            | "history.jsonl"
            | "id_rsa"
            | "api_key"
            | "apikey"
    ) {
        return true;
    }

    const PROTECTED_SUFFIXES: &[&str] = &[
        ".db",
        ".db-wal",
        ".db-shm",
        ".sqlite",
        ".sqlite3",
        ".sqlite-wal",
        ".sqlite-shm",
        ".key",
        ".pem",
        ".token",
        ".gguf",
        ".safetensors",
        ".bin",
    ];
    PROTECTED_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
}

pub fn extract_orphan_command_candidates(json_value: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(root) = json_value.as_object() else {
        return out;
    };

    if let Some(servers) = root.get("mcpServers").and_then(Value::as_object) {
        for (server_name, entry) in servers {
            if let Some(cmd) = entry.get("command").and_then(Value::as_str) {
                let trimmed = cmd.trim();
                if !trimmed.is_empty() {
                    out.push((server_name.clone(), trimmed.to_string()));
                }
            }
        }
    }

    if let Some(hooks) = root.get("hooks") {
        collect_hook_commands(hooks, "hook", 0, &mut out);
    }

    out
}

fn collect_hook_commands(
    value: &Value,
    prefix: &str,
    depth: usize,
    out: &mut Vec<(String, String)>,
) {
    const MAX_HOOK_DEPTH: usize = 8;
    if depth > MAX_HOOK_DEPTH {
        return;
    }

    match value {
        Value::Object(map) => {
            if let Some(cmd) = map.get("command").and_then(Value::as_str) {
                let trimmed = cmd.trim();
                if !trimmed.is_empty() {
                    let label = match map.get("name").and_then(Value::as_str) {
                        Some(name) if !name.trim().is_empty() => {
                            format!("{prefix}:{}", name.trim())
                        }
                        _ => prefix.to_string(),
                    };
                    out.push((label, trimmed.to_string()));
                }
            }

            if depth == 0 {
                for (key, child) in map {
                    if key == "command" {
                        continue;
                    }
                    if key == "hooks" {
                        collect_hook_commands(child, prefix, depth + 1, out);
                    } else {
                        collect_hook_commands(child, &format!("{prefix}:{key}"), depth + 1, out);
                    }
                }
            } else if let Some(nested) = map.get("hooks") {
                collect_hook_commands(nested, prefix, depth + 1, out);
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                collect_hook_commands(item, &format!("{prefix}[{idx}]"), depth + 1, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn is_protected_ai_name_blocks_sensitive_files_and_allows_temp_logs() {
        for blocked in [
            "auth.json",
            "AUTH.JSON",
            "credentials",
            "credentials.json",
            "settings.json",
            "settings.local.json",
            "mcp.json",
            "config.json",
            "config.toml",
            ".env",
            "models",
            "sessions",
            "conversations",
            "chats",
            "history.jsonl",
            "id_rsa",
            "api_key",
            "apikey",
            "history.db",
            "history.db-wal",
            "history.db-shm",
            "state.sqlite",
            "state.sqlite3",
            "state.sqlite-wal",
            "state.sqlite-shm",
            "private.key",
            "cert.pem",
            "oauth.token",
            "model.gguf",
            "weights.safetensors",
            "shard.bin",
        ] {
            assert!(is_protected_ai_name(blocked), "expected protected: {blocked}");
        }

        for allowed in ["temp-123.log", "crash-01.dmp", "cache-chunk", "debug.txt"] {
            assert!(!is_protected_ai_name(allowed), "expected allowed: {allowed}");
        }
    }

    #[test]
    fn rule_for_ai_category_maps_all_four_categories_and_fallback() {
        assert_eq!(
            rule_for_ai_category("ai_temp"),
            AiRule {
                category: "ai_temp",
                description_key: "desc.aiTemp",
                risk: RiskLevel::Caution,
                read_only: false,
            }
        );
        assert_eq!(
            rule_for_ai_category("ai_session_archive"),
            AiRule {
                category: "ai_session_archive",
                description_key: "desc.aiSessionArchive",
                risk: RiskLevel::Advanced,
                read_only: false,
            }
        );
        assert_eq!(
            rule_for_ai_category("ai_worktree"),
            AiRule {
                category: "ai_worktree",
                description_key: "desc.aiWorktree",
                risk: RiskLevel::Advanced,
                read_only: false,
            }
        );
        assert_eq!(
            rule_for_ai_category("ai_orphan_config"),
            AiRule {
                category: "ai_orphan_config",
                description_key: "desc.aiOrphanConfig",
                risk: RiskLevel::Advanced,
                read_only: true,
            }
        );
        assert_eq!(
            rule_for_ai_category("unknown_cat"),
            AiRule {
                category: "ai_temp",
                description_key: "desc.aiTemp",
                risk: RiskLevel::Caution,
                read_only: false,
            }
        );
    }

    #[test]
    fn extract_orphan_command_candidates_parses_mcp_servers_and_hooks() {
        let doc = json!({
            "mcpServers": {
                "dead-mcp": { "command": "/nonexistent/mcp-bin", "args": ["--stdio"] },
                "npx-mcp": { "command": "npx", "args": ["-y", "some-pkg"] },
                "empty-mcp": { "command": "   " },
                "no-cmd": { "url": "http://localhost:3000" }
            },
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [
                            { "type": "command", "command": "/nonexistent/pre-hook.sh" }
                        ]
                    },
                    {
                        "command": "/bin/sh"
                    }
                ],
                "PostToolUse": [
                    { "name": "notify", "command": "/nonexistent/notify.sh" }
                ]
            }
        });

        let candidates = extract_orphan_command_candidates(&doc);
        assert!(
            candidates.contains(&("dead-mcp".to_string(), "/nonexistent/mcp-bin".to_string())),
            "missing dead-mcp: {candidates:?}"
        );
        assert!(
            candidates.contains(&("npx-mcp".to_string(), "npx".to_string())),
            "missing npx-mcp: {candidates:?}"
        );
        assert!(
            !candidates.iter().any(|(label, _)| label == "empty-mcp" || label == "no-cmd"),
            "should skip empty/missing command: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .any(|(label, cmd)| label.contains("PreToolUse") && cmd == "/nonexistent/pre-hook.sh"),
            "missing nested PreToolUse hook: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .any(|(label, cmd)| label.contains("PreToolUse") && cmd == "/bin/sh"),
            "missing flat PreToolUse hook: {candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .any(|(label, cmd)| label.contains("notify") && cmd == "/nonexistent/notify.sh"),
            "missing named PostToolUse hook: {candidates:?}"
        );
    }
}
