//! Diagnostics and capability contract (RC-12: PLT-10, PLT-12)

use crate::{
    ConnectionLogPreviewDto, StatusExtras, SyncStatusDto, connection_log_preview_dto,
    sync_status_dto,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Storage health of the local store (`DiagnosticsDto.storage`, RC-12,
/// PLT-10, DSN-09): the database file's size, the free space on its volume
/// and the counts of stored rides and workout templates. The shell edge reads
/// the filesystem and the store; the use case formats nothing (D-V4-16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct StorageDto {
    /// The database file's size in bytes — DSN-09's `412 MB` storage row.
    pub database_bytes: u64,
    /// Free space on the volume holding the store, in bytes — DSN-09's
    /// `1.6 GB free` value.
    pub free_bytes: u64,
    /// How many rides the store holds — UI-45's storage row.
    pub ride_count: u32,
    /// How many workout templates the library holds — UI-45's storage row.
    pub template_count: u32,
}

/// The [`StorageDto`] of one diagnostics read (RC-12, PLT-10, BE-78): the
/// database file's size in bytes, free space in bytes and the ride and
/// template counts.
pub fn storage_dto(
    database_bytes: u64,
    free_bytes: u64,
    ride_count: u32,
    template_count: u32,
) -> StorageDto {
    StorageDto {
        database_bytes,
        free_bytes,
        ride_count,
        template_count,
    }
}

/// One row of the capability matrix (`DiagnosticsDto.capabilities`, RC-12,
/// PLT-12, DSN-09 decision 4, UI-45/UI-46): the row word and the state word
/// this device reports.
///
/// The rows are the five rows of PLT-12 in the fixed order `ble`, `ant`,
/// `backgroundRecording`, `notifications`, `localNetwork` and **no more** —
/// there is no `replication` row in v0.4, it lands with the cluster in v0.5
/// (Q52 = a); the cluster's local-network permission is the `localNetwork`
/// row (issue #494). `state` is one of the five contract words: `available`
/// and `notOnThisDevice` for the hardware rows (`ble`, `ant`), `allowed`,
/// `denied` and `notAsked` for the permission rows (`backgroundRecording`,
/// `notifications`, and all three words for `localNetwork` since it reads
/// the raw OS permission state from API 37 on). The screen prints a dot
/// **and** the state word, never colour alone (DSN-09 decision 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CapabilityRowDto {
    /// The capability row word: `ble`, `ant`, `backgroundRecording`,
    /// `notifications` or `localNetwork` (the five rows of PLT-12, Q52 = a).
    pub row: &'static str,
    /// The capability state word: `available`, `notOnThisDevice`,
    /// `allowed`, `denied` or `notAsked`.
    pub state: &'static str,
}

/// One [`CapabilityRowDto`] row of the capability matrix (RC-12, PLT-12,
/// BE-78): the row word and the state word this device reports.
pub fn capability_row_dto(row: &'static str, state: &'static str) -> CapabilityRowDto {
    CapabilityRowDto { row, state }
}

/// One entry of the cluster log of the Diagnostics screen (`clusterLog`,
/// issue 639, PLT-20, CLU-01): the instant, the event kind word, the display
/// name of the device the event is about (captured with the entry — a removed
/// device keeps its name) and the state / reason word where they apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterLogEntryDto {
    /// The event instant, epoch milliseconds.
    pub at_ms: i64,
    /// `linkRestored` | `linkLost` | `paired` | `pairingRefused` | `unpaired`
    /// | `syncState` | `dialFailed` | `sessionFormed` | `sessionAdopted` |
    /// `leaderChanged` | `joinRefused` | `sessionFault` | `pairingStarted` |
    /// `pairingCodeRejected` | `sessionQuorum` | `sessionMember` |
    /// `sessionPermit`.
    pub kind: &'static str,
    /// The display name of the device the event is about.
    pub device_name: String,
    /// The state word where the event carries one: the CLU-23 word of a
    /// `syncState` event (`synced` | `syncing` | `degraded` | `error`), the
    /// quorum word of a `sessionQuorum` event (`held` | `lost`), the
    /// membership word of a `sessionMember` event (`joined` | `left`) or the
    /// permit word of a `sessionPermit` event (`granted` | `renewed` |
    /// `refused` | `failed` | `released`); `null` otherwise.
    pub state: Option<String>,
    /// The cause word of the event where it applies (issue 670): the
    /// link-lost cause, the link-restored origin, the dial failure, the
    /// leader-change basis, the refusal word of a `pairingRefused` or
    /// `joinRefused` event, and (issue 764) the failing step of a blocked
    /// replication lane with the short store word after `: ` (`blocked: seed:
    /// store`); may carry a detail tail after `, ` (the attempt count, the
    /// last-seen age, the sync pending count and convergence age, the quorum
    /// census, the member role or the permit peripheral and detail). `null`
    /// where the kind names no cause.
    pub reason: Option<String>,
}

/// The read-only cluster log of the Diagnostics screen (issue 639, PLT-20,
/// CLU-01): the newest `CLUSTER_LOG_VIEW_LIMIT` entries, newest first, and
/// the total number of events the in-memory ring holds (at most 256). Local
/// only, in memory only — cleared when the app restarts; nothing is uploaded.
/// A consecutive repeat of the identical event collapses into the newest one
/// (issue 670), so the ring keeps the latest causes instead of flap copies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ClusterLogDto {
    /// The newest entries, newest first (at most 50).
    pub entries: Vec<ClusterLogEntryDto>,
    /// How many events the core ring holds (at most 256).
    pub total: usize,
}

/// One [`ClusterLogEntryDto`] (issue 639, PLT-20, CLU-01).
pub fn cluster_log_entry_dto(entry: &sb_app::ClusterLogEntry) -> ClusterLogEntryDto {
    ClusterLogEntryDto {
        at_ms: entry.at_ms,
        kind: entry.kind.word(),
        device_name: entry.device_name.clone(),
        state: entry.state.clone(),
        reason: entry.reason.clone(),
    }
}

/// The diagnostics cluster log (issue 639, PLT-20, CLU-01): the entries come
/// newest first from the core ring; the DTO keeps the newest
/// `CLUSTER_LOG_VIEW_LIMIT` of them and carries the ring's total beside them.
pub fn cluster_log_dto(entries: &[sb_app::ClusterLogEntry]) -> ClusterLogDto {
    ClusterLogDto {
        entries: entries
            .iter()
            .take(sb_app::CLUSTER_LOG_VIEW_LIMIT)
            .map(cluster_log_entry_dto)
            .collect(),
        total: entries.len(),
    }
}

/// The answer of `diagnostics {}` (RC-12, PLT-10, PLT-12, DSN-09, BE-78):
/// the build version, the schema version, storage health, the capability
/// matrix, the connection-log entry and the sync summary.
///
/// `version` is the shell edge's build version (`env!("CARGO_PKG_VERSION")`
/// passed as a string); `schemaVersion` is the store's `user_version`
/// (BE-69) — both are rendered by UI-45 (the requirement governs, plan §6
/// item 20). `connectionLog` nests the existing BE-51 preview
/// ([`ConnectionLogPreviewDto`]): format, ride id, entry count and the
/// suggested file name — never a raw payload and never an entry line
/// (DSN-09 decision 3: the raw detail lives in the exported file only).
/// `syncSummary` is the existing RC-11 [`SyncStatusDto`] while a destination
/// is configured, `null` otherwise; it carries the credential record only
/// (`saved`/`lastFour`/`state`), never a key (D-V4-12). The DTO carries no
/// replication field in v0.4 (Q52 = a).
///
/// Commands fixed by RC-12: `diagnostics {}` answers this DTO;
/// `export_diagnostics { format, destinationPath }` answers
/// [`DiagnosticsReportDto`]; the save dialog is the existing
/// `pick_export_destination { suggestedFileName }`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DiagnosticsDto {
    /// The build version string (`env!("CARGO_PKG_VERSION")` at the shell
    /// edge) — UI-45's build row.
    pub version: String,
    /// The schema version the open store runs at (`user_version`, BE-69) —
    /// UI-45's schema row.
    pub schema_version: u32,
    /// Storage health: database and free bytes, ride and template counts —
    /// UI-45's storage section.
    pub storage: StorageDto,
    /// The capability matrix: the five rows of PLT-12 in fixed order —
    /// UI-45's capability section and UI-46's surfaces.
    pub capabilities: Vec<CapabilityRowDto>,
    /// The connection-log entry: the existing BE-51 preview (format, ride
    /// id, entry count, suggested file name) — no raw payload.
    pub connection_log: ConnectionLogPreviewDto,
    /// The sync summary: the RC-11 [`SyncStatusDto`] while a destination is
    /// configured, `null` otherwise — UI-45's sync section.
    pub sync_summary: Option<SyncStatusDto>,
    /// The cluster log (issue 639, PLT-20, CLU-01): the newest 50 named
    /// events of the in-memory ring, newest first, and the ring total —
    /// the Diagnostics LOGS cluster-log row and its read-only view. Local
    /// only, nothing uploaded.
    pub cluster_log: ClusterLogDto,
}

/// The written-state answer of `export_diagnostics { format,
/// destinationPath }` (RC-12, PLT-10, BE-78, DSN-09): the format that was
/// written (`json` or `text`), the file's name, its size in bytes and the
/// full path written — the written state UI-45 prints without path
/// arithmetic. Nothing is uploaded (DSN-09 decision 8: the report is written
/// where the operator chooses). No job, progress or cancel type: the write is
/// one synchronous answer or an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DiagnosticsReportDto {
    /// The format that was written: `json` or `text` (UI-45's `Export
    /// report` choice).
    pub format: &'static str,
    /// The file's name — the last component of `place`.
    pub file_name: String,
    /// The file's size in bytes (UI-45's written state prints the size).
    pub byte_count: u64,
    /// The full path actually written — the path the operator chose in the
    /// OS save dialog; UI-45's written state names it.
    pub place: String,
}

/// The written-state [`DiagnosticsReportDto`] of `export_diagnostics`
/// (RC-12, PLT-10, BE-78): the format word, the file's name, its size in
/// bytes and the full path written.
pub fn diagnostics_report_dto(
    format: &'static str,
    file_name: &str,
    byte_count: u64,
    place: &str,
) -> DiagnosticsReportDto {
    DiagnosticsReportDto {
        format,
        file_name: file_name.to_owned(),
        byte_count,
        place: place.to_owned(),
    }
}

/// Map the diagnostics view onto the RC-12 `DiagnosticsDto` answer (BE-78,
/// PLT-10, PLT-12, DSN-09): build version, schema version, storage facts, the
/// five-capability matrix, the BE-51 connection-log preview and the RC-11
/// sync summary while a destination is configured (`null` otherwise). The
/// credential record is `saved`/`lastFour`/`state` only — never a key.
pub fn diagnostics_dto(view: &sb_app::DiagnosticsView) -> DiagnosticsDto {
    DiagnosticsDto {
        version: view.version.clone(),
        schema_version: view.schema_version,
        storage: storage_dto(
            view.storage.database_bytes,
            view.storage.free_bytes,
            view.storage.ride_count,
            view.storage.template_count,
        ),
        capabilities: view
            .capabilities
            .iter()
            .map(|row| capability_row_dto(row.row, row.state))
            .collect(),
        connection_log: connection_log_preview_dto(&view.connection_log),
        sync_summary: view
            .sync_summary
            .as_ref()
            .map(|status| sync_status_dto(status, &StatusExtras::none())),
        cluster_log: cluster_log_dto(&view.cluster_log),
    }
}

/// One error report of the error-report directory (`ErrorReportsDto.reports`,
/// PLT-25, DSN-09 diagnostics error-report surface): the kind word the file name
/// carries (`launch`, `android-crash`, `kotlin-init`, `rust-panic`,
/// `start-error` or `report`), the timestamp the file name (or, for
/// `launch.log`, the newest breadcrumb line) carries — `null` when none — and
/// the report's text, readable and selectable in Diagnostics and carried
/// verbatim in the diagnostics report export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ErrorReportDto {
    /// The report file's name inside the error-report directory
    /// (`rust-panic-<epoch>.txt`, `launch.log`, …). An identity only — never a
    /// path; the export command takes it to write one report.
    pub file_name: String,
    /// The kind word: `launch`, `android-crash`, `kotlin-init`,
    /// `rust-panic`, `start-error` or `report`.
    pub kind: &'static str,
    /// The epoch milliseconds the report's file name (or the `launch.log`
    /// breadcrumb) carries; `null` when none could be read.
    pub timestamp_ms: Option<u64>,
    /// The report's text (capped at 256 KB in total across the answer).
    pub text: String,
}

/// One [`ErrorReportDto`] (PLT-25, DSN-09).
pub fn error_report_dto(report: &sb_app::ErrorReport) -> ErrorReportDto {
    ErrorReportDto {
        file_name: report.file_name.clone(),
        kind: report.kind,
        timestamp_ms: report.timestamp_ms,
        text: report.text.clone(),
    }
}

/// The answer of `error_reports {}` and `clear_error_reports {}` (PLT-25,
/// DSN-09 diagnostics error-report surface): the error reports the error-report directory
/// holds, newest first, at most ten and at most 256 KB of text — the same
/// list the Diagnostics export carries as its `errors` entries. An
/// empty directory (or none yet) answers an empty list, never an error.
/// Nothing is uploaded and no report carries a credential or ride data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ErrorReportsDto {
    /// The error reports, newest first (capped at ten / 256 KB).
    pub reports: Vec<ErrorReportDto>,
}

/// The [`ErrorReportsDto`] of `error_reports {}` / `clear_error_reports {}`
/// (PLT-25, DSN-09): the newest-first, capped error report list.
pub fn error_reports_dto(reports: &[sb_app::ErrorReport]) -> ErrorReportsDto {
    ErrorReportsDto {
        reports: reports.iter().map(error_report_dto).collect(),
    }
}

/// One phase mark of the app shell's boot trail (`BootFailureDto.phases`,
/// PLT-25, DSN-09): the phase name (`js-boot-entry`, `core-ready`,
/// `capabilities asked`, …) and the monotonic milliseconds the shared UI clock
/// (`performance.now()`, counted from the page's time origin) read when the
/// phase happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BootPhaseDto {
    /// The phase name.
    pub name: String,
    /// Monotonic milliseconds of the UI clock.
    pub at_ms: u64,
}

/// The failed app-shell start the `record_boot_failure { failure }` command
/// writes as one `start-error-<epoch>.txt` report (PLT-25, DSN-09): the error
/// message, the action (the start read that did not answer or failed), the
/// route, the version, the failure time and the boot phase trail, plus the
/// optional error context the UI received (retryable, reason, copy key,
/// boot attempts, boot elapsed). No path, no secret and no ride data — what
/// the process itself says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BootFailureDto {
    /// The error message the shell showed.
    pub message: String,
    /// The action that failed — the pending start read (`capabilities`, …).
    pub action: String,
    /// The route in force when the start failed.
    pub route: String,
    /// The app version the build was cut from.
    pub version: String,
    /// The failure time, ISO 8601 UTC (`2026-12-29T10:58:06.370Z`).
    pub time: String,
    /// The boot phase trail, in the order the phases happened.
    pub phases: Vec<BootPhaseDto>,
    /// Whether the error the UI received was retryable; absent when the
    /// failure carried no error answer (a boot deadline).
    #[ts(optional = nullable)]
    #[serde(default)]
    pub retryable: Option<bool>,
    /// The error reason word the UI received (`storeStillOpening`, …).
    #[ts(optional = nullable)]
    #[serde(default)]
    pub reason: Option<String>,
    /// The copy key of the error the UI received (`app.error.stillOpening`, …).
    #[ts(optional = nullable)]
    #[serde(default)]
    pub copy_key: Option<String>,
    /// How many `capabilities` invokes the boot issued before it gave up.
    #[ts(optional = nullable)]
    #[serde(default)]
    pub boot_attempts: Option<u32>,
    /// Milliseconds from the boot's `js-boot-entry` mark to the failure.
    #[ts(optional = nullable)]
    #[serde(default)]
    pub boot_elapsed_ms: Option<u64>,
}

// --- Setup contract (RC-13: PLT-21) -----------------------------------------
