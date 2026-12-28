//! Simulator adapter (NFR-26, W2), behind `sb_ports::TrainerPort`.
//!
//! One deterministic trainer for the whole product: CI runs the feature-level
//! device tests and the three-tap end-to-end path against it, with no radio,
//! no clock and no I/O. It implements the same port trait as
//! `sb-adapter-ble`, so swapping the adapter changes no line above the port
//! (PLT-18, NFR-56). It can also advertise optional sensors (heart rate,
//! power, speed and cadence — DEV-02, BE-13), so the sensor path is exercised
//! without a radio too.
//!
//! Determinism is the contract of this crate:
//!
//! * sample timestamps advance by [`SAMPLE_INTERVAL_MS`] from zero and never
//!   read a clock; `poll_sample` ignores its wait,
//! * power follows the last accepted ERG target, cadence and heart rate are
//!   the fixed profile values (configurable once, at construction),
//! * every connected device is served in a fixed round-robin order — the
//!   trainer first, then the sensors in the order they were configured — so
//!   the same call sequence yields the same samples,
//! * NFR-26's scripted faults (connect, drop, delay, malformed, permission
//!   loss) are consumed in order by the port call they affect.

#![forbid(unsafe_code)]

pub mod sim;

pub use sim::{
    CYCLING_POWER_RSSI_DBM, DEFAULT_CADENCE_RPM, DEFAULT_DEVICE_ID, DEFAULT_HEART_RATE_BPM,
    DEFAULT_NAME, Fault, HEART_RATE_RSSI_DBM, SAMPLE_INTERVAL_MS, SPEED_CADENCE_RSSI_DBM,
    SimSensorKind, SimTrainer, TRAINER_RSSI_DBM,
};

use sb_ports::{HostCapabilities, HostCapabilitiesPort, LocalNetworkAccess};

/// The simulator's host capability probe (BE-47, BE-78, A-BLE-2): the
/// simulator stands in for a laptop client with a radio, so the pair, devices
/// and diagnostics flows are exercisable over `sim` — BLE is available, ANT+
/// is not, background recording is not (PLT-22 is out of v0.4) and
/// notifications are allowed (BE-78) and local network access is allowed (the
/// simulator's stand-in laptop needs no permission for the cluster's mDNS
/// discovery — PLT-12, issue #494).
#[derive(Debug, Clone, Copy, Default)]
pub struct SimProbe;

impl SimProbe {
    pub fn new() -> Self {
        Self
    }
}

impl HostCapabilitiesPort for SimProbe {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_simulator_stands_in_for_a_ble_client_without_ant() {
        assert_eq!(
            SimProbe::new().host_capabilities(),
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
