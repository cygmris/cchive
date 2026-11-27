//! cchive backend entry point.
//!
//! S1 keeps the Rust side intentionally minimal: open the window, register the
//! single-instance guard (first) and the store plugin (for non-secret prefs).
//! S14 adds the system-tray quick-switch (desktop only).

mod commands;
mod core;
mod model;
#[cfg(desktop)]
mod tray;
#[cfg(target_os = "linux")]
mod gpu_probe;

/// Redraw the tray menu so it reflects the state a command just wrote.
///
/// The tray menu is a snapshot (see `tray::build_menu`), so every mutation the
/// tray can show — the account/provider lists, which one is live — must call
/// this or the tray keeps drawing the pre-mutation truth. Best-effort and
/// infallible: a redraw that fails must never fail the command. No-op off-desktop.
pub(crate) fn refresh_tray<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(desktop)]
    tray::rebuild_menu(app);
    #[cfg(not(desktop))]
    let _ = app;
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Choose the WebKitGTK render path before GTK starts; on a driver/card
    // seen for the first time this may probe in a child process.
    #[cfg(target_os = "linux")]
    gpu_probe::prepare();

    let mut builder = tauri::Builder::default();

    // Single-instance must be the FIRST plugin registered; on a second launch
    // it focuses the existing window instead of spawning a duplicate.
    #[cfg(desktop)]
    {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
                tray::show_main_window(app);
            }))
            // Launch-at-login: a LaunchAgent on macOS (the default launcher);
            // `--autostart` lets the app tell a login-triggered start apart later.
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                Some(vec!["--autostart"]),
            ));
    }

    builder
        // Non-secret key/value store (UI prefs, account metadata, ordering).
        .plugin(tauri_plugin_store::Builder::new().build())
        // Desktop notifications for the Notifications screen's Test action.
        .plugin(tauri_plugin_notification::init())
        // Opens the "Report an issue" link (Settings) in the default browser.
        .plugin(tauri_plugin_opener::init())
        // Native open/save dialogs for the Settings export/import flow.
        .plugin(tauri_plugin_dialog::init())
        // Build the system tray (icon + dynamic quick-switch menu) once the app
        // is ready. Desktop only; tray actions reuse the safe core::switch path.
        .setup(|app| {
            #[cfg(desktop)]
            tray::build_tray(app.handle())?;
            commands::grok::spawn_saved_copy_sync(app.handle().clone());
            Ok(())
        })
        // The first finished page load is the evidence the render path works.
        .on_page_load(|_webview, payload| {
            #[cfg(target_os = "linux")]
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                gpu_probe::on_page_ready();
            }
            #[cfg(not(target_os = "linux"))]
            let _ = payload;
        })
        // The narrow, typed command surface. Every return carries labels +
        // non-secret metadata only; tokens never cross IPC to the webview.
        .invoke_handler(tauri::generate_handler![
            commands::accounts::list_accounts,
            commands::accounts::get_active_identity,
            commands::accounts::add_account_from_active,
            commands::accounts::switch_account,
            commands::accounts::remove_account,
            commands::accounts::count_legacy_credential_backups,
            commands::accounts::purge_legacy_credential_backups,
            commands::codex::list_codex_accounts,
            commands::codex::get_active_codex_identity,
            commands::codex::add_codex_account_from_active,
            commands::codex::switch_codex_account,
            commands::codex::remove_codex_account,
            commands::codex::list_codex_providers,
            commands::codex::get_codex_provider,
            commands::codex::save_codex_provider,
            commands::codex::delete_codex_provider,
            commands::codex::apply_codex_provider,
            commands::codex::clear_codex_provider,
            commands::codex::codex_daemon_status,
            commands::codex::restart_codex_daemon,
            commands::grok::list_grok_accounts,
            commands::grok::get_active_grok_identity,
            commands::grok::add_grok_account_from_active,
            commands::grok::switch_grok_account,
            commands::grok::remove_grok_account,
            commands::providers::list_providers,
            commands::providers::get_provider,
            commands::providers::save_provider,
            commands::providers::delete_provider,
            commands::providers::apply_provider,
            commands::providers::clear_provider,
            commands::portable::export_config,
            commands::portable::import_config,
            commands::backups::list_backups,
            commands::backups::restore_backup,
            commands::latency::test_latency,
            commands::mcp::list_mcp_servers,
            commands::mcp::save_mcp_server,
            commands::mcp::delete_mcp_server,
            commands::mcp::set_mcp_enabled,
            commands::resources::list_resources,
            commands::resources::get_resource,
            commands::resources::save_resource,
            commands::resources::delete_resource,
            commands::resources::set_skill_enabled,
            commands::settings::read_settings_summary,
            commands::settings::detect_env_overrides,
            commands::settings::get_initial_screen,
            commands::usage::read_usage,
            commands::usage::read_grok_usage,
            commands::usage::read_codex_usage,
            commands::memory::read_memory,
            commands::memory::write_memory,
            commands::projects::list_projects,
            commands::projects::read_project_settings,
            commands::projects::write_project_settings,
            commands::activity::append_activity,
            commands::activity::read_activity,
            commands::notifications::read_notification_state,
            commands::notifications::set_notification,
            commands::notifications::test_notification,
            #[cfg(desktop)]
            commands::app_prefs::get_autostart,
            #[cfg(desktop)]
            commands::app_prefs::set_autostart,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the cchive application");
}
