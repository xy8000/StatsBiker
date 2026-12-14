//! StatsBiker domain.
//!
//! Pure model and pure policy: values, invariants and state machines that
//! decide what a ride *is*. Nothing here performs I/O, spawns work, reads the
//! clock or pays for a serialiser. See `docs/architecture/README.md` §2 and
//! ADR-0002.
//!
//! Placement rules for this crate (enforced by `scripts/check-architecture.sh`):
//!
//! * no `serde` — wire and storage types are adapter-local (ADR-0004);
//! * no async runtime and no `async fn` — ports are synchronous (ADR-0005);
//! * no `std::fs`, `std::net`, `std::env`, `std::process`, no clock reads;
//! * no dependency except `thiserror` (allowlist in the crate manifest).

#![forbid(unsafe_code)]

pub mod device;
pub mod error;
pub mod pause;
pub mod ride;
pub mod setpoint;
pub mod workout;

pub use device::{DeviceId, DeviceState, Metric, SourceId};
pub use error::DomainError;
pub use pause::{PAUSE_STEP_DOWN_PERCENT, Pause, PauseEvent, RESUME_LEAD_IN, Resume};
pub use ride::{Committed, Millis, RideId, RideLog, Sample};
pub use setpoint::{Fault, FaultClass, SetpointMachine, SetpointState};
pub use workout::{Target, Watt};

#[cfg(test)]
mod tests {
    /// The domain is clock-free and I/O-free; the only thing a pure test needs
    /// to prove is that it links without a runtime.
    #[test]
    fn crate_is_usable_without_a_runtime() {
        assert_eq!(crate::Watt::new(200).unwrap().value(), 200);
    }
}
