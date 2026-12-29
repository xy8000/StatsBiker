//! Sync switch and ride-upload contract (RC-10: SYNC-16, SYNC-01)

use serde::Serialize;
use ts_rs::TS;

/// One of the destination's four independent switches (SYNC-16, RC-10).
///
/// `kind` is the contract's lower-case literal: `metadata`,
/// `plannedWorkouts`, `templateLibrary` or `rideUpload`. All four are off at
/// first run; the reachable contract carries all four rows even while only
/// `rideUpload` has a built path in this slice (D-V4-8; which rows the Sync
/// screen renders is Q49 and no card decides it here).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncSwitchDto {
    /// The switch word: `metadata`, `plannedWorkouts`, `templateLibrary` or
    /// `rideUpload` (SYNC-16).
    pub kind: &'static str,
    /// Whether this switch is on; `false` at first run (SYNC-16).
    pub enabled: bool,
}

/// The answer of `sync_switches {}` and `set_sync_switch { kind, enabled }`
/// (RC-10, SYNC-16): one destination's four switches, always four rows in
/// the fixed order `metadata`, `plannedWorkouts`, `templateLibrary`,
/// `rideUpload` — a missing stored row reads as all off, never an invented on
/// (D-V4-8).
///
/// `destination` is the contract's lower-case literal `intervals`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncSwitchesDto {
    /// The destination word: `intervals` (the only destination of this slice,
    /// D-V4-2).
    pub destination: &'static str,
    /// Always the four switch rows in the fixed order `metadata`,
    /// `plannedWorkouts`, `templateLibrary`, `rideUpload` (SYNC-16).
    pub switches: Vec<SyncSwitchDto>,
}

/// Build the `SyncSwitchesDto` answer for one destination (RC-10, SYNC-16):
/// always the four switch rows in the fixed order `metadata`,
/// `plannedWorkouts`, `templateLibrary`, `rideUpload`. All four flags are
/// `false` at first run and a missing stored row reads as all off (D-V4-8) —
/// the caller passes the four stored values, never a fabricated on.
pub fn sync_switches_dto(
    destination: &'static str,
    metadata: bool,
    planned_workouts: bool,
    template_library: bool,
    ride_upload: bool,
) -> SyncSwitchesDto {
    SyncSwitchesDto {
        destination,
        switches: vec![
            SyncSwitchDto {
                kind: "metadata",
                enabled: metadata,
            },
            SyncSwitchDto {
                kind: "plannedWorkouts",
                enabled: planned_workouts,
            },
            SyncSwitchDto {
                kind: "templateLibrary",
                enabled: template_library,
            },
            SyncSwitchDto {
                kind: "rideUpload",
                enabled: ride_upload,
            },
        ],
    }
}

/// One destination's upload facts on the ride's summary (`SummaryDto.uploads`,
/// RC-10, SYNC-01): the destination word `intervals`, the stable
/// `externalId` (`statsbiker:<ride id>`, D-V4-7), the destination's remote id
/// and the upload instant once the ride has been uploaded.
///
/// The upload row carries no sync state word (that is RC-11's contract), no
/// load/NP/IF/TSS figure and no credential field — never a key.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RideUploadDto {
    /// The destination word: `intervals`.
    pub destination: &'static str,
    /// The stable external id the upload sends and the server de-duplicates
    /// on: `statsbiker:<ride id>` (D-V4-7).
    pub external_id: String,
    /// The destination's own activity id once uploaded; `null` before any
    /// upload has recorded one.
    pub remote_id: Option<String>,
    /// Wall-clock upload instant, epoch milliseconds; `null` before any
    /// upload has recorded one.
    pub uploaded_at_epoch_ms: Option<i64>,
}

// --- Sync core contract (RC-11: SYNC-02, SYNC-05, SYNC-07, SYNC-09) ---------

/// Build the `SyncSwitchesDto` answer from the stored switch record of a
/// destination (BE-62): the fixed four-row order `metadata`,
/// `plannedWorkouts`, `templateLibrary`, `rideUpload` with the stored flags.
pub fn sync_switches_from(
    destination: &'static str,
    switches: &sb_app::SyncSwitches,
) -> SyncSwitchesDto {
    sync_switches_dto(
        destination,
        switches.metadata,
        switches.planned_workouts,
        switches.template_library,
        switches.ride_upload,
    )
}
