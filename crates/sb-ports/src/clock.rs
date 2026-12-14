//! Time as a port, so the domain and the use cases never read a clock.
//!
//! Two clocks, because two questions are different: `epoch_millis` stamps the
//! ride header and the export (a wall-clock fact), `monotonic_millis` measures
//! ride-relative time and must never jump when the operator changes the system
//! clock mid-ride.

pub trait ClockPort {
    /// Milliseconds since the Unix epoch, UTC.
    fn epoch_millis(&self) -> u64;

    /// A monotonic millisecond counter. Only differences are meaningful.
    fn monotonic_millis(&self) -> u64;
}
