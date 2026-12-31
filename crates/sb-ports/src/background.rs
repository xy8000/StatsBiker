//! The cluster keep-alive background port (PLT-22, CLU-21; issue #694).
//!
//! The phone keeps its cluster alive while the app is minimised or in the
//! background through the one foreground service that also carries the ride
//! role (`RideRecordingService`, BE-100). The shell's `sb-cluster` lane asks
//! this port to hold that background lifetime while the phone has something
//! to replicate — a trusted peer, an open pairing window or a running cluster
//! session — and to release it when none of those holds.
//!
//! The port is deliberately small: no domain types, no copy and no error
//! channel — a platform refusal never stops the cluster from working in the
//! foreground (the lane retries on the next pass). `false` answers that the
//! platform could not apply the state; the caller keeps the last accepted
//! state and retries later. The laptop has no service: its implementation
//! answers `false` and changes nothing.

/// The platform's background lifetime for the cluster (PLT-22, CLU-21).
pub trait ClusterKeepAlivePort {
    /// Hold (`true`) or release (`false`) the platform background lifetime
    /// for the cluster. `false` when the platform could not apply it (no
    /// service, the runtime prerequisite is missing, a background start is
    /// not allowed); the caller retries later and the cluster keeps running
    /// in the foreground.
    fn set_cluster_active(&self, active: bool) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform with no background service changes nothing and refuses
    /// every state change.
    struct NoBackground;

    impl ClusterKeepAlivePort for NoBackground {
        fn set_cluster_active(&self, _active: bool) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_service_refuses_every_state_change() {
        let port = NoBackground;
        assert!(!port.set_cluster_active(true));
        assert!(!port.set_cluster_active(false));
    }
}
