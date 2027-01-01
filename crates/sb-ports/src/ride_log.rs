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
//! time and block index (WKT-12, WKT-18, ACT-02). Gap marks (BE-19, DEV-06,
//! NFR-06) are append-only rows of their own: a [`RideGap`] with source,
//! `start`, `end`, cause and expected period, written when the silence closes
//! and read back in [`RideLogPort::read_record`] — never a synthetic sample
//! and never an edit of the samples around it. The connection log (DEV-10,
//! ERG-04, BE-20) is likewise append-only rows of [`ConnectionLogEntry`],
//! projected from the state machines' own event lists and written through the
//! ride record. There is no update and no
//! delete: a correction would be a new record (ADR-0004). `read` returns the
//! samples only; [`RideLogPort::read_record`] returns the whole record for the
//! summary, finalisation and export.

use sb_domain::{Committed as DomainCommitted, RideId, RidePlanSnapshot, Sample, Watt};

use crate::error::PortError;

pub use sb_domain::{
    ConnectionLogEntry, DeviceRole, EndedBy, HrZoneTime, InterventionKind,
    RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideGap, RideHeader, RideIntervention, RideRecord,
    StartModeSource,
};

/// Durable acknowledgement of an append. Aliased so a caller imports one name.
pub type Committed = DomainCommitted;

/// The result of finalising a ride exactly once (DATA-02, BE-32).
///
/// The values are the stored finalisation index row — the same `summarize_ride`
/// figures the summary shows (duration, work, average power) plus the content
/// hash — so a second `finalise` returns the row that was written instead of a
/// recomputation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finalised {
    pub ride: RideId,
    pub last_seq: u64,
    /// Content hash over the stored record values, used for duplicate
    /// detection (DATA-07) and for the parity contract (PLT-03).
    pub content_hash: String,
    /// Wall-clock epoch milliseconds of the ride's end
    /// (`header.started_at_epoch_ms + duration_ms`).
    pub ended_at_ms: u64,
    /// Ride duration in milliseconds, the summary's `duration_ms`.
    pub duration_ms: u64,
    /// Work over the ride in kilojoules, `None` when no power was stored.
    pub work_kj: Option<u32>,
    /// Average power over the ride, `None` when no power was stored.
    pub avg_power_w: Option<Watt>,
    /// Wall-clock epoch milliseconds at which the finalisation row was first
    /// written; a repeat call returns the stored value.
    pub finalised_at_ms: u64,
}

/// One counted ride's stored power series — the input of the all-workouts
/// Max curve (DATA-15, issue 788): the finalisation row's duration and the
/// stored samples that carry power, in stored (`seq`) order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalisedPowerSeries {
    pub ride: RideId,
    pub duration_ms: i64,
    pub samples: Vec<Sample>,
}

pub trait RideLogPort {
    /// Open a ride: write its immutable header row, device list and role
    /// assignment in one transaction. Opening the same ride id twice is a loud
    /// error; there is no second header (ADR-0004, ADR-0007).
    fn open_ride(&mut self, header: &RideHeader) -> Result<(), PortError>;

    /// Open a **planned** ride: the immutable header, its devices and role
    /// assignment and the executed plan snapshot in one transaction (BE-27
    /// follow-up, BE-33, DATA-01, WKT-10). The snapshot is what the use case
    /// took at Start from the previewed, adjusted plan
    /// ([`RidePlanSnapshot::from_plan`]); its `plan_checksum` must equal the
    /// header's `plan_checksum` (a planned header always carries one, a free
    /// ride never does). A free ride opens through [`RideLogPort::open_ride`]
    /// and stores no plan. Opening the same ride id twice is a loud error and
    /// leaves no half-written plan behind.
    fn open_planned_ride(
        &mut self,
        header: &RideHeader,
        plan: &RidePlanSnapshot,
    ) -> Result<(), PortError>;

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

    /// Append one gap mark (BE-19, DEV-06, NFR-06) in its own transaction: the
    /// source, the last sample before the silence, the first sample after it,
    /// the cause and the expected period. The ride must have been opened; the
    /// gap never touches the sample sequence or the rows around it. A gap that
    /// names no missed sample is refused.
    fn append_gap(&mut self, ride: &RideId, gap: &RideGap) -> Result<(), PortError>;

    /// Append one connection-log entry (DEV-10, ERG-04, BE-20) in its own
    /// transaction: the projected row of a device move, setpoint write, fault
    /// decision, notice transition or reconnect attempt. The ride must have
    /// been opened; the entry never touches the sample sequence or the rows
    /// around it.
    fn append_connection_entry(
        &mut self,
        ride: &RideId,
        entry: &ConnectionLogEntry,
    ) -> Result<(), PortError>;

    /// The last committed sample sequence for a ride, or `None` if the ride is
    /// not stored yet. An opened ride with no samples is `Some(0)`. Used to
    /// recover after a crash without creating a second ride (DATA-01).
    fn last_committed(&self, ride: &RideId) -> Result<Option<u64>, PortError>;

    /// The ride a crash, kill or power cut left unfinished (DATA-01, BE-27):
    /// the most recently started stored ride that was never finalised, or
    /// `None` when every stored ride is finalised. A ride is finished by
    /// [`RideLogPort::finalise`]; opening a new ride never finalises the old
    /// one, so an unfinished ride stays offered across restarts until the
    /// athlete resumes it (and finishes it) or starts fresh.
    fn unfinished_ride(&self) -> Result<Option<RideId>, PortError>;

    /// Read back committed samples for the summary and for the export (DATA-05).
    fn read(&self, ride: &RideId) -> Result<Vec<Sample>, PortError>;

    /// Read the complete stored record — header (with devices), interventions,
    /// samples, gap marks, connection log and the executed plan of a planned
    /// ride (BE-27 follow-up) — for finalisation, recovery and export. `None`
    /// when the ride is not stored.
    fn read_record(&self, ride: &RideId) -> Result<Option<RideRecord>, PortError>;

    /// The finalisation index row of `ride`, or `None` when the ride has no
    /// finalisation row — never finalised, still running, or unknown. This is
    /// how `ride_detail` (BE-35) tells a finalised ride from an unfinished or
    /// unknown one without inferring it from the intervention log: the same
    /// row the history list reads (BE-34).
    fn finalisation(&self, ride: &RideId) -> Result<Option<Finalised>, PortError>;

    /// Every counted ride's power series — finalised, no tombstone, not a
    /// merged duplicate (the counted-ride predicate of the history listing),
    /// origin-independent. A ride without a power sample is absent. Read in
    /// one pass over the stored samples, no per-ride record read.
    fn finalised_power_series(&self) -> Result<Vec<FinalisedPowerSeries>, PortError>;

    /// Finalise once. A second call returns the same `Finalised` rather than
    /// an error: the athlete may tap `End` twice. The finalisation is
    /// durable and idempotent (DATA-02, BE-27): the first call records the
    /// ride as finished, later calls return the same value, and a finalised
    /// ride is no longer offered by [`RideLogPort::unfinished_ride`].
    ///
    /// With a max HR in the ride header the first finalise also stores the
    /// time the ride's resolved heart-rate series spent in each of the five
    /// HR-zone bands of ANA-12 (Q35 = b, BE-39) in the same transaction as the
    /// finalisation row, readable through [`RideLogPort::hr_zone_times`]; a
    /// ride without a max HR stores no zone rows.
    fn finalise(&mut self, ride: &RideId) -> Result<Finalised, PortError>;

    /// The stored per-band HR-zone times of a finalised ride (Q35 = b,
    /// BE-39): the five rows written by the first [`RideLogPort::finalise`]
    /// in band order `1..=5`, or an empty list when the ride was not
    /// finalised with a max HR (and for an unknown ride). Read-only: the
    /// table is insert-only (ADR-0004).
    fn hr_zone_times(&self, ride: &RideId) -> Result<Vec<HrZoneTime>, PortError>;

    /// Discard a ride that was never finalised (SYNC-18, operator decision
    /// 2026-12-29): every stored row of the ride — header, devices, roles,
    /// samples, gaps, connection log, interventions, the executed plan copy,
    /// working sync rows and the ride's replication meta row — is removed in
    /// one transaction, and **no** `ride_deletions` tombstone is written: the
    /// ride leaves no trace. A **finalised** ride is refused — the confirmed
    /// `RetentionPort::delete_ride` path is the only delete for those — and an
    /// unknown ride is refused loudly.
    fn discard_ride(&mut self, ride: &RideId) -> Result<(), PortError>;
}
