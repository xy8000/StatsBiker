//! Backup and restore contract (DATA-10)

use sb_app::{BackupFacts, BackupWritten};
use serde::Serialize;
use ts_rs::TS;

/// The written-state answer of `backup_store { destinationPath }`: the
/// full-store JSON document written atomically to the path the operator
/// chose — file name, size, the ride count the document carries and the full
/// path written. No job, progress or cancel type: the write is one
/// synchronous answer or an error. The document carries the credential
/// reference and the last four characters only, never a key.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BackupResultDto {
    /// The file's name — the last component of `place`.
    pub file_name: String,
    /// The file's size in bytes.
    pub byte_count: u64,
    /// How many rides the written document lists.
    pub ride_count: u32,
    /// The full path actually written — the path the operator chose in the
    /// OS save dialog.
    pub place: String,
}

/// The written-state [`BackupResultDto`]: what `backup_store` wrote — the
/// file's name, its size in bytes, the document's ride count and the full
/// path written.
pub fn backup_result_dto(written: &BackupWritten) -> BackupResultDto {
    BackupResultDto {
        file_name: written.file_name.clone(),
        byte_count: written.byte_count,
        ride_count: written.ride_count,
        place: written.place.clone(),
    }
}

/// The answer of `restore_backup { sourcePath, confirmed }`: the facts of the
/// restore into a fresh data directory — the document's format version, how
/// many rides and templates were restored, whether the settings row was
/// restored and how many operational records (if any) were skipped. A
/// document whose format version is newer than this app knows is refused
/// before any write, with the untouched store still in place.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RestoreResultDto {
    /// The `format_version` the document itself carried (1 or 2).
    pub format_version: u32,
    /// How many rides were restored.
    pub rides: u32,
    /// How many template files were restored.
    pub templates: u32,
    /// Whether the store's settings row was restored.
    pub settings: bool,
    /// How many operational records the document carried that the restore
    /// skipped (the exclusion rule of the documented format).
    pub skipped_operational: u32,
}

/// The [`RestoreResultDto`] of one restored document: the format version, the
/// restored ride and template counts, the settings flag and the skipped
/// operational count.
pub fn restore_result_dto(
    format_version: u32,
    rides: u32,
    templates: u32,
    settings: bool,
    skipped_operational: u32,
) -> RestoreResultDto {
    RestoreResultDto {
        format_version,
        rides,
        templates,
        settings,
        skipped_operational,
    }
}

/// The answer of `backup_preview {}` (UI-44, DATA-10, D-V4-16): the default
/// file name the core computes for the OS save dialog —
/// `statsbiker-backup-YYYYMMDD-HHMMSS.json` from the shell clock's local
/// stamp. The UI formats no date and builds no name (ADR-0006); it passes
/// this name to `pick_export_destination { suggestedFileName }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BackupPreviewDto {
    /// The suggested file name the OS save dialog opens with.
    pub suggested_file_name: String,
}

/// The [`BackupPreviewDto`] of one backup preview: the core's suggested file
/// name for the save dialog.
pub fn backup_preview_dto(suggested_file_name: &str) -> BackupPreviewDto {
    BackupPreviewDto {
        suggested_file_name: suggested_file_name.to_owned(),
    }
}

/// The facts `restore_preview { sourcePath }` (UI-44, DATA-10) reads from a
/// backup document before the destructive confirmation: the document's
/// `format_version` and how many rides its `rides` section lists. Reading the
/// facts writes nothing; a document whose version is newer than this app
/// reads is refused non-retryably (`ErrorDto`, naming the version) before
/// this shape is answered, so the store stays untouched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RestorePreviewDto {
    /// The `format_version` the document itself carries (`1` or `2`).
    pub format_version: u32,
    /// How many rides the document's top-level `rides` section lists.
    pub rides: u32,
}

/// The [`RestorePreviewDto`] of one backup document: its `format_version` and
/// its ride count (the BE-73 `BackupFacts`).
pub fn restore_preview_dto(facts: &BackupFacts) -> RestorePreviewDto {
    RestorePreviewDto {
        format_version: facts.format_version,
        rides: facts.rides,
    }
}

// --- Schema status and rollback contract (PLT-09, BE-70) ---------------------
