//! The connection-log export use case (BE-51, DEV-10, RC-09, A-BLE-6).
//!
//! `sb-ipc`'s RC-09 contract (`ConnectionLogPreviewDto` / `ConnectionLogExportDto`)
//! is filled by three pure pieces here; the shell adds the file write and the
//! local start stamp:
//!
//! * [`newest_logged_ride`] — the **newest finalised ride that carries a
//!   connection log**. The candidate order is the history read port's newest
//!   first; a finalised ride whose log is empty is skipped, so a ride recorded
//!   with no device (or an older ride without a log) never hides the last ride
//!   that logged. No such ride answers `None` — the frozen `No ride logged yet`
//!   state, a state and not an error (DSN-09 item 6).
//! * [`connection_log_preview`] / [`no_connection_log_preview`] — the preview:
//!   the ride id, how many entries its log carries and the save dialog's
//!   suggested file name `YYYY-MM-DD_HHMM_connection-log.<json|txt>`, computed
//!   here in the core from the caller's local [`ExportStamp`] (the shell edge
//!   formats the stored `started_at_epoch_ms`, as for `export_preview`). The
//!   format's extension is `json` or `txt` (not `text`).
//! * [`read_connection_log_for_export`] — the gate for an explicit export: the
//!   ride must be **finalised** (an unknown, unfinished or tombstoned ride is
//!   the same non-retryable [`AppError::RideNotFound`] as every export) and
//!   the stored record's connection-log rows are read by reference, never
//!   touched.
//!
//! Nothing here touches a file, a path or a clock; the rendering lives in
//! `sb-adapter-export::connection_log` and the atomic file write in
//! `sb-adapter-export::write_export_file`.

use sb_domain::{ConnectionLogEntry, ExportStamp, RideId};
use sb_ports::{HistoryPort, HistoryRange, HistorySort, RideHistoryQuery, RideLogPort};

use crate::error::AppError;

/// The two connection-log exports of DEV-10 (RC-09): the wire words `json` and
/// `text`, and the suggested file name's extensions `json` and `txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionLogExportFormat {
    Json,
    Text,
}

impl ConnectionLogExportFormat {
    /// Parse the format word a caller passes (`json` or `text`); any other
    /// value is `None` (outside the contract).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "json" => Some(ConnectionLogExportFormat::Json),
            "text" => Some(ConnectionLogExportFormat::Text),
            _ => None,
        }
    }

    /// The wire word: `json` or `text` (RC-09's `format` field).
    pub fn word(self) -> &'static str {
        match self {
            ConnectionLogExportFormat::Json => "json",
            ConnectionLogExportFormat::Text => "text",
        }
    }

    /// The suggested file name's extension: `json` or `txt` (A-BLE-6 — the
    /// text export's extension is `txt`, not the wire word `text`).
    pub fn extension(self) -> &'static str {
        match self {
            ConnectionLogExportFormat::Json => "json",
            ConnectionLogExportFormat::Text => "txt",
        }
    }
}

/// One stored ride's connection log, read for the preview or for an export:
/// the ride id, the ride's stored wall-clock start (the shell edge turns it
/// into the [`ExportStamp`] for the suggested file name) and the log rows in
/// stored order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredConnectionLog {
    pub ride: RideId,
    pub started_at_epoch_ms: u64,
    pub entries: Vec<ConnectionLogEntry>,
}

/// The connection-log preview (RC-09 `ConnectionLogPreviewDto`): the requested
/// format, the newest finalised ride carrying a log (or `None` for the no-ride
/// shape), its entry count and the core-built suggested file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionLogPreview {
    pub format: ConnectionLogExportFormat,
    pub ride_id: Option<String>,
    pub entry_count: usize,
    pub suggested_file_name: Option<String>,
}

/// Read the stored connection log of a finalised ride for export (BE-51,
/// RC-09). The finalisation index row is the gate: an unknown id, an empty
/// id, an unfinished ride and a tombstoned ride (whose finalisation row is
/// gone with the rest of the ride) all answer the non-retryable
/// [`AppError::RideNotFound`]. The record is read by reference and never
/// touched, so an export cannot mutate the ride or write into the store.
pub fn read_connection_log_for_export(
    log: &dyn RideLogPort,
    ride_id: &str,
) -> Result<StoredConnectionLog, AppError> {
    let ride = RideId::new(ride_id)?;
    if log.finalisation(&ride)?.is_none() {
        return Err(AppError::RideNotFound(ride_id.to_owned()));
    }
    let Some(record) = log.read_record(&ride)? else {
        return Err(AppError::RideNotFound(ride_id.to_owned()));
    };
    Ok(StoredConnectionLog {
        ride,
        started_at_epoch_ms: record.header.started_at_epoch_ms,
        entries: record.connection_log,
    })
}

/// The newest finalised ride that carries a connection log (A-BLE-6, BE-51):
/// the history read port lists the finalised, unmerged rides newest first and
/// the first ride whose stored log is non-empty wins. A finalised ride with an
/// empty log is skipped; no ride with a log answers `None`.
pub fn newest_logged_ride(
    history: &dyn HistoryPort,
    log: &dyn RideLogPort,
) -> Result<Option<StoredConnectionLog>, AppError> {
    let query = RideHistoryQuery {
        range: HistoryRange::All,
        cutoff_epoch_ms: None,
        workout_id: None,
        sort: HistorySort::Newest,
    };
    for ride in history.list_rides(&query)? {
        let Some(record) = log.read_record(&ride.ride_id)? else {
            continue;
        };
        if record.connection_log.is_empty() {
            continue;
        }
        return Ok(Some(StoredConnectionLog {
            ride: ride.ride_id,
            started_at_epoch_ms: record.header.started_at_epoch_ms,
            entries: record.connection_log,
        }));
    }
    Ok(None)
}

/// The save dialog's default file name for a connection-log export (A-BLE-6):
/// `YYYY-MM-DD_HHMM_connection-log.<json|txt>` from the ride's local start
/// stamp and the format's extension.
pub fn connection_log_suggested_file_name(
    format: ConnectionLogExportFormat,
    started_local: ExportStamp,
) -> String {
    format!("{started_local}_connection-log.{}", format.extension())
}

/// Build the populated preview for `stored` in `format` (RC-09, A-BLE-6).
/// `started_local` is the ride's local start stamp, supplied by the shell
/// edge; the suggested file name is computed here.
pub fn connection_log_preview(
    stored: &StoredConnectionLog,
    format: ConnectionLogExportFormat,
    started_local: ExportStamp,
) -> ConnectionLogPreview {
    ConnectionLogPreview {
        format,
        ride_id: Some(stored.ride.as_str().to_owned()),
        entry_count: stored.entries.len(),
        suggested_file_name: Some(connection_log_suggested_file_name(format, started_local)),
    }
}

/// The no-ride preview (`rideId: null`, `entryCount: 0`, `suggestedFileName:
/// null`): the frozen `No ride logged yet` state — a state, not an error.
pub fn no_connection_log_preview(format: ConnectionLogExportFormat) -> ConnectionLogPreview {
    ConnectionLogPreview {
        format,
        ride_id: None,
        entry_count: 0,
        suggested_file_name: None,
    }
}
