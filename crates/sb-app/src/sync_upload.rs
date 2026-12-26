//! The one-shot ride upload (BE-56, SYNC-01, SYNC-03, SYNC-16, D-V4-7, D-V4-8).
//!
//! [`upload_finalised_ride`] is the core's upload path: one call is one upload
//! attempt of one finalised ride to the named destination (Intervals.icu or
//! Strava, BE-80). It writes no state, queues nothing, stores no
//! credential and retries nothing (D-V4-10 — the runner of BE-60 builds on
//! this path). The order of the checks is the contract:
//!
//! 1. **The switch first** (SYNC-16, D-V4-8): `ride_upload` is read through
//!    [`SyncSwitchesPort`] before any other port is asked. When it is off the
//!    call refuses with the non-retryable [`AppError::RideUploadOff`] and no
//!    other port is called at all: zero upload attempts, nothing rendered,
//!    nothing queued.
//! 2. **The ride gate** (DATA-02, DATA-04, BE-42): an unknown, unfinished or
//!    tombstoned ride — every ride without a finalisation index row, because
//!    the confirmed delete removes the ride's rows in the tombstone's
//!    transaction — is the non-retryable [`AppError::RideNotFound`], never a
//!    partial upload.
//! 3. **Not a merged duplicate** (DATA-07, BE-41): a ride that was merged into
//!    a primary is hidden from history and refused non-retryably
//!    ([`AppError::RideMerged`]); the primary is the ride that uploads, so the
//!    destination never receives a second activity for the same recording.
//! 4. **The bytes** (D-V4-7, DATA-11): the export model is derived from the
//!    stored record (`ride_export`) and rendered as FIT through
//!    [`RideFilePort`] — never read from a file on disk, so the uploaded file
//!    is the same rendering the athlete's own FIT export writes.
//! 5. **The request** (D-V4-6): the stable `external_id`
//!    (`statsbiker:<ride id>`, `sb_domain::external_id`) so a retry reports
//!    "already synced" rather than creating a second activity (SYNC-03); the
//!    FIT bytes; the multipart file name `<ride id>.fit`; the activity name
//!    the destination shows (the workout's name, `Free ride` for a free ride
//!    and the ride id for a plan-less legacy ride, D-V4-16); and the
//!    credential as [`Secret`], which never prints its value.
//!
//! What comes back is the port's [`UploadReport`] unchanged — outcome, HTTP
//! status, remote id, `Retry-After` seconds and the sanitised error text. No
//! adapter type appears in this module: the store, the history, the switches,
//! the file renderer and the upload client are all ports.

use sb_domain::{ExportFormat, RideId, external_id};
use sb_ports::{
    HistoryPort, RideFilePort, RideLogPort, Secret, SyncDestination, SyncSwitchKind,
    SyncSwitchesPort, UploadPort, UploadReport, UploadRequest,
};

use crate::error::AppError;
use crate::export::read_for_export;

/// The multipart file name the request carries: `<ride id>.fit` — stable
/// across attempts, like the `external_id`, and no local clock is needed to
/// build it.
fn fit_file_name(ride: &RideId) -> String {
    format!("{}.fit", ride.as_str())
}

/// The activity name the destination shows (D-V4-6, D-V4-16): the executed
/// plan's workout name when the ride had one, `Free ride` for a free ride
/// (WKT-26) and the ride id for a plan-less legacy ride (Q31 = a) — never an
/// invented empty name.
///
/// Shared with the remote check (BE-65): the conflict compares the remote
/// name against exactly the name the upload sent.
pub(crate) fn activity_name(workout_name: Option<&str>, free_ride: bool, ride: &RideId) -> String {
    match workout_name.map(str::trim) {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ if free_ride => "Free ride".to_owned(),
        _ => ride.as_str().to_owned(),
    }
}

/// Upload one finalised ride to `destination` — one attempt (BE-56, BE-80,
/// SYNC-01, SYNC-03, SYNC-16).
///
/// `switches` is read **first** and an off `ride_upload` of the destination
/// refuses with [`AppError::RideUploadOff`] before any other port is called.
/// An unknown, unfinished or tombstoned ride is [`AppError::RideNotFound`]; a
/// ride merged into a primary is [`AppError::RideMerged`]. Both are
/// non-retryable refusals.
///
/// Otherwise the ride's stored record is rendered to FIT through `file` (via
/// the export gate [`read_for_export`], so the bytes are the rendering the
/// athlete's own FIT export writes), the request carries the destination and
/// `external_id = statsbiker:<ride id>` (the one rule in
/// `sb_domain::external_id`) and the port's [`UploadReport`] is answered as it
/// came back. `upload` is that destination's adapter (one `UploadPort` per
/// destination, wired in the shell — SYNC-11). The credential crosses as a
/// [`Secret`] and is never printed.
#[allow(clippy::too_many_arguments)]
pub fn upload_finalised_ride(
    destination: SyncDestination,
    log: &dyn RideLogPort,
    history: &dyn HistoryPort,
    switches: &dyn SyncSwitchesPort,
    file: &dyn RideFilePort,
    upload: &dyn UploadPort,
    ride_id: &str,
    api_key: &Secret,
) -> Result<UploadReport, AppError> {
    // 1. The switch first (SYNC-16, D-V4-8): off means zero attempts and no
    //    other port call for the ride.
    let stored_switches = switches.sync_switches(destination)?;
    if !stored_switches.is_on(SyncSwitchKind::RideUpload) {
        return Err(AppError::RideUploadOff);
    }

    // 2. The ride gate (BE-38): the finalisation index row of an unknown,
    //    unfinished or tombstoned ride is absent, so `read_for_export` answers
    //    the non-retryable `RideNotFound` and returns the BE-31 export model
    //    of the stored record.
    let ride = RideId::new(ride_id)?;
    let stored = read_for_export(log, ride_id)?;

    // 3. A ride merged into a primary is hidden from history (BE-41) and not
    //    uploaded on its own.
    let merged = history.merged_sources(&ride)?;
    if let Some(primary) = merged.merged_into {
        return Err(AppError::RideMerged {
            ride: ride_id.to_owned(),
            into: primary.as_str().to_owned(),
        });
    }

    // 4. The bytes come from the stored record, rendered through the port.
    let fit_bytes = file.render(&stored.model, ExportFormat::Fit)?;

    // 5. One request: the one definition of external_id, the FIT bytes, the
    //    activity name and the credential in its redacted newtype.
    let request = UploadRequest {
        destination,
        external_id: external_id(&ride),
        file_name: fit_file_name(&ride),
        name: activity_name(
            stored.model.snapshot.workout_name.as_deref(),
            stored.free_ride,
            &ride,
        ),
        ride_id: ride,
        fit_bytes,
        api_key: api_key.clone(),
    };
    Ok(upload.upload(&request)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ride() -> RideId {
        RideId::new("ride-1797444000000").unwrap()
    }

    #[test]
    fn the_file_name_is_the_ride_id_with_the_fit_extension() {
        assert_eq!(fit_file_name(&ride()), "ride-1797444000000.fit");
    }

    #[test]
    fn the_activity_name_prefers_the_workout_then_free_ride_then_the_ride_id() {
        assert_eq!(
            activity_name(Some("Sweet Spot 3 × 20"), false, &ride()),
            "Sweet Spot 3 × 20"
        );
        assert_eq!(
            activity_name(Some("   "), false, &ride()),
            "ride-1797444000000",
            "a blank workout name falls back to the ride id"
        );
        assert_eq!(activity_name(None, true, &ride()), "Free ride");
        assert_eq!(
            activity_name(None, false, &ride()),
            "ride-1797444000000",
            "a plan-less legacy ride is named by its ride id"
        );
    }
}
