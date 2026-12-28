//! Fixed host-probe double (BE-47, BE-79).
//!
//! Its answer is mutable through a shared handle, so a shell test can flip
//! the answer between two calls without rebuilding the shell: `Shell` reads
//! the probe per call and caches nothing at boot. The setup permission rows
//! of PLT-21 are scripted the same way (BE-79): empty by default — the Linux
//! laptop of Q47 = a — and replaceable with any list the test wants.

use std::sync::{Arc, Mutex};

use sb_ports::{
    HostCapabilities, HostCapabilitiesPort, SetupPermission, SetupPermissionRow,
    SetupPermissionState,
};

/// A probe with a scripted answer; clones share the same answer.
#[derive(Debug, Clone, Default)]
pub struct FakeProbe {
    answer: Arc<Mutex<HostCapabilities>>,
    permissions: Arc<Mutex<Vec<SetupPermission>>>,
    asked: Arc<Mutex<Vec<SetupPermissionRow>>>,
}

impl FakeProbe {
    pub fn new(answer: HostCapabilities) -> Self {
        Self {
            answer: Arc::new(Mutex::new(answer)),
            permissions: Arc::new(Mutex::new(Vec::new())),
            asked: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Replace the answer the next `host_capabilities()` call returns.
    pub fn set_answer(&self, answer: HostCapabilities) {
        *self
            .answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = answer;
    }

    /// Script the permission rows the next `permission_rows()` call returns
    /// (BE-79, Q47 = a: empty on the Linux laptop).
    pub fn set_permissions(&self, rows: Vec<SetupPermission>) {
        *self
            .permissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = rows;
    }

    /// The rows `ask_permission` was asked for, in order.
    pub fn asked_permissions(&self) -> Vec<SetupPermissionRow> {
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl HostCapabilitiesPort for FakeProbe {
    fn host_capabilities(&self) -> HostCapabilities {
        *self
            .answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn permission_rows(&self) -> Vec<SetupPermission> {
        self.permissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn ask_permission(&mut self, row: SetupPermissionRow) -> SetupPermissionState {
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(row);
        self.permission_rows()
            .into_iter()
            .find(|reported| reported.row == row)
            .map_or(SetupPermissionState::NotAsked, |reported| reported.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::LocalNetworkAccess;

    #[test]
    fn the_probe_premissions_are_scripted_and_the_ask_records_the_row() {
        let probe = FakeProbe::new(HostCapabilities::default());
        assert!(probe.permission_rows().is_empty());
        probe.set_permissions(vec![SetupPermission::new(
            SetupPermissionRow::Location,
            SetupPermissionState::Denied,
        )]);
        assert_eq!(
            probe.permission_rows(),
            vec![SetupPermission::new(
                SetupPermissionRow::Location,
                SetupPermissionState::Denied,
            )]
        );
        let mut probe = probe;
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::Location),
            SetupPermissionState::Denied
        );
        assert_eq!(
            probe.ask_permission(SetupPermissionRow::BluetoothScan),
            SetupPermissionState::NotAsked
        );
        assert_eq!(
            probe.asked_permissions(),
            vec![
                SetupPermissionRow::Location,
                SetupPermissionRow::BluetoothScan
            ]
        );
    }

    #[test]
    fn the_answer_flips_on_the_next_call() {
        let probe = FakeProbe::new(HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: LocalNetworkAccess::NotAsked,
        });
        let handle = probe.clone();
        assert_eq!(
            probe.host_capabilities(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: false,
                local_network: LocalNetworkAccess::NotAsked,
            }
        );
        handle.set_answer(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::Allowed,
        });
        assert_eq!(
            probe.host_capabilities(),
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: true,
                local_network: LocalNetworkAccess::Allowed,
            }
        );
    }
}
