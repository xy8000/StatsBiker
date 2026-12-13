//! The ride-log port and the unit-of-work boundary.
//!
//! **Transaction boundary (DATA-01, NFR-02).** One call to
//! [`RideLogPort::append`] is one transaction: it takes a batch of samples
//! belonging to one ride, appends them in order, and returns only once the
//! batch is durable enough that a power cut loses at most the last second. The
//! application never sees a `begin`/`commit` pair, so it cannot leave a
//! transaction open across a device call, and an adapter cannot make a
//! half-written ride visible.
//!
//! The rule that keeps this honest: **the use case batches a second's worth of
//! samples and calls `append` once for that second.** It does not call `append`
//! per sample, and it does not hold samples across a pause or a ride end.

use sb_domain::{Committed as DomainCommitted, RideId, Sample};

use crate::error::PortError;

/// Durable acknowledgement of an append. Aliased so a caller imports one name.
pub type Committed = DomainCommitted;

/// The result of finalising a ride exactly once (DATA-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finalised {
    pub ride: RideId,
    pub last_seq: u64,
    /// Content hash over the stored bytes, used for duplicate detection
    /// (DATA-07) and for the parity contract (PLT-03).
    pub content_hash: String,
}

pub trait RideLogPort {
    /// One durable transaction. `batch` must be contiguous and in sequence.
    fn append(&mut self, ride: &RideId, batch: &[Sample]) -> Result<Committed, PortError>;

    /// The last committed sequence for a ride, or `None` if the ride is not
    /// stored yet. Used to recover after a crash without creating a second
    /// ride (DATA-01).
    fn last_committed(&self, ride: &RideId) -> Result<Option<u64>, PortError>;

    /// Read back a committed ride for the summary and for the export (DATA-05).
    fn read(&self, ride: &RideId) -> Result<Vec<Sample>, PortError>;

    /// Finalise once. A second call returns the same `Finalised` rather than
    /// an error: the athlete may tap `End` twice.
    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError>;
}
