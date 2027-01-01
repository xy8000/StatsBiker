//! The seam between the probe's mapping logic and the Android runtime (BE-94).
//!
//! The mapping — which PLT-21 row is backed by which OS permission at which
//! API level, which state word the row carries, whether asking a row raises
//! the OS — lives in [`crate::probe`] over this trait. The one production
//! implementation is the JNI bridge ([`crate::jni_bridge`]) into the Kotlin
//! `Probe` object in the phone's `gen/android`; the unit tests run the same
//! mapping over a fake bridge with no device and no JNI (BE-94, §2.3 item 4).

use sb_ports::SetupPermissionRow;

/// The state Android reports for one permission or one special access.
///
/// Android itself answers only "granted" or "not granted"
/// (`checkSelfPermission`, `isIgnoringBatteryOptimizations`, …) and cannot
/// tell "never asked" from "denied"; the bridge keeps the ask on record (the
/// Kotlin `Probe` persists it and reads
/// `shouldShowRequestPermissionRationale`), so the three PLT-21 state words
/// stay real.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
// The words are answered by the JNI bridge (Android target) and the mapping
// tests; on the host the lib build only constructs states through the fake.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) enum OsState {
    /// The OS reports the permission granted (or the special access allowed).
    Granted,
    /// The OS refuses the permission (or the access is blocked).
    Denied,
    /// No request is on record for this permission yet.
    #[default]
    NotAsked,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
impl OsState {
    /// Parse the word `Probe.kt` answers over JNI (`"granted"`, `"denied"`,
    /// `"notAsked"`). An unknown word is read as `denied` — never as a
    /// granted permission.
    pub(crate) fn from_word(word: &str) -> Self {
        match word {
            "granted" => OsState::Granted,
            "notAsked" => OsState::NotAsked,
            _ => OsState::Denied,
        }
    }
}

/// What the probe asks of the Android runtime (BE-94, PLT-21, PLT-12): private
/// to the crate, so the JNI side is exercised on the device only while the
/// mapping logic is unit-tested over a fake bridge.
pub(crate) trait AndroidBridge {
    /// `Build.VERSION.SDK_INT` of the device.
    fn api_level(&self) -> u32;

    /// The Android release and API level (`<RELEASE> (API <n>)`) (issue 756).
    fn os_release(&self) -> String;

    /// `Build.MODEL` — the device model (issue 756).
    fn device_model(&self) -> String;

    /// The state the OS reports for one Android permission name
    /// (`android.permission.BLUETOOTH_SCAN`, …).
    fn permission_state(&self, permission: &str) -> OsState;

    /// The battery-optimisation exemption
    /// (`PowerManager.isIgnoringBatteryOptimizations(packageName)`): the OS
    /// state behind the `batteryExemption` row.
    fn battery_exemption(&self) -> OsState;

    /// Background activity (`ActivityManager.isBackgroundRestricted()`,
    /// Android 9 / API 28+): `Granted` while the OS does not restrict the app's
    /// background activity, `Denied` once the user restricted it. Never
    /// `NotAsked` — the OS holds a state from install on.
    fn background_activity(&self) -> OsState;

    /// `NotificationManagerCompat.areNotificationsEnabled()` (BE-100,
    /// §8.11): whether the OS will show this app's notifications right now —
    /// the runtime permission on API 33+ and the app's notification toggle on
    /// every API level.
    fn notifications_enabled(&self) -> bool;

    /// Raise `Activity.requestPermissions` on the running activity for these
    /// permissions together, wait for the answer and report whether the OS was
    /// asked at all (`false`: no running activity to ask from).
    fn request_permissions(&mut self, permissions: &[&str]) -> bool;

    /// Start the OS settings screen for `row` (`ACTION_APPLICATION_DETAILS_SETTINGS`,
    /// `ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS`, …). `Ok(())` means a
    /// settings screen was started; `Err(reason)` carries the platform's own
    /// reason (no running activity, class or method not found, or the
    /// exception the OS raised for the refused intent) — never a bare `false`
    /// with a guessed cause (#434).
    fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_os_state_words_are_read_and_an_unknown_word_is_never_granted() {
        assert_eq!(OsState::from_word("granted"), OsState::Granted);
        assert_eq!(OsState::from_word("denied"), OsState::Denied);
        assert_eq!(OsState::from_word("notAsked"), OsState::NotAsked);
        assert_eq!(OsState::from_word(""), OsState::Denied);
        assert_eq!(OsState::from_word("allowed"), OsState::Denied);
        assert_eq!(OsState::default(), OsState::NotAsked);
    }
}
