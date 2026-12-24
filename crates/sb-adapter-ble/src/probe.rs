//! The host capability probe of the BLE adapter (BE-47, BE-78, PLT-12).
//!
//! [`BleProbe`] asks the radio seam how many Bluetooth adapters the platform
//! reports and answers the port's [`HostCapabilitiesPort`] from that count:
//! at least one adapter means BLE is available on this device. The async call
//! is confined to this adapter (ADR-0005); a build without the `ble` feature
//! answers `false` and names no radio stack.
//!
//! The two permission-shaped rows of BE-78 are the Linux laptop's answers:
//! background recording is not available here (PLT-22 is out of v0.4), and
//! notifications need no runtime permission on the Linux desktop, so the
//! radio build reports them allowed. A build without the `ble` feature is a
//! build without a probe: both are `false`.

use sb_ports::{HostCapabilities, HostCapabilitiesPort};

/// The adapter's read of `/sys/class/bluetooth`-style availability through
/// `btleplug`: `true` when the platform reports at least one adapter.
pub struct BleProbe {
    #[cfg(feature = "ble")]
    radio: Box<dyn crate::radio::Radio>,
}

impl BleProbe {
    /// The production probe: the platform's `btleplug` manager.
    pub fn new() -> Self {
        Self {
            #[cfg(feature = "ble")]
            radio: Box::new(crate::radio::BtleplugRadio::new()),
        }
    }

    /// The radio-seam constructor (`fake-radio`, BE-47): the probe tests run
    /// against a `FakeRadio` with and without an adapter, never a real stack.
    #[cfg(feature = "fake-radio")]
    pub fn with_radio(radio: Box<dyn crate::radio::Radio>) -> Self {
        Self { radio }
    }

    #[cfg(feature = "ble")]
    fn probe_adapters(&self) -> bool {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return false;
        };
        match rt.block_on(self.radio.adapters()) {
            Ok(count) => count > 0,
            Err(_) => false,
        }
    }

    #[cfg(not(feature = "ble"))]
    fn probe_adapters(&self) -> bool {
        false
    }

    /// Notifications on the Linux desktop (BE-78): the OS raises no runtime
    /// permission for them, so the radio build reports the row allowed. A
    /// build without the probe reports nothing (`false`).
    fn notifications_allowed(&self) -> bool {
        cfg!(feature = "ble")
    }
}

impl Default for BleProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl HostCapabilitiesPort for BleProbe {
    fn host_capabilities(&self) -> HostCapabilities {
        HostCapabilities {
            ble: self.probe_adapters(),
            ant: false,
            // PLT-22 is out of v0.4 (D-V4-1): the Linux laptop cannot record
            // in the background, so the row reads `notOnThisDevice` (BE-78).
            background_recording: false,
            notifications: self.notifications_allowed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The notifications word the build reports: `true` with the radio
    /// feature (the Linux desktop), `false` for a build without a probe.
    #[cfg(feature = "fake-radio")]
    const NOTIFICATIONS: bool = cfg!(feature = "ble");

    #[test]
    fn no_radio_answers_no_capabilities() {
        assert_eq!(
            crate::NoRadio.host_capabilities(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: false,
            }
        );
    }

    /// A build without the radio feature names no stack and answers `false`.
    #[cfg(not(feature = "ble"))]
    #[test]
    fn a_build_without_the_radio_feature_answers_no_ble() {
        assert_eq!(
            BleProbe::new().host_capabilities(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: false,
            }
        );
    }

    /// The probe asks the radio seam: an adapter on the fake answers BLE,
    /// no adapter answers not-BLE; ANT+ and background recording stay `false`
    /// either way and notifications are the Linux desktop's answer (BE-78).
    #[cfg(feature = "fake-radio")]
    #[test]
    fn the_probe_answers_ble_from_the_radio_adapter_count() {
        let present = BleProbe::with_radio(Box::new(crate::FakeRadio::trainer()));
        assert_eq!(
            present.host_capabilities(),
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: NOTIFICATIONS,
            }
        );
        let absent = BleProbe::with_radio(Box::new(crate::FakeRadio::without_adapter()));
        assert_eq!(
            absent.host_capabilities(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: NOTIFICATIONS,
            }
        );
    }
}
