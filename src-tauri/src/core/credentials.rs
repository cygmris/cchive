//! Per-OS access to the live Claude Code subscription credential.
//!
//! Linux/Windows keep the credential in a `0600` JSON file
//! (`~/.claude/.credentials.json`); macOS keeps it in the login Keychain as a
//! generic password (service `"Claude Code-credentials"`, account `$USER`) — and
//! deletes the plaintext file, so on macOS the Keychain is the source of truth
//! (G3). Both stores hold `claudeAiOauth` (the subscription secret), `mcpOAuth`
//! (per-MCP-server tokens) and, depending on what the user has signed in to, the
//! keys in [`ACCOUNT_BOUND_KEYS`] that belong to the signed-in account. A write
//! replaces `claudeAiOauth` and the account-bound keys, and PRESERVES `mcpOAuth`
//! + every other key (G4).
//!
//! Tokens never leave this layer: callers see the opaque blob (used internally by
//! the switch flow) plus a non-secret `CredentialDescriptor` (plan tier + expiry)
//! that the UI labels accounts by. The descriptor never contains a token string.
#![allow(dead_code)] // some entry points are wired up by commands in a later task

use std::path::PathBuf;

use serde_json::{Map, Value};

use super::{atomic_fs, paths};
use crate::model::CoreError;

/// Non-secret descriptor parsed from `claudeAiOauth`. Carries ONLY the fields the
/// UI labels an account by — never an access/refresh token.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CredentialDescriptor {
    /// Plan family, e.g. `"max"`.
    pub subscription_type: Option<String>,
    /// Rate-limit tier, e.g. `"default_claude_max_20x"` (5x vs 20x lives here).
    pub rate_limit_tier: Option<String>,
    /// Epoch milliseconds the credential expires at (drives the countdown badge).
    pub expires_at: Option<i64>,
}

/// The live credential as read from the active backend: the full store blob
/// (`claudeAiOauth` + `mcpOAuth` + any other keys) plus a non-secret descriptor.
///
/// SECRET: `blob` stays inside the Rust core (it holds tokens); only `descriptor`
/// is safe to surface to a caller/IPC.
pub struct ActiveCredential {
    pub blob: Value,
    pub descriptor: CredentialDescriptor,
}

impl ActiveCredential {
    /// The `claudeAiOauth` object from the blob, if present (the swappable secret).
    pub fn claude_ai_oauth(&self) -> Option<&Value> {
        self.blob.get("claudeAiOauth").filter(|v| !v.is_null())
    }
}

/// Parse the non-secret descriptor out of a `claudeAiOauth` object.
pub fn descriptor_of(claude_ai_oauth: &Value) -> CredentialDescriptor {
    let o = claude_ai_oauth.as_object();
    CredentialDescriptor {
        subscription_type: o
            .and_then(|m| m.get("subscriptionType"))
            .and_then(Value::as_str)
            .map(str::to_string),
        rate_limit_tier: o
            .and_then(|m| m.get("rateLimitTier"))
            .and_then(Value::as_str)
            .map(str::to_string),
        expires_at: o.and_then(|m| m.get("expiresAt")).and_then(Value::as_i64),
    }
}

/// The credential-store keys Claude Code deletes together with `claudeAiOauth`
/// when it signs out (2.1.325, `performLogout`). They belong to the signed-in
/// account — `designOauth` is the `/design-login` token, `cloudSessionsOauth`
/// the cloud-sessions token — so a switch carries them with the account instead
/// of leaving the previous account's behind. `claudeAiOauth` is handled on its
/// own and is not in this list.
pub const ACCOUNT_BOUND_KEYS: [&str; 7] = [
    "designOauth",
    "cloudSessionsOauth",
    "cloudSessionsSignInEnded",
    "organizationUuid",
    "trustedDeviceToken",
    "trustedDeviceEnrolledAfterRefusalAtMs",
    "enterpriseGateway",
];

/// The account-bound keys present in a store blob. A `null` value counts as
/// absent.
pub fn account_bound_of(blob: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(obj) = blob.as_object() {
        for key in ACCOUNT_BOUND_KEYS {
            if let Some(v) = obj.get(key).filter(|v| !v.is_null()) {
                out.insert(key.to_string(), v.clone());
            }
        }
    }
    out
}

/// Make `root` hold `claude_ai_oauth` and exactly the account-bound keys given
/// in `account_bound`: a listed key is written when given (in place when it is
/// already there) and removed when not. Keys in `account_bound` that are not in
/// [`ACCOUNT_BOUND_KEYS`] are ignored, and every other key in `root` keeps its
/// value and position. Both store backends write through this one function.
pub(crate) fn apply_account(
    root: &mut Value,
    claude_ai_oauth: &Value,
    account_bound: &Map<String, Value>,
) {
    if !root.is_object() {
        *root = Value::Object(Map::new());
    }
    let Some(obj) = root.as_object_mut() else {
        return;
    };
    obj.insert("claudeAiOauth".to_string(), claude_ai_oauth.clone());
    for key in ACCOUNT_BOUND_KEYS {
        match account_bound.get(key).filter(|v| !v.is_null()) {
            Some(v) => {
                obj.insert(key.to_string(), v.clone());
            }
            None => {
                // `remove` under preserve_order is a swap_remove: it would move
                // the last key (often `mcpOAuth`) into this slot.
                obj.shift_remove(key);
            }
        }
    }
}

/// Abstraction over the OS-specific credential store. `read_blob` returns the
/// whole store (or `None` when absent); `write_blob` writes `claudeAiOauth` and
/// the account-bound keys through [`apply_account`] and PRESERVES `mcpOAuth` +
/// every other key.
pub trait CredentialBackend {
    fn read_blob(&self) -> Result<Option<Value>, CoreError>;
    fn write_blob(
        &self,
        claude_ai_oauth: &Value,
        account_bound: &Map<String, Value>,
    ) -> Result<(), CoreError>;
}

/// Linux/Windows: the credential is a `0600` JSON file.
pub struct FileBackend {
    path: PathBuf,
}

impl FileBackend {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl CredentialBackend for FileBackend {
    fn read_blob(&self) -> Result<Option<Value>, CoreError> {
        if !self.path.exists() {
            return Ok(None);
        }
        Ok(Some(atomic_fs::read_json_value(&self.path)?))
    }

    fn write_blob(
        &self,
        claude_ai_oauth: &Value,
        account_bound: &Map<String, Value>,
    ) -> Result<(), CoreError> {
        // Via write_json_preserving: mcpOAuth and every other top-level key keep
        // their value + position; atomic 0600 (G2, G4).
        let oauth = claude_ai_oauth.clone();
        let bound = account_bound.clone();
        atomic_fs::write_json_preserving(&self.path, Some(0o600), move |root| {
            apply_account(root, &oauth, &bound)
        })
    }
}

/// macOS: the credential is a Keychain generic password. CC reads the Keychain
/// first and deletes the plaintext file, so writing the file is futile (G3) —
/// write the Keychain item instead.
#[cfg(target_os = "macos")]
pub struct KeychainBackend {
    service: String,
    account: String,
}

#[cfg(target_os = "macos")]
impl KeychainBackend {
    fn entry(&self) -> Result<keyring::Entry, CoreError> {
        keyring::Entry::new(&self.service, &self.account)
            .map_err(|e| CoreError::Keyring(e.to_string()))
    }
}

#[cfg(target_os = "macos")]
impl CredentialBackend for KeychainBackend {
    fn read_blob(&self) -> Result<Option<Value>, CoreError> {
        match self.entry()?.get_password() {
            Ok(s) => {
                let v = serde_json::from_str(&s).map_err(|_| {
                    CoreError::CorruptFile("macOS Keychain credential".to_string())
                })?;
                Ok(Some(v))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CoreError::Keyring(e.to_string())),
        }
    }

    fn write_blob(
        &self,
        claude_ai_oauth: &Value,
        account_bound: &Map<String, Value>,
    ) -> Result<(), CoreError> {
        // Read-merge-write with the same key rules as the file store; mcpOAuth
        // and every other key are kept (G4).
        let mut root = self.read_blob()?.unwrap_or_else(|| Value::Object(Map::new()));
        apply_account(&mut root, claude_ai_oauth, account_bound);
        let serialized = serde_json::to_string(&root).map_err(CoreError::from)?;
        self.entry()?
            .set_password(&serialized)
            .map_err(|e| CoreError::Keyring(e.to_string()))
    }
}

/// The credential backend for the current OS.
pub fn active_backend() -> Box<dyn CredentialBackend> {
    #[cfg(target_os = "macos")]
    {
        let svc = paths::macos_keychain_service();
        Box::new(KeychainBackend {
            service: svc.service,
            account: svc.account,
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        Box::new(FileBackend::new(paths::credentials_path()))
    }
}

/// Read the live credential via the OS backend.
pub fn read_active() -> Result<ActiveCredential, CoreError> {
    read_active_from(active_backend().as_ref())
}

/// Read the live credential from a specific backend (injectable for the switch
/// flow + tests). Absent store -> empty blob + default (all-`None`) descriptor.
pub fn read_active_from(backend: &dyn CredentialBackend) -> Result<ActiveCredential, CoreError> {
    let blob = backend
        .read_blob()?
        .unwrap_or_else(|| Value::Object(Map::new()));
    let descriptor = blob
        .get("claudeAiOauth")
        .filter(|v| !v.is_null())
        .map(descriptor_of)
        .unwrap_or_default();
    Ok(ActiveCredential { blob, descriptor })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn seed(path: &std::path::Path, value: &Value) {
        atomic_fs::atomic_write(path, value.to_string().as_bytes(), Some(0o600)).unwrap();
    }

    #[test]
    fn write_blob_replaces_oauth_and_keeps_mcp_and_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".credentials.json");
        seed(
            &path,
            &json!({
                "claudeAiOauth": { "accessToken": "OLD-TOKEN", "rateLimitTier": "default_claude_max_5x" },
                "mcpOAuth": { "plugin:demo|h": { "accessToken": "MCP-TOKEN" } },
                "extra": { "keep": true }
            }),
        );

        let backend = FileBackend::new(&path);
        backend
            .write_blob(
                &json!({ "accessToken": "NEW-TOKEN", "rateLimitTier": "default_claude_max_20x" }),
                &Map::new(),
            )
            .unwrap();

        let after = atomic_fs::read_json_value(&path).unwrap();
        let obj = after.as_object().unwrap();
        // claudeAiOauth replaced wholesale.
        assert_eq!(obj["claudeAiOauth"]["accessToken"], json!("NEW-TOKEN"));
        assert_eq!(
            obj["claudeAiOauth"]["rateLimitTier"],
            json!("default_claude_max_20x")
        );
        // mcpOAuth and unrelated keys preserved (G4).
        assert_eq!(
            obj["mcpOAuth"],
            json!({ "plugin:demo|h": { "accessToken": "MCP-TOKEN" } })
        );
        assert_eq!(obj["extra"], json!({ "keep": true }));

        // Written at 0600.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn write_blob_carries_the_account_bound_keys_it_is_given() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".credentials.json");
        seed(
            &path,
            &json!({
                "claudeAiOauth": { "accessToken": "OLD-TOKEN" },
                "designOauth": { "refreshToken": "design-OLD" },
                "trustedDeviceToken": "device-OLD",
                "mcpOAuth": { "plugin:demo|h": { "accessToken": "MCP-TOKEN" } }
            }),
        );

        let mut bound = Map::new();
        bound.insert("designOauth".into(), json!({ "refreshToken": "design-NEW" }));
        FileBackend::new(&path)
            .write_blob(&json!({ "accessToken": "NEW-TOKEN" }), &bound)
            .unwrap();

        let after = atomic_fs::read_json_value(&path).unwrap();
        assert_eq!(after["claudeAiOauth"]["accessToken"], json!("NEW-TOKEN"));
        assert_eq!(after["designOauth"], json!({ "refreshToken": "design-NEW" }));
        assert!(after.get("trustedDeviceToken").is_none(), "the target has none");
        assert_eq!(after["mcpOAuth"]["plugin:demo|h"]["accessToken"], json!("MCP-TOKEN"));
    }

    #[test]
    fn apply_account_writes_listed_keys_and_removes_the_rest() {
        let mut root = json!({
            "claudeAiOauth": { "accessToken": "OLD" },
            "designOauth": { "refreshToken": "design-OLD" },
            "mcpOAuth": { "srv": { "accessToken": "MCP" } },
            "enterpriseGateway": { "token": "GW-OLD" },
            "extra": 1
        });
        let mut bound = Map::new();
        bound.insert("designOauth".into(), json!({ "refreshToken": "design-NEW" }));
        bound.insert("cloudSessionsOauth".into(), json!({ "organizationUuid": "org-1" }));
        bound.insert("notAccountBound".into(), json!("ignored"));

        apply_account(&mut root, &json!({ "accessToken": "NEW" }), &bound);

        let obj = root.as_object().unwrap();
        assert_eq!(obj["claudeAiOauth"], json!({ "accessToken": "NEW" }));
        assert_eq!(obj["designOauth"], json!({ "refreshToken": "design-NEW" }));
        assert_eq!(obj["cloudSessionsOauth"], json!({ "organizationUuid": "org-1" }));
        assert!(obj.get("enterpriseGateway").is_none(), "a key the account lacks is removed");
        assert!(obj.get("notAccountBound").is_none(), "keys outside the list are never written");
        assert_eq!(obj["mcpOAuth"], json!({ "srv": { "accessToken": "MCP" } }));
        // Replaced keys stay in place, a removal does not move the last key into
        // the gap, and a new key goes to the end.
        let keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            vec!["claudeAiOauth", "designOauth", "mcpOAuth", "extra", "cloudSessionsOauth"]
        );
    }

    #[test]
    fn account_bound_of_takes_only_listed_non_null_keys() {
        let blob = json!({
            "claudeAiOauth": { "accessToken": "A" },
            "designOauth": { "refreshToken": "d" },
            "organizationUuid": null,
            "mcpOAuth": {}
        });
        let bound = account_bound_of(&blob);
        assert_eq!(bound.keys().map(String::as_str).collect::<Vec<_>>(), vec!["designOauth"]);
    }

    #[test]
    fn read_active_descriptor_parses_tier_and_expiry_without_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".credentials.json");
        seed(
            &path,
            &json!({
                "claudeAiOauth": {
                    "accessToken": "SECRET-ACCESS",
                    "refreshToken": "SECRET-REFRESH",
                    "expiresAt": 1_750_000_000_000i64,
                    "subscriptionType": "max",
                    "rateLimitTier": "default_claude_max_20x"
                },
                "mcpOAuth": {}
            }),
        );

        let active = read_active_from(&FileBackend::new(&path)).unwrap();
        assert_eq!(active.descriptor.subscription_type.as_deref(), Some("max"));
        assert_eq!(
            active.descriptor.rate_limit_tier.as_deref(),
            Some("default_claude_max_20x")
        );
        assert_eq!(active.descriptor.expires_at, Some(1_750_000_000_000));

        // The descriptor must not carry any token material.
        let rendered = format!("{:?}", active.descriptor);
        assert!(!rendered.contains("SECRET-ACCESS"));
        assert!(!rendered.contains("SECRET-REFRESH"));
        assert!(!rendered.contains("accessToken"));
    }

    #[test]
    fn read_active_missing_store_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("absent.json");
        let active = read_active_from(&FileBackend::new(&path)).unwrap();
        assert!(active.claude_ai_oauth().is_none());
        assert_eq!(active.descriptor, CredentialDescriptor::default());
    }
}
