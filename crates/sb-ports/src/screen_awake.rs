//! The screen-awake control port (BE-101, PLT-22).
//!
//! The shell owns whether the workout screen is visible and asks the platform
//! to keep the display awake while it is (on Android `FLAG_KEEP_SCREEN_ON` on
//! the running activity's window, D-APK-12 (4)), implemented in
//! `sb-adapter-android` over JNI into the phone's Kotlin `Probe`
//! (`gen/android/app/src/main/java/de/xy8000/statsbiker/Probe.kt`). The flag
//! holds "as long as this window is visible to the user" and Android lets the
//! screen turn off normally once the app is in the background, so the shell
//! clears nothing on background (D-APK-12 (4)).
//!
//! On the laptop there is no such window flag: the command is a no-op success
//! (the requirement's screen-awake clause is the phone's). Like the recording
//! port the answer is only "did the platform accept the state change" — the
//! ride never depends on the screen flag.

/// The platform's screen-awake window flag (BE-101, PLT-22).
pub trait ScreenAwakePort {
    /// Keep the display awake while the workout screen is visible (`true`) or
    /// let the display turn off normally again (`false`). `true` when the
    /// platform accepted the window flag; a platform with no window flag (the
    /// laptop) changes nothing and answers `false`.
    fn set_screen_awake(&self, awake: bool) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform with no window flag — the laptop — changes nothing and
    /// answers false for either request.
    struct NoWindowFlag;

    impl ScreenAwakePort for NoWindowFlag {
        fn set_screen_awake(&self, _awake: bool) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_window_flag_refuses_both_requests() {
        let port = NoWindowFlag;
        assert!(!port.set_screen_awake(true));
        assert!(!port.set_screen_awake(false));
    }
}
