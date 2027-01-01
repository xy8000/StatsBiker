//! The Android host probe (BE-94, PLT-21, PLT-12, §8.11, Q56 = c).
//!
//! [`AndroidProbe`] is the phone's [`HostCapabilitiesPort`]: the OS permission
//! rows the setup screen asks (PLT-21), the one dialog a row raises, the
//! OS-settings route of a denied row (UI-51) and the capability answers of
//! PLT-12. Every answer is read per call — nothing is cached at boot, so a
//! grant given in the OS settings is answered granted on the next read.
//!
//! **The rows (Q56 = c, 2026-12-25 — PLT-22 is in scope).** All five PLT-21
//! rows are raised, in PLT-21's order, and each is backed by the OS state that
//! exists at the device's API level (`Build.VERSION.SDK_INT`):
//!
//! | Row | API ≤ 30 | API 31–32 | API 33+ | asking the row |
//! |---|---|---|---|---|
//! | `bluetoothScan` | `BLUETOOTH` | `BLUETOOTH_SCAN` + `BLUETOOTH_CONNECT` | same | `Activity.requestPermissions` |
//! | `location` | `ACCESS_FINE_LOCATION` | same | same | `Activity.requestPermissions` |
//! | `notifications` | no permission: `granted` | `granted` | `POST_NOTIFICATIONS` | `Activity.requestPermissions` (API 33+ only) |
//! | `backgroundActivity` | `isBackgroundRestricted` (API 28–30; **no row** on API 24–27) | `isBackgroundRestricted` | same | the OS settings screen |
//! | `batteryExemption` | `PowerManager.isIgnoringBatteryOptimizations` | same | same | the OS settings screen |
//!
//! There is no row for something the platform cannot ask for: below Android 9
//! (API 28) the OS reports no background restriction at all, so no
//! `backgroundActivity` row exists there; `notifications` below API 33 is
//! reported `granted` because `POST_NOTIFICATIONS` does not exist to ask for
//! (the card's own rule, BE-94). The two background rows are special access
//! on Android: there is no `requestPermissions` dialog for them, so the row's
//! OS ask is its settings screen (the battery-optimisation list, the app's
//! OS settings page) — the same route `open_settings` takes for a denied row.
//!
//! **The recording foreground service (BE-100, PLT-22; the rows BE-104).**
//! The probe's `background_recording` answer is the platform question the
//! recording depends on, read from the OS state of the setup rows: the API
//! level where `startForegroundService` and the notification channel exist
//! (API 26 / Android 8), the `connectedDevice` runtime prerequisite of
//! D-APK-12 (2) — at least one of `BLUETOOTH_CONNECT` / `BLUETOOTH_SCAN`
//! granted on API 31+, the legacy install-time `BLUETOOTH` permission below —
//! and the two background rows granted: the OS does not restrict the app's
//! background activity (`ActivityManager.isBackgroundRestricted`, the
//! `backgroundActivity` row) and the battery-optimisation exemption is in
//! place (`PowerManager.isIgnoringBatteryOptimizations`, the
//! `batteryExemption` row, §8.11 "keep recording when the screen is locked").
//! Otherwise it is `false`, no service is started and the capability matrix /
//! §8.11 state what is off, so the Diagnostics capability matrix and the
//! setup rows state the same facts. The `notifications` answer is
//! `NotificationManagerCompat.areNotificationsEnabled()` — the OS permission
//! on API 33+ and the app's own notification toggle on every API level —
//! read per call over the bridge. The `localNetwork` capability row (issue
//! #494, PLT-12) answers the local-network permission the cluster's LAN
//! discovery needs: from API 37 the OS state of `ACCESS_LOCAL_NETWORK`
//! (`allowed` / `denied` / `notAsked`); below API 37 the permission does not
//! exist and the OS grants LAN access without one, so the row is `allowed`.
//!
//! **The local-network permission (issue 459, Android 17 / API 37).** From API
//! 37 on the `bluetoothScan` row is backed by `BLUETOOTH_SCAN`,
//! `BLUETOOTH_CONNECT` *and* `ACCESS_LOCAL_NETWORK`: an app targeting API 37
//! cannot register or browse with `NsdManager` — nor open or accept a LAN
//! socket — without it, and the permission sits in the same `NEARBY_DEVICES`
//! group as the two Bluetooth permissions, so the one "Nearby devices" dialog
//! asks for all three. Below API 37 the permission does not exist and the row
//! is unchanged. The cluster discovery itself answers a missing grant as
//! `local network permission required` (see `ClusterDiscovery.kt`).
//!
//! **What is proven where.** The mapping above is unit-tested over the fake
//! bridge ([`crate::bridge::AndroidBridge`]); the JNI bridge
//! ([`crate::jni_bridge`]) and with it the dialogs, their denial and the
//! settings intent are exercised on the device only (BE-94's acceptance).

use sb_ports::{
    HostCapabilities, HostCapabilitiesPort, LocalNetworkAccess, PortError, SetupPermission,
    SetupPermissionRow, SetupPermissionState,
};

use crate::bridge::{AndroidBridge, OsState};

/// Android 9 / API 28: `ActivityManager.isBackgroundRestricted()` exists —
/// below it the OS reports no background-activity state, so no
/// `backgroundActivity` row is listed.
pub const API_BACKGROUND_RESTRICTION: u32 = 28;

/// Android 12 / API 31: the runtime Bluetooth permissions `BLUETOOTH_SCAN`
/// and `BLUETOOTH_CONNECT` replace the install-time `BLUETOOTH` permission.
pub const API_BLUETOOTH_RUNTIME: u32 = 31;

/// Android 13 / API 33: `POST_NOTIFICATIONS` is a runtime permission; below it
/// notifications are granted without a dialog.
pub const API_POST_NOTIFICATIONS: u32 = 33;

/// Android 17 / API 37: local network access — `NsdManager` registration and
/// browsing and every LAN socket — is blocked by default for an app targeting
/// API 37 unless `ACCESS_LOCAL_NETWORK` is granted (issue 459). The permission
/// is a runtime permission of the `NEARBY_DEVICES` group, the group of
/// `BLUETOOTH_SCAN` / `BLUETOOTH_CONNECT`, so the setup screen's Bluetooth row
/// asks for it together with them from API 37 on.
pub const API_LOCAL_NETWORK: u32 = 37;

/// Android 8 / API 26: `startForegroundService` and the notification channel
/// exist — the API level the recording foreground service can promote from
/// (BE-100, PLT-22).
pub const API_FOREGROUND_SERVICE: u32 = 26;

/// The legacy Bluetooth permission (API ≤ 30).
pub const PERMISSION_BLUETOOTH: &str = "android.permission.BLUETOOTH";
/// Android 12+: scan for nearby BLE devices.
pub const PERMISSION_BLUETOOTH_SCAN: &str = "android.permission.BLUETOOTH_SCAN";
/// Android 12+: connect to and control a paired device.
pub const PERMISSION_BLUETOOTH_CONNECT: &str = "android.permission.BLUETOOTH_CONNECT";
/// The location permission Android still expects for an unfiltered BLE scan.
pub const PERMISSION_FINE_LOCATION: &str = "android.permission.ACCESS_FINE_LOCATION";
/// Android 13+: post the ride notification.
pub const PERMISSION_POST_NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";
/// Android 17+ (API 37): reach local devices, including the platform NSD
/// (issue 459).
pub const PERMISSION_LOCAL_NETWORK: &str = "android.permission.ACCESS_LOCAL_NETWORK";

/// How one PLT-21 row is backed on Android at one API level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowBacking {
    /// Runtime permission(s) `Activity.requestPermissions` asks for together:
    /// the row is granted only when every one of them is granted.
    Permissions(&'static [&'static str]),
    /// The platform grants the row without a permission (below API 33 there
    /// is no `POST_NOTIFICATIONS` to ask for): reported `granted`.
    PlatformGranted,
    /// Special access the OS reports but has no `requestPermissions` dialog
    /// for: the OS settings screen is the only OS ask (PLT-22, Q56 = c).
    SpecialAccess,
}

/// How `row` is backed at `api_level`, or `None` when the platform has nothing
/// to ask or report for it (no row exists then).
fn row_backing(row: SetupPermissionRow, api_level: u32) -> Option<RowBacking> {
    match row {
        SetupPermissionRow::BluetoothScan => {
            if api_level >= API_LOCAL_NETWORK {
                Some(RowBacking::Permissions(&[
                    PERMISSION_BLUETOOTH_SCAN,
                    PERMISSION_BLUETOOTH_CONNECT,
                    PERMISSION_LOCAL_NETWORK,
                ]))
            } else if api_level >= API_BLUETOOTH_RUNTIME {
                Some(RowBacking::Permissions(&[
                    PERMISSION_BLUETOOTH_SCAN,
                    PERMISSION_BLUETOOTH_CONNECT,
                ]))
            } else {
                Some(RowBacking::Permissions(&[PERMISSION_BLUETOOTH]))
            }
        }
        SetupPermissionRow::Location => Some(RowBacking::Permissions(&[PERMISSION_FINE_LOCATION])),
        SetupPermissionRow::Notifications => {
            if api_level >= API_POST_NOTIFICATIONS {
                Some(RowBacking::Permissions(&[PERMISSION_POST_NOTIFICATIONS]))
            } else {
                Some(RowBacking::PlatformGranted)
            }
        }
        SetupPermissionRow::BackgroundActivity => {
            if api_level >= API_BACKGROUND_RESTRICTION {
                Some(RowBacking::SpecialAccess)
            } else {
                None
            }
        }
        SetupPermissionRow::BatteryExemption => Some(RowBacking::SpecialAccess),
    }
}

/// The PLT-21 state word of one OS state.
fn state_word(state: OsState) -> SetupPermissionState {
    match state {
        OsState::Granted => SetupPermissionState::Granted,
        OsState::Denied => SetupPermissionState::Denied,
        OsState::NotAsked => SetupPermissionState::NotAsked,
    }
}

/// The state the OS reports for one row: every backing permission granted →
/// `granted`; any refused → `denied`; else `notAsked` while none was refused
/// and at least one is still unasked.
fn row_state(
    bridge: &dyn AndroidBridge,
    row: SetupPermissionRow,
    backing: RowBacking,
) -> SetupPermissionState {
    match backing {
        RowBacking::PlatformGranted => SetupPermissionState::Granted,
        RowBacking::Permissions(permissions) => {
            let mut unasked = false;
            for permission in permissions {
                match bridge.permission_state(permission) {
                    OsState::Granted => {}
                    OsState::NotAsked => unasked = true,
                    OsState::Denied => return SetupPermissionState::Denied,
                }
            }
            if unasked {
                SetupPermissionState::NotAsked
            } else {
                SetupPermissionState::Granted
            }
        }
        RowBacking::SpecialAccess => match row {
            SetupPermissionRow::BackgroundActivity => state_word(bridge.background_activity()),
            SetupPermissionRow::BatteryExemption => state_word(bridge.battery_exemption()),
            // Only the two background rows are special access; a row that is
            // not backed is never listed (see `row_backing`).
            _ => SetupPermissionState::NotAsked,
        },
    }
}

/// The Android host probe (BE-94, PLT-21, PLT-12).
pub struct AndroidProbe {
    bridge: Box<dyn AndroidBridge + Send>,
}

impl AndroidProbe {
    /// The production probe: the JNI bridge into the Kotlin `Probe` object of
    /// the phone's `gen/android` (`Probe.kt`, BE-94). The shell selects this
    /// probe under `#[cfg(target_os = "android")]` only.
    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        Self {
            bridge: Box::new(crate::jni_bridge::JniBridge),
        }
    }

    /// A probe over a bridge double: the mapping tests run on the host with
    /// no device and no JNI (BE-94, §2.3 item 4). Never wired by the shell.
    #[cfg(test)]
    fn with_bridge(bridge: impl AndroidBridge + Send + 'static) -> Self {
        Self {
            bridge: Box::new(bridge),
        }
    }

    /// The Android release and API level the report and diagnostics export
    /// carry (`<RELEASE> (API <n>)`, issue 756).
    pub fn os_release(&self) -> String {
        self.bridge.os_release()
    }

    /// The device model (`Build.MODEL`, issue 756): the empty string when the
    /// bridge has no answer.
    pub fn device_model(&self) -> String {
        self.bridge.device_model()
    }

    /// The rows this phone can ask for, in PLT-21's order, with the state the
    /// OS reports now.
    fn rows(&self) -> Vec<SetupPermission> {
        let api_level = self.bridge.api_level();
        SetupPermissionRow::ALL
            .into_iter()
            .filter_map(|row| {
                let backing = row_backing(row, api_level)?;
                Some(SetupPermission::new(
                    row,
                    row_state(self.bridge.as_ref(), row, backing),
                ))
            })
            .collect()
    }

    /// Whether notifications are allowed on this phone:
    /// `NotificationManagerCompat.areNotificationsEnabled()` as the JNI bridge
    /// reads it — the runtime permission on API 33+ and the app's notification
    /// toggle on every API level (BE-100, §8.11).
    fn notifications_allowed(&self) -> bool {
        self.bridge.notifications_enabled()
    }

    /// The local-network capability the cluster's LAN discovery needs (PLT-12,
    /// DSN-09 decision 4, issue #494): from Android 17 (API 37) the OS state
    /// of `ACCESS_LOCAL_NETWORK`, read per call; below API 37 the permission
    /// does not exist and the OS grants LAN access without one (`allowed`).
    fn local_network(&self) -> LocalNetworkAccess {
        if self.bridge.api_level() < API_LOCAL_NETWORK {
            return LocalNetworkAccess::Allowed;
        }
        match self.bridge.permission_state(PERMISSION_LOCAL_NETWORK) {
            OsState::Granted => LocalNetworkAccess::Allowed,
            OsState::Denied => LocalNetworkAccess::Denied,
            OsState::NotAsked => LocalNetworkAccess::NotAsked,
        }
    }

    /// Whether background recording is allowed on this phone (BE-100,
    /// BE-104, PLT-22, PLT-12, §8.11): the recording foreground service can
    /// promote — the API level carries `startForegroundService` and the
    /// notification channel (API 26 / Android 8) and the `connectedDevice`
    /// runtime prerequisite of D-APK-12 (2) is granted (at least one of
    /// `BLUETOOTH_CONNECT` / `BLUETOOTH_SCAN` on API 31+, the legacy
    /// install-time `BLUETOOTH` permission below) — and both background rows
    /// of the setup screen hold: the OS does not restrict the app's
    /// background activity (`ActivityManager.isBackgroundRestricted`) and the
    /// battery-optimisation exemption is granted
    /// (`PowerManager.isIgnoringBatteryOptimizations`). So the Diagnostics
    /// capability matrix, PLT-12's report and the setup rows state the same
    /// facts. `false` otherwise: the capability says so and the shell starts
    /// no service.
    fn background_recording(&self) -> bool {
        let api_level = self.bridge.api_level();
        if api_level < API_FOREGROUND_SERVICE {
            return false;
        }
        let bluetooth = if api_level >= API_BLUETOOTH_RUNTIME {
            [PERMISSION_BLUETOOTH_CONNECT, PERMISSION_BLUETOOTH_SCAN]
                .into_iter()
                .any(|permission| self.bridge.permission_state(permission) == OsState::Granted)
        } else {
            self.bridge.permission_state(PERMISSION_BLUETOOTH) == OsState::Granted
        };
        bluetooth
            && self.bridge.background_activity() == OsState::Granted
            && self.bridge.battery_exemption() == OsState::Granted
    }
}

#[cfg(target_os = "android")]
impl Default for AndroidProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl HostCapabilitiesPort for AndroidProbe {
    fn host_capabilities(&self) -> HostCapabilities {
        HostCapabilities {
            // A phone build reports the radio only when it was compiled with
            // it (BE-95, D-APK-4): the `sim` APK answers `ble: false`.
            ble: cfg!(feature = "ble"),
            ant: false,
            // BE-100 (PLT-22, PLT-12): the OS answer — true only when the
            // recording foreground service can promote (API level and the
            // Bluetooth runtime prerequisite, D-APK-12 (2)).
            background_recording: self.background_recording(),
            notifications: self.notifications_allowed(),
            local_network: self.local_network(),
        }
    }

    fn permission_rows(&self) -> Vec<SetupPermission> {
        self.rows()
    }

    fn ask_permission(&mut self, row: SetupPermissionRow) -> SetupPermissionState {
        let api_level = self.bridge.api_level();
        let Some(backing) = row_backing(row, api_level) else {
            // No such row on this platform: the bridge is never raised.
            return SetupPermissionState::NotAsked;
        };
        match backing {
            // No dialog exists below API 33; the platform already grants it.
            RowBacking::PlatformGranted => SetupPermissionState::Granted,
            RowBacking::Permissions(permissions) => {
                self.bridge.request_permissions(permissions);
                row_state(self.bridge.as_ref(), row, backing)
            }
            // A special access has no `requestPermissions` dialog: the OS ask
            // for the row is its settings screen.
            RowBacking::SpecialAccess => {
                // The ask's answer is the row's OS state, not the settings
                // screen's: a refused screen leaves the state as it was.
                let _ = self.bridge.open_settings(row);
                row_state(self.bridge.as_ref(), row, backing)
            }
        }
    }

    fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), PortError> {
        if row_backing(row, self.bridge.api_level()).is_none() {
            return Err(PortError::Unavailable(
                "this Android version has no OS settings screen for that permission row",
            ));
        }
        self.bridge.open_settings(row).map_err(|reason| {
            // #434: the platform's own reason (no running activity, the JNI
            // method missing after R8 minified it, or the exception the OS
            // raised for the refused settings intent) — the fixed "there is no
            // running activity" line named the wrong cause.
            PortError::UnavailableReason(format!(
                "the Android settings screen could not be opened — {reason}"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex, MutexGuard};

    /// What the fake bridge recorded and the OS states it holds.
    struct FakeState {
        permissions: BTreeMap<String, OsState>,
        battery: OsState,
        background: OsState,
        /// Scripted `NotificationManagerCompat.areNotificationsEnabled()`
        /// answer; `None` derives it from API level and POST_NOTIFICATIONS.
        notifications: Option<bool>,
        grant_on_request: bool,
        activity: bool,
        /// One entry per `request_permissions` call: the permissions asked
        /// together in that one dialog.
        requests: Vec<Vec<String>>,
        /// The settings screens opened, in order.
        settings: Vec<SetupPermissionRow>,
        /// Scripted refusal of `open_settings` (the platform's own reason);
        /// `None` opens the screen as Android does.
        settings_failure: Option<String>,
        /// Every permission name whose state was read, in order.
        reads: Vec<String>,
    }

    impl Default for FakeState {
        fn default() -> Self {
            Self {
                permissions: BTreeMap::new(),
                battery: OsState::NotAsked,
                background: OsState::Granted,
                notifications: None,
                grant_on_request: false,
                activity: true,
                requests: Vec::new(),
                settings: Vec::new(),
                settings_failure: None,
                reads: Vec::new(),
            }
        }
    }

    /// The fake bridge: a platform shape (API level + OS states) that records
    /// what the probe asks and answers like Android does — an unregistered
    /// permission is denied, a request grants or denies, a settings screen
    /// records the ask.
    #[derive(Clone)]
    struct FakeBridge {
        api_level: u32,
        state: Arc<Mutex<FakeState>>,
    }

    impl FakeBridge {
        fn at(api_level: u32) -> Self {
            Self {
                api_level,
                state: Arc::new(Mutex::new(FakeState::default())),
            }
        }

        fn permission(self, permission: &str, state: OsState) -> Self {
            self.locked().permissions.insert(permission.into(), state);
            self
        }

        fn battery(self, state: OsState) -> Self {
            self.locked().battery = state;
            self
        }

        fn background(self, state: OsState) -> Self {
            self.locked().background = state;
            self
        }

        /// Script `NotificationManagerCompat.areNotificationsEnabled()`.
        fn notifications(self, enabled: bool) -> Self {
            self.locked().notifications = Some(enabled);
            self
        }

        fn granting_on_request(self, grant: bool) -> Self {
            self.locked().grant_on_request = grant;
            self
        }

        fn without_activity(self) -> Self {
            self.locked().activity = false;
            self
        }

        /// Script a refused settings screen with the platform's own reason.
        fn refusing_settings(self, reason: &str) -> Self {
            self.locked().settings_failure = Some(reason.to_owned());
            self
        }

        fn locked(&self) -> MutexGuard<'_, FakeState> {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        fn requests(&self) -> Vec<Vec<String>> {
            self.locked().requests.clone()
        }

        fn settings(&self) -> Vec<SetupPermissionRow> {
            self.locked().settings.clone()
        }

        fn reads(&self) -> Vec<String> {
            self.locked().reads.clone()
        }
    }

    impl AndroidBridge for FakeBridge {
        fn api_level(&self) -> u32 {
            self.api_level
        }

        fn os_release(&self) -> String {
            format!("Android 15 (API {})", self.api_level)
        }

        fn device_model(&self) -> String {
            "Pixel 9".to_owned()
        }

        fn permission_state(&self, permission: &str) -> OsState {
            let mut state = self.locked();
            state.reads.push(permission.to_owned());
            // A permission the fake was not scripted for is unasked.
            state
                .permissions
                .get(permission)
                .copied()
                .unwrap_or(OsState::NotAsked)
        }

        fn battery_exemption(&self) -> OsState {
            self.locked().battery
        }

        fn background_activity(&self) -> OsState {
            self.locked().background
        }

        fn notifications_enabled(&self) -> bool {
            let api_level = self.api_level;
            let state = self.locked();
            if let Some(enabled) = state.notifications {
                return enabled;
            }
            // Derive like Android does when the test scripts no toggle: below
            // API 33 notifications are allowed; on API 33+ POST_NOTIFICATIONS
            // is the runtime permission.
            if api_level >= API_POST_NOTIFICATIONS {
                state.permissions.get(PERMISSION_POST_NOTIFICATIONS) == Some(&OsState::Granted)
            } else {
                true
            }
        }

        fn request_permissions(&mut self, permissions: &[&str]) -> bool {
            let mut state = self.locked();
            if !state.activity {
                return false;
            }
            state
                .requests
                .push(permissions.iter().map(|name| (*name).to_owned()).collect());
            let granted = state.grant_on_request;
            for permission in permissions {
                if granted {
                    state
                        .permissions
                        .insert((*permission).to_owned(), OsState::Granted);
                } else if state.permissions.get(*permission) != Some(&OsState::Granted) {
                    state
                        .permissions
                        .insert((*permission).to_owned(), OsState::Denied);
                }
            }
            true
        }

        fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), String> {
            let mut state = self.locked();
            if !state.activity {
                return Err("there is no running activity".to_owned());
            }
            if let Some(reason) = state.settings_failure.clone() {
                return Err(reason);
            }
            state.settings.push(row);
            // The OS screen is the row's ask: an unasked special access reads
            // `denied` after it until the user toggles it, as on Android.
            match row {
                SetupPermissionRow::BatteryExemption if state.battery == OsState::NotAsked => {
                    state.battery = OsState::Denied;
                }
                SetupPermissionRow::BackgroundActivity if state.background == OsState::NotAsked => {
                    state.background = OsState::Denied;
                }
                _ => {}
            }
            Ok(())
        }
    }

    fn words(probe: &AndroidProbe) -> Vec<(&'static str, &'static str)> {
        probe
            .permission_rows()
            .into_iter()
            .map(|reported| (reported.row.word(), reported.state.word()))
            .collect()
    }

    #[test]
    fn an_api_30_phone_lists_the_five_rows_backed_by_the_legacy_bluetooth_permission() {
        let bridge = FakeBridge::at(30)
            .permission(PERMISSION_BLUETOOTH, OsState::Granted)
            .permission(PERMISSION_FINE_LOCATION, OsState::Denied)
            .battery(OsState::NotAsked)
            .background(OsState::Granted);
        let probe = AndroidProbe::with_bridge(bridge.clone());

        assert_eq!(
            words(&probe),
            [
                ("bluetoothScan", "granted"),
                ("location", "denied"),
                // POST_NOTIFICATIONS does not exist below API 33: reported granted.
                ("notifications", "granted"),
                ("backgroundActivity", "granted"),
                ("batteryExemption", "notAsked"),
            ]
        );
        // The legacy permission is the one read at API 30 — never the API 31+
        // pair, which does not exist here.
        assert_eq!(
            bridge.reads(),
            [PERMISSION_BLUETOOTH, PERMISSION_FINE_LOCATION]
        );
    }

    #[test]
    fn an_api_31_phone_reads_scan_and_connect_together() {
        // Both granted → granted.
        let both = FakeBridge::at(31)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted)
            .permission(PERMISSION_FINE_LOCATION, OsState::Granted);
        let probe = AndroidProbe::with_bridge(both);
        assert_eq!(
            words(&probe),
            [
                ("bluetoothScan", "granted"),
                ("location", "granted"),
                ("notifications", "granted"),
                ("backgroundActivity", "granted"),
                ("batteryExemption", "notAsked"),
            ]
        );

        // One of the two granted, the other still unasked → notAsked.
        let half = FakeBridge::at(31)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::NotAsked);
        let probe = AndroidProbe::with_bridge(half.clone());
        assert_eq!(words(&probe)[0], ("bluetoothScan", "notAsked"));
        assert!(half.reads().contains(&PERMISSION_BLUETOOTH_SCAN.to_owned()));
        assert!(
            half.reads()
                .contains(&PERMISSION_BLUETOOTH_CONNECT.to_owned()),
            "API 31+ reads both Bluetooth permissions"
        );
        assert!(
            !half.reads().contains(&PERMISSION_BLUETOOTH.to_owned()),
            "the legacy BLUETOOTH permission is not read on API 31"
        );

        // Connect refused → denied, whatever scan says.
        let refused = FakeBridge::at(31)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Denied);
        let probe = AndroidProbe::with_bridge(refused);
        assert_eq!(words(&probe)[0], ("bluetoothScan", "denied"));
    }

    #[test]
    fn an_api_37_phone_asks_the_local_network_permission_with_the_bluetooth_row() {
        // Issue 459: Android 17 blocks NSD and every LAN socket without
        // ACCESS_LOCAL_NETWORK; the permission sits in the NEARBY_DEVICES
        // group, so the one "Nearby devices" dialog asks for all three.
        let all = FakeBridge::at(37)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted)
            .permission(PERMISSION_LOCAL_NETWORK, OsState::Granted);
        let probe = AndroidProbe::with_bridge(all);
        assert_eq!(words(&probe)[0], ("bluetoothScan", "granted"));

        // Bluetooth granted, the local network grant missing: the row is not
        // granted — the cluster discovery cannot run without it.
        let without = FakeBridge::at(37)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted);
        let probe = AndroidProbe::with_bridge(without.clone());
        assert_eq!(words(&probe)[0], ("bluetoothScan", "notAsked"));
        assert!(
            without
                .reads()
                .contains(&PERMISSION_LOCAL_NETWORK.to_owned()),
            "API 37 reads ACCESS_LOCAL_NETWORK with the Bluetooth row"
        );

        // The ask raises one dialog with all three permissions.
        let asked = FakeBridge::at(37).granting_on_request(true);
        let mut probe = AndroidProbe::with_bridge(asked.clone());
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::Granted
        );
        assert_eq!(
            asked.requests(),
            [vec![
                PERMISSION_BLUETOOTH_SCAN.to_owned(),
                PERMISSION_BLUETOOTH_CONNECT.to_owned(),
                PERMISSION_LOCAL_NETWORK.to_owned(),
            ]]
        );

        // Below API 37 the permission does not exist and is neither read nor asked.
        let old = FakeBridge::at(36).granting_on_request(true);
        let mut probe = AndroidProbe::with_bridge(old.clone());
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::Granted
        );
        assert_eq!(
            old.requests(),
            [vec![
                PERMISSION_BLUETOOTH_SCAN.to_owned(),
                PERMISSION_BLUETOOTH_CONNECT.to_owned(),
            ]]
        );
        assert!(
            !old.reads().contains(&PERMISSION_LOCAL_NETWORK.to_owned()),
            "API 36 knows no ACCESS_LOCAL_NETWORK"
        );
    }

    /// Issue #494 (PLT-12, DSN-09 decision 4): the `localNetwork` capability
    /// is the OS state of `ACCESS_LOCAL_NETWORK` from API 37 on, and `allowed`
    /// below API 37 where the permission does not exist.
    #[test]
    fn the_local_network_capability_is_the_os_state_from_api_37_and_allowed_below() {
        let granted = AndroidProbe::with_bridge(
            FakeBridge::at(37).permission(PERMISSION_LOCAL_NETWORK, OsState::Granted),
        );
        assert_eq!(
            granted.host_capabilities().local_network,
            LocalNetworkAccess::Allowed
        );
        let refused = AndroidProbe::with_bridge(
            FakeBridge::at(37).permission(PERMISSION_LOCAL_NETWORK, OsState::Denied),
        );
        assert_eq!(
            refused.host_capabilities().local_network,
            LocalNetworkAccess::Denied
        );
        let unasked_bridge = FakeBridge::at(37);
        let unasked = AndroidProbe::with_bridge(unasked_bridge.clone());
        assert_eq!(
            unasked.host_capabilities().local_network,
            LocalNetworkAccess::NotAsked
        );
        assert!(
            unasked_bridge
                .reads()
                .contains(&PERMISSION_LOCAL_NETWORK.to_owned()),
            "API 37 reads ACCESS_LOCAL_NETWORK per call"
        );

        // Below API 37 the permission does not exist: the OS grants LAN
        // access without one, so the row is `allowed` and never reads it.
        let old_bridge = FakeBridge::at(36);
        let old = AndroidProbe::with_bridge(old_bridge.clone());
        assert_eq!(
            old.host_capabilities().local_network,
            LocalNetworkAccess::Allowed
        );
        assert!(
            !old_bridge
                .reads()
                .contains(&PERMISSION_LOCAL_NETWORK.to_owned()),
            "API 36 knows no ACCESS_LOCAL_NETWORK"
        );
    }

    #[test]
    fn an_api_33_phone_reads_post_notifications_and_the_two_background_rows() {
        let bridge = FakeBridge::at(33)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted)
            .permission(PERMISSION_FINE_LOCATION, OsState::Denied)
            .permission(PERMISSION_POST_NOTIFICATIONS, OsState::NotAsked)
            .background(OsState::Denied)
            .battery(OsState::Denied);
        let probe = AndroidProbe::with_bridge(bridge.clone());
        assert_eq!(
            words(&probe),
            [
                ("bluetoothScan", "granted"),
                ("location", "denied"),
                ("notifications", "notAsked"),
                ("backgroundActivity", "denied"),
                ("batteryExemption", "denied"),
            ]
        );
        assert!(
            bridge
                .reads()
                .contains(&PERMISSION_POST_NOTIFICATIONS.to_owned()),
            "API 33+ reads POST_NOTIFICATIONS for the notifications row"
        );
        // Nothing is cached at boot: the same probe reads a grant given in
        // the OS settings on the next call.
        bridge
            .locked()
            .permissions
            .insert(PERMISSION_POST_NOTIFICATIONS.into(), OsState::Granted);
        bridge.locked().battery = OsState::Granted;
        assert_eq!(
            words(&probe)[2..5],
            [
                ("notifications", "granted"),
                ("backgroundActivity", "denied"),
                ("batteryExemption", "granted"),
            ]
        );
    }

    #[test]
    fn a_denied_row_answers_denied_and_a_refusal_after_the_dialog_also_does() {
        // A row the OS already refuses answers denied, and asking it raises
        // the dialog once and answers the refusal the OS reports back.
        let denied = FakeBridge::at(33)
            .permission(PERMISSION_FINE_LOCATION, OsState::Denied)
            .granting_on_request(false);
        let mut probe = AndroidProbe::with_bridge(denied.clone());
        assert_eq!(words(&probe)[1], ("location", "denied"));
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::Location),
            SetupPermissionState::Denied,
            "BE-94: a denied row answers denied after the dialog"
        );
        assert_eq!(denied.requests(), [[PERMISSION_FINE_LOCATION]]);

        // The first ask of a not-asked row that the user refuses answers denied.
        let refused = FakeBridge::at(31).granting_on_request(false);
        let mut probe = AndroidProbe::with_bridge(refused.clone());
        assert_eq!(words(&probe)[0], ("bluetoothScan", "notAsked"));
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::Denied
        );
        assert_eq!(
            refused.requests(),
            [[
                PERMISSION_BLUETOOTH_SCAN.to_owned(),
                PERMISSION_BLUETOOTH_CONNECT.to_owned()
            ]]
        );
        assert_eq!(words(&probe)[0], ("bluetoothScan", "denied"));

        // A granted dialog answers granted and the row reads granted after.
        let granted = FakeBridge::at(31).granting_on_request(true);
        let mut probe = AndroidProbe::with_bridge(granted);
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::Granted
        );
        assert_eq!(words(&probe)[0], ("bluetoothScan", "granted"));
    }

    #[test]
    fn ask_permission_raises_the_os_once_per_call_for_a_row_in_the_list() {
        let bridge = FakeBridge::at(33);
        let mut probe = AndroidProbe::with_bridge(bridge.clone());

        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::Denied
        );
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::Denied
        );
        assert_eq!(
            bridge.requests(),
            [
                [
                    PERMISSION_BLUETOOTH_SCAN.to_owned(),
                    PERMISSION_BLUETOOTH_CONNECT.to_owned()
                ],
                [
                    PERMISSION_BLUETOOTH_SCAN.to_owned(),
                    PERMISSION_BLUETOOTH_CONNECT.to_owned()
                ],
            ],
            "one requestPermissions per ask — twice asked, twice raised"
        );

        assert_eq!(
            probe.ask_permission(SetupPermissionRow::Location),
            SetupPermissionState::Denied
        );
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::Notifications),
            SetupPermissionState::Denied
        );
        assert_eq!(
            bridge.requests()[2..],
            [
                [PERMISSION_FINE_LOCATION.to_owned()],
                [PERMISSION_POST_NOTIFICATIONS.to_owned()],
            ]
        );

        // The two background rows have no requestPermissions dialog: their OS
        // ask is the settings screen, raised once per ask, and no runtime
        // request is made for them.
        let before = bridge.requests().len();
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BackgroundActivity),
            SetupPermissionState::Granted
        );
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BatteryExemption),
            SetupPermissionState::Denied
        );
        assert_eq!(bridge.requests().len(), before);
        assert_eq!(
            bridge.settings(),
            [
                SetupPermissionRow::BackgroundActivity,
                SetupPermissionRow::BatteryExemption
            ]
        );
    }

    #[test]
    fn notifications_below_api_33_are_granted_and_raise_no_dialog() {
        let bridge = FakeBridge::at(31);
        let mut probe = AndroidProbe::with_bridge(bridge.clone());
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::Notifications),
            SetupPermissionState::Granted
        );
        assert!(
            bridge.requests().is_empty() && bridge.settings().is_empty(),
            "no OS dialog exists for notifications below API 33"
        );
        assert!(
            probe.host_capabilities().notifications,
            "notifications are allowed below API 33"
        );
    }

    #[test]
    fn no_row_exists_for_a_permission_the_platform_cannot_request() {
        // Below Android 9 (API 28) the OS reports no background restriction:
        // no backgroundActivity row exists, and asking it raises nothing.
        let bridge = FakeBridge::at(27)
            .permission(PERMISSION_BLUETOOTH, OsState::Granted)
            .permission(PERMISSION_FINE_LOCATION, OsState::Denied);
        let mut probe = AndroidProbe::with_bridge(bridge.clone());
        assert_eq!(
            words(&probe),
            [
                ("bluetoothScan", "granted"),
                ("location", "denied"),
                ("notifications", "granted"),
                ("batteryExemption", "notAsked"),
            ],
            "no backgroundActivity row below API 28"
        );
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BackgroundActivity),
            SetupPermissionState::NotAsked
        );
        assert!(
            bridge.requests().is_empty() && bridge.settings().is_empty(),
            "BE-94: ask_permission never raises the bridge for a row not in the list"
        );
        let refused = probe
            .open_settings(SetupPermissionRow::BackgroundActivity)
            .expect_err("no row, no settings route");
        assert!(matches!(refused, PortError::Unavailable(_)));
        assert!(refused.is_permanent(), "a refusal is never retried");
        assert!(bridge.settings().is_empty());

        // The four rows that exist are each backed by an OS permission or
        // state the platform has: every row reads a real state word.
        for reported in probe.permission_rows() {
            assert!(
                matches!(
                    reported.state,
                    SetupPermissionState::Granted
                        | SetupPermissionState::Denied
                        | SetupPermissionState::NotAsked
                ),
                "every row carries one of the three PLT-21 state words"
            );
            assert!(
                row_backing(reported.row, 27).is_some(),
                "a listed row is backed by the platform"
            );
        }
    }

    #[test]
    fn host_capabilities_answer_the_ble_feature_and_the_notifications_state() {
        // A `sim`-shaped build: no `ble` feature → `ble: false`.
        let sim = AndroidProbe::with_bridge(
            FakeBridge::at(33).permission(PERMISSION_POST_NOTIFICATIONS, OsState::Denied),
        );
        assert_eq!(
            sim.host_capabilities(),
            HostCapabilities {
                ble: cfg!(feature = "ble"),
                ant: false,
                background_recording: false,
                notifications: false,
                local_network: LocalNetworkAccess::Allowed,
            }
        );

        // API 33: the notifications capability is the OS permission state of
        // the notifications row — not asked yet → not allowed.
        assert!(!sim.host_capabilities().notifications);
        let granted = AndroidProbe::with_bridge(
            FakeBridge::at(33).permission(PERMISSION_POST_NOTIFICATIONS, OsState::Granted),
        );
        assert!(granted.host_capabilities().notifications);
        assert!(!granted.host_capabilities().ant);
        assert!(
            !granted.host_capabilities().background_recording,
            "BE-100: no Bluetooth permission granted → the recording service cannot promote"
        );
        assert_eq!(
            granted.host_capabilities().ble,
            cfg!(feature = "ble"),
            "ble is answered by the build feature only (BE-95)"
        );
    }

    #[test]
    fn open_settings_opens_the_rows_route_and_refuses_when_no_activity_runs() {
        let bridge = FakeBridge::at(33);
        let mut probe = AndroidProbe::with_bridge(bridge.clone());
        probe
            .open_settings(SetupPermissionRow::BatteryExemption)
            .expect("the battery-optimisation screen opens");
        probe
            .open_settings(SetupPermissionRow::BluetoothScan)
            .expect("the app's OS settings screen opens");
        assert_eq!(
            bridge.settings(),
            [
                SetupPermissionRow::BatteryExemption,
                SetupPermissionRow::BluetoothScan
            ]
        );

        // No running activity → the route cannot be opened: a non-retryable
        // refusal (the shell answers it as `ErrorDto { retryable: false }`),
        // carrying the platform's own reason instead of a guessed one.
        let idle = FakeBridge::at(33).without_activity();
        let mut probe = AndroidProbe::with_bridge(idle.clone());
        let refused = probe
            .open_settings(SetupPermissionRow::Location)
            .expect_err("without an activity there is no settings screen");
        assert!(matches!(refused, PortError::UnavailableReason(_)));
        assert!(refused.is_permanent());
        assert!(
            refused.to_string().contains("there is no running activity"),
            "the platform's own reason reaches the athlete: {refused}"
        );
        assert!(idle.settings().is_empty());
    }

    /// Issue #434: a refused settings screen reports the reason the platform
    /// answered — never the fixed "there is no running activity" line, which
    /// blamed the wrong cause when the intent or the JNI method was missing.
    #[test]
    fn open_settings_reports_the_platforms_own_reason_when_the_screen_is_refused() {
        let reason = "android.content.ActivityNotFoundException: No Activity found to \
                      handle Intent { act=android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS }";
        let bridge = FakeBridge::at(33).refusing_settings(reason);
        let mut probe = AndroidProbe::with_bridge(bridge.clone());

        let refused = probe
            .open_settings(SetupPermissionRow::BatteryExemption)
            .expect_err("a refused settings intent is a refusal, not a success");
        assert!(matches!(refused, PortError::UnavailableReason(_)));
        assert!(refused.is_permanent(), "a refusal is never retried");
        let message = refused.to_string();
        assert!(
            message.contains("ActivityNotFoundException: No Activity found"),
            "the platform's reason is carried verbatim: {message}"
        );
        assert!(
            message.contains("IGNORE_BATTERY_OPTIMIZATION_SETTINGS"),
            "the reason names the intent that was refused: {message}"
        );
        assert!(
            !message.contains("there is no running activity"),
            "a running activity is not blamed for a refused intent: {message}"
        );
        assert!(
            bridge.settings().is_empty(),
            "a refused screen was never opened"
        );

        // The same bridge still reports the rows' OS state unchanged: a refused
        // settings screen never invents a grant.
        let rows = probe.permission_rows();
        let battery = rows
            .iter()
            .find(|row| row.row == SetupPermissionRow::BatteryExemption)
            .expect("the batteryExemption row is listed on API 33");
        assert_eq!(battery.state.word(), "notAsked");
    }

    /// BE-100 (PLT-22, PLT-12, D-APK-12 (2)), BE-104 (§8.11): background
    /// recording is allowed only when the recording foreground service can
    /// promote — API 26+, the Bluetooth runtime prerequisite of the
    /// `connectedDevice` type — and both background setup rows hold: the app's
    /// background activity is not restricted and the battery-optimisation
    /// exemption is granted (`PowerManager.isIgnoringBatteryOptimizations`).
    #[test]
    fn background_recording_is_true_only_when_the_service_can_promote() {
        // API 33: one of BLUETOOTH_CONNECT / BLUETOOTH_SCAN granted is enough,
        // with both background rows granted.
        let connect = FakeBridge::at(33)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::NotAsked)
            .battery(OsState::Granted);
        assert!(
            AndroidProbe::with_bridge(connect)
                .host_capabilities()
                .background_recording
        );

        let scan = FakeBridge::at(33)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Denied)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .battery(OsState::Granted);
        assert!(
            AndroidProbe::with_bridge(scan)
                .host_capabilities()
                .background_recording
        );

        // None granted (or only the legacy permission below API 31) → false.
        let none = FakeBridge::at(33)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Denied)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Denied)
            .permission(PERMISSION_BLUETOOTH, OsState::Granted)
            .battery(OsState::Granted);
        assert!(
            !AndroidProbe::with_bridge(none)
                .host_capabilities()
                .background_recording
        );

        // The battery-optimisation exemption is not granted (the setup row
        // reads `notAsked` or `denied`) → background recording is off, the
        // same fact the `batteryExemption` row states (§8.11).
        for battery in [OsState::NotAsked, OsState::Denied] {
            let unexempt = FakeBridge::at(33)
                .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted)
                .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
                .battery(battery);
            assert!(
                !AndroidProbe::with_bridge(unexempt)
                    .host_capabilities()
                    .background_recording,
                "battery exemption {battery:?} → background recording off"
            );
        }

        // The OS restricts the app's background activity (`isBackgroundRestricted`,
        // the `backgroundActivity` row) → background recording is off too.
        let restricted = FakeBridge::at(33)
            .permission(PERMISSION_BLUETOOTH_CONNECT, OsState::Granted)
            .permission(PERMISSION_BLUETOOTH_SCAN, OsState::Granted)
            .background(OsState::Denied)
            .battery(OsState::Granted);
        assert!(
            !AndroidProbe::with_bridge(restricted)
                .host_capabilities()
                .background_recording,
            "background activity restricted → background recording off"
        );

        // API 30: no runtime Bluetooth permission exists; the legacy install
        // permission is the prerequisite.
        let legacy = FakeBridge::at(30)
            .permission(PERMISSION_BLUETOOTH, OsState::Granted)
            .battery(OsState::Granted);
        assert!(
            AndroidProbe::with_bridge(legacy.clone())
                .host_capabilities()
                .background_recording
        );
        legacy
            .locked()
            .permissions
            .insert(PERMISSION_BLUETOOTH.into(), OsState::Denied);
        assert!(
            !AndroidProbe::with_bridge(legacy)
                .host_capabilities()
                .background_recording
        );

        // Below API 26 (Android 8) the foreground service cannot promote at all.
        let old = FakeBridge::at(25)
            .permission(PERMISSION_BLUETOOTH, OsState::Granted)
            .battery(OsState::Granted);
        assert!(
            !AndroidProbe::with_bridge(old)
                .host_capabilities()
                .background_recording
        );
    }

    /// BE-100 (§8.11): the `notifications` capability is
    /// `NotificationManagerCompat.areNotificationsEnabled()` — the runtime
    /// permission on API 33+ and the app's own toggle on every API level.
    #[test]
    fn notifications_capability_is_the_os_notification_state() {
        // API 33: permission granted but the app's notifications switched off
        // in the OS → false.
        let toggled_off = FakeBridge::at(33)
            .permission(PERMISSION_POST_NOTIFICATIONS, OsState::Granted)
            .notifications(false);
        assert!(
            !AndroidProbe::with_bridge(toggled_off)
                .host_capabilities()
                .notifications
        );

        // Below API 33 there is no runtime permission: the app toggle decides,
        // both ways.
        assert!(
            AndroidProbe::with_bridge(FakeBridge::at(31).notifications(true))
                .host_capabilities()
                .notifications
        );
        assert!(
            !AndroidProbe::with_bridge(FakeBridge::at(31).notifications(false))
                .host_capabilities()
                .notifications
        );
    }
}
