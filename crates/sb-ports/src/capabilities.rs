//! The host capability probe (BE-47, PLT-12, PLT-18).
//!
//! The UI asks what this device can do before the first device call: whether
//! a BLE radio is available here and whether ANT+ is. The question is answered
//! by an adapter-side probe behind this port, so the use case and the shell
//! name no radio, and the answer is read per call rather than cached at boot:
//! a probe whose answer flips is answered flipped on the next call.

/// What this host can do (BE-47, PLT-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HostCapabilities {
    /// A BLE radio is available on this device.
    pub ble: bool,
    /// ANT+ is available on this device (always `false` until ANT+ lands in
    /// v0.3; the pair screen renders the labelled capability).
    pub ant: bool,
}

/// The host capability probe: one synchronous question, answered by the
/// adapter wired beside the trainer.
pub trait HostCapabilitiesPort {
    /// The host's capabilities as the adapter sees them right now.
    fn host_capabilities(&self) -> HostCapabilities;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PreferBle;

    impl HostCapabilitiesPort for PreferBle {
        fn host_capabilities(&self) -> HostCapabilities {
            HostCapabilities {
                ble: true,
                ant: false,
            }
        }
    }

    #[test]
    fn the_probe_answers_through_the_port_and_defaults_to_nothing() {
        assert_eq!(
            HostCapabilities::default(),
            HostCapabilities {
                ble: false,
                ant: false,
            }
        );
        assert_eq!(
            PreferBle.host_capabilities(),
            HostCapabilities {
                ble: true,
                ant: false,
            }
        );
    }
}
