//! The host probe (BE-47, BE-78, BE-79, PLT-12, PLT-18, PLT-21).
//!
//! The UI asks what this device can do before the first device call and the
//! diagnostics read states it now: whether a BLE radio is available here,
//! whether ANT+ is, whether background recording is allowed, whether
//! notifications are allowed and whether local network access is allowed (the
//! cluster's LAN discovery, PLT-12, issue #494). The setup screen asks the
//! same probe which OS
//! permission rows this platform actually raises (BE-79, PLT-21, Q47 = a) and
//! delegates one permission request to it. The question is answered by an
//! adapter-side probe behind this port, so the use case and the shell name no
//! radio, and the answer is read per call rather than cached at boot: a probe
//! whose answer flips is answered flipped on the next call.

use crate::error::PortError;
use crate::setup::{SetupPermission, SetupPermissionRow, SetupPermissionState};

/// The local-network capability state of a host (PLT-12, DSN-09 decision 4,
/// issue #494): the cluster's LAN discovery is mDNS on the laptop and needs no
/// runtime permission, and below Android API 37 no such permission exists —
/// both report [`LocalNetworkAccess::Allowed`]. From Android 17 (API 37) on
/// `ACCESS_LOCAL_NETWORK` is a runtime permission and the probe reports what
/// the OS answers: [`LocalNetworkAccess::Allowed`],
/// [`LocalNetworkAccess::Denied`] or [`LocalNetworkAccess::NotAsked`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalNetworkAccess {
    /// The OS lets the app reach local devices — the permission is granted,
    /// or the platform has no such permission to ask for. Reads `allowed`.
    Allowed,
    /// The OS refused the local-network permission: the cluster's LAN
    /// discovery cannot run. Reads `denied`.
    Denied,
    /// The permission exists and has not been asked yet, or the build reports
    /// nothing. Reads `notAsked`.
    #[default]
    NotAsked,
}

impl LocalNetworkAccess {
    /// The capability state word of the matrix (RC-12, DSN-09 decision 4).
    pub const fn word(self) -> &'static str {
        match self {
            LocalNetworkAccess::Allowed => "allowed",
            LocalNetworkAccess::Denied => "denied",
            LocalNetworkAccess::NotAsked => "notAsked",
        }
    }
}

/// What this host can do (BE-47, BE-78, PLT-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HostCapabilities {
    /// A BLE radio is available on this device.
    pub ble: bool,
    /// ANT+ is available on this device (always `false` until ANT+ lands in
    /// v0.3; the pair screen renders the labelled capability).
    pub ant: bool,
    /// Background recording is allowed on this device (PLT-22; `false` on the
    /// Linux laptop until background recording lands — the capability matrix
    /// reads `notOnThisDevice`).
    pub background_recording: bool,
    /// Notifications are allowed on this device (the capability matrix reads
    /// `allowed` / `notAsked`).
    pub notifications: bool,
    /// The local-network access the cluster's LAN discovery needs (PLT-12,
    /// DSN-09 decision 4, issue #494): the capability matrix reads `allowed`
    /// / `denied` / `notAsked` from the probe's OS answer.
    pub local_network: LocalNetworkAccess,
}

/// The host probe: one synchronous question, answered by the adapter wired
/// beside the trainer — plus the setup permission surface of PLT-21 (BE-79).
pub trait HostCapabilitiesPort {
    /// The host's capabilities as the adapter sees them right now.
    fn host_capabilities(&self) -> HostCapabilities;

    /// The setup permission rows this platform actually raises, in PLT-21's
    /// order (BE-79, §8.11, Q47 = a): **empty** on a platform that raises no
    /// OS permission dialog — the Linux laptop — and read per call like the
    /// capabilities. There is no row for a permission the platform cannot
    /// request and no invented state word: the list is empty or it is real.
    fn permission_rows(&self) -> Vec<SetupPermission> {
        Vec::new()
    }

    /// Raise that one system permission dialog and answer the state the
    /// platform now reports (BE-79, PLT-21): `granted` or `denied` after a
    /// dialog, the state the platform reports when it has no dialog for the
    /// row. The default is the no-dialog answer of Q47 = a: the row's reported
    /// state when the list names it, `notAsked` otherwise, and the list stays
    /// unchanged.
    fn ask_permission(&mut self, row: SetupPermissionRow) -> SetupPermissionState {
        self.permission_rows()
            .into_iter()
            .find(|reported| reported.row == row)
            .map_or(SetupPermissionState::NotAsked, |reported| reported.state)
    }

    /// Open this platform's OS settings screen for one permission row (BE-94,
    /// UI-51, PLT-21, §8.11: "a denied row … offers the route into system
    /// settings and a retry"). `Ok(())` when the platform started its settings
    /// route for `row`; `Err(PortError::Unavailable(..))` on a platform with
    /// no such route — the Linux laptop of Q47 = a — which the shell answers
    /// as a non-retryable refusal. The default is that refusal; the Android
    /// probe raises this app's OS settings screen (BE-94).
    fn open_settings(&mut self, _row: SetupPermissionRow) -> Result<(), PortError> {
        Err(PortError::Unavailable(
            "this platform has no OS settings screen for permission rows",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{SetupPermission, SetupPermissionRow, SetupPermissionState};

    struct PreferBle;

    impl HostCapabilitiesPort for PreferBle {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: true,
                local_network: LocalNetworkAccess::Allowed,
            }
        }
    }

    /// A probe that raises one row and uses the port's default
    /// `ask_permission` (no system dialog): the reported state is the answer.
    struct OneRow;

    impl HostCapabilitiesPort for OneRow {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities::default()
        }

        fn permission_rows(&self) -> Vec<SetupPermission> {
            vec![SetupPermission::new(
                SetupPermissionRow::Location,
                SetupPermissionState::Denied,
            )]
        }
    }

    #[test]
    fn the_probe_answers_through_the_port_and_defaults_to_nothing() {
        assert_eq!(
            HostCapabilities::default(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: false,
                local_network: LocalNetworkAccess::NotAsked,
            }
        );
        assert_eq!(
            PreferBle.host_capabilities(),
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: true,
                local_network: LocalNetworkAccess::Allowed,
            }
        );
    }

    #[test]
    fn the_default_permission_rows_are_empty_and_the_default_ask_reports_the_platform_state() {
        // Q47 = a: a platform that raises no dialog reports no rows; the
        // default ask answers the state the platform reports (the row's
        // state when listed, `notAsked` when it raises no such row).
        let mut no_dialog = PreferBle;
        assert!(no_dialog.permission_rows().is_empty());
        assert_eq!(
            no_dialog.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::NotAsked
        );

        let mut one_row = OneRow;
        assert_eq!(
            one_row.permission_rows(),
            vec![SetupPermission::new(
                SetupPermissionRow::Location,
                SetupPermissionState::Denied,
            )]
        );
        assert_eq!(
            one_row.ask_permission(SetupPermissionRow::Location),
            SetupPermissionState::Denied
        );
        assert_eq!(
            one_row.ask_permission(SetupPermissionRow::Notifications),
            SetupPermissionState::NotAsked
        );
    }

    #[test]
    fn the_default_settings_route_is_a_non_retryable_refusal() {
        // BE-94, UI-51: a platform that raises no OS dialog raises no OS
        // settings route for a permission row either (the Linux laptop,
        // Q47 = a) — a permanent refusal, never a silent Ok.
        let mut no_dialog = PreferBle;
        let refused = no_dialog
            .open_settings(SetupPermissionRow::Location)
            .expect_err("the default has no settings route");
        assert!(matches!(refused, crate::PortError::Unavailable(_)));
        assert!(
            refused.is_permanent(),
            "a platform with no such route is never retried"
        );
        assert_eq!(
            no_dialog.permission_rows(),
            Vec::new(),
            "the refusal changes no row"
        );
    }
}
