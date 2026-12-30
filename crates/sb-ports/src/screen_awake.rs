//! The screen-awake control port (BE-101, PLT-22).
//!
//! The shell owns whether the workout screen is visible and asks the platform
//! to keep the display awake while it is. On the Android phone that is
//! `FLAG_KEEP_SCREEN_ON` on the running activity's window (D-APK-12 (4)),
//! implemented in `sb-adapter-android` over JNI into the phone's Kotlin
//! `Probe` (`gen/android/app/src/main/java/de/xy8000/statsbiker/Probe.kt`).
//! The flag holds "as long as this window is visible to the user" and Android
//! lets the screen turn off normally once the app is in the background, so
//! the shell clears nothing on background (D-APK-12 (4)).
//!
//! On the Linux laptop there is no window flag: the desktop session blanks the
//! display when the session goes idle, so `sb-shell-core`'s `screen_awake.rs`
//! asks the session's D-Bus inhibition service (`org.freedesktop.ScreenSaver`,
//! then `org.gnome.SessionManager`, issue 659) and releases the inhibition on
//! `awake = false` and on drop. Every other desktop target (Windows, macOS —
//! not shipped laptop builds) has no bridge yet: the call changes nothing and
//! answers `false`. Like the recording port the answer is only "did the
//! platform accept the state change" — the ride never depends on the screen
//! state.

/// The platform's screen-awake control (BE-101, PLT-22).
pub trait ScreenAwakePort {
    /// Keep the display awake while the workout screen is visible (`true`) or
    /// let the display turn off normally again (`false`). `true` when the
    /// platform holds the requested state — the window flag set or cleared, the
    /// session inhibition held or released — and `false` when it has no such
    /// control (a platform without a bridge changes nothing) or refused.
    fn set_screen_awake(&self, awake: bool) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform with no bridge at all — the Windows and macOS desktops —
    /// changes nothing and answers false for either request.
    struct NoBridge;

    impl ScreenAwakePort for NoBridge {
        fn set_screen_awake(&self, _awake: bool) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_bridge_refuses_both_requests() {
        let port = NoBridge;
        assert!(!port.set_screen_awake(true));
        assert!(!port.set_screen_awake(false));
    }
}
