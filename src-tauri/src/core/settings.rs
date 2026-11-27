//! Editor for `~/.claude/settings.json` — the provider-switch surface.
//!
//! `merge_env` shallow-merges keys into the `env` block (add a provider override
//! without disturbing other settings), and `clear_provider_env` removes only
//! the env keys a provider apply writes ("reset to subscription"), keeping the
//! user's own env vars. `read_summary` returns a
//! non-secret view (model id, whether an env block exists, top-level key names).
//! Every write goes through `atomic_fs::write_json_preserving` after a backup, so
//! unknown/future top-level keys are never dropped (G11).
#![allow(dead_code)] // callers (switch/commands) land in later tasks

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value};

use super::{atomic_fs, paths};
use crate::model::{CoreError, SettingsSummary};

/// Shallow-merge `vars` into `settings.json` `env`, preserving every other
/// settings key and any existing env vars not in `vars`. Backs up first.
pub fn merge_env(vars: BTreeMap<String, String>) -> Result<(), CoreError> {
    merge_env_at(&paths::settings_path(), vars)
}

/// The `env` keys a provider apply owns (`providers::compose_env`). Clearing a
/// provider removes exactly these. `HTTPS_PROXY` / `DISABLE_TELEMETRY` are
/// written by apply too but are left alone: users set them on their own, and
/// deleting a user's proxy costs more than leaving a provider's behind.
pub const PROVIDER_ENV_KEYS: &[&str] = &[
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "MAX_THINKING_TOKENS",
    "CLAUDE_CODE_MAX_OUTPUT_TOKENS",
];

/// A provider counts as active when one of these routing keys is in `env`.
const PROVIDER_MARKER_KEYS: &[&str] = &["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN"];

/// Switch back to the subscription: remove the provider's env keys from
/// `settings.json` (see `PROVIDER_ENV_KEYS`). Returns whether a provider was active.
pub fn clear_provider_env() -> Result<bool, CoreError> {
    clear_provider_env_at(&paths::settings_path())
}

/// Non-secret summary of `settings.json` for the settings screen.
pub fn read_summary() -> Result<SettingsSummary, CoreError> {
    read_summary_at(&paths::settings_path())
}

/// Path-parameterized merge (for tests, the switch flow's provider apply, and an
/// explicit config dir).
pub(crate) fn merge_env_at(path: &Path, vars: BTreeMap<String, String>) -> Result<(), CoreError> {
    atomic_fs::backup(path)?;
    atomic_fs::write_json_preserving(path, None, move |value| {
        let obj = match value.as_object_mut() {
            Some(o) => o,
            None => return,
        };
        // Ensure `env` is an object before merging into it.
        if !matches!(obj.get("env"), Some(Value::Object(_))) {
            obj.insert("env".to_string(), Value::Object(Map::new()));
        }
        if let Some(Value::Object(env)) = obj.get_mut("env") {
            for (k, v) in vars {
                env.insert(k, Value::String(v));
            }
        }
    })
}

/// Path-parameterized provider clear (for tests and the switch flow).
/// Zero-change (no backup, no write) when no provider is active.
pub(crate) fn clear_provider_env_at(path: &Path) -> Result<bool, CoreError> {
    if !path.exists() {
        return Ok(false);
    }
    let value = atomic_fs::read_json_value(path)?;
    let active = value
        .get("env")
        .and_then(Value::as_object)
        .map(|env| PROVIDER_MARKER_KEYS.iter().any(|k| env.contains_key(*k)))
        .unwrap_or(false);
    if !active {
        return Ok(false);
    }
    atomic_fs::backup(path)?;
    atomic_fs::write_json_preserving(path, None, |value| {
        let Some(obj) = value.as_object_mut() else { return };
        let now_empty = match obj.get_mut("env") {
            Some(Value::Object(env)) => {
                for k in PROVIDER_ENV_KEYS {
                    env.remove(*k);
                }
                env.is_empty()
            }
            _ => false,
        };
        if now_empty {
            obj.remove("env");
        }
    })?;
    Ok(true)
}

/// Path-parameterized summary (for tests + an explicit config dir).
fn read_summary_at(path: &Path) -> Result<SettingsSummary, CoreError> {
    if !path.exists() {
        return Ok(SettingsSummary {
            model: None,
            has_env: false,
            top_level_keys: Vec::new(),
        });
    }
    let value = atomic_fs::read_json_value(path)?;
    let obj = value.as_object();

    let model = obj
        .and_then(|o| o.get("model"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let has_env = obj
        .and_then(|o| o.get("env"))
        .and_then(Value::as_object)
        .map(|env| !env.is_empty())
        .unwrap_or(false);
    let top_level_keys = obj
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();

    Ok(SettingsSummary {
        model,
        has_env,
        top_level_keys,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn seed(path: &Path, value: Value) {
        atomic_fs::atomic_write(path, value.to_string().as_bytes(), None).unwrap();
    }

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn merge_env_adds_env_but_keeps_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        seed(
            &path,
            json!({
                "model": "claude-opus",
                "hooks": { "Stop": [] },
                "theme": "dark"
            }),
        );

        merge_env_at(
            &path,
            map(&[("ANTHROPIC_BASE_URL", "https://provider.test/anthropic")]),
        )
        .unwrap();

        let after = atomic_fs::read_json_value(&path).unwrap();
        let obj = after.as_object().unwrap();
        // env added.
        assert_eq!(
            obj.get("env"),
            Some(&json!({ "ANTHROPIC_BASE_URL": "https://provider.test/anthropic" }))
        );
        // Other top-level keys preserved.
        assert_eq!(obj.get("model"), Some(&json!("claude-opus")));
        assert_eq!(obj.get("hooks"), Some(&json!({ "Stop": [] })));
        assert_eq!(obj.get("theme"), Some(&json!("dark")));
    }

    #[test]
    fn merge_env_shallow_merges_existing_env() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        seed(
            &path,
            json!({
                "model": "m",
                "env": { "KEEP_ME": "1", "ANTHROPIC_MODEL": "old" }
            }),
        );

        merge_env_at(
            &path,
            map(&[
                ("ANTHROPIC_MODEL", "new"),
                ("ANTHROPIC_BASE_URL", "https://x.test"),
            ]),
        )
        .unwrap();

        let after = atomic_fs::read_json_value(&path).unwrap();
        let env = after.get("env").unwrap();
        // Pre-existing unrelated env var kept.
        assert_eq!(env.get("KEEP_ME"), Some(&json!("1")));
        // Overlapping key overwritten, new key added.
        assert_eq!(env.get("ANTHROPIC_MODEL"), Some(&json!("new")));
        assert_eq!(env.get("ANTHROPIC_BASE_URL"), Some(&json!("https://x.test")));
        // Other settings untouched.
        assert_eq!(after.get("model"), Some(&json!("m")));
    }

    #[test]
    fn clear_provider_env_keeps_user_env_and_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        seed(
            &path,
            json!({
                "model": "claude-opus",
                "env": {
                    "ANTHROPIC_BASE_URL": "https://x.test",
                    "ANTHROPIC_AUTH_TOKEN": "sk-x",
                    "ANTHROPIC_MODEL": "glm",
                    "CLAUDE_CODE_SHELL": "/bin/bash",
                    "HTTPS_PROXY": "http://127.0.0.1:7890"
                },
                "theme": "dark"
            }),
        );

        assert!(clear_provider_env_at(&path).unwrap(), "a provider was active");

        let after = atomic_fs::read_json_value(&path).unwrap();
        let env = after["env"].as_object().unwrap();
        for k in ["ANTHROPIC_BASE_URL", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_MODEL"] {
            assert!(!env.contains_key(k), "{k} must be removed");
        }
        assert_eq!(env.get("CLAUDE_CODE_SHELL"), Some(&json!("/bin/bash")));
        assert_eq!(env.get("HTTPS_PROXY"), Some(&json!("http://127.0.0.1:7890")));
        assert_eq!(after["model"], json!("claude-opus"));
        assert_eq!(after["theme"], json!("dark"));
    }

    #[test]
    fn clear_provider_env_drops_env_once_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        seed(&path, json!({ "env": { "ANTHROPIC_BASE_URL": "https://x.test" }, "theme": "dark" }));

        assert!(clear_provider_env_at(&path).unwrap());
        let after = atomic_fs::read_json_value(&path).unwrap();
        assert!(after.get("env").is_none(), "an emptied env block is removed");
        assert_eq!(after["theme"], json!("dark"));
    }

    #[test]
    fn clear_provider_env_is_zero_change_without_a_provider() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        seed(&path, json!({ "env": { "CLAUDE_CODE_SHELL": "/bin/bash", "ANTHROPIC_MODEL": "mine" } }));
        let before = std::fs::read(&path).unwrap();

        assert!(!clear_provider_env_at(&path).unwrap(), "no provider active");
        assert_eq!(std::fs::read(&path).unwrap(), before, "file must be byte-identical");
        assert!(!clear_provider_env_at(&dir.path().join("missing.json")).unwrap());
    }

    #[test]
    fn read_summary_reports_model_env_and_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        seed(
            &path,
            json!({
                "model": "claude-opus",
                "env": { "ANTHROPIC_BASE_URL": "https://x.test" },
                "theme": "dark"
            }),
        );

        let summary = read_summary_at(&path).unwrap();
        assert_eq!(summary.model.as_deref(), Some("claude-opus"));
        assert!(summary.has_env);
        assert_eq!(summary.top_level_keys, vec!["model", "env", "theme"]);
    }

    #[test]
    fn read_summary_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("absent.json");
        let summary = read_summary_at(&path).unwrap();
        assert_eq!(summary.model, None);
        assert!(!summary.has_env);
        assert!(summary.top_level_keys.is_empty());
    }
}
