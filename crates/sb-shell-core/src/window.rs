//! The calling window as the shell's fullscreen seam (issue 658).
//!
//! `set_fullscreen` is invoked on a webview window, so the window the shell
//! acts on is the caller's: it arrives as a command argument and never enters
//! `wire()`'s composition. [`TauriWindow`] is the one place that names the
//! Tauri handle — it wraps the calling window and answers the
//! [`sb_ports::FullscreenPort`] that
//! [`crate::service::Shell::set_fullscreen`] takes, so the shell and its host
//! tests (no webview) never see a window.

use sb_ports::FullscreenPort;

/// The calling Tauri window, handed to the shell as the fullscreen seam
/// (issue 658).
pub struct TauriWindow<R: tauri::Runtime>(tauri::WebviewWindow<R>);

impl<R: tauri::Runtime> TauriWindow<R> {
    /// Wrap the window the `set_fullscreen` command was invoked on.
    pub fn new(window: tauri::WebviewWindow<R>) -> Self {
        Self(window)
    }
}

/// The laptop's desktop window: Tauri's own `WebviewWindow::set_fullscreen`
/// puts the calling window into OS fullscreen (`true`) or back into the
/// windowed state (`false`); a window that refuses the request answers `false`.
#[cfg(not(target_os = "android"))]
impl<R: tauri::Runtime> FullscreenPort for TauriWindow<R> {
    fn set_fullscreen(&self, fullscreen: bool) -> bool {
        self.0.set_fullscreen(fullscreen).is_ok()
    }
}

/// The Android phone has no desktop window (its ride screen is the phone's own
/// layout): the request changes nothing and answers `false`, which the command
/// reports as the non-retryable `ErrorDto` — the `leave_app` precedent.
#[cfg(target_os = "android")]
impl<R: tauri::Runtime> FullscreenPort for TauriWindow<R> {
    fn set_fullscreen(&self, _fullscreen: bool) -> bool {
        false
    }
}
