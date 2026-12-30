//! The desktop window's fullscreen state (issue 658).
//!
//! The laptop ride screen toggles OS fullscreen. The shared `set_fullscreen`
//! Tauri command hands the window it was invoked on to the shell as this port,
//! and on the laptop that window answers Tauri's own
//! `WebviewWindow::set_fullscreen`. The window is the caller's (the shell owns
//! no window), so the port is asked per call instead of being wired at shell
//! build time like [`crate::ScreenAwakePort`]; a shell test drives it over
//! `sb_testkit::FakeFullscreen` where the host has no webview.
//!
//! A platform without a desktop window (the Android phone, whose ride screen is
//! the phone's own layout) changes nothing and answers `false`: the command
//! reports that the way `leave_app` reports a platform with no Android system
//! back. Like the screen-awake port the answer is only "did the window accept
//! the state change" — the ride never depends on it.

/// The calling desktop window's fullscreen state (issue 658).
pub trait FullscreenPort {
    /// Put this window into OS fullscreen (`true`) or back into the windowed
    /// state (`false`). `true` when the window accepted the request; a platform
    /// with no desktop window changes nothing and answers `false`.
    fn set_fullscreen(&self, fullscreen: bool) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform with no desktop window — the phone — changes nothing and
    /// answers false for either request.
    struct NoDesktopWindow;

    impl FullscreenPort for NoDesktopWindow {
        fn set_fullscreen(&self, _fullscreen: bool) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_desktop_window_refuses_both_requests() {
        let port = NoDesktopWindow;
        assert!(!port.set_fullscreen(true));
        assert!(!port.set_fullscreen(false));
    }
}
