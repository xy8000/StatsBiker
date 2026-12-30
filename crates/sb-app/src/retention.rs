//! The retention preview and explicit-delete use cases (BE-42, DATA-09,
//! NFR-15, Q29 = a, Q30 = a).
//!
//! * **The policy is a setting** (DATA-09, NFR-15): `keepForever` by default,
//!   written durably through [`crate::Settings::set_retention_policy`]
//!   (`SettingsPort::save`, one transaction). Writing `months12` or `months6`
//!   deletes nothing — nothing in this crate deletes automatically.
//! * **The preview counts** (Q29 = a): [`retention_preview`] asks the store
//!   how many finalised rides are older than the policy's window. The use case
//!   owns the calendar: it reads [`ClockPort::epoch_millis`] and turns
//!   "older than 12 / 6 months" into the epoch-millisecond bound with
//!   [`sb_domain::months_before_epoch_ms`] (same day of the month, clamped to a
//!   shorter month's last day, UTC time of day kept); the store only compares
//!   the stored ride end against that bound and never consults a clock.
//!   `keepForever` needs no cutoff and counts 0.
//! * **Deleting is explicit** (Q29 = a, Q30 = a): [`delete_ride`] takes
//!   `confirmed`; without it the use case refuses with the non-retryable
//!   [`AppError::DeleteRefused`] and the store is never called. With it the
//!   store writes the tombstone and deletes the ride's rows in one transaction
//!   at the instant read from [`ClockPort`].
//! * The delete path offers **no export, zip or file**: the export lives in
//!   the ride detail only and the confirmation states the consequence on this
//!   device instead (issue 418; the wording is UI-25/UI-27/UI-31).

use sb_domain::{RideId, months_before_epoch_ms};
use sb_ports::{
    ClockPort, DeletionReason, RetentionPolicy, RetentionPort, RetentionPreview,
    RetentionPreviewQuery, RideDeletion,
};

use crate::error::AppError;

/// The epoch-millisecond cutoff for a retention policy at `now_epoch_ms`:
/// `now − 12` or `now − 6` calendar months for `months12` / `months6`, `None`
/// for `keepForever` (no ride is ever eligible, NFR-15).
///
/// The one piece of time arithmetic the feature needs lives here, exactly as
/// the history use case computes its 30-day bound: the adapter compares
/// `ride_finalisations.ended_at_ms` against the bound and never reads a clock.
pub fn retention_cutoff_epoch_ms(policy: RetentionPolicy, now_epoch_ms: u64) -> Option<u64> {
    policy
        .months()
        .map(|months| months_before_epoch_ms(now_epoch_ms, months))
}

/// The consequence of a retention policy for the stored store (DATA-09,
/// Q29 = a): count the finalised rides older than the policy's window, oldest
/// first. **Never deletes anything (NFR-15)** — the policy is a setting and the
/// deletion is the explicit, confirmed `delete_ride` on each ride.
pub fn retention_preview(
    retention: &dyn RetentionPort,
    clock: &dyn ClockPort,
    policy: RetentionPolicy,
) -> Result<RetentionPreview, AppError> {
    let query = RetentionPreviewQuery {
        policy,
        cutoff_epoch_ms: retention_cutoff_epoch_ms(policy, clock.epoch_millis()),
    };
    Ok(retention.retention_preview(&query)?)
}

/// The athlete's explicit delete of one ride from History or the ride detail
/// (DATA-09, Q29 = a, Q30 = a): `confirmed` must be `true` — a `false` call is
/// refused non-retryable ([`AppError::DeleteRefused`]) and touches nothing.
/// With the confirmation the store writes the tombstone and deletes the ride's
/// rows in one transaction at the current [`ClockPort`] instant, with reason
/// `athlete`.
pub fn delete_ride(
    retention: &mut dyn RetentionPort,
    clock: &dyn ClockPort,
    ride_id: &str,
    confirmed: bool,
) -> Result<RideDeletion, AppError> {
    delete_ride_with_reason(
        retention,
        clock,
        ride_id,
        confirmed,
        DeletionReason::Athlete,
    )
}

/// The explicit, confirmed delete of every ride the store's own retention
/// eligibility query names for `policy` (DATA-09, Q29 = a, Q30 = a, UI-31):
/// `confirmed: false` is refused non-retryable ([`AppError::DeleteRefused`])
/// before anything is read or written.
///
/// With the confirmation the use case asks [`RetentionPort::retention_preview`]
/// for the eligible ids (the store's `ended_at_ms` order, tombstones and merge
/// state included — the same set the preview counted, no UI-side guess) and
/// deletes each one through [`delete_ride_with_reason`] with
/// [`DeletionReason::Retention`] at this one clock instant. `keepForever`
/// names no ride and deletes nothing (NFR-15). A store failure on one ride
/// stops the loop and leaves the rides already deleted tombstoned: the next
/// preview counts only what is left.
pub fn delete_expired_rides(
    retention: &mut dyn RetentionPort,
    clock: &dyn ClockPort,
    policy: RetentionPolicy,
    confirmed: bool,
) -> Result<Vec<RideDeletion>, AppError> {
    if !confirmed {
        return Err(AppError::DeleteRefused {
            reason: "rides are deleted only after the explicit confirmation",
        });
    }
    let now = clock.epoch_millis();
    let query = RetentionPreviewQuery {
        policy,
        cutoff_epoch_ms: retention_cutoff_epoch_ms(policy, now),
    };
    let preview = retention.retention_preview(&query)?;
    let mut deleted = Vec::with_capacity(preview.eligible.len());
    for ride in &preview.eligible {
        deleted.push(retention.delete_ride(ride, true, DeletionReason::Retention, now)?);
    }
    // Q60 (answered 2026-12-29): the cluster replication tombstones follow the
    // same window — `keepForever` prunes nothing, `months12` / `months6` drop
    // the tombstones older than the policy's cutoff.
    retention.prune_replication_tombstones(query.cutoff_epoch_ms)?;
    Ok(deleted)
}

/// [`delete_ride`] with an explicit reason word: the athlete's own delete
/// (`DeletionReason::Athlete`, UI-25 / UI-27) or a ride deleted through the
/// retention policy's explicit confirmation (`DeletionReason::Retention`,
/// UI-31). Both are explicit and confirmed; neither is automatic (NFR-15).
pub fn delete_ride_with_reason(
    retention: &mut dyn RetentionPort,
    clock: &dyn ClockPort,
    ride_id: &str,
    confirmed: bool,
    reason: DeletionReason,
) -> Result<RideDeletion, AppError> {
    if !confirmed {
        return Err(AppError::DeleteRefused {
            reason: "a ride is deleted only after the explicit confirmation",
        });
    }
    let ride = RideId::new(ride_id)?;
    Ok(retention.delete_ride(&ride, true, reason, clock.epoch_millis())?)
}
