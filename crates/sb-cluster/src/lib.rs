//! `sb-cluster` — the LAN cluster adapter at layer 3 (Cluster-Sync-MVP,
//! CLU-01, CLU-02, CLU-22, PLT-07, PLT-08, PLT-13, PLT-20).
//!
//! What it implements behind `sb_ports::cluster`:
//!
//! * **discovery** — `mdns-sd` on the desktop (`discovery::linux`), service
//!   `_statsbiker._tcp.local.`, TXT `id`/`name`/`platform`/`proto`/`data`/
//!   `transport`, 3 s expiry. No mDNS stack on Android; the NSD bridge lands
//!   behind the same port in `sb-adapter-android` (card 4).
//! * **transport** — TCP with mutual TLS (`rustls` 0.23 + `aws-lc-rs`,
//!   self-signed 10-year device certificate from `rcgen`), certificate pin as
//!   SHA-256 of the DER, JSON frames ≤ 4 KiB (`protocol`).
//! * **pairing/trust** — six-digit code, 120 s window, rolls every 30 s,
//!   ten wrong codes invalidate the session, SPAKE2 (`spake2` 0.4) binds the
//!   code to the TLS certificates, both sides pin after the code matched,
//!   paired devices rejoin without a code (`trust`, `service`).
//! * **link lane** — one loop thread per installed link: polled reads, a
//!   bounded outbound queue written in slices between the reads (session
//!   frames and the 1 s `Ping` ahead of the replication batch, a full socket
//!   window ends a turn at `LINK_WRITE_TIMEOUT`) and a first-contact
//!   catch-up in batches of `PUSH_BATCH_FRAMES` frames. The loop ends a
//!   channel that heard nothing for the 5 s lost-silence window itself, and
//!   the reconnect driver dials only a peer without an installed link
//!   (`sb_domain::cluster_link::link_redial_due`, issue 669).
//!
//! The trust and replication path is synchronous and blocking. Behind the
//! `session` feature (default) the Cluster-Session slice adds the `session`
//! lane: `openraft` 0.10, `loro` 1.21 and the lane's own private current-thread
//! `tokio` runtime (Cluster-Session plan §4.4, Q63 = a). The async ban is
//! lifted for this crate only; the `sim` graph never enables `sb-cluster`, so
//! it stays free of a runtime (architecture gate, plan §5.1).
//!
//! ```text
//! ClusterService::open(config, trust_store, secrets, discovery, clock)
//!     ├─ ensure_device_identity   identity (store + OS keystore key)
//!     ├─ listener 47820 / OS port + discovery advert (SRV = real port)
//!     └─ ClusterServicePort: snapshot, start/cancel_pairing, pair_with_code,
//!        connect, disconnect, unpair
//! ```

#![forbid(unsafe_code)]

pub mod discovery;
pub mod identity;
pub mod protocol;
pub mod replication;
pub mod service;
#[cfg(feature = "session")]
pub mod session;
pub mod transport;
pub mod trust;

pub use identity::{DeviceIdentity, ensure_device_identity};
pub use service::{ClusterConfig, ClusterService, ProbeStall};
pub use trust::{PairingSession, derive_code};

/// Deterministic, advanceable clock for the timeout and roll tests (the
/// testkit's `ManualClock` keeps its epoch fixed).
pub mod test_support {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use sb_ports::ClockPort;

    /// A clock whose epoch and monotonic counters advance by hand.
    #[derive(Debug, Clone)]
    pub struct StepClock {
        epoch_ms: Arc<AtomicU64>,
        mono_ms: Arc<AtomicU64>,
    }

    impl StepClock {
        pub fn new(epoch_ms: u64) -> Self {
            Self {
                epoch_ms: Arc::new(AtomicU64::new(epoch_ms)),
                mono_ms: Arc::new(AtomicU64::new(0)),
            }
        }

        /// Advance both the wall-clock epoch and the monotonic counter.
        pub fn advance(&self, delta_ms: u64) {
            self.epoch_ms.fetch_add(delta_ms, Ordering::SeqCst);
            self.mono_ms.fetch_add(delta_ms, Ordering::SeqCst);
        }
    }

    impl ClockPort for StepClock {
        fn epoch_millis(&self) -> u64 {
            self.epoch_ms.load(Ordering::SeqCst)
        }

        fn monotonic_millis(&self) -> u64 {
            self.mono_ms.load(Ordering::SeqCst)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_step_clock_advances_epoch_and_monotonic_together() {
            let clock = StepClock::new(1_000);
            assert_eq!(clock.epoch_millis(), 1_000);
            assert_eq!(clock.monotonic_millis(), 0);
            clock.advance(250);
            assert_eq!(clock.epoch_millis(), 1_250);
            assert_eq!(clock.monotonic_millis(), 250);
        }
    }
}
