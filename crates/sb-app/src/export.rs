//! The export use case (BE-38, DATA-05, Q32 = c).
//!
//! An export is derived from the stored record and never writes back
//! (ADR-0004). This module holds the two pure pieces the shell's export
//! commands are built from:
//!
//! * [`read_for_export`] — the gate: the ride must be **finalised**. An
//!   unknown ride, an unfinished (unfinalised) ride and a tombstoned ride
//!   (BE-42's delete removes the ride's rows including its finalisation index
//!   row in the same transaction as the tombstone) all answer the same
//!   non-retryable [`AppError::RideNotFound`] — never an export of a ride
//!   that never ended or no longer exists. The answer is the BE-31
//!   [`ExportModel`] built from the stored record, the one model every
//!   format writer consumes, plus the ride's `free_ride` word.
//! * [`export_preview`] — the choice state's contents (RC-05
//!   `ExportPreviewDto`): the ride's export numbers and the suggested file
//!   name, computed here in the core from the model and the ride's local
//!   start stamp.
//!
//! **The suggested file name (Q32 = c):**
//! `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>` — the ride's local start
//! date and wall-clock minute, then the workout name as a lower-case kebab
//! slug (`Sweet Spot 3 × 20` → `sweet-spot-3-20`), then the format's one
//! extension. A free ride has the stem `free-ride`; a plan-less legacy ride
//! (Q31 = a) has `ride-<id>` — the ride id itself (`ride-1797444000000`),
//! or `ride-` prefixed to it when the id carries no such prefix. The name
//! differs per format and is only the save dialog's default: the athlete may
//! rename it.
//!
//! The local start stamp is supplied by the caller: the domain and the use
//! cases read no clock or timezone — the shell edge formats the stored
//! `started_at_epoch_ms` into its local zone ([`ExportStamp`]).
//!
//! Nothing here touches a file, a path or a clock; the bytes and the atomic
//! file write live in `sb-adapter-export` (`write_export`).

use sb_domain::{ExportFormat, ExportModel, ExportStamp, RideId, ride_export};
use sb_ports::RideLogPort;

use crate::error::AppError;

/// The answer of the export gate: the ride's BE-31 export model and whether
/// the ride was a free ride (needed only by the suggested file name — a free
/// ride and a plan-less legacy ride both carry no workout name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredExport {
    pub model: ExportModel,
    pub free_ride: bool,
}

/// The export choice state's data (RC-05 `ExportPreviewDto`, BE-38): every
/// number comes from the one `ExportModel` the writers consume, and the
/// suggested file name is computed here in the core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPreview {
    pub format: ExportFormat,
    pub duration_ms: i64,
    pub sample_count: usize,
    pub interval_count: usize,
    pub ftp_w: u16,
    pub max_hr_bpm: Option<u8>,
    pub suggested_file_name: String,
}

/// Read a finalised ride for export (BE-38, DATA-05).
///
/// The finalisation index row is the gate: an unknown id, an empty id, an
/// unfinished ride and a tombstoned ride (whose finalisation row is gone with
/// the rest of the ride, BE-42) all answer the non-retryable
/// [`AppError::RideNotFound`]. The model is derived from the stored record
/// alone — the record is read by reference and never touched, so an export
/// cannot mutate the ride or write into the store.
pub fn read_for_export(log: &dyn RideLogPort, ride_id: &str) -> Result<StoredExport, AppError> {
    let ride = RideId::new(ride_id)?;
    if log.finalisation(&ride)?.is_none() {
        return Err(AppError::RideNotFound(ride_id.to_owned()));
    }
    let Some(record) = log.read_record(&ride)? else {
        return Err(AppError::RideNotFound(ride_id.to_owned()));
    };
    let free_ride = record.header.free_ride;
    Ok(StoredExport {
        model: ride_export(&record),
        free_ride,
    })
}

/// Build the export preview of `stored` for `format` (BE-38, RC-05).
///
/// The numbers are the export model's own: duration, the resolved series
/// length (`sampleCount`), the lap count (`intervalCount` — 0 on a free ride
/// and on a plan-less legacy ride), the ride's own effective FTP and max HR.
/// `started_local` is the ride's local start stamp (the shell edge supplies
/// it); the suggested file name is `suggested_file_name`.
pub fn export_preview(
    stored: &StoredExport,
    format: ExportFormat,
    started_local: ExportStamp,
) -> ExportPreview {
    let model = &stored.model;
    ExportPreview {
        format,
        duration_ms: model.duration_ms,
        sample_count: model.sample_count,
        interval_count: model.lap_count(),
        ftp_w: model.snapshot.effective_ftp_w.value(),
        max_hr_bpm: model.snapshot.max_hr_bpm,
        suggested_file_name: suggested_file_name(format, model, stored.free_ride, started_local),
    }
}

/// The save dialog's default file name (Q32 = c):
/// `YYYY-MM-DD_HHMM_<workout-slug>.<ext>` for a planned ride,
/// `YYYY-MM-DD_HHMM_free-ride.<ext>` for a free ride and
/// `YYYY-MM-DD_HHMM_ride-<id>.<ext>` for a plan-less legacy ride.
pub fn suggested_file_name(
    format: ExportFormat,
    model: &ExportModel,
    free_ride: bool,
    started_local: ExportStamp,
) -> String {
    let stem = if free_ride {
        "free-ride".to_owned()
    } else {
        match model.snapshot.workout_name.as_deref().map(slug) {
            Some(workout) if !workout.is_empty() => workout,
            _ => planless_stem(&model.ride_id),
        }
    };
    format!("{started_local}_{stem}.{}", format.extension())
}

/// The stem of a plan-less legacy ride: `ride-<id>` — the ride id itself,
/// which the flow mints as `ride-<epoch ms>`, or `ride-` prefixed to an id
/// that does not already start with it.
fn planless_stem(ride_id: &RideId) -> String {
    let id = slug(ride_id.as_str());
    if id.is_empty() {
        "ride".to_owned()
    } else if id.starts_with("ride-") {
        id
    } else {
        format!("ride-{id}")
    }
}

/// A lower-case kebab slug for a file name: ASCII alphanumerics are kept
/// lower-cased, every run of anything else (spaces, punctuation, a `×`, a
/// non-ASCII letter) becomes one `-`, and leading/trailing dashes are
/// dropped. `Sweet Spot 60` → `sweet-spot-60`,
/// `Sweet Spot 3 × 20` → `sweet-spot-3-20`.
fn slug(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}
