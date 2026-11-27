//! The Codex app-server daemon, as far as cchive needs to know about it.
//!
//! `codex app-server --listen unix://` is a long-lived process the Codex TUI
//! talks to. For a provider that is not the current default it uses the provider
//! definitions it loaded at startup, not the current `config.toml` — so a gateway
//! table cchive wrote after the daemon started is unknown to it, and resuming a
//! session on that gateway fails with `modelProviderNotConfigured` once the
//! gateway is no longer the default. Restarting the daemon fixes it.
//!
//! Two timestamps decide whether a restart is needed, both read off the
//! filesystem: the control-socket symlink (the daemon recreates it on every
//! start) and a marker file cchive touches whenever an apply changes a table.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use super::paths;
use crate::model::{CodexDaemonStatus, CoreError};

/// `<codex_dir>/app-server-control/app-server-control.sock` — a symlink to the
/// daemon's Unix socket.
pub fn control_socket_path() -> PathBuf {
    paths::codex_dir()
        .join("app-server-control")
        .join("app-server-control.sock")
}

/// Record "a gateway table changed just now" (the marker's mtime is the value).
pub fn mark_gateway_written(marker: &Path) -> Result<(), CoreError> {
    std::fs::write(marker, b"").map_err(|e| CoreError::Io(e.to_string()))
}

/// Whether the daemon is running, and whether it started before the last
/// gateway-table change. Never errors: anything unreadable means "no prompt".
pub fn status_at(socket: &Path, marker: &Path) -> CodexDaemonStatus {
    let running = is_listening(socket);
    let started = std::fs::symlink_metadata(socket).and_then(|m| m.modified()).ok();
    let written = std::fs::metadata(marker).and_then(|m| m.modified()).ok();
    CodexDaemonStatus {
        running,
        needs_restart: running && started_before(started, written),
    }
}

fn started_before(started: Option<SystemTime>, written: Option<SystemTime>) -> bool {
    matches!((started, written), (Some(s), Some(w)) if s < w)
}

#[cfg(unix)]
fn is_listening(socket: &Path) -> bool {
    std::os::unix::net::UnixStream::connect(socket).is_ok()
}

/// The control socket is a Unix socket; elsewhere there is nothing to probe.
#[cfg(not(unix))]
fn is_listening(_socket: &Path) -> bool {
    false
}

/// Run `codex app-server daemon restart`. Blocks for a few seconds — call it
/// off the UI thread. Interrupts running Codex sessions; the caller confirms.
pub fn restart() -> Result<(), CoreError> {
    let managed = paths::codex_dir().join("packages/app-server-daemon/current/bin/codex");
    let program = if managed.exists() { managed } else { PathBuf::from("codex") };
    let out = Command::new(&program)
        .args(["app-server", "daemon", "restart"])
        .output()
        .map_err(|e| CoreError::Io(format!("couldn't run {}: {e}", program.display())))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let detail = if stderr.trim().is_empty() { stdout } else { stderr };
    Err(CoreError::Io(format!(
        "codex app-server daemon restart failed: {}",
        detail.trim().lines().last().unwrap_or("no output")
    )))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::time::Duration;

    /// A listening socket behind a symlink, like the daemon's control socket.
    fn daemon(dir: &Path) -> (UnixListener, PathBuf) {
        let real = dir.join("real.sock");
        let listener = UnixListener::bind(&real).unwrap();
        let link = dir.join("control.sock");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        (listener, link)
    }

    fn tick() {
        std::thread::sleep(Duration::from_millis(20));
    }

    #[test]
    fn no_daemon_means_no_prompt() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        mark_gateway_written(&marker).unwrap();
        let st = status_at(&dir.path().join("missing.sock"), &marker);
        assert!(!st.running && !st.needs_restart);
    }

    #[test]
    fn a_table_written_after_the_daemon_started_needs_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let (_l, link) = daemon(dir.path());
        tick();
        let marker = dir.path().join("marker");
        mark_gateway_written(&marker).unwrap();
        let st = status_at(&link, &marker);
        assert!(st.running && st.needs_restart);
    }

    #[test]
    fn a_daemon_started_after_the_last_write_is_current() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("marker");
        mark_gateway_written(&marker).unwrap();
        tick();
        let (_l, link) = daemon(dir.path());
        let st = status_at(&link, &marker);
        assert!(st.running && !st.needs_restart);
        // Never written by cchive at all: nothing to prompt about either.
        let st = status_at(&link, &dir.path().join("no-marker"));
        assert!(st.running && !st.needs_restart);
    }

    #[test]
    fn a_stale_symlink_with_nobody_listening_is_not_running() {
        let dir = tempfile::tempdir().unwrap();
        let (listener, link) = daemon(dir.path());
        drop(listener);
        std::fs::remove_file(dir.path().join("real.sock")).unwrap();
        tick();
        let marker = dir.path().join("marker");
        mark_gateway_written(&marker).unwrap();
        let st = status_at(&link, &marker);
        assert!(!st.running && !st.needs_restart);
    }
}
