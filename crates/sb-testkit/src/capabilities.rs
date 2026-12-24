//! Fixed host-capability probe double (BE-47).
//!
//! Its answer is mutable through a shared handle, so a shell test can flip
//! the answer between two calls without rebuilding the shell: `Shell` reads
//! the probe per call and caches nothing at boot.

use std::sync::{Arc, Mutex};

use sb_ports::{HostCapabilities, HostCapabilitiesPort};

/// A probe with a scripted answer; clones share the same answer.
#[derive(Debug, Clone, Default)]
pub struct FakeProbe {
    answer: Arc<Mutex<HostCapabilities>>,
}

impl FakeProbe {
    pub fn new(answer: HostCapabilities) -> Self {
        Self {
            answer: Arc::new(Mutex::new(answer)),
        }
    }

    /// Replace the answer the next `host_capabilities()` call returns.
    pub fn set_answer(&self, answer: HostCapabilities) {
        *self
            .answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = answer;
    }
}

impl HostCapabilitiesPort for FakeProbe {
    fn host_capabilities(&self) -> HostCapabilities {
        *self
            .answer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_flips_on_the_next_call() {
        let probe = FakeProbe::new(HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
        });
        let handle = probe.clone();
        assert_eq!(
            probe.host_capabilities(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: false,
            }
        );
        handle.set_answer(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
        });
        assert_eq!(
            probe.host_capabilities(),
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: true,
            }
        );
    }
}
