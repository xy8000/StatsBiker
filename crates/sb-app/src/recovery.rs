//! Recovery of an unfinished ride after a restart (DATA-01, BE-27).
//!
//! A ride is **unfinished** while its header row exists and no finalisation was
//! recorded for it (`RideLogPort::unfinished_ride`): a crash, a kill or a
//! power cut leaves the ride in exactly that state, because SQLite rolls back
//! the uncommitted transaction and the ride's last committed batch is what
//! survives. Recovery never opens a second ride and never rewrites a row of
//! the stored one: it reads the record, marks the silence between the last
//! committed sample and the restart as a gap with cause
//! [`GapCause::AppRestart`](sb_domain::GapCause::AppRestart), and offers the
//! ride to the athlete as *Resume* or *Start fresh*.
//!
//! **The restart time.** The ride's own clock is monotonic and dies with the
//! process; the header keeps the wall-clock start, so the ride-relative time
//! the app came back is `clock.epoch_millis() - header.started_at_epoch_ms`,
//! never earlier than the last committed sample. A ride resumed on that clock
//! continues at the restart time, so its next sample follows the restart gap
//! instead of landing inside it, and the gap keeps its own committed end.
//!
//! **Recovering twice writes nothing twice.** The restart gaps are derived by
//! the pure `sb_domain::restart_gaps`: a source whose silence from its last
//! committed sample is already recorded as an `app_restart` gap yields
//! nothing, and a silence that missed no expected tick is no gap at all.

use sb_domain::{EXPECTED_SAMPLE_PERIOD_MS, Millis, RideHeader, RideId, restart_gaps};
use sb_ports::PortError;

use crate::error::AppError;
use crate::flow::SessionPorts;

/// The ride a crash or kill left unfinished (DATA-01, BE-27): what the home
/// screen offers as `unfinishedRideId` and what *Resume* / *Start fresh* act
/// on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredRide {
    pub ride_id: RideId,
    /// Ride-relative time the app came back: wall-clock time since the ride
    /// started, never earlier than the last committed sample.
    pub restart_at_ms: i64,
    /// The last committed sample sequence recovered; `0` for a ride that was
    /// opened and never received a sample.
    pub last_seq: u64,
    /// From the immutable header: a free ride (WKT-26) has no plan and no
    /// target to continue.
    pub free_ride: bool,
}

impl RecoveredRide {
    /// The ride id as the DTO carries it.
    pub fn ride_id_str(&self) -> &str {
        self.ride_id.as_str()
    }
}

/// The ride-relative time of the restart: wall-clock milliseconds since the
/// ride's header start, saturated at zero and at `i64::MAX`.
fn restart_ride_time_ms(header: &RideHeader, now_epoch_ms: u64) -> i64 {
    let elapsed = now_epoch_ms.saturating_sub(header.started_at_epoch_ms);
    i64::try_from(elapsed).unwrap_or(i64::MAX)
}

/// Recover the unfinished ride, if the store holds one (DATA-01, BE-27).
///
/// Called once at app start. Returns `None` when every stored ride is
/// finalised. Otherwise it records the restart gap(s) — one per source that
/// delivered before the crash, from its last committed sample to the restart,
/// with cause `app_restart` — and returns what the shell needs to offer
/// *Resume* (continue the same ride id) or *Start fresh* (finalise the
/// recovered ride, then start new). Opening the same unfinished ride again is
/// idempotent: the same ride, the same gap marks, no new row and no new ride.
pub fn recover_unfinished_ride(
    ports: &mut SessionPorts<'_>,
) -> Result<Option<RecoveredRide>, AppError> {
    let Some(ride_id) = ports.log.unfinished_ride()? else {
        return Ok(None);
    };
    let record = ports
        .log
        .read_record(&ride_id)?
        .ok_or_else(|| AppError::Port(PortError::Store(format!("ride {ride_id} is not stored"))))?;
    let last_sample_at_ms = record
        .samples
        .last()
        .map_or(0, |sample| sample.at.as_millis());
    let last_seq = record.samples.last().map_or(0, |sample| sample.seq);
    let restart_at_ms =
        restart_ride_time_ms(&record.header, ports.clock.epoch_millis()).max(last_sample_at_ms);
    let gaps = restart_gaps(
        &record.samples,
        &record.gaps,
        Millis::from_millis(restart_at_ms),
        EXPECTED_SAMPLE_PERIOD_MS,
    );
    for gap in &gaps {
        ports.log.append_gap(&ride_id, gap)?;
    }
    Ok(Some(RecoveredRide {
        ride_id,
        restart_at_ms,
        last_seq,
        free_ride: record.header.free_ride,
    }))
}
