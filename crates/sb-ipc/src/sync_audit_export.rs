//! Sync audit log export contract (UI-39: SYNC-07)

use serde::Serialize;
use ts_rs::TS;

/// The answer of `sync_audit_preview { rideId }` (UI-39, SYNC-07): the sync
/// audit rows an `Export log` would write — every row, or only one ride's
/// when `rideId` is given — their count and the save dialog's default file
/// name `YYYY-MM-DD_HHMM_sync-audit-log.txt` computed by the core. The UI
/// never builds a file name and picks no path.
///
/// `entryCount: 0` with `suggestedFileName: null` is the empty-log shape: no
/// export is offered because there is nothing to write.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncAuditPreviewDto {
    /// The ride the list is filtered to, or `null` for the whole log (the
    /// sync screen's entry).
    pub ride_id: Option<String>,
    /// How many audit rows the view carries; `0` when the log (or the ride's
    /// rows) is empty.
    pub entry_count: u32,
    /// The default file name the core computes for the OS save dialog
    /// (`YYYY-MM-DD_HHMM_sync-audit-log.txt`), or `null` when there are no
    /// rows; the UI passes it to `pick_export_destination { suggestedFileName }`.
    pub suggested_file_name: Option<String>,
}

/// The written-state answer of `export_sync_audit { rideId, destinationPath }`
/// (UI-39, SYNC-07): the plain-text audit log written atomically to the path
/// the athlete chose — file name, size, exported row count and the full path
/// written. No job, progress or cancel type: the write is one synchronous
/// answer or an error. The text holds no key (D-V4-12).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncAuditExportDto {
    /// The file's name — the last component of `place`.
    pub file_name: String,
    /// The file's size in bytes.
    pub byte_count: u64,
    /// How many audit rows the exported file carries.
    pub entry_count: u32,
    /// The full path actually written — the path the athlete chose in the
    /// OS save dialog.
    pub place: String,
}

/// The preview of `sync_audit_preview` (UI-39): the ride filter (or `None`
/// for the whole log), the row count and the core-built suggested file name
/// (`None` when the view is empty).
pub fn sync_audit_preview_dto(
    ride_id: Option<&str>,
    entry_count: usize,
    suggested_file_name: Option<String>,
) -> SyncAuditPreviewDto {
    let empty = entry_count == 0;
    SyncAuditPreviewDto {
        ride_id: ride_id.map(str::to_owned),
        entry_count: u32::try_from(entry_count).unwrap_or(u32::MAX),
        suggested_file_name: if empty { None } else { suggested_file_name },
    }
}

/// The written-state [`SyncAuditExportDto`] (UI-39): what `export_sync_audit`
/// wrote — the file's name, its size in bytes, the exported row count and the
/// full path written.
pub fn sync_audit_export_dto(
    file_name: &str,
    byte_count: u64,
    entry_count: u32,
    place: &str,
) -> SyncAuditExportDto {
    SyncAuditExportDto {
        file_name: file_name.to_owned(),
        byte_count,
        entry_count,
        place: place.to_owned(),
    }
}

// --- Backup and restore contract (DATA-10) -----------------------------------
