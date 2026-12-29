//! Connection-log export contract (RC-09: DEV-10, PLT-10)

use sb_app::{ConnectionLogExportFormat, ConnectionLogPreview};
use serde::Serialize;
use ts_rs::TS;

/// The answer of `connection_log_preview { format }` (RC-09, A-BLE-6, UI-35's
/// `Connection log` card): the newest finalised ride that carries a
/// connection log, its entry count and the save dialog's default file name
/// for that format. `rideId: null`, `entryCount: 0`, `suggestedFileName:
/// null` is the no-ride shape — the frozen `No ride logged yet` state, a
/// state and not an error (DSN-09 item 6).
///
/// `format` is the word `json` or `text` (the two exports of DEV-10). The
/// suggested name is `YYYY-MM-DD_HHMM_connection-log.<json|txt>` computed by
/// the core from the ride's local start stamp (same rule as `export_preview`
/// / A-BLE-6); the UI never builds a file name and picks no path.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ConnectionLogPreviewDto {
    /// The format the preview was requested for: `json` or `text` (UI-35's
    /// `Export JSON` / `Export text` actions).
    pub format: &'static str,
    /// The newest finalised ride carrying a connection log, or `null` when
    /// none carries one — UI-35's `No ride logged yet` state and the ride id
    /// `export_connection_log { rideId, format, destinationPath }` takes.
    pub ride_id: Option<String>,
    /// How many entries the ride's connection log carries, `0` in the
    /// no-ride shape (UI-35's `<N> entries` value).
    pub entry_count: u32,
    /// The default file name the core computes for the OS save dialog
    /// (`YYYY-MM-DD_HHMM_connection-log.<json|txt>`), or `null` in the
    /// no-ride shape; UI-35 passes it to `pick_export_destination
    /// { suggestedFileName }` and never builds a name itself.
    pub suggested_file_name: Option<String>,
}

/// The written-state answer of `export_connection_log { rideId, format,
/// destinationPath }` (RC-09, A-BLE-6, UI-35's written state): what was
/// written, where, how big and how many entries — so the card prints the
/// written state (file name, size, entry count, full path) without path
/// arithmetic. No job, progress or cancel type: the write is one synchronous
/// answer or an error.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ConnectionLogExportDto {
    /// The format that was written: `json` or `text` (UI-35's written state).
    pub format: &'static str,
    /// The file's name — the last component of `place` (UI-35's written
    /// state).
    pub file_name: String,
    /// The file's size in bytes (UI-35's written state prints the size).
    pub byte_count: u64,
    /// How many entries the exported log carries, equal to the preview's
    /// `entryCount` (UI-35's written state).
    pub entry_count: u32,
    /// The full path actually written — the path the athlete chose in the
    /// OS save dialog; UI-35's written state names it.
    pub place: String,
}

/// The preview of `connection_log_preview` (RC-09, A-BLE-6, BE-51): the
/// connection-log use case's preview — the requested format word, the newest
/// finalised ride that carries a log (or `None`), its entry count and the
/// core-built suggested file name — mapped to the contract the UI reads.
pub fn connection_log_preview_dto(preview: &ConnectionLogPreview) -> ConnectionLogPreviewDto {
    ConnectionLogPreviewDto {
        format: preview.format.word(),
        ride_id: preview.ride_id.clone(),
        entry_count: u32::try_from(preview.entry_count).unwrap_or(u32::MAX),
        suggested_file_name: preview.suggested_file_name.clone(),
    }
}

/// The written-state [`ConnectionLogExportDto`] (RC-09, A-BLE-6, BE-51): what
/// `export_connection_log` wrote — the format word, the file's name (the last
/// component of `place`), its size in bytes, the exported entry count and the
/// full path written.
pub fn connection_log_export_dto(
    format: ConnectionLogExportFormat,
    file_name: &str,
    byte_count: u64,
    entry_count: u32,
    place: &str,
) -> ConnectionLogExportDto {
    ConnectionLogExportDto {
        format: format.word(),
        file_name: file_name.to_owned(),
        byte_count,
        entry_count,
        place: place.to_owned(),
    }
}

// --- Sync audit log export contract (UI-39: SYNC-07) ------------------------
