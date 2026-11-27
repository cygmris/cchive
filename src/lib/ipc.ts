/**
 * Typed IPC client — the single place the React shell calls the privileged Rust
 * core.
 *
 * Each wrapper invokes one `#[tauri::command]` and is guarded by {@link isTauri}:
 * in a plain browser (`vite dev`, the gallery, unit tests without a mock) there
 * is no Tauri runtime, so the call throws a clear error instead of hanging. Every
 * return carries labels + non-secret metadata only — tokens never cross this
 * boundary (they stay in the OS keyring + the on-disk credential files).
 *
 * `applyProvider`'s `env` argument is the only secret-bearing value here, and it
 * travels webview → Rust (an input that gets written to `settings.json`); it is
 * never returned.
 */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";

import type {
  AccountMeta,
  ActiveIdentity,
  CodexAccountMeta,
  CodexDaemonStatus,
  CodexIdentity,
  GrokAccountMeta,
  GrokIdentity,
  GrokUsageSummary,
  CodexProviderConfigView,
  CodexProviderInput,
  CodexProviderMeta,
  ActivityEntry,
  BackupEntry,
  EnvOverrides,
  ImportSummary,
  LatencyResult,
  McpServer,
  McpServerInput,
  MemoryDoc,
  MemoryScope,
  NotificationKind,
  NotificationState,
  Project,
  ProjectSettings,
  ProviderConfigInput,
  ProviderConfigView,
  ProviderMeta,
  Resource,
  ResourceDetail,
  ResourceKind,
  SettingsSummary,
  SwitchResult,
  UsageSummary,
} from "./types";


/** Throw a clear error when invoked outside the Tauri runtime. */
function ensureTauri(command: string): void {
  if (!isTauri()) {
    throw new Error(
      `cchive IPC "${command}" requires the Tauri runtime and is unavailable in a plain browser.`,
    );
  }
}

/** List saved accounts (non-secret metadata only). */
export function listAccounts(): Promise<AccountMeta[]> {
  ensureTauri("list_accounts");
  return invoke<AccountMeta[]>("list_accounts");
}

/** Report who the active session currently is (label/email/tier/model/expiry). */
export function getActiveIdentity(): Promise<ActiveIdentity> {
  ensureTauri("get_active_identity");
  return invoke<ActiveIdentity>("get_active_identity");
}

/** Capture the currently-logged-in account into the vault + account index. */
export function addAccountFromActive(): Promise<AccountMeta> {
  ensureTauri("add_account_from_active");
  return invoke<AccountMeta>("add_account_from_active");
}

/** Switch the active subscription account to `id`. */
export function switchAccount(id: string): Promise<SwitchResult> {
  ensureTauri("switch_account");
  return invoke<SwitchResult>("switch_account", { id });
}

/** Remove a saved account from the vault + account index. */
export function removeAccount(id: string): Promise<void> {
  ensureTauri("remove_account");
  return invoke<void>("remove_account", { id });
}

/** List saved Codex accounts (non-secret metadata only). */
export function listCodexAccounts(): Promise<CodexAccountMeta[]> {
  ensureTauri("list_codex_accounts");
  return invoke<CodexAccountMeta[]>("list_codex_accounts");
}

/** Report the active Codex identity (label/email/plan/expiry). */
export function getActiveCodexIdentity(): Promise<CodexIdentity> {
  ensureTauri("get_active_codex_identity");
  return invoke<CodexIdentity>("get_active_codex_identity");
}

/** Capture the currently-signed-in Codex account into the vault + index. */
export function addCodexAccountFromActive(): Promise<CodexAccountMeta> {
  ensureTauri("add_codex_account_from_active");
  return invoke<CodexAccountMeta>("add_codex_account_from_active");
}

/** Switch the active Codex account to `id`; returns the new active identity. */
export function switchCodexAccount(id: string): Promise<CodexIdentity> {
  ensureTauri("switch_codex_account");
  return invoke<CodexIdentity>("switch_codex_account", { id });
}

/** Remove a saved Codex account from the vault + index. */
export function removeCodexAccount(id: string): Promise<void> {
  ensureTauri("remove_codex_account");
  return invoke<void>("remove_codex_account", { id });
}

/** List saved Grok accounts (non-secret metadata only). */
export function listGrokAccounts(): Promise<GrokAccountMeta[]> {
  ensureTauri("list_grok_accounts");
  return invoke<GrokAccountMeta[]>("list_grok_accounts");
}

/** Report the active Grok identity (label/email/plan/expiry). */
export function getActiveGrokIdentity(): Promise<GrokIdentity> {
  ensureTauri("get_active_grok_identity");
  return invoke<GrokIdentity>("get_active_grok_identity");
}

/** Capture the currently-signed-in Grok account into the vault + index. */
export function addGrokAccountFromActive(): Promise<GrokAccountMeta> {
  ensureTauri("add_grok_account_from_active");
  return invoke<GrokAccountMeta>("add_grok_account_from_active");
}

/** Switch the active Grok account to `id`; returns the new active identity. */
export function switchGrokAccount(id: string): Promise<GrokIdentity> {
  ensureTauri("switch_grok_account");
  return invoke<GrokIdentity>("switch_grok_account", { id });
}

/** Remove a saved Grok account from the vault + index. */
export function removeGrokAccount(id: string): Promise<void> {
  ensureTauri("remove_grok_account");
  return invoke<void>("remove_grok_account", { id });
}

/** List saved Codex providers (gateway routing metadata; no keys). */
export function listCodexProviders(): Promise<CodexProviderMeta[]> {
  ensureTauri("list_codex_providers");
  return invoke<CodexProviderMeta[]>("list_codex_providers");
}

/** Read one Codex provider as a key-free view. */
export function getCodexProvider(id: string): Promise<CodexProviderConfigView> {
  ensureTauri("get_codex_provider");
  return invoke<CodexProviderConfigView>("get_codex_provider", { id });
}

/** Upsert a Codex provider; `token` is sent only when the user (re)types the key. */
export function saveCodexProvider(
  input: CodexProviderInput,
  token?: string,
): Promise<CodexProviderConfigView> {
  ensureTauri("save_codex_provider");
  return invoke<CodexProviderConfigView>("save_codex_provider", { input, token });
}

/** Delete a Codex provider + its vaulted key. */
export function deleteCodexProvider(id: string): Promise<void> {
  ensureTauri("delete_codex_provider");
  return invoke<void>("delete_codex_provider", { id });
}

/** Apply a Codex provider — point Codex at the gateway (writes config.toml). */
export function applyCodexProvider(id: string): Promise<void> {
  ensureTauri("apply_codex_provider");
  return invoke<void>("apply_codex_provider", { id });
}

/** Clear the active Codex provider — back to the Codex account. */
export function clearCodexProvider(): Promise<void> {
  ensureTauri("clear_codex_provider");
  return invoke<void>("clear_codex_provider");
}

/** Whether the Codex daemon is running and predates the last gateway change. */
export function codexDaemonStatus(): Promise<CodexDaemonStatus> {
  ensureTauri("codex_daemon_status");
  return invoke<CodexDaemonStatus>("codex_daemon_status");
}

/** Restart the Codex daemon (interrupts running Codex sessions). */
export function restartCodexDaemon(): Promise<void> {
  ensureTauri("restart_codex_daemon");
  return invoke<void>("restart_codex_daemon");
}

/** Dev/testing: the screen to open on launch (from `CCHIVE_INITIAL_SCREEN`).
 * Returns null off-Tauri or when unset — a screenshot harness sets it to boot
 * straight onto a screen with no synthetic navigation. */
export function getInitialScreen(): Promise<string | null> {
  if (!isTauri()) return Promise.resolve(null);
  return invoke<string | null>("get_initial_screen");
}

/** List configured API-provider presets (non-secret metadata only). */
export function listProviders(): Promise<ProviderMeta[]> {
  ensureTauri("list_providers");
  return invoke<ProviderMeta[]>("list_providers");
}

/** Read one saved provider as a token-free view (full payload + `hasToken`). */
export function getProvider(id: string): Promise<ProviderConfigView> {
  ensureTauri("get_provider");
  return invoke<ProviderConfigView>("get_provider", { id });
}

/**
 * Create or replace a provider (upsert), returning the saved token-free view.
 * `token` is the only secret-bearing value here: pass it ONLY when the user
 * (re)types it; omit it to leave any existing vaulted token untouched. It travels
 * webview → Rust (input only, written to the vault) and is never echoed back.
 */
export function saveProvider(
  input: ProviderConfigInput,
  token?: string,
): Promise<ProviderConfigView> {
  ensureTauri("save_provider");
  return invoke<ProviderConfigView>("save_provider", { input, token });
}

/** Delete a provider from the index and its vaulted token (idempotent). */
export function deleteProvider(id: string): Promise<void> {
  ensureTauri("delete_provider");
  return invoke<void>("delete_provider", { id });
}

/**
 * Activate a provider preset by merging `env` into `settings.json`.
 * `env` is an input-only block (may include the provider key); it is never echoed
 * back.
 */
export function applyProvider(
  meta: ProviderMeta,
  env: Record<string, string>,
): Promise<void> {
  ensureTauri("apply_provider");
  return invoke<void>("apply_provider", { meta, env });
}

/** Reset to the subscription by removing only the provider's `env` keys. */
export function clearProvider(): Promise<void> {
  ensureTauri("clear_provider");
  return invoke<void>("clear_provider");
}

/** Non-secret summary of `settings.json` (model, has-env, top-level keys). */
export function readSettingsSummary(): Promise<SettingsSummary> {
  ensureTauri("read_settings_summary");
  return invoke<SettingsSummary>("read_settings_summary");
}

/** Detect auth-relevant env vars that override or relocate what cchive writes. */
export function detectEnvOverrides(): Promise<EnvOverrides> {
  ensureTauri("detect_env_overrides");
  return invoke<EnvOverrides>("detect_env_overrides");
}

/**
 * Export the cchive setup to a single JSON file the user picks via the native
 * save dialog, then atomically write it through `export_config`. Returns the
 * chosen path, or `null` when the dialog was cancelled (a no-op).
 *
 * SAFETY: the written document is secret-free — providers carry no key, accounts
 * no token. No secret crosses this boundary (the core never reads the keyring).
 */
export async function exportConfig(): Promise<string | null> {
  ensureTauri("export_config");
  const path = await save({
    title: "Export cchive configuration",
    defaultPath: "cchive-config.json",
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (path == null) return null;
  await invoke<void>("export_config", { path });
  return path;
}

/**
 * Import a cchive setup from a JSON file the user picks via the native open
 * dialog, merging it back through `import_config`. Returns the {@link ImportSummary}
 * counts, or `null` when the dialog was cancelled (a no-op).
 *
 * SAFETY: the core writes providers KEYLESS and applies only allow-listed prefs;
 * no secret is ever written. A foreign/invalid header is rejected pre-apply.
 */
export async function importConfig(): Promise<ImportSummary | null> {
  ensureTauri("import_config");
  const selected = await open({
    title: "Import cchive configuration",
    multiple: false,
    directory: false,
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  const path = Array.isArray(selected) ? selected[0] : selected;
  if (path == null) return null;
  return invoke<ImportSummary>("import_config", { path });
}

/** List the rotating Claude-file backups newest-first (timestamp + size + name). */
export function listBackups(): Promise<BackupEntry[]> {
  ensureTauri("list_backups");
  return invoke<BackupEntry[]>("list_backups");
}

/**
 * How many legacy credential backups (`.credentials.json.cchive.bak.*`) are
 * still on disk. Earlier versions wrote one before every switch.
 */
export function countLegacyCredentialBackups(): Promise<number> {
  ensureTauri("count_legacy_credential_backups");
  return invoke<number>("count_legacy_credential_backups");
}

/**
 * Delete every legacy credential backup, returning how many went. They are not
 * restore points: each holds a refresh token the server has already replaced.
 */
export function purgeLegacyCredentialBackups(): Promise<number> {
  ensureTauri("purge_legacy_credential_backups");
  return invoke<number>("purge_legacy_credential_backups");
}

/**
 * Restore the backup `id` back to its original Claude file (snapshotting the
 * current state first so it stays recoverable). Touches only Claude file content.
 */
export function restoreBackup(id: string): Promise<void> {
  ensureTauri("restore_backup");
  return invoke<void>("restore_backup", { id });
}

/**
 * Measure the round-trip latency to a provider `baseUrl`. The probe sends NO auth
 * header, so nothing secret crosses this boundary — only timing + the (optional)
 * HTTP status come back.
 */
export function testLatency(baseUrl: string): Promise<LatencyResult> {
  ensureTauri("test_latency");
  return invoke<LatencyResult>("test_latency", { baseUrl });
}

/**
 * Aggregate local token usage from `~/.claude/projects/**` over the last
 * `rangeDays` days (0 ⇒ the core's default of 30). The core streams the session
 * logs and returns numbers only — token counts, model ids, dates, an estimated
 * cost — never a credential.
 */
export function readUsage(rangeDays: number): Promise<UsageSummary> {
  ensureTauri("read_usage");
  return invoke<UsageSummary>("read_usage", { rangeDays });
}

/**
 * Aggregate Grok spend from `$GROK_HOME/sessions` `updates.jsonl` files plus the
 * weekly credit percent from `unified.jsonl`. Numbers only — never a credential.
 */
export function readGrokUsage(rangeDays: number): Promise<GrokUsageSummary> {
  ensureTauri("read_grok_usage");
  return invoke<GrokUsageSummary>("read_grok_usage", { rangeDays });
}

/**
 * Aggregate Codex tokens from `$CODEX_HOME/sessions` rollout jsonl files.
 * Same wire shape as Grok; costUsd is always 0. Numbers only.
 */
export function readCodexUsage(rangeDays: number): Promise<GrokUsageSummary> {
  ensureTauri("read_codex_usage");
  return invoke<GrokUsageSummary>("read_codex_usage", { rangeDays });
}

/**
 * List global MCP servers: enabled (from `~/.claude.json` `mcpServers`) + disabled
 * (from the cchive stash), each normalized. `.credentials.json`/`mcpOAuth`
 * untouched.
 */
export function listMcpServers(): Promise<McpServer[]> {
  ensureTauri("list_mcp_servers");
  return invoke<McpServer[]>("list_mcp_servers");
}

/**
 * Create or replace a global MCP server (always enabled), returning the saved
 * normalized server. Writes `~/.claude.json` `mcpServers` atomically, preserving
 * every other key. The `env` block in `input` is the user's own per-server config
 * (input only; written to `~/.claude.json`).
 */
export function saveMcpServer(input: McpServerInput): Promise<McpServer> {
  ensureTauri("save_mcp_server");
  return invoke<McpServer>("save_mcp_server", { input });
}

/** Delete a global MCP server by name (from both `~/.claude.json` and the stash). */
export function deleteMcpServer(name: string): Promise<void> {
  ensureTauri("delete_mcp_server");
  return invoke<void>("delete_mcp_server", { name });
}

/**
 * Enable/disable a global MCP server by moving its definition between
 * `~/.claude.json` `mcpServers` and the disabled stash (never losing it).
 */
export function setMcpEnabled(name: string, on: boolean): Promise<void> {
  ensureTauri("set_mcp_enabled");
  return invoke<void>("set_mcp_enabled", { name, on });
}

/**
 * List markdown resources of one `kind`: agents/commands (`*.md`) or skills
 * (`<name>/SKILL.md`, plus the cchive stash as disabled). Each is summarized from
 * its frontmatter + body. Touches ONLY `~/.claude/{agents,commands,skills}` + the
 * stash — credentials/`mcpOAuth` are never read.
 */
export function listResources(kind: ResourceKind): Promise<Resource[]> {
  ensureTauri("list_resources");
  return invoke<Resource[]>("list_resources", { kind });
}

/** Read one resource's raw `.md` + parsed meta (for the markdown editor). */
export function getResource(
  kind: ResourceKind,
  name: string,
): Promise<ResourceDetail> {
  ensureTauri("get_resource");
  return invoke<ResourceDetail>("get_resource", { kind, name });
}

/**
 * Atomically write a resource's `.md` to its path (skills → `<name>/SKILL.md`).
 * `raw` is plain markdown the user edits as-is — never a credential.
 */
export function saveResource(
  kind: ResourceKind,
  name: string,
  raw: string,
): Promise<void> {
  ensureTauri("save_resource");
  return invoke<void>("save_resource", { kind, name, raw });
}

/** Delete a resource (the `.md` file, or the whole skill folder). Idempotent. */
export function deleteResource(
  kind: ResourceKind,
  name: string,
): Promise<void> {
  ensureTauri("delete_resource");
  return invoke<void>("delete_resource", { kind, name });
}

/**
 * Enable/disable a skill by MOVING its folder between `~/.claude/skills/<name>/`
 * and the cchive stash (never deleted).
 */
export function setSkillEnabled(name: string, on: boolean): Promise<void> {
  ensureTauri("set_skill_enabled");
  return invoke<void>("set_skill_enabled", { name, on });
}

/**
 * Read the `CLAUDE.md` for `scope` → `{ path, content }` (`content` empty when the
 * file is absent). Touches ONLY `~/.claude/CLAUDE.md` or `<project>/CLAUDE.md` —
 * plain markdown, never a credential.
 */
export function readMemory(scope: MemoryScope): Promise<MemoryDoc> {
  ensureTauri("read_memory");
  return invoke<MemoryDoc>("read_memory", { scope });
}

/**
 * Atomically write `content` to the `CLAUDE.md` for `scope` (create if absent).
 * `content` is plain markdown the user edits as-is — never a credential.
 */
export function writeMemory(scope: MemoryScope, content: string): Promise<void> {
  ensureTauri("write_memory");
  return invoke<void>("write_memory", { scope, content });
}

/**
 * List the projects discovered in `~/.claude.json` `projects` (empty when the file
 * is absent or malformed). Reads ONLY the `projects` map + probes each
 * `<project>/.claude/settings.local.json` for existence — credentials untouched.
 */
export function listProjects(): Promise<Project[]> {
  ensureTauri("list_projects");
  return invoke<Project[]>("list_projects");
}

/** Read a project's `.claude/settings.local.json` raw text (`"{}"` if absent). */
export function readProjectSettings(path: string): Promise<ProjectSettings> {
  ensureTauri("read_project_settings");
  return invoke<ProjectSettings>("read_project_settings", { path });
}

/**
 * Append a label-only `{ kind, message }` entry to the capped recent-activity log
 * (newest 50, in the cchive config dir). `message` carries a display label only —
 * never a token.
 */
export function appendActivity(kind: string, message: string): Promise<void> {
  ensureTauri("append_activity");
  return invoke<void>("append_activity", { kind, message });
}

/** Read up to `limit` activity entries, newest-first (empty when absent/corrupt). */
export function readActivity(limit: number): Promise<ActivityEntry[]> {
  ensureTauri("read_activity");
  return invoke<ActivityEntry[]>("read_activity", { limit });
}

/**
 * Validate `raw` is JSON, then atomically write it to the project's
 * `.claude/settings.local.json` (creating `.claude/`). Rejects invalid JSON. The
 * raw text is the user's own per-project settings — never a credential.
 */
export function writeProjectSettings(
  path: string,
  raw: string,
): Promise<void> {
  ensureTauri("write_project_settings");
  return invoke<void>("write_project_settings", { path, raw });
}

/**
 * Derive which cchive-marked notification hooks are installed in
 * `~/.claude/settings.json` `hooks` (booleans only; reads, never writes).
 */
export function readNotificationState(): Promise<NotificationState> {
  ensureTauri("read_notification_state");
  return invoke<NotificationState>("read_notification_state");
}

/**
 * Install (`on`) or remove (`!on`) the cchive-marked hook for `kind`, touching
 * ONLY the mapped `hooks` event in `settings.json` (the user's hooks + every
 * other key are preserved; atomic write).
 */
export function setNotification(
  kind: NotificationKind,
  on: boolean,
): Promise<void> {
  ensureTauri("set_notification");
  return invoke<void>("set_notification", { kind, on });
}

/**
 * Whether cchive is registered to launch at login. Reads the OS autostart entry
 * (a LaunchAgent / registry entry / `.desktop` file); an unsupported environment
 * reports `false`. Touches no credentials and no `~/.claude` files.
 */
export function getAutostart(): Promise<boolean> {
  ensureTauri("get_autostart");
  return invoke<boolean>("get_autostart");
}

/**
 * Register (`on`) or remove (`!on`) cchive's own launch-at-login entry. The only
 * on-disk effect is the OS autostart entry for this app.
 */
export function setAutostart(on: boolean): Promise<void> {
  ensureTauri("set_autostart");
  return invoke<void>("set_autostart", { on });
}

/** Human-readable body fired by the Test action, per kind (matches the hook). */
const NOTIFICATION_BODIES: Record<NotificationKind, string> = {
  completion: "Claude Code finished a task",
  general: "Claude Code sent a message",
  toolUse: "Claude Code is running a tool",
};

/**
 * Fire a live desktop notification previewing `kind` via the Tauri notification
 * plugin. Requests permission first; throws when permission is denied so the
 * caller can surface a hint. Writes nothing.
 */
export async function testNotification(kind: NotificationKind): Promise<void> {
  ensureTauri("test_notification");
  let granted = await isPermissionGranted();
  if (!granted) {
    granted = (await requestPermission()) === "granted";
  }
  if (!granted) {
    throw new Error("Notification permission was denied.");
  }
  sendNotification({ title: "cchive", body: NOTIFICATION_BODIES[kind] });
}
