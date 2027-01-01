//! The ride-detail use case (BE-35, DATA-03, DATA-04, ANA-10).
//!
//! `ride_detail` answers the summary of **any finalised ride**, not only the
//! last one: it reads the stored record, prefers the executed plan stored with
//! it (BE-29, BE-33 — `summarize_ride` reads `record.plan` first and the
//! caller's plan argument is `None`), and carries the length of the ride's
//! resolved export series (BE-31) so the export contents line and the detail
//! print the same sample count.
//!
//! The finalisation index is the gate: an unknown ride and a ride without a
//! finalisation row (an interrupted ride) answer the same non-retryable
//! [`AppError::RideNotFound`] — never a summary of a ride that never ended.
//!
//! Everything the answer shows comes from the stored record — the ride's own
//! header snapshot (base FTP, start scale, steps, effective FTP, max HR, zone
//! model), the stored plan and the raw samples — so a later change to the
//! athlete's settings cannot rewrite a finished ride (ANA-10).
//!
//! **Merged rides (BE-41, DATA-07).** A detail of either source of a merge
//! names both: the primary's `merged_sources.merged_from` lists the duplicates
//! merged into it, the duplicate's `merged_sources.merged_into` names the
//! primary. Neither read hides or alters the stored record: the duplicate
//! stays addressable and exportable by its id.

use sb_domain::{HrZoneTime, PowerCurvePoint, RideId, RideSummary, ride_export, summarize_ride};
use sb_ports::{HistoryPort, MergedSources, RideLogPort};

use crate::error::AppError;

/// The answer of the ride-detail use case: the summary recomputed from the
/// stored record and the resolved export series length (RC-05 `sampleCount`,
/// BE-31) — never the raw multi-source sample row count — plus the stored
/// `ride_hr_zone_times` rows (BE-39) for the ride detail's five-band
/// HR-zone time block (Q35 = b, BE-40; empty when the ride had no max HR or
/// no rows were stored), and the merge rows naming the ride (BE-41, DATA-07).
#[derive(Debug, Clone, PartialEq)]
pub struct RideDetail {
    pub summary: RideSummary,
    pub sample_count: usize,
    pub hr_zone_times: Vec<HrZoneTime>,
    /// The duplicates merged into this ride and, when it is itself a
    /// duplicate, the primary it was merged into; both empty/`None` for an
    /// unmerged ride.
    pub merged_sources: MergedSources,
    /// The all-workouts Max power curve over every counted ride of the store
    /// (DATA-15, issue 788), recomputed on read — see
    /// [`crate::power_curve_max`]. Empty when no counted ride holds power.
    pub power_curve_max: Vec<PowerCurvePoint>,
}

/// Read the detail of a finalised ride (BE-35, DATA-04, ANA-10).
///
/// An unknown id, an empty id and a stored ride that has no finalisation row
/// (unfinished) are [`AppError::RideNotFound`] — non-retryable. The summary is
/// recomputed from the stored record with the stored plan, exactly as
/// `finish_ride` and `ride_summary` compute the last finished ride. The merge
/// rows come from the history read port ([`HistoryPort::merged_sources`]).
pub fn ride_detail(
    log: &dyn RideLogPort,
    history: &dyn HistoryPort,
    ride_id: &str,
) -> Result<RideDetail, AppError> {
    let ride = RideId::new(ride_id)?;
    if log.finalisation(&ride)?.is_none() {
        return Err(AppError::RideNotFound(ride_id.to_owned()));
    }
    let Some(record) = log.read_record(&ride)? else {
        return Err(AppError::RideNotFound(ride_id.to_owned()));
    };
    // Q35 = b: the five stored HR-zone time rows (written by `finalise` and
    // backfilled by migration 16, BE-39) travel with the detail only. A ride
    // without a max HR has no rows; a legacy header without rows answers an
    // empty list.
    let hr_zone_times = log.hr_zone_times(&ride)?;
    let merged_sources = history.merged_sources(&ride)?;
    let power_curve_max = crate::power_curve_max::power_curve_max(log)?;
    Ok(RideDetail {
        summary: summarize_ride(&record, None, true),
        sample_count: ride_export(&record).sample_count,
        hr_zone_times,
        merged_sources,
        power_curve_max,
    })
}
