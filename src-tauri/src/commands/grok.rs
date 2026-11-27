//! Grok account commands: list, active identity, add-from-active, switch, remove.
//!
//! Same SAFETY CONTRACT as the Claude/Codex account commands: every return
//! carries labels + non-secret metadata only; the `auth.json` payload (`key` /
//! `refresh_token`) stays in the Rust core and never crosses this IPC boundary.

use std::time::Duration;

use tauri::{AppHandle, Runtime};

use super::{read_index, write_index};
use crate::core::grok;
use crate::model::{CoreError, GrokAccountMeta, GrokIdentity};

/// Store file + key holding the non-secret Grok account index (no tokens).
const GROK_ACCOUNTS_FILE: &str = "cchive-grok-accounts.json";
const GROK_ACCOUNTS_KEY: &str = "grokAccounts";

/// List saved Grok accounts as non-secret metadata.
/// On-disk effect: reads the Grok index from the cchive store; no auth I/O.
#[tauri::command]
pub fn list_grok_accounts<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<GrokAccountMeta>, CoreError> {
    read_index(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY)
}

fn now_ms() -> i64 {
    crate::core::atomic_fs::now_millis() as i64
}

/// Record in the index that the saved copy of account `id` was just rewritten
/// from the live `auth.json`.
fn mark_saved<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), CoreError> {
    let mut accounts: Vec<GrokAccountMeta> =
        read_index(app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY)?;
    let Some(account) = accounts.iter_mut().find(|a| a.id == id) else {
        return Ok(());
    };
    account.saved_at = Some(now_ms());
    write_index(app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY, &accounts)
}

/// How often the background thread looks at the live `auth.json`.
const SAVED_COPY_SYNC_INTERVAL: Duration = Duration::from_secs(300);

/// Keep the saved copy of the live Grok account in step with `auth.json` for as
/// long as cchive runs: grok rewrites the file each time it refreshes its tokens,
/// and `grok login` can replace the account without cchive being involved.
/// On-disk effect: when `auth.json` changed since the last look, its login is a
/// saved account and the copy differs, rewrites that account's keyring copy and
/// its `savedAt`.
pub fn spawn_saved_copy_sync<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let mut synced_mtime = None;
        loop {
            if let Some(id) = grok::sync_live_grok_account_if_changed(&mut synced_mtime) {
                let _ = mark_saved(&app, &id);
            }
            std::thread::sleep(SAVED_COPY_SYNC_INTERVAL);
        }
    });
}

/// Report the active Grok identity (label/email/plan/expiry).
/// On-disk effect: reads `~/.grok/auth.json` and the billing log tail; writes nothing.
#[tauri::command]
pub fn get_active_grok_identity() -> Result<GrokIdentity, CoreError> {
    grok::read_active_grok_identity()
}

/// Capture the currently-signed-in Grok account into the vault and the index.
/// On-disk effect: writes the secret `auth.json` payload to the OS keyring
/// (`app.cchive.grok.accounts`) and upserts the non-secret meta into the store.
#[tauri::command]
pub fn add_grok_account_from_active<R: Runtime>(
    app: AppHandle<R>,
) -> Result<GrokAccountMeta, CoreError> {
    let mut meta = grok::add_grok_account_from_active()?;
    meta.saved_at = Some(now_ms());
    let mut accounts: Vec<GrokAccountMeta> =
        read_index(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY)?;
    accounts.retain(|a| a.id != meta.id);
    accounts.push(meta.clone());
    write_index(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY, &accounts)?;
    Ok(meta)
}

/// Switch the active Grok account to `id`.
/// On-disk effect: first saves the outgoing account's live tokens back to its
/// keyring copy, then backs up and atomically rewrites `~/.grok/auth.json`;
/// rolls back if that write fails. Then records `savedAt` / `lastUsed` in the
/// index — the switch has already happened by then, so an index failure does
/// not fail it. Touches no Claude/Codex file and no Grok config.
#[tauri::command]
pub fn switch_grok_account<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> Result<GrokIdentity, CoreError> {
    let (identity, outgoing) = grok::switch_grok_account(&id)?;
    if let Ok(mut accounts) =
        read_index::<R, GrokAccountMeta>(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY)
    {
        let now = now_ms();
        for account in accounts.iter_mut() {
            if outgoing.as_deref() == Some(account.id.as_str()) {
                account.saved_at = Some(now);
            }
            if account.id == id {
                account.last_used = Some(now);
            }
        }
        let _ = write_index(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY, &accounts);
    }
    Ok(identity)
}

/// Remove a saved Grok account from the vault and the index.
/// On-disk effect: deletes the secret from the OS keyring and drops the matching
/// meta from the store; the live `~/.grok/auth.json` is untouched.
#[tauri::command]
pub fn remove_grok_account<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), CoreError> {
    grok::remove_grok_account(&id)?;
    let mut accounts: Vec<GrokAccountMeta> =
        read_index(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY)?;
    accounts.retain(|a| a.id != id);
    write_index(&app, GROK_ACCOUNTS_FILE, GROK_ACCOUNTS_KEY, &accounts)
}
