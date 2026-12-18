//! The ride-log port and the unit-of-work boundary (Q20, ADR-0007).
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
//!
//! **The ride record (BE-03).** A ride is opened once with a [`RideHeader`]
//! (DATA-12, DATA-13, WKT-17) carrying the athlete snapshot, start mode and
//! device roles. Interventions (pause, resume with its lead-in, next block,
//! mode switch, scale step, source switch, ended-by) are append-only rows with ride-relative
//! time and block index (WKT-12, WKT-18, ACT-02). There is no update and no
//! delete: a correction would be a new record (ADR-0004). `read` returns the
//! samples only; [`RideLogPort::read_record`] returns the whole record for the
//! summary, finalisation and export.

use sb_domain::{Committed as DomainCommitted, RideId, Sample};

use crate::error::PortError;

pub use sb_domain::{
    DeviceRole, EndedBy, InterventionKind, RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideHeader,
    RideIntervention, RideRecord, StartModeSource,
};

/// Durable acknowledgement of an append. Aliased so a caller imports one name.
pub type Committed = DomainCommitted;

/// The result of finalising a ride exactly once (DATA-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finalised {
    pub ride: RideId,
    pub last_seq: u64,
    /// Content hash over the stored record values, used for duplicate
    /// detection (DATA-07) and for the parity contract (PLT-03).
    pub content_hash: String,
}

pub trait RideLogPort {
    /// Open a ride: write its immutable header row, device list and role
    /// assignment in one transaction. Opening the same ride id twice is a loud
    /// error; there is no second header (ADR-0004, ADR-0007).
    fn open_ride(&mut self, header: &RideHeader) -> Result<(), PortError>;

    /// One durable transaction. `batch` must be contiguous and in sequence for
    /// a ride that has been opened.
    fn append(&mut self, ride: &RideId, batch: &[Sample]) -> Result<Committed, PortError>;

    /// Append one intervention row (pause, resume + lead-in span, next block,
    /// mode switch, scale step, ended-by) in its own transaction. The ride
    /// must have been opened.
    fn append_intervention(
        &mut self,
        ride: &RideId,
        intervention: &RideIntervention,
    ) -> Result<(), PortError>;

    /// The last committed sample sequence for a ride, or `None` if the ride is
    /// not stored yet. An opened ride with no samples is `Some(0)`. Used to
    /// recover after a crash without creating a second ride (DATA-01).
    fn last_committed(&self, ride: &RideId) -> Result<Option<u64>, PortError>;

    /// Read back committed samples for the summary and for the export (DATA-05).
    fn read(&self, ride: &RideId) -> Result<Vec<Sample>, PortError>;

    /// Read the complete stored record — header (with devices), interventions
    /// and samples — for finalisation and export. `None` when the ride is not
    /// stored.
    fn read_record(&self, ride: &RideId) -> Result<Option<RideRecord>, PortError>;

    /// Finalise once. A second call returns the same `Finalised` rather than
    /// an error: the athlete may tap `End` twice.
    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError>;
}
