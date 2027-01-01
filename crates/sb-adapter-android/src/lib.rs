//! The Android host probe (BE-94, PLT-21, PLT-12, §8.11, D-APK-1), the
//! recording foreground service control (BE-100, PLT-22) and the LAN-cluster
//! discovery (Cluster-Sync-MVP, CLU-01, PLT-20): `AndroidClusterDiscovery`
//! answers `sb_ports::ClusterDiscoveryPort` over the platform `NsdManager`
//! (`ClusterDiscovery.kt` in the phone's `gen/android`), selected by
//! `sb-shell-core` under `cfg(target_os = "android")` instead of the desktop
//! `mdns-sd` discovery of `sb-cluster`.
//!
//! Layer 3 adapter: [`AndroidProbe`] implements the ports'
//! `HostCapabilitiesPort` for the phone — the OS permission rows the setup
//! screen lists (PLT-21), the one dialog a row raises (`ask_permission`), the
//! OS-settings route of a denied row (`open_settings`, UI-51) and the
//! capability answers of PLT-12. `sb-shell-core` selects it under
//! `#[cfg(target_os = "android")]`; the laptop's probe is unchanged and the
//! `sim` tree carries no Android crate.
//!
//! The mapping — which row is backed by which OS permission at which API
//! level, which state word it carries, whether asking it raises a dialog —
//! lives in [`probe`] over the crate-private `AndroidBridge` trait, so it is
//! unit-tested on the host over a fake bridge. The one production bridge
//! (`jni_bridge`, Android target only) calls the small Kotlin `Probe` object
//! in the phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/Probe.kt`); the dialogs, their
//! denial and the settings intent are exercised on the device only (BE-94).
//!
//! The crate's one third-party dependency is `jni` 0.22 (Android target only):
//! the pinned Tauri (`tauri 2.11.6` / `wry 0.55.1`) carries no `ndk-context`,
//! so the JavaVM and the running activity are captured from
//! `Probe.attach(activity)` in `MainActivity.onCreate` instead.

#![deny(unsafe_code)]

mod app_exit;
mod background;
mod bridge;
mod cluster;
mod document_write;
mod notifications;
mod probe;
mod radio;
mod screen_awake;

pub use app_exit::AndroidAppExit;
pub use background::AndroidBackground;
pub use cluster::AndroidClusterDiscovery;
#[cfg(target_os = "android")]
pub use cluster::cluster_identity_seed;
pub use document_write::AndroidDocumentWrite;
pub use probe::AndroidProbe;
#[cfg(target_os = "android")]
pub fn bind_jni() {
    radio::bind_jni();
    notifications::bind_jni();
}

/// The Android release and API level (`<RELEASE> (API <n>)`) the report and
/// diagnostics export carry (issue 756).
#[cfg(target_os = "android")]
pub fn os_release() -> String {
    probe::AndroidProbe::new().os_release()
}

/// The device model (`Build.MODEL`) the report and diagnostics export carry
/// (issue 756).
#[cfg(target_os = "android")]
pub fn device_model() -> String {
    probe::AndroidProbe::new().device_model()
}
#[cfg(target_os = "android")]
pub use notifications::install_sink as install_action_sink;
pub use notifications::{deliver_word as deliver_action_word, payload as notification_payload};
pub use radio::{deliver_word, install_sink};
pub use screen_awake::AndroidScreenAwake;

// The crate denies unsafe code; the one JNI entry point (`jni_bridge`, Android
// target only) carries a scoped `allow(unsafe_code)` for its exported symbol.
#[cfg(target_os = "android")]
mod jni_bridge;
