//! The UI ↔ shell contract.
//!
//! The web UI is a view over commands; it never sees a domain type, a port or a
//! device. This crate is the one place where a ride becomes JSON, which is what
//! keeps `serde` out of `sb-domain` and `sb-ports` (ADR-0004) while still
//! giving the UI something to render.
//!
//! Field names are camelCase because that is what the TypeScript side reads;
//! the mapping is explicit rather than a global rename so a wire change is a
//! compile error here, not a silent one in the UI.

#![forbid(unsafe_code)]

pub mod cluster;
pub use cluster::{
    ClusterHlcDto, ClusterPairedPeerDto, ClusterPairingDto, ClusterPairingOutcomeDto,
    ClusterPeerDto, ClusterRefusedPeerDto, ClusterReplacedValueDto, ClusterReplicationDto,
    ClusterStateDto, ClusterThisDeviceDto, cluster_state_dto,
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use sb_app::{
    AthleteSettingsView, BackupFacts, BackupWritten, Capabilities, ConnectionLogExportFormat,
    ConnectionLogPreview, DuplicateCandidate, ExportPreview, HistoryListing, HistoryRide,
    HistoryWorkout, LibraryListing, LiveReadout, PlannedRow, PreRideView, READ_ONLY_TRAINER_REASON,
    RemoteDeleteRecord, RepeatControl, RetentionPolicy, RetentionPreview, RideDeletion, RideDetail,
    RideMerge, RideSignal, SchemaStatusView, SessionSnapshot,
    StarterRestoreDto as AppStarterRestore, WorkoutLibrary, WorkoutRow,
};
use sb_domain::{
    Block, DeviceRole, ExportFormat, FREE_TARGET_MAX_W, FREE_TARGET_MIN_W, FREE_TARGET_STEP_W,
    HR_ZONE_BAND_COUNT, HrZoneBand, HrZoneTime, MaxHrSource, Plan, PowerBandRange, PowerZoneRange,
    RideDevice, RideSummary, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
    Zone, hr_zone_shares_permille, hr_zones, zone_of_permille,
};

/// One row the live view plots (W2). Numeric fields are optional because a
/// missing strap is `N.A.` on screen, not a zero (LIVE-01).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SampleDto {
    pub seq: u64,
    pub t_ms: i64,
    pub power_w: Option<u16>,
    pub cadence_rpm: Option<u8>,
    pub heart_rate_bpm: Option<u8>,
}

impl From<&sb_domain::Sample> for SampleDto {
    // The projection deliberately carries no `speed_kmh`: this DTO is the row
    // the live view plots (LIVE-01's ten numbers, LIVE-02's two axes, LIVE-10)
    // and no v0.1 screen shows speed (ADR-0009). The reading is stored in the
    // ride record and leaves the app through the export.
    fn from(s: &sb_domain::Sample) -> Self {
        Self {
            seq: s.seq,
            t_ms: s.at.as_millis(),
            power_w: s.power.map(|w| w.value()),
            cadence_rpm: s.cadence_rpm,
            heart_rate_bpm: s.heart_rate_bpm,
        }
    }
}

/// Everything the workout screen needs for one frame. Deliberately flat: the
/// UI composes, the core decides.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RideStateDto {
    pub ride_id: String,
    pub elapsed_ms: i64,
    pub target_w: Option<u16>,
    /// §9.2 state name, lower-case, as the UI's status strip shows it.
    pub setpoint: &'static str,
    pub paused: bool,
    pub enforcing: bool,
    pub samples: usize,
}

pub mod ts;

pub fn setpoint_name(state: sb_domain::SetpointState) -> &'static str {
    use sb_domain::SetpointState as S;
    match state {
        S::Idle => "idle",
        S::Requested => "requested",
        S::Applied => "applied",
        S::Drift => "drift",
        S::Retrying => "retrying",
        S::Advisory => "advisory",
        S::Warned => "warned",
        S::Diverted => "diverted",
        S::Resolved => "resolved",
    }
}

/// The DEV-05 state-machine word for one device line (PLT-15). Adapters may
/// not invent states; this is the vocabulary the UI prints. The words live in
/// the domain's state machine ([`sb_domain::DeviceState::word`]).
pub fn device_state_name(state: sb_domain::DeviceState) -> &'static str {
    state.word()
}

/// Map a live session to the view model.
pub fn ride_state(ride: &sb_app::RideSession<'_>) -> RideStateDto {
    let setpoint = ride.setpoint();
    RideStateDto {
        ride_id: ride.ride().as_str().to_owned(),
        elapsed_ms: ride.ride_time().as_millis(),
        target_w: setpoint.target().map(|w| w.value()),
        setpoint: setpoint_name(setpoint.state()),
        paused: ride.is_paused(),
        enforcing: setpoint.is_enforcing(),
        samples: ride.samples().len(),
    }
}

/// An error as the UI receives it. `retryable` is decided by the application
/// layer, so the UI never learns what a `PortError` is.
///
/// A connect, scan or pair failure also answers the named reason word (F3,
/// DEV-01, PLT-19) and the copy key of its reason line: the UI reads
/// `copyKey` from the string table (one key per word) and never prints an OS
/// error text. A refused role assignment answers the same shape from the
/// role-refusal vocabulary (DEV-04, issue 554). `reason` and `copyKey` are
/// absent on every other error.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ErrorDto {
    pub message: String,
    pub retryable: bool,
    #[ts(optional = nullable)]
    pub reason: Option<String>,
    #[ts(optional = nullable)]
    pub copy_key: Option<String>,
}

impl From<&sb_app::AppError> for ErrorDto {
    fn from(e: &sb_app::AppError) -> Self {
        // F3 (DEV-01, PLT-19): a connect, scan or pair failure answers the
        // named reason word, its copy key and the vocabulary's English
        // sentence — the adapter's own OS text never reaches this DTO.
        if let sb_app::AppError::Port(port) = e
            && let Some(reason) = port.failure_reason()
        {
            return Self {
                message: reason.sentence().to_owned(),
                retryable: !port.is_permanent(),
                reason: Some(reason.word().to_owned()),
                copy_key: Some(reason.copy_key().to_owned()),
            };
        }
        // DEV-04 (issue 554): a refused role assignment answers its named
        // reason word and its copy key — the sheet prints the catalogue
        // sentence, never the wire reason.
        if let sb_app::AppError::RoleRefused { reason, .. } = e {
            return Self {
                message: reason.sentence().to_owned(),
                retryable: false,
                reason: Some(reason.word().to_owned()),
                copy_key: Some(reason.copy_key().to_owned()),
            };
        }
        Self {
            message: e.to_string(),
            retryable: e.is_retryable(),
            reason: None,
            copy_key: None,
        }
    }
}

impl From<sb_domain::DeviceFailure> for ErrorDto {
    /// The one answer of a named device failure (F3, DEV-01, PLT-19): the
    /// word, its copy key, the English sentence and the retry rule of the
    /// vocabulary — the shell's own bounded-wait timeout answers with this.
    fn from(reason: sb_domain::DeviceFailure) -> Self {
        Self {
            message: reason.sentence().to_owned(),
            retryable: reason.retryable(),
            reason: Some(reason.word().to_owned()),
            copy_key: Some(reason.copy_key().to_owned()),
        }
    }
}

/// What this client can do (PLT-12: a property of the device in hand).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct CapabilitiesDto {
    pub ble: bool,
    pub ant: bool,
    pub platform: String,
}

/// The result of pairing, as the pre-ride check renders it (PLT-15).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PairedDto {
    pub device_id: String,
    pub control: bool,
    pub power: bool,
    pub cadence: bool,
    pub elapsed_ms: u64,
}

// --- Workout library, plan and the three-tap flow (PLT-15, WKT-19) ----------

/// The repeat stepper state before Start (WKT-06, WKT-08): whole blocks only,
/// `1..=99`, with the bounds the UI disables at.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RepeatControlDto {
    pub count: u16,
    pub min: u16,
    pub max: u16,
}

/// A workout's render-ready profile (WKT-03, WKT-04, WKT-05): every block of
/// the plan as a rectangle the renderer only has to place — width is
/// `durationS`, height is `heightPermille` of FTP — plus the one repeat
/// group's span when the template has one. Generated from the template model
/// at load time; no stored image (WKT-05).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutProfileDto {
    pub blocks: Vec<ProfileBlockDto>,
    pub repeat: Option<ProfileRepeatDto>,
    /// The athlete's base FTP in watts that `height_permille` was computed
    /// against (ADR-0008): the full profile labels its watts axis from it.
    /// Never `effectiveFtpW` (§8.9, WKT-19); the use case resolves the
    /// WKT-16 200 W default before `profile_dto`.
    pub ftp_w: u16,
}

/// One block of a profile. `kind` is the segment kind word (`warmup`, `work`,
/// `recovery`, `steady`, `cooldown`); `height_permille` is the block's target
/// as per-mille of FTP — a `% FTP` target is its percentage × 10, an absolute
/// target is converted by the core against the athlete's FTP, and a ramp is
/// the mean of its two endpoints — so the profile renderer does no domain
/// arithmetic (ADR-0006). `from_permille` and `to_permille` carry the target's
/// endpoints in the same unit (`from == to == height_permille` for a steady
/// block, `550`/`700` for a 55 → 70 % ramp), so the renderer draws a ramp as a
/// slope instead of a flat step at the mean (ADR-0008, issue #324).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ProfileBlockDto {
    pub index: usize,
    pub label: String,
    pub kind: &'static str,
    pub duration_s: u32,
    /// The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
    pub height_permille: u32,
    /// The target's start height as per-mille of FTP (steady: the height).
    pub from_permille: u32,
    /// The target's end height as per-mille of FTP (steady: the height).
    pub to_permille: u32,
    /// The block's ANA-11 zone word (`z1` … `z7`, style guide §13), computed
    /// from `height_permille` by the domain zone model. The renderer colours
    /// the block from this word and never re-derives a zone from the height.
    pub zone: &'static str,
    pub cadence_rpm: Option<u8>,
}

/// The one repeat group's span in `blocks`, for the bracket of WKT-04: the
/// bracket covers `blocks[firstIndex .. firstIndex + blockCount]` — every
/// block the group expands to, including the segments placed between
/// repetitions — and `times` is the repeat count in force.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ProfileRepeatDto {
    pub first_index: usize,
    pub block_count: usize,
    pub times: u16,
}

/// One row of the workout library (WKT-03, WKT-27), with the thumbnail
/// profile its row draws (WKT-03, WKT-05).
///
/// **Import provenance (SYNC-17, UI-50).** `import_source` is the source word
/// of an imported template (`intervals`) and `null` for a starter or an
/// athlete-made template; `source_removed` is the `source removed` mark of a
/// template whose workout was deleted at the source (it stays in the library).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutSummaryDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub starter: bool,
    pub slot_minutes: Option<u16>,
    pub duration_s: u32,
    pub block_count: usize,
    pub repeat: Option<RepeatControlDto>,
    pub profile: WorkoutProfileDto,
    /// The import source word (`intervals`) of an imported template; `null`
    /// for a starter or the athlete's own template (SYNC-17, UI-50).
    pub import_source: Option<String>,
    /// The imported template's workout was deleted at its source: the row
    /// stays in the library marked `source removed` (SYNC-17, UI-50).
    pub source_removed: bool,
}

/// One starter slot group; an empty list is still a group on screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LibrarySlotDto {
    pub slot_minutes: u16,
    pub workouts: Vec<WorkoutSummaryDto>,
}

/// The chooser list: `yourWorkouts` above the four slots (WKT-27), with the
/// PLT-15 pre-selected entry when the shell has one and the WKT-13 load
/// counts of the folder library (BE-23).
///
/// `importEnabled` is the `template/library download` switch of the intervals
/// destination (SYNC-16, SYNC-17): the library offers the import control only
/// while it is on.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutLibraryDto {
    pub your_workouts: Vec<WorkoutSummaryDto>,
    pub slots: Vec<LibrarySlotDto>,
    pub preselected_id: Option<String>,
    /// Template files parsed into templates on the last load (WKT-13, BE-23).
    pub loaded_count: u32,
    /// Template files that failed to load on the last load (WKT-13, BE-23) —
    /// the count of `Could not load N files` over `N of M templates`
    /// (`M = failedCount + loadedCount`). A failed file is never described:
    /// the count is everything the loader reports (no per-file reason).
    /// `loadedCount + failedCount` is the number of template files the
    /// library attempted to read.
    pub failed_count: u32,
    /// The `template/library download` switch is on: the import control
    /// exists on the library only then (SYNC-17, UI-50).
    pub import_enabled: bool,
}

/// The answer of `import_workouts_now {}` (SYNC-17, UI-50; BE-86's run): the
/// counts of one Intervals.icu structured-workout import run and the word of
/// the reason when it stopped early.
///
/// **`refused` is a count only** (WKT-13, SYNC-17): a refused workout has no
/// template and no per-workout reason in this answer. `stop` is the
/// `WorkoutImportStop` word — `switchOff`, `noCredential`, `credentialRejected`,
/// `authRejected`, `rateLimited`, `failed` — and `null` when the read answered
/// and every decision was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutImportRunDto {
    /// How many structured workouts the source delivered.
    pub total: u32,
    /// Templates added to the library (first import of that source id).
    pub added: u32,
    /// Unedited imported templates updated in place (revision bumped by one).
    pub updated: u32,
    /// Templates edited locally and kept byte-identical (the incoming
    /// structure stayed a proposal, PLT-17).
    pub kept_edited: u32,
    /// Imported templates the source still holds unchanged.
    pub unchanged: u32,
    /// Templates the source no longer holds, now marked `source removed`.
    pub removed: u32,
    /// Templates whose source workout came back, the mark cleared.
    pub restored: u32,
    /// How many workouts of the batch were refused whole (count only).
    pub refused: u32,
    /// The `WorkoutImportStop` word of an early stop; `null` when the run
    /// completed.
    pub stop: Option<String>,
}

/// The answer of `restore_starter_workouts {}` (WKT-25, BE-74, D-V4-14): the
/// starter template ids that were missing and re-added from the shipped
/// seeds, and those already present and left untouched (an edited copy
/// included). The screen shows the lengths as the `added` / `kept` counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct StarterRestoreDto {
    /// The starter template ids re-added from the shipped seeds.
    pub added: Vec<String>,
    /// The starter template ids already present and left untouched.
    pub kept: Vec<String>,
}

// --- Home: planned entries and remembered device lines (RC-01) -------------

/// One planned workout entry (WKT-20): a template scheduled on a date, with
/// the thumbnail profile its row draws (WKT-03, WKT-05).
///
/// `available` is `false` when the entry's template is no longer in the
/// library (the file was deleted, WKT-01): the entry is **listed, never
/// dropped** (WKT-20) — with `name` set to its workout id, `durationS` and
/// `blockCount` zero and an empty `profile` — and it is not choosable (the
/// UI renders it inert). Every other field describes the template.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PlannedEntryDto {
    pub workout_id: String,
    pub name: String,
    /// The local calendar date of the planned session, `YYYY-MM-DD`.
    pub date: String,
    /// Whether the entry's template is in the library; `false` keeps the
    /// entry listed as unavailable, not dropped.
    pub available: bool,
    pub duration_s: u32,
    pub block_count: usize,
    pub profile: WorkoutProfileDto,
}

/// One device line of the home screen's remembered-devices status and of the
/// pre-ride check (DEV-04, DEV-05, DEV-11, PLT-15).
///
/// `state` is a DEV-05 word (`idle`, `scanning`, `connecting`, `ready`,
/// One of the device lines the home screen and the pre-ride check show
/// (BE-14, PLT-12: the capabilities are a property of the device in hand).
///
/// `state` is the DEV-05 state word (`idle`, `scanning`, `connecting`,
/// `ready`, `degraded`, `reconnecting`, `lost`, `closed`); `role` is the
/// DEV-04 role the device holds (`control`, `power`, `cadence`, `heartRate`,
/// `speed`); `control`/`simulation`/`resistance`/`power`/`cadence`/
/// `heartRate`/`speed` say what the device can do at all. A trainer without
/// Control Point is `control: false`, with `missingCharacteristics` naming
/// `controlPoint` and `readOnlyReason` carrying the labelled reason the
/// disabled ERG and resistance controls show (DEV-01); recording stays
/// allowed. `ready` is the one-word answer the home line needs — connected
/// and usable for the ride (DEV-11).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceLineDto {
    pub id: String,
    pub name: String,
    pub role: &'static str,
    pub state: &'static str,
    pub control: bool,
    pub simulation: bool,
    pub resistance: bool,
    pub power: bool,
    pub cadence: bool,
    pub heart_rate: bool,
    pub speed: bool,
    /// The FTMS characteristics/features the device lacks (DEV-01), as the
    /// words the pre-ride check names (`controlPoint`, `feature`, …).
    pub missing_characteristics: Vec<String>,
    /// The labelled reason the trainer is read-only (DEV-01), when it is.
    pub read_only_reason: Option<String>,
    /// A Bluetooth contention note for this device (issue 286): `busy` (the
    /// adapter reported an OS busy/permission/authentication refusal) or
    /// `noAnswer` (a device that worked before failed repeatedly) — the UI
    /// says another program **may** be using it, never that one is.
    pub contention: Option<&'static str>,
    /// The adapter's connection limit, as the sentence the device line prints
    /// (DEV-14, device report F4): present after a connect the adapter refused
    /// because it cannot hold another link, with the links observed at that
    /// moment (and the maximum when the stack reported one). Absent on every
    /// other line; it never blames another program.
    pub connection_limit: Option<String>,
    pub ready: bool,
}

/// The one note a device line may carry: the Bluetooth contention suspicion
/// (#286) and the adapter's connection-limit sentence (DEV-14, F4). Both are
/// empty on a plain line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceNote {
    /// The contention word (`busy`, `noAnswer`), when the adapter saw one.
    pub contention: Option<&'static str>,
    /// The adapter's connection-limit sentence, when the adapter refused the
    /// link for want of a slot.
    pub connection_limit: Option<String>,
}

/// Fill one [`DeviceLineDto`] from the capabilities a device reported at
/// connect (DEV-01, PLT-12, BE-14). The shell's home and pre-ride lines come
/// through here, so the read-only label, its reason and the missing
/// characteristics cannot disagree with the capabilities.
pub fn device_line(
    id: &str,
    name: &str,
    role: &'static str,
    state: &'static str,
    capabilities: &Capabilities,
    ready: bool,
    note: DeviceNote,
) -> DeviceLineDto {
    let read_only_reason = if capabilities.control {
        None
    } else {
        capabilities
            .read_only_reason()
            // A trainer that reports no control without naming a missing
            // characteristic is still labelled read-only; a sensor carries
            // no read-only reason (its metrics are its own).
            .or_else(|| (role == "control").then_some(READ_ONLY_TRAINER_REASON))
            .map(str::to_owned)
    };
    DeviceLineDto {
        id: id.to_owned(),
        name: name.to_owned(),
        role,
        state,
        control: capabilities.control,
        simulation: capabilities.simulation,
        resistance: capabilities.resistance,
        power: capabilities.power,
        cadence: capabilities.cadence,
        heart_rate: capabilities.heart_rate,
        speed: capabilities.speed,
        missing_characteristics: capabilities
            .missing
            .items()
            .map(|missing| missing.word().to_owned())
            .collect(),
        read_only_reason,
        contention: note.contention,
        connection_limit: note.connection_limit,
        ready,
    }
}

/// Fill one [`DeviceLineDto`] from one entry of the device registry (DEV-05,
/// BE-15): the entry's role, its state word from the domain's single state
/// machine and the capabilities it reported at connect (DEV-01). The home
/// screen, the pre-ride check and the session snapshot all come through here,
/// so the read-only label, its reason, the missing characteristics and the
/// per-device state cannot disagree with the registry.
pub fn device_entry_line(entry: &sb_app::DeviceEntry) -> DeviceLineDto {
    device_line(
        entry.id.as_str(),
        &entry.name,
        device_role_word(entry.role),
        device_state_name(entry.state),
        &entry.capabilities,
        entry.ready(),
        DeviceNote {
            contention: entry.contention.map(sb_app::BleContention::word),
            connection_limit: entry
                .connection_limit
                .as_ref()
                .map(sb_domain::ConnectionLimit::sentence),
        },
    )
}

/// The home screen's one read (PLT-15, §8.6, WKT-20, WKT-26, DEV-11).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HomeDto {
    /// The workout the chooser highlights as the default choice: today's
    /// first planned entry, else the last workout ridden, else the first
    /// template in the library (§8.6).
    pub preselected_id: Option<String>,
    /// Planned workouts dated today (WKT-20), taken from the today-forward
    /// planned list and ordered by date with a stable order inside the day;
    /// the first is the planned entry the home screen offers. An entry whose
    /// template is missing stays listed with `available: false`.
    pub planned_today: Vec<PlannedEntryDto>,
    /// The remembered devices (DEV-11), one line each; they are `ready`
    /// before the first tap when the three-tap path holds.
    pub devices: Vec<DeviceLineDto>,
    /// The ride a crash or power cut left unfinished (DATA-01); `Some` shows
    /// `Resume` / `Start fresh`.
    pub unfinished_ride_id: Option<String>,
    /// Whether the `Free ride` entry is offered (WKT-26).
    pub can_free_ride: bool,
    /// Whether the FTP in force is the 200 W default rather than a value the
    /// athlete entered (WKT-16).
    pub ftp_is_default: bool,
}

/// A target value: absolute watts or a percentage of FTP (WKT-02).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum TargetValueDto {
    Watts { watts: u16 },
    PercentFtp { percent: u16 },
}

/// A block target: steady power or a ramp between two values.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum TargetDto {
    Power {
        value: TargetValueDto,
    },
    Ramp {
        from: TargetValueDto,
        to: TargetValueDto,
    },
}

/// One block in the session plan's queue (WKT-10).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BlockDto {
    pub index: usize,
    pub label: String,
    pub kind: &'static str,
    pub duration_s: u32,
    pub target: TargetDto,
    pub cadence_rpm: Option<u8>,
}

/// The adjusted plan: the block queue the session executes, with the repeat
/// count applied and the derived duration/work estimates (WKT-07…WKT-10).
/// `checksum` is the deterministic digest of the adjusted plan (WKT-10,
/// BE-25): the value the pre-ride check shows is the one Start compares the
/// executed plan against and the one the ride header records.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PlanDto {
    pub workout_id: String,
    pub name: String,
    pub repeat_count: Option<u16>,
    pub blocks: Vec<BlockDto>,
    pub total_duration_s: u32,
    pub total_work_kj: u32,
    pub checksum: String,
}

/// The pre-ride check after `Choose` (tap 2, PLT-15): the plan plus its
/// render-ready profile (WKT-03, WKT-04, WKT-06, WKT-10 — rebuilt by
/// `set_repeats` with the adjusted repeat span), the FTP, the start scale
/// `n0` and the effective FTP at Start, the control mode carried into
/// the ride (WKT-17), one device line per device (DEV-05, DEV-11) and the
/// metrics no ready device supplies (§8.6 "3 + 1"). It is also the answer of
/// `save_settings` (the rebuilt check after the stored values changed). No
/// `maxHrBpm` in v0.1 (Q19 = a — it arrives with ANA-12 in v0.4) and no load
/// figure (Q18 = a).
///
/// Since the operator rule of 2026-12-20 every new ride starts at 100 % of
/// the base FTP: `startScalePercent` is always `100` and `effectiveFtpW` the
/// base FTP (kept on the wire so old clients and fixtures still parse).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PreRideDto {
    pub workout_id: String,
    pub name: String,
    pub description: String,
    pub plan: PlanDto,
    pub profile: WorkoutProfileDto,
    pub repeat: Option<RepeatControlDto>,
    pub ftp_w: u16,
    pub ftp_min_w: u16,
    pub ftp_max_w: u16,
    pub start_scale_percent: u16,
    pub effective_ftp_w: u16,
    pub scale_min_percent: u16,
    pub scale_max_percent: u16,
    /// The control mode carried into the ride: `erg` or `sim` (WKT-17).
    pub control_mode: &'static str,
    /// One line per device with its state (DEV-05, DEV-11, PLT-15).
    pub devices: Vec<DeviceLineDto>,
    /// The §8.6 "3 + 1" line: metrics no ready device supplies; GO still starts.
    pub missing_metrics: Vec<&'static str>,
    /// Whether the FTP in force is the 200 W default (WKT-16).
    pub ftp_is_default: bool,
}

/// The request patch of `save_settings` (UI-19, PLT-15, WKT-16): the one
/// athlete value the laptop L02 check edits, a partial write with at least
/// one field set. `ftpW` is the base FTP in whole watts, bounded by the
/// rebuilt [`PreRideDto`]'s `ftpMinW`/`ftpMaxW` (150–400 W, WKT-16).
///
/// There is **no start-scale field** (operator rule 2026-12-20): every new
/// ride starts at 100 % of the base FTP, so a persisted start scale is not a
/// setting the wire may write. The command answers with the
/// [`SaveSettingsAnswerDto`]: the rebuilt athlete settings read and — while a
/// workout is selected — the rebuilt pre-ride check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase", optional_fields)]
pub struct SaveSettingsDto {
    /// The base FTP in whole watts; omitted leaves the stored value untouched.
    pub ftp_w: Option<u16>,
}

/// The answer of `save_settings` (UI-19, PLT-15, WKT-16, issue #461): the FTP
/// write needs no selected workout — the Setup screen and the Settings FTP
/// dialog save while the host holds no selection — so the answer carries the
/// two reads the write changes, both rebuilt after the commit so the callers
/// render the core's figures and compute nothing themselves (ADR-0006).
///
/// `settings` is the `athlete_settings` read model ([`AthleteSettingsDto`])
/// in every session state: the stored FTP, its default flag, the effective
/// FTP, the start scale and the seven power zones' watt ranges at the new FTP.
/// `pre_ride` is the rebuilt pre-ride check ([`PreRideDto`]) while a workout
/// is selected — a `Selected` plan is re-priced by the rebuild — and `null`
/// when no workout is selected (the idle host on Setup and Settings) or a ride
/// runs: there the running ride's base changes only through `set_ftp`
/// (ADR-0020) and the pre-ride stepper is not on screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SaveSettingsAnswerDto {
    /// The `athlete_settings` read model rebuilt from the stored values.
    pub settings: AthleteSettingsDto,
    /// The rebuilt pre-ride check while a workout is selected; `null` otherwise.
    pub pre_ride: Option<PreRideDto>,
}

// --- Live readout: metrics, plan progress, notices and signals (RC-02) -----

/// The current interval's averages (LIVE-01's right-hand column): `null` per
/// metric when its source has no sample in the interval yet — `N.A.` on
/// screen, never a zero (LIVE-01, LIVE-06).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct IntervalAvgDto {
    pub power_w: Option<u16>,
    pub heart_rate_bpm: Option<u8>,
    pub cadence_rpm: Option<u8>,
}

/// One block of the plan's overview (LIVE-04, LIVE-11): the overview strip
/// and the zone progress bar are drawn from this list in plan order. `zone`
/// is the block's ANA-11 zone word (`z1` … `z7`, style guide §13; a 90 % FTP
/// block is `z3`), `heightPermille` its target as per-mille of FTP and
/// `targetW` the same target in watts against the ride's effective FTP; a
/// free ride has no plan and an empty overview.
///
/// A ramp carries its endpoints next to the mean: `fromPermille`/`toPermille`
/// are the declared heights and `fromW`/`toW` the resolved, half-up rounded
/// endpoint watts the runtime writes at block start and block end. A steady
/// block has `from == to == height`/`targetW` (ADR-0008, issue #324).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct OverviewBlockDto {
    pub label: String,
    /// The segment kind word (`warmup`, `work`, `recovery`, `steady`, `cooldown`).
    pub kind: &'static str,
    pub duration_s: u32,
    /// The block's zone word, `z1` … `z7` (ANA-11).
    pub zone: &'static str,
    /// The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
    pub height_permille: u32,
    /// The target's start height as per-mille of the base FTP.
    pub from_permille: u32,
    /// The target's end height as per-mille of the base FTP.
    pub to_permille: u32,
    /// The block's target in watts against the ride's effective FTP; a ramp's
    /// target is the mean of its resolved endpoint watts.
    pub target_w: u16,
    /// The target's start in watts against the ride's effective FTP.
    pub from_w: u16,
    /// The target's end in watts against the ride's effective FTP.
    pub to_w: u16,
}

/// One sample of the live graph (LIVE-02, LIVE-03, LIVE-10): ride-relative
/// milliseconds and the two plotted channels. Cadence is a number in the live
/// stats strip, never a trace, so it is never part of this series; a metric
/// with no source at that moment is `null`, never a zero.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LiveSampleDto {
    /// Ride-clock time of the sample (the basis for freshness and gaps).
    pub t_ms: i64,
    /// Plan-clock time of the same sample (ISSUE-274): the core's plan clock
    /// at the moment the sample was recorded, `None` on a free ride. Every
    /// graph element plots this clock on a planned ride, so a skipped block
    /// (`Next`) moves trace, playhead, zone band and overview together.
    pub plan_t_ms: Option<i64>,
    pub power_w: Option<u16>,
    pub heart_rate_bpm: Option<u8>,
}

/// The live graph's sample series (LIVE-02, LIVE-03, LIVE-10): the core sends
/// every recorded sample carrying power and/or heart rate, stamped with the
/// plan clock (`planTMs`), so the screen plots the DTO instead of buffering
/// its own polls (a reload keeps the trace). The series is neither decimated
/// nor cut at the plan span: on a ride that continues past the plan end,
/// `planTMs` passes the plan's total and the graph's x axis grows with the
/// ridden time (ISSUE-332). A
/// metric with no source is `null` at that sample and a gap stays a hole,
/// never an interpolated value. A free ride (WKT-26, operator decision
/// 2026-12-20) draws the same series of the watts actually ridden, with no
/// plan band; it is filled from its own samples like a planned ride's.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LiveGraphDto {
    pub samples: Vec<LiveSampleDto>,
}

/// One Race Mode notice (NTC-01, NTC-02, NTC-04, §9.5).
///
/// `id` is stable and unique within the ride — a standing notice reopened by
/// a tap is a new occurrence with its own `id` and its own 8 s. `severity` is
/// `info`, `success`, `warning` or `danger`; `phase` is `warmup` or `work`,
/// frozen when the notice is raised; `tone` is true only for a warm-up notice
/// with audio enabled (NTC-03); `actionability` is `recoverable` (no action
/// group at all) or `actionable` (the slots `actions` carries: `pause` then
/// `sim` in ERG, `pause` alone in SIM — NTC-04, NFR-30); `raisedAtMs` and
/// `clearsAtMs` are ride-relative
/// milliseconds, `clearsAtMs = raisedAtMs + 8 000` fixed at raise time and
/// moved by no tap or dialog; `standing` says the condition still holds after
/// its announcement clears (the standing row, NTC-01); `state` is the §9.5
/// lifecycle word: `raised`, `escalated`, `acknowledged` or `resolved`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct NoticeDto {
    pub id: String,
    /// `info`, `success`, `warning` or `danger`.
    pub severity: &'static str,
    /// True only for a warm-up notice with audio enabled (NTC-03).
    pub tone: bool,
    /// `warmup` or `work`, frozen when the notice is raised.
    pub phase: &'static str,
    pub title: String,
    pub body: String,
    /// `recoverable` (no actions) or `actionable` (NTC-04, NFR-30).
    pub actionability: &'static str,
    /// The action slots the notice offers, in their fixed order, while it is
    /// actionable — `["pause", "sim"]` in ERG, `["pause"]` in SIM (NTC-04: a
    /// notice offers only actions that do something in the control mode; Sim
    /// in SIM would be the no-op) — else `null`.
    pub actions: Option<Vec<&'static str>>,
    /// Ride-relative milliseconds when the notice was raised.
    pub raised_at_ms: i64,
    /// Ride-relative milliseconds when the 8 s announcement ends.
    pub clears_at_ms: i64,
    /// The condition still holds: the standing row stays (NTC-01).
    pub standing: bool,
    /// `raised`, `escalated`, `acknowledged` or `resolved` (§9.5).
    pub state: &'static str,
}

/// One signal of a poll (WKT-21, NTC-03), consumed once per poll.
///
/// `id` is stable and unique within the ride (`<kind>-<counter>`), minted by
/// the core's signal tracker; the UI consumes each id once instead of deriving
/// an identity from the kind and block. `kind` is `countdownStart` (an interval
/// of 16 s or more about to end: four short beeps then the long boundary tone),
/// `shortCountdownStart` (an interval of 15 s or less: `bip, beeeep`),
/// `intervalBoundary` (the long beep exactly on the boundary), `workoutEnd`, or
/// `noticeTone` (a warm-up notice's tone, linked by `noticeId` — a `work`-phase
/// notice raises no tone signal). `blockIndex` is the block the signal belongs
/// to: the interval about to end for a countdown, the boundary's block for
/// `intervalBoundary`, the executing block for `noticeTone`, `null` for
/// `workoutEnd`. `noticeId` names the notice of a `noticeTone` and is `null`
/// for every other kind. `countdownMs` is the span from a countdown signal to
/// the interval boundary (4000 for `countdownStart`; the interval's full
/// duration for `shortCountdownStart`) and `null` for every other kind;
/// `beepIntervalMs` is the spacing between the four short beeps of a
/// `countdownStart` (1000) and `null` for every other kind. The UI therefore
/// owns neither the signal identity nor the 1 s beep spacing.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SignalDto {
    /// Stable and unique within the ride: `<kind>-<counter>`.
    pub id: String,
    /// `countdownStart`, `shortCountdownStart`, `intervalBoundary`, `workoutEnd` or `noticeTone`.
    pub kind: &'static str,
    /// The block the signal belongs to; `null` for `workoutEnd`.
    pub block_index: Option<usize>,
    /// The notice of a `noticeTone`; `null` for every other kind.
    pub notice_id: Option<String>,
    /// Milliseconds from a countdown signal to the boundary; `null` otherwise.
    pub countdown_ms: Option<u32>,
    /// Spacing of the four short beeps of a `countdownStart`; `null` otherwise.
    pub beep_interval_ms: Option<u32>,
}

impl From<&RideSignal> for SignalDto {
    fn from(signal: &RideSignal) -> Self {
        Self {
            id: signal.id.clone(),
            kind: signal.kind.as_str(),
            block_index: signal.block_index,
            notice_id: signal.notice_id.clone(),
            countdown_ms: signal.countdown_ms,
            beep_interval_ms: signal.beep_interval_ms,
        }
    }
}

/// The live read model while a session runs (LIVE-01, LIVE-04, LIVE-06,
/// LIVE-10, LIVE-11, LIVE-12, WKT-26): per-metric current value, resolved
/// source and age/stale flag; the current interval's averages; remaining
/// times; the target zone; the plan overview (with every block's target in
/// watts) and progress; the graph's bounded sample series; the free-ride
/// facts; the notices and the poll's signals.
///
/// A metric with no source is `null` in value, source and age and `stale` is
/// `false` — the screen shows `N.A.`, never a zero (LIVE-01, LIVE-06). The
/// `*Source` fields name the device the metric was resolved from (DEV-04);
/// the metric is the field they are named after. `*AgeMs` is the age of that
/// source's last sample at snapshot time (`null` with no source) and `*Stale`
/// is true once the age passed the staleness threshold (LIVE-06). `targetZone`
/// is the ANA-11 zone word of the current target (`z1` … `z7`, `null` on a
/// free ride or with no target); `toleranceW` is the ERG-02 tolerance band
/// half-width of that target in watts (`max(10 W, 5 % of target)`, the one
/// rule the D1 fault decision and the LIVE-01 gauge share, `null` on a free
/// ride or with no target); `progressPermille` runs 0…1000 through the
/// plan (0 on a free ride); `gearLevel` is the ride's SIM gear `0..=9`
/// while SIM is in force — on a planned ride and on a free ride alike
/// (the `RESISTANCE n / 9` stat, WKT-26, operator decision 2026-12-23;
/// planned rides included since issue 346) — and `null` otherwise: in ERG the
/// ride holds its ERG target (`SessionStateDto.targetW`) instead and the gear
/// stat is empty; `leadInRemainingMs` counts the 5 s resume
/// lead-in down to 0 (0 when no lead-in runs, LIVE-12); `blockRemainingMs` and
/// `workoutRemainingMs` are the plan's remaining times on the domain clock (0
/// on a free ride); `planElapsedMs` is the plan clock the ride has reached —
/// uncapped, so it passes the plan's total when the ride continues past the
/// plan end (ISSUE-332) and the live graph's x axis follows the ridden time
/// (`null` on a free ride).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LiveReadoutDto {
    pub power_w: Option<u16>,
    /// The resolved power source as `<device>:<metric>` (DEV-04, BE-16):
    /// the `SourceId::key()` of the device the priority resolved power from.
    pub power_source: Option<String>,
    /// Age of power's last sample at snapshot time.
    pub power_age_ms: Option<i64>,
    /// Power's source passed the staleness threshold (LIVE-06).
    pub power_stale: bool,
    pub cadence_rpm: Option<u8>,
    /// The resolved cadence source as `<device>:cadence` (DEV-04, BE-16).
    pub cadence_source: Option<String>,
    /// Age of cadence's last sample at snapshot time.
    pub cadence_age_ms: Option<i64>,
    /// Cadence's source passed the staleness threshold (LIVE-06).
    pub cadence_stale: bool,
    pub heart_rate_bpm: Option<u8>,
    /// The resolved heart-rate source as `<device>:hr` (DEV-04, BE-16).
    pub heart_rate_source: Option<String>,
    /// Age of heart rate's last sample at snapshot time.
    pub heart_rate_age_ms: Option<i64>,
    /// Heart rate's source passed the staleness threshold (LIVE-06).
    pub heart_rate_stale: bool,
    pub interval_avg: IntervalAvgDto,
    pub block_remaining_ms: i64,
    pub workout_remaining_ms: i64,
    /// The plan clock the ride has reached, uncapped by the plan length
    /// (ISSUE-332): it passes the plan's total when the ride continues past
    /// the plan end, so the live graph's x axis extends with the ridden time;
    /// `null` on a free ride.
    pub plan_elapsed_ms: Option<i64>,
    /// The current target's ANA-11 zone word, `z1` … `z7`; `null` on a free ride.
    pub target_zone: Option<&'static str>,
    /// The ERG tolerance band half-width in watts of the current target at
    /// the ride clock — for a ramp the momentary target, the same watts
    /// `SessionStateDto.targetW` carries: `max(10 W, 5 % of target)`, whole
    /// watts, rounded half-up (ERG-02, §9.3; LIVE-01). The D1 fault rule and
    /// the gauge's middle third read this one figure, so the gauge never
    /// computes the tolerance itself; `null` on a free ride or with no target.
    pub tolerance_w: Option<u16>,
    pub overview: Vec<OverviewBlockDto>,
    /// The graph's bounded series (LIVE-02, LIVE-10): actual power and heart
    /// rate; a free ride draws the watts actually ridden with no plan band.
    pub graph: LiveGraphDto,
    /// Progress through the plan, 0 … 1000 per-mille (0 on a free ride).
    pub progress_permille: u32,
    /// A session with no plan (WKT-26).
    pub free_ride: bool,
    /// The ride's SIM gear `0..=9` while SIM is in force (WKT-26, operator
    /// decision 2026-12-23; a planned ride too since issue 346): gear 0 = no
    /// resistance, gear 9 the highest step; `null` in ERG (the ERG target
    /// takes that place) and with no ride.
    pub gear_level: Option<u8>,
    /// The 5 s resume lead-in still running, 0 when none is (LIVE-12).
    pub lead_in_remaining_ms: i64,
    /// Which power the ERG loop regulates on, as `<device>:power` (DEV-04,
    /// BE-16): the control device's own power measurement. With no Power
    /// Match the displayed `powerSource` may differ; the screen states this
    /// one so the rider knows the trainer regulates on its own power. `null`
    /// when no control device with a power measurement is ready.
    pub erg_regulates_on: Option<String>,
    pub notices: Vec<NoticeDto>,
    pub signals: Vec<SignalDto>,
}

/// The live read model of a running session as the UI contract carries it
/// (RC-02, LIVE-01, LIVE-06, LIVE-10, LIVE-11, LIVE-12): BE-04's
/// [`LiveReadout`] mapped one-to-one.
///
/// A metric without a sample stays `null` in value, source and age with
/// `stale` false — never a zero; a stale metric keeps its last value and its
/// age. `notices` is BE-11's notice record mapped one-to-one, and `signals`
/// are the signals raised on the snapshot's poll.
pub fn live_readout_dto(live: &LiveReadout) -> LiveReadoutDto {
    fn resolved_source(
        device: &Option<sb_domain::DeviceId>,
        metric: sb_domain::Metric,
    ) -> Option<String> {
        device
            .as_ref()
            .map(|id| sb_domain::SourceId::new(id.clone(), metric).key())
    }
    LiveReadoutDto {
        power_w: live.power.value.map(|watts| watts.value()),
        power_source: resolved_source(&live.power.source, sb_domain::Metric::Power),
        power_age_ms: live.power.age_ms,
        power_stale: live.power.stale,
        cadence_rpm: live.cadence.value,
        cadence_source: resolved_source(&live.cadence.source, sb_domain::Metric::Cadence),
        cadence_age_ms: live.cadence.age_ms,
        cadence_stale: live.cadence.stale,
        heart_rate_bpm: live.heart_rate.value,
        heart_rate_source: resolved_source(&live.heart_rate.source, sb_domain::Metric::HeartRate),
        heart_rate_age_ms: live.heart_rate.age_ms,
        heart_rate_stale: live.heart_rate.stale,
        interval_avg: IntervalAvgDto {
            power_w: live.interval_avg.power_w.map(|watts| watts.value()),
            heart_rate_bpm: live.interval_avg.heart_rate_bpm,
            cadence_rpm: live.interval_avg.cadence_rpm,
        },
        block_remaining_ms: live.block_remaining_ms,
        workout_remaining_ms: live.workout_remaining_ms,
        plan_elapsed_ms: live.plan_elapsed_ms,
        target_zone: live.target_zone.map(Zone::word),
        tolerance_w: live.tolerance_w.map(|watts| watts.value()),
        overview: live
            .overview
            .iter()
            .map(|block| OverviewBlockDto {
                label: block.label.clone(),
                kind: block.kind,
                duration_s: block.duration_s,
                zone: block.zone.word(),
                height_permille: block.height_permille,
                from_permille: block.from_permille,
                to_permille: block.to_permille,
                target_w: block.target_w.value(),
                from_w: block.from_w.value(),
                to_w: block.to_w.value(),
            })
            .collect(),
        graph: LiveGraphDto {
            samples: live
                .graph
                .iter()
                .map(|sample| LiveSampleDto {
                    t_ms: sample.t_ms,
                    plan_t_ms: sample.plan_t_ms,
                    power_w: sample.power_w.map(|watts| watts.value()),
                    heart_rate_bpm: sample.heart_rate_bpm,
                })
                .collect(),
        },
        progress_permille: live.progress_permille,
        free_ride: live.free_ride,
        gear_level: live.gear_level,
        lead_in_remaining_ms: live.lead_in_remaining_ms,
        erg_regulates_on: resolved_source(&live.erg_regulates_on, sb_domain::Metric::Power),
        notices: live.notices.iter().map(notice_view_dto).collect(),
        signals: live.signals.iter().map(SignalDto::from).collect(),
    }
}

/// One notice of the live read model mapped onto the RC-02 contract (BE-11):
/// the record's frozen fields, the action slots the notice offers in the
/// control mode while actionable (`pause`, `sim` in ERG; `pause` in SIM) and
/// the body copy the core wrote (§9.5, NTC-01, NTC-04, NFR-30).
pub fn notice_view_dto(view: &sb_app::NoticeView) -> NoticeDto {
    let notice = &view.notice;
    NoticeDto {
        id: notice.id.clone(),
        severity: notice.severity.word(),
        tone: notice.tone,
        phase: notice.phase.word(),
        title: view.title.clone(),
        body: view.body.clone(),
        actionability: notice.actionability.word(),
        actions: notice
            .action_slots()
            .map(|slots| slots.iter().map(|action| action.word()).collect()),
        raised_at_ms: notice.raised_at.as_millis(),
        clears_at_ms: notice.expires_at.as_millis(),
        standing: notice.is_standing(),
        state: notice.state.word(),
    }
}

/// Everything the live/workout screen needs from the flow, in any of the
/// three states `idle`, `selected`, `running` (PLT-15, WKT-19, LIVE-12).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SessionStateDto {
    pub state: &'static str,
    pub workout_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub plan: Option<PlanDto>,
    pub repeat: Option<RepeatControlDto>,
    pub ride_id: Option<String>,
    pub elapsed_ms: i64,
    pub paused: bool,
    pub in_lead_in: bool,
    pub block_index: Option<usize>,
    pub block_count: usize,
    /// The current block's full target; while paused, the value resume writes.
    /// A ramp's target is the momentary value at the ride clock — the start
    /// endpoint before its first tick (and on a selected but unstarted plan),
    /// the end endpoint at the block end. On a free ride (WKT-26, operator
    /// decision 2026-12-20) this is the manual ERG watt target while ERG is
    /// in force — and stays as the SIM reference after a switch back — `null`
    /// in the initial SIM ride.
    pub target_w: Option<u16>,
    /// The value last written to the trainer (20 % of the target while paused).
    pub written_target_w: Option<u16>,
    pub setpoint: &'static str,
    pub enforcing: bool,
    /// The control mode in force on the ride: `erg` or `sim` (WKT-18, §8.8); in
    /// SIM the target is a reference and no setpoint is written. A free ride
    /// switches between SIM (manual resistance) and ERG (manual watt target).
    pub control_mode: &'static str,
    pub samples: usize,
    pub ftp_w: u16,
    pub start_scale_percent: u16,
    pub scale_percent: u16,
    pub effective_ftp_w: u16,
    pub can_scale_up: bool,
    pub can_scale_down: bool,
    /// The free-ride target stepper's bounds and step in watts (WKT-26,
    /// operator decision 2026-12-20): the core's [`sb_domain::FreeTarget`]
    /// bounds, sent so the UI does no bound arithmetic of its own. Present for
    /// planned rides too — the values are the domain's fixed limits.
    pub free_target_min_w: u16,
    pub free_target_max_w: u16,
    pub free_target_step_w: u16,
    /// The live readout while a session runs (LIVE-01, LIVE-06); `null`
    /// before GO. BE-04's live read model fills it.
    pub live: Option<LiveReadoutDto>,
    /// The devices the registry holds and their DEV-05 state, one line each
    /// (BE-15): empty while no device is connected — a ride may start that
    /// way and still records.
    pub devices: Vec<DeviceLineDto>,
}

// --- Short-ride end decision (SYNC-18) --------------------------------------

/// What the explicit `End workout` action answers (SYNC-18, operator decision
/// 2026-12-29): the core decides from the ride's wall clock whether the
/// athlete first chooses `discard` or `save`, or the ride finishes straight
/// away. The UI renders the dialog and sends the chosen action, never a
/// duration.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum EndWorkoutDto {
    /// The ride reached five minutes of wall clock (or no decision is due):
    /// today's finish path finalised it once (DATA-02) and the summary is the
    /// answer.
    Finished { summary: Box<SummaryDto> },
    /// The ride is strictly under five minutes of wall clock, pauses
    /// included: nothing is finalised yet — the athlete answers
    /// `resolve_end_decision` with `discard` or `save`.
    DecisionRequired,
}

/// The athlete's answer to the SYNC-18 end dialog: `discard` drops the ride
/// with no trace, `save` finalises it like any other ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum EndDecisionDto {
    /// Drop the ride at once: not finalised, not stored, no history entry, no
    /// sync queue or audit row, no tombstone.
    Discard,
    /// Finalise the ride once (DATA-02), enqueue it per SYNC-16 and open the
    /// summary — today's finish path.
    Save,
}

/// The answer to the athlete's end decision (SYNC-18).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "outcome", rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum EndDecisionAnswerDto {
    /// `save`: the ride was finalised once (DATA-02) and enqueued for every
    /// destination whose `ride upload` switch is on (SYNC-16); the summary is
    /// the answer.
    Saved { summary: Box<SummaryDto> },
    /// `discard`: the ride left no trace and the session is back at `Idle`
    /// with no `last_finished` ride (`session` is that idle snapshot).
    Discarded { session: Box<SessionStateDto> },
}

// --- Post-ride summary: stats, zones, intervals, graph, devices, sync (RC-03) --

/// One zone of the ride's zone distribution (WKT-23, ANA-11): the whole
/// ride's time in one of the seven fixed zones, with the share the stacked
/// bar and the `zone · time · share` table print and the per-zone mean power
/// and heart rate the laptop L04 five-column zone table prints.
///
/// The two averages are means over the ride's own samples taken inside this
/// zone (BE-05): a source the ride was missing leaves its average `null`
/// (`N.A.`), never 0, and a zone the ride never entered has no samples and
/// is `null` on both even when the ride had power and a strap.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ZoneShareDto {
    /// The zone word `z1` … `z7` (ANA-11).
    pub zone: &'static str,
    /// The zone name of style guide §13 (`Active recovery` … `Neuromuscular`).
    pub name: String,
    /// The whole ride's time in this zone, seconds (warm-up and cool-down included).
    pub seconds: u32,
    /// Share of the ride's zoned time, per-mille 0 … 1000.
    pub share_permille: u32,
    /// The zone's mean power in watts; `null` with no power source or an unentered zone (`N.A.`).
    pub avg_power_w: Option<u16>,
    /// The zone's mean heart rate in bpm; `null` with no heart-rate source or an unentered zone (`N.A.`).
    pub avg_heart_rate_bpm: Option<u16>,
}

/// The Sweet Spot "of which" line (WKT-23, ANA-11): the 88–94 % FTP band
/// inside Z3/Z4, reported under the zone table and never as an eighth
/// segment.
///
/// `null` when the ride has no power data to zone (the same absence that
/// leaves the power stats `null`); `{ seconds: 0, sharePermille: 0 }` when
/// the ride was zoned and never entered the band.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SweetSpotDto {
    /// The ride's time in the 88–94 % FTP band, seconds.
    pub seconds: u32,
    /// Share of the ride's zoned time, per-mille 0 … 1000.
    pub share_permille: u32,
}

/// One row of the summary's interval table (WKT-23): Block, duration,
/// target W, average W, average cadence and average HR — no deviation
/// column (the deviation is a live gauge signal, never a summary statistic).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SummaryIntervalDto {
    pub index: usize,
    pub label: String,
    pub duration_s: u32,
    /// The block's target as ridden, watts; a ramp's target is the mean of its endpoints.
    pub target_w: u16,
    /// The interval's average power; `null` with no power source (`N.A.`).
    pub avg_power_w: Option<u16>,
    /// The interval's average cadence; `null` with no cadence source (`N.A.`).
    pub avg_cadence_rpm: Option<u8>,
    /// The interval's average heart rate; `null` with no heart-rate source (`N.A.`).
    pub avg_heart_rate_bpm: Option<u8>,
}

/// One point of the summary's ride graph (WKT-23, Q25 = a). `tMs` is
/// ride-relative milliseconds, as the samples were recorded; the core has
/// already decimated the series to ≤ 1200 min/max points.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct GraphPointDto {
    pub t_ms: i64,
    pub power_w: Option<u16>,
    pub heart_rate_bpm: Option<u8>,
}

/// The ride's power and heart-rate traces at min/max compression and the
/// axis ranges the graph prints (WKT-23, UI-16): two channels and no third —
/// cadence is a number, never a trace (LIVE-10).
///
/// A channel the ride had no source for is `null` throughout (points and
/// min/max alike): the screen draws the other trace only and never axes over
/// a fabricated zero. `minPowerW` is the observed minimum, not a forced 0 —
/// the power axis itself starts at 0 W (UI-16).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RideGraphDto {
    pub points: Vec<GraphPointDto>,
    /// The lowest power the ride observed; `null` with no power source.
    pub min_power_w: Option<u16>,
    /// The highest power the ride observed; `null` with no power source.
    pub max_power_w: Option<u16>,
    /// The lowest heart rate the ride observed; `null` with no heart-rate source.
    pub min_heart_rate_bpm: Option<u8>,
    /// The highest heart rate the ride observed; `null` with no heart-rate source.
    pub max_heart_rate_bpm: Option<u8>,
}

/// One point of the ride's power curve (DATA-15, issue 551): the best average
/// power the ride sustained over a standard duration.
///
/// `durationS` is the effort's duration in **seconds** — one of 1 s, 5 s,
/// 10 s, 20 s, 30 s, 1 min, 2, 5, 10, 20, 30, 45, 60 min; `bestPowerW` is the
/// best average power in **watts** over a gap-free window of that duration
/// in the ride's stored power samples (the half-up mean over the window,
/// never a held value across a sample gap).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PowerCurvePointDto {
    /// The effort's duration, seconds.
    pub duration_s: u32,
    /// The best average power over that duration, watts.
    pub best_power_w: u16,
}

/// One destination's sync state on the summary (WKT-23, SYNC-07; Operator
/// finding V17-5, 2026-12-25): `state` is the destination's word for this
/// ride — the destination-level `notConfigured` while the destination is
/// really unconfigured (RC-11, SYNC-07: a destination that was never
/// configured shows as not configured, never as an error), and once the
/// destination is configured the ride's own word `localOnly`, `pending`,
/// `synced`, `conflict` or `failed`, derived by the core exactly as the
/// History row derives it (`sb_app::ride_summary_sync_state`, the same
/// derivation as [`HistoryRideDto::sync_state`], so the two views never
/// disagree about the same ride). `nextAttemptAtEpochMs` is the core's
/// computed instant of the next attempt (D-V4-10, ADR-0006), never arithmetic
/// the screen does itself.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncStateDto {
    /// The sync destination the row names (SYNC-07).
    pub destination: String,
    /// The destination's state word for the ride (SYNC-07, D-V4-9): the
    /// destination-level `notConfigured` only while the destination is
    /// unconfigured, else the ride's own word `localOnly`, `pending`,
    /// `synced`, `conflict` or `failed` — never a ride word while the
    /// destination has no key saved.
    pub state: &'static str,
    /// The core's computed instant of the next attempt, epoch milliseconds
    /// (D-V4-10, ADR-0006); `null` when nothing waits or no attempt is
    /// scheduled. The screen prints it and does no arithmetic (D-V4-16).
    pub next_attempt_at_epoch_ms: Option<i64>,
}

// --- Sync switch and ride-upload contract (RC-10: SYNC-16, SYNC-01) ---------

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

/// One field of a destination's field mapping (UI-48, SYNC-12; BE-81,
/// `DSN-07 · Field mapping — Strava — phone`): the field word
/// (`name`, `description`, `privacy` or `sportType`), the source value the
/// core writes to it (`Ride title`, `Ride notes`, `Private`, `Ride`) and the
/// opt-out — `enabled: false` is the opt-out and means the field is absent
/// from the upload request, never sent empty.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct FieldMappingFieldDto {
    /// The field word: `name`, `description`, `privacy` or `sportType`.
    pub field: &'static str,
    /// The source value written to the destination field when it is on.
    pub source: String,
    /// Whether the field is sent; `false` = opted out.
    pub enabled: bool,
}

/// The answer of `set_field_mapping { destination, field, enabled }` and the
/// `fieldMapping` of [`SyncStatusDto`] (UI-48, SYNC-12; BE-81): one
/// destination's field mapping — the four fields in the DSN-07 frame's order
/// (Name, Description, Privacy, Sport type), each with its source value and
/// its opt-out, and the count the entry row prints (`3 of 4`).
///
/// The drawn defaults: Name `Ride title` on, Description `Ride notes` **off**
/// (the opt-out), Privacy `Private` on, Sport type `Ride` on — three of four.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct FieldMappingDto {
    /// The destination word: `strava` (the mapped outbound destination of the
    /// DSN-07 field-mapping sheet) or `intervals`.
    pub destination: &'static str,
    /// The four fields in the fixed order `name`, `description`, `privacy`,
    /// `sportType`.
    pub fields: Vec<FieldMappingFieldDto>,
    /// How many of the four fields are on — the `3` of `3 of 4`, counted by
    /// the core (D-V4-16).
    pub enabled_count: u32,
    /// How many fields the mapping carries — the `4` of `3 of 4`.
    pub field_count: u32,
}

/// One athlete-value record on the contract (UI-49, SYNC-15; BE-84): the FTP
/// the app holds with the source and instant the athlete record names — the
/// `local` value the athlete confirmed, or the `intervals` proposal they
/// accepted.
///
/// `source` is the contract's lower-case literal of
/// `sb_domain::AthleteValueSource` (`local` or `intervals`; the 200 W default
/// has no record and reads `null` on [`AthleteValuesDto::record`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteValueRecordDto {
    /// The destination the record belongs to.
    pub destination: &'static str,
    /// The FTP the record holds, in whole watts.
    pub ftp_w: u16,
    /// Where the value came from: `local` or `intervals`.
    pub source: &'static str,
    /// When the value was recorded, epoch milliseconds (the confirmed write's
    /// instant, or the proposal's fetch instant on an accepted proposal).
    pub at_epoch_ms: i64,
}

/// One remote athlete value on the table as a proposal (UI-49, SYNC-15,
/// NFR-45; BE-84): the value the destination holds, its source, when it was
/// fetched and the local FTP it was compared against — **never a write**. The
/// value only becomes the stored FTP when the athlete accepts it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteValueProposalDto {
    /// The destination the proposal was read from: `intervals`.
    pub destination: &'static str,
    /// The remote FTP in whole watts — the proposed value.
    pub value_w: u16,
    /// Where the value came from: `intervals`.
    pub source: &'static str,
    /// When the value was fetched, epoch milliseconds (the run's instant).
    pub fetched_at_epoch_ms: i64,
    /// The local FTP the remote value was compared against, in whole watts.
    pub current_local_w: u16,
    /// The destination's own `updated` instant of its value, epoch
    /// milliseconds; `null` when the destination exposes none.
    pub remote_updated_at_epoch_ms: Option<i64>,
}

/// The athlete-value conflict statement on the contract (UI-49, SYNC-15,
/// NFR-45; BE-84): both values with their timestamps, which one is newer and
/// which one would win — the local value always stands until the athlete
/// accepts the proposal (0 silent overwrites).
///
/// `newer` is the contract's literal `local`, `remote`, `same` or `unknown`;
/// `winner` is `local` or `remote` (the comparison answers `local` only until
/// the athlete confirms).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteValueConflictDto {
    /// The stored local FTP, in whole watts.
    pub local_ftp_w: u16,
    /// Where the stored local value came from: `default`, `local` or
    /// `intervals`.
    pub local_source: &'static str,
    /// When the stored local value was recorded, epoch milliseconds; `null`
    /// while the store still holds the 200 W default.
    pub local_at_epoch_ms: Option<i64>,
    /// The remote FTP, in whole watts.
    pub remote_ftp_w: u16,
    /// The remote value's own timestamp, epoch milliseconds; `null` when the
    /// destination exposes none.
    pub remote_at_epoch_ms: Option<i64>,
    /// Which timestamp is the later one: `local`, `remote`, `same` or
    /// `unknown`.
    pub newer: &'static str,
    /// Which value would win: `local` (the stored value) — `remote` only after
    /// the athlete accepted the proposal.
    pub winner: &'static str,
}

/// The athlete-value read of the intervals destination (UI-49, SYNC-15;
/// BE-84) — the `athleteValues` record of [`SyncStatusDto`] and the answer of
/// `set_athlete_value_direction`, `accept_athlete_value_proposal` and
/// `decline_athlete_value_proposal`: the stored direction, whether the
/// destination's `metadata` switch is on, the stored FTP, the athlete record,
/// the proposal on the table and the conflict statement.
///
/// Nothing here carries a credential. `direction` is the contract's lower-case
/// word `off`, `download` (`intervals → local`, the default when enabled) or
/// `twoWay`; `proposal` and `conflict` are `null` when nothing is on the table.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteValuesDto {
    /// The destination the state belongs to: `intervals`.
    pub destination: &'static str,
    /// The stored direction word: `off`, `download` or `twoWay`.
    pub direction: &'static str,
    /// Whether the destination's `metadata` switch is on — the gate of the
    /// athlete-value path (D-V4-8, SYNC-16).
    pub switch_on: bool,
    /// The FTP the athlete settings hold, in whole watts.
    pub local_ftp_w: u16,
    /// The athlete record — the source and time of the value the app holds;
    /// `null` while the store still holds the 200 W default.
    pub record: Option<AthleteValueRecordDto>,
    /// The proposal the athlete may accept; `null` when none is on the table
    /// (a declined proposal is never offered again).
    pub proposal: Option<AthleteValueProposalDto>,
    /// Both values with their timestamps and which one would win; `null` when
    /// the remote value equals the stored one (or nothing is proposed).
    pub conflict: Option<AthleteValueConflictDto>,
}

/// The answer of `sync_athlete_values {}` (UI-49, SYNC-15; BE-84): what the
/// athlete-value run did — its outcome word and redacted reason — and the
/// state read right after it. The stored FTP is unchanged by the run; a remote
/// value arrives as a proposal in `values`.
///
/// `outcome` is `sb_app::ValueSyncOutcome::word()`: `off`, `switchOff`,
/// `noCredential`, `credentialRejected`, `unchanged`, `proposed`,
/// `declinedBefore`, `pushed`, `pushFailed`, `alreadyPushed`, `noRemoteValue`,
/// `outOfRange`, `authRejected` or `failed`. `errorText` never carries a key.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteValueRunDto {
    /// What the run did (the `ValueSyncOutcome` word).
    pub outcome: &'static str,
    /// The redacted reason line of a refusal or failure, if any; never a key.
    pub error_text: Option<String>,
    /// The athlete-value state read right after the run.
    pub values: AthleteValuesDto,
}

/// The Garmin Connect destination's record on the sync screen (UI-49, SYNC-10;
/// BE-83) — the `garminImport` record of [`SyncStatusDto`]: the pull-only
/// destination's state word, the instant of its last import run and that run's
/// counts, read from the stored Garmin credential record and the append-only
/// import audit log.
///
/// The destination word is `garmin`; the tile's identity line (`Pull-only ·
/// JSON, FIT`) is copy, not data. `state` is a D-V4-9 destination word:
/// `notConfigured`, `synced` or `failed`. `lastRunAtEpochMs` and the four
/// counts are `null`/`0` before the first run.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct GarminImportDto {
    /// The destination word: `garmin`.
    pub destination: &'static str,
    /// The destination-level state word (D-V4-9): `notConfigured`, `synced` or
    /// `failed`.
    pub state: &'static str,
    /// The instant of the newest import audit row — the last run — epoch
    /// milliseconds; `null` before the first run.
    pub last_run_at_epoch_ms: Option<i64>,
    /// How many activities the last run imported as rides.
    pub imported_count: u32,
    /// How many the last run found already held locally.
    pub duplicate_count: u32,
    /// How many activities the last run could not read.
    pub unparsable_count: u32,
    /// How many activity fetches the last run failed.
    pub failed_count: u32,
    /// The Garmin destination's own credential record — state, `saved` and
    /// `lastFour` only, never the key.
    pub credential: SyncCredentialDto,
}

/// One destination row of the sync screen's destination list (UI-48, SYNC-11,
/// SYNC-12; DSN-07 2026-12-12 `DESTINATIONS`): the destination word, its
/// aggregate state word, the last successful upload instant of that
/// destination, how many rides wait and the newest uploaded ride's identity
/// facts — the remote id the destination recorded (Strava: the upload id) and
/// the ride it belongs to (`upload 2847193642 · ride 8f3c2a1b`).
///
/// `state` is the destination-level word of D-V4-9; `remoteId` and `rideId`
/// are `null` before the first upload of that destination.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncDestinationRowDto {
    /// The destination word: `intervals` or `strava`.
    pub destination: &'static str,
    /// The destination-level state word (D-V4-9): `notConfigured`, `queued`,
    /// `uploading`, `synced`, `conflict` or `failed`.
    pub state: &'static str,
    /// The newest successful upload instant of this destination, epoch
    /// milliseconds; `null` before its first upload.
    pub last_synced_at_epoch_ms: Option<i64>,
    /// How many rides wait in this destination's queue.
    pub queued_count: u32,
    /// The newest uploaded ride's remote id at the destination (Strava: the
    /// upload id, BE-80); `null` before its first upload.
    pub remote_id: Option<String>,
    /// The ride that remote id belongs to; `null` before its first upload.
    pub ride_id: Option<String>,
    /// This destination's own credential record — state, `saved` and
    /// `lastFour` only, never the key.
    pub credential: SyncCredentialDto,
}

/// One row of the destination's sync queue (`SyncStatusDto.queue`, RC-11,
/// SYNC-02, SYNC-07): the work waiting for one ride at one destination.
///
/// `state` is one of the destination-level words of D-V4-9 — `queued`,
/// `uploading`, `synced`, `conflict` or `failed`; `notConfigured` never names
/// a queue row (a row exists only once the destination is configured), and
/// the ride's own word of [`HistoryRideDto::sync_state`] is never used here.
/// `nextAttemptAtEpochMs` is the core's computed instant (D-V4-10, ADR-0006)
/// and `attempts` its count so far; the screen prints both and does no
/// arithmetic itself (D-V4-16). `errorText` never carries a credential value
/// or the `Authorization` header (D-V4-12).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncQueueRowDto {
    /// The queued ride's id (UI-37, UI-38 open the ride or its repair sheet
    /// from it).
    pub ride_id: String,
    /// The ride's own start, epoch milliseconds (UI-37's row date).
    pub started_at_epoch_ms: i64,
    /// The executed plan's workout name; `null` on a plan-less or free ride
    /// (UI-37 prints `—`).
    pub workout_name: Option<String>,
    /// The destination word: `intervals` (D-V4-2).
    pub destination: &'static str,
    /// The destination-level state word (D-V4-9): `queued`, `uploading`,
    /// `synced`, `conflict` or `failed`.
    pub state: &'static str,
    /// How many attempts this row has had so far (UI-38 `attempts 4 of 5`).
    pub attempts: u32,
    /// The core's computed instant of the next attempt, epoch milliseconds
    /// (D-V4-10, ADR-0006); `null` when no automatic attempt is scheduled
    /// (a permanent failure or an auth stop) — UI-37's `next attempt HH:MM`.
    pub next_attempt_at_epoch_ms: Option<i64>,
    /// The HTTP status of the last attempt, when one reached the server
    /// (UI-38 `HTTP 429`); `null` before any request or when unreachable.
    pub http_status: Option<u16>,
    /// The redacted last error line, if any (UI-38); never the key.
    pub error_text: Option<String>,
}

/// The answer of `sync_status {}`, `sync_now {}`, `set_credential { apiKey }`,
/// `repair_ride { rideId }`, `disconnect {}` and a successful
/// `resolve_conflict` (RC-11, SYNC-07, SYNC-09, SYNC-16, Q42 = a): one
/// destination's aggregate state, counts, credential record, four switches and
/// the queue rows in the core's order.
///
/// The credential is the record only — [`SyncCredentialDto`] carries `saved`,
/// `lastFour` and `state`, never the key (D-V4-12). `state` is the
/// destination-level word of D-V4-9, `queuedCount`/`conflictCount` are the
/// counts UI-37 and UI-41 print, and `nextAttemptAtEpochMs` is the earliest
/// wait across the queue, computed by the core (ADR-0006).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncStatusDto {
    /// The destination word: `intervals`.
    pub destination: &'static str,
    /// The destination-level state word (D-V4-9): `notConfigured`, `queued`,
    /// `uploading`, `synced`, `conflict` or `failed`.
    pub state: &'static str,
    /// Wall-clock instant of the last successful upload, epoch milliseconds;
    /// `null` before the first one — UI-37's `synced <time>` line.
    pub last_synced_at_epoch_ms: Option<i64>,
    /// How many rides wait in the queue (UI-37, UI-41's unsynced count).
    pub queued_count: u32,
    /// How many rides are in conflict (UI-37's state line).
    pub conflict_count: u32,
    /// The earliest next attempt across the queue, epoch milliseconds,
    /// computed by the core (ADR-0006); `null` when nothing is scheduled.
    pub next_attempt_at_epoch_ms: Option<i64>,
    /// The credential record — `saved`/`lastFour`/`state` only, never the key.
    pub credential: SyncCredentialDto,
    /// The destination's four switches in the fixed order of RC-10.
    pub switches: SyncSwitchesDto,
    /// The queue rows, one per waiting (ride, destination).
    pub queue: Vec<SyncQueueRowDto>,
    /// The destination list of the sync screen (UI-48, SYNC-11, SYNC-12):
    /// every outbound destination in the contract's order — Intervals.icu
    /// first, then Strava — each with its own state word, upload instant,
    /// queue count and newest uploaded ride.
    pub destinations: Vec<SyncDestinationRowDto>,
    /// The Strava destination's field mapping (UI-48, SYNC-12; BE-81) — the
    /// four fields and the `3 of 4` count of the screen's `Field mapping ·
    /// Strava · 3 of 4` entry row and its sheet. `null` when the read carries
    /// no mapping (the diagnostics summary of a destination is the RC-11
    /// status only).
    pub field_mapping: Option<FieldMappingDto>,
    /// The ATHLETE VALUES read of the intervals destination (UI-49, SYNC-15;
    /// BE-84): the direction (`off` / `download` / `twoWay`), the athlete
    /// record, the proposal on the table and the conflict statement. `null`
    /// when the read carries no athlete-value record (the diagnostics summary
    /// carries the RC-11 status only).
    pub athlete_values: Option<AthleteValuesDto>,
    /// The Garmin Connect destination's record (UI-49, SYNC-10; BE-83): its
    /// state word, the last import run and that run's counts — the pull-only
    /// destination tile and its queue row. `null` when the read carries no
    /// Garmin record (the diagnostics summary).
    pub garmin_import: Option<GarminImportDto>,
}

/// The answer of `probe_credential {}` (Operator finding V17-3, 2026-12-25):
/// the connection attempt the sync screen makes right after a key is saved.
///
/// `status` is the freshly read status after the probe — a 401/403 has marked
/// the credential `rejected`, so the existing rejected state stands. `outcome`
/// is the probe's contract word `accepted`, `rejected` or `failed`;
/// `httpStatus` is the status of the answer when one reached the server
/// (`null` on a transport failure) and `errorText` the redacted reason of a
/// refusal or failure — never a key or an `Authorization` value (D-V4-12).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncProbeDto {
    /// The sync status read right after the probe.
    pub status: SyncStatusDto,
    /// The probe outcome word: `accepted`, `rejected` or `failed`.
    pub outcome: &'static str,
    /// The HTTP status of the answer; `null` when no HTTP answer arrived.
    pub http_status: Option<u16>,
    /// The redacted reason line of a refusal or failure, if any.
    pub error_text: Option<String>,
}

/// The credential record of one destination (RC-11, SYNC-09, D-V4-12): what
/// the UI prints as `•••• 7f2a` from `lastFour`, never the key itself.
///
/// `state` is the contract's lower-case literal: `none` (no credential
/// saved), `saved` or `rejected` (the destination stopped on a 401/403 until
/// the key is replaced). `lastFour` is `null` while `state` is `none`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncCredentialDto {
    /// Whether a credential record is stored for the destination
    /// (`state != none`).
    pub saved: bool,
    /// The last four characters of the stored key, or `null` when none is
    /// saved; never the key.
    pub last_four: Option<String>,
    /// The credential state word: `none`, `saved` or `rejected` (SYNC-09).
    pub state: &'static str,
}

/// One row of the append-only sync audit log (`sync_audit { rideId }`,
/// RC-11, SYNC-07, SYNC-09): timestamp, destination, category, event,
/// outcome, HTTP status, redacted error text and the actor — manual repair
/// is a distinct actor (`manual` vs `automatic`).
///
/// `category` and `event` are the core's own words (for example
/// `rideUpload` and `upload`); `outcome` names what happened (`uploaded`,
/// `alreadySynced`, `authRejected`, `rateLimited`, `failed`, `repaired`,
/// `resolved`, …). `errorText` never carries the key or an `Authorization`
/// header (D-V4-12).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncAuditEntryDto {
    /// When the attempt was recorded, epoch milliseconds (UI-40 audit row).
    pub at_epoch_ms: i64,
    /// The destination word: `intervals`.
    pub destination: &'static str,
    /// The category word the row belongs to (e.g. `rideUpload`).
    pub category: String,
    /// The event word (e.g. `upload`, `repair`, `resolve`).
    pub event: String,
    /// What happened (e.g. `uploaded`, `alreadySynced`, `authRejected`,
    /// `rateLimited`, `repaired`, `resolved`).
    pub outcome: String,
    /// The HTTP status of the attempt when one reached the server, else
    /// `null`.
    pub http_status: Option<u16>,
    /// The redacted error line, if any; never the key.
    pub error_text: Option<String>,
    /// The actor word: `automatic` or `manual` (SYNC-07's distinct manual
    /// repair).
    pub actor: &'static str,
}

/// The answer of `sync_audit { rideId }` (RC-11, SYNC-07): the audit rows
/// (all of them, or only one ride's when `rideId` is given) and how many
/// rows the log holds in total — UI-40's `412 entries over 7 days`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncAuditDto {
    /// The rows in the log's order; empty when nothing has been recorded.
    pub entries: Vec<SyncAuditEntryDto>,
    /// How many rows the log holds in total (across every ride) — the
    /// audit screen's count.
    pub total_count: u32,
}

/// One differing field of a sync conflict (RC-11, SYNC-05, UI-40): the
/// field name and the local and remote values, both rendered as the screen
/// prints them — never an overwrite of the local record.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ConflictFieldDto {
    /// The differing field's name (e.g. `name`, `startTime`).
    pub field: String,
    /// The local value as the sheet prints it.
    pub local_value: String,
    /// The remote value as the sheet prints it.
    pub remote_value: String,
}

/// The answer of `sync_conflict { rideId }` (RC-11, SYNC-05, UI-40): why the
/// ride is in conflict and which fields differ.
///
/// `reason` is the contract's lower-case literal: `remoteEdited` (the remote
/// copy changed) or `remoteMissing` (the remote activity is gone; `fields`
/// is then empty and only `repair` re-uploads). `fields` is insert-only
/// evidence of the difference (D-V4-11) and names `field`, `localValue` and
/// `remoteValue`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncConflictDto {
    /// The conflicted ride's id.
    pub ride_id: String,
    /// The destination word: `intervals`.
    pub destination: &'static str,
    /// The conflict reason word: `remoteEdited` or `remoteMissing`.
    pub reason: &'static str,
    /// The differing fields (`remoteEdited`); empty for `remoteMissing`.
    pub fields: Vec<ConflictFieldDto>,
    /// When the conflict was detected, epoch milliseconds.
    pub detected_at_epoch_ms: i64,
}

/// The input of `set_credential { apiKey }` (RC-11, SYNC-09): the API key
/// the athlete typed, **input only** — the answer is [`SyncStatusDto`],
/// which carries the credential record (`saved`, `lastFour`, `state`) and
/// never this key.
///
/// The key must never reach a log or a failure message: `Debug` prints the
/// redacted form only (D-V4-12). Rotation is the same command (SYNC-09:
/// rotation keeps the queue).
#[derive(Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetCredentialDto {
    /// The destination word the key belongs to: `intervals`, `strava` or
    /// `garmin`. Required — no hidden default.
    pub destination: String,
    /// The API key the athlete typed; input only, never echoed back in an
    /// answer, a log or an audit row.
    pub api_key: String,
}

impl std::fmt::Debug for SetCredentialDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetCredentialDto")
            .field("destination", &self.destination)
            .field("api_key", &"••••")
            .finish()
    }
}

/// The input of `resolve_conflict { rideId, choice }` (RC-11, SYNC-05,
/// UI-40): which way the athlete closes a conflict.
///
/// `choice` is the contract's lower-case literal: `keepLocal` (local stays
/// authoritative, the ride returns to `synced`), `keepRemoteMetadata` (the
/// remote metadata is recorded on the sync state, never rewriting the ride
/// record) or `detach` (drop the link to the remote copy).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ResolveConflictDto {
    /// The conflicted ride's id.
    pub ride_id: String,
    /// The choice word: `keepLocal`, `keepRemoteMetadata` or `detach`.
    pub choice: String,
}

/// The post-ride summary (WKT-23, PLT-16, Q25 = a): every figure the 05
/// Summary screen prints, computed from the stored ride by BE-05.
///
/// Every statistic whose source was absent is `null` — `N.A.` on screen,
/// never a zero (WKT-23). Zones are classified against the ride's own FTP
/// snapshot and scale (DATA-13), over the whole ride including warm-up and
/// cool-down. The summary carries no load figure (Q18 = a), no NP/IF/TSS
/// (DATA-14) and no gap list (WKT-23).
///
/// RC-05 extends the same DTO for the ride detail and the export flow: the
/// ride's own snapshot (`baseFtpW` … `planChecksum`), the executed plan's
/// `workoutName`, the resolved export series length `sampleCount` and the
/// five-band HR-zone time block `hrZoneTimes` (Q35 = b). All snapshot values
/// come from the ride's immutable header — never from today's settings
/// (DATA-13, ANA-10).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SummaryDto {
    pub ride_id: String,
    /// Wall-clock start of the ride, epoch milliseconds.
    pub started_at_epoch_ms: i64,
    /// Wall-clock end of the ride, epoch milliseconds.
    pub ended_at_epoch_ms: i64,
    /// The ride's duration as the summary prints it (end − start, BE-05).
    pub duration_ms: i64,
    /// The ride is finalised (DATA-02): `Done` and `Quit` render only then (PLT-16).
    pub finalised: bool,
    /// The ride was a free ride (WKT-26, BE-22): no plan, SIM with manual
    /// resistance. Its summary carries empty `zones` and `intervals`, a
    /// `null` `sweetSpot` and the stats/graph/devices of the recording.
    pub free_ride: bool,
    /// Average power over the whole ride; `null` with no power source (`N.A.`).
    pub avg_power_w: Option<u16>,
    /// Maximum power of the ride; `null` with no power source (`N.A.`).
    pub max_power_w: Option<u16>,
    /// Work over the whole ride, kJ; `null` with no power source (`N.A.`).
    pub work_kj: Option<u32>,
    /// Average cadence over the whole ride; `null` with no cadence source (`N.A.`).
    pub avg_cadence_rpm: Option<u8>,
    /// Average heart rate over the whole ride; `null` with no heart-rate source (`N.A.`).
    pub avg_heart_rate_bpm: Option<u8>,
    /// The seven zones `z1` … `z7` in order (ANA-11); a zone with no time is still listed.
    /// Empty on a free ride (WKT-26).
    pub zones: Vec<ZoneShareDto>,
    /// The Sweet Spot band (88–94 % FTP); `null` when the ride has no power data to zone or is a free ride.
    pub sweet_spot: Option<SweetSpotDto>,
    /// The interval table in plan order (WKT-23); empty on a free ride.
    pub intervals: Vec<SummaryIntervalDto>,
    /// The ride's power and heart-rate graph (WKT-23, Q25 = a).
    pub graph: RideGraphDto,
    /// The devices the ride used (WKT-23), one line each.
    pub devices: Vec<DeviceLineDto>,
    /// The sync state per destination (WKT-23, SYNC-07): the destination's
    /// word for this ride — `notConfigured` only while the destination is
    /// unconfigured, never an error, else the ride's own word `localOnly`,
    /// `pending`, `synced`, `conflict` or `failed` once the ride's stored
    /// facts fill the row (`apply_ride_sync`, Operator finding V17-5,
    /// 2026-12-25). RC-11 adds the core's computed `nextAttemptAtEpochMs` on
    /// [`SyncStateDto`].
    pub sync: Vec<SyncStateDto>,
    /// The ride's upload facts per destination (SYNC-01, RC-10): empty until
    /// the ride has been uploaded, then one row per destination. Carries no
    /// state word (that is RC-11) and no credential.
    pub uploads: Vec<RideUploadDto>,
    /// The executed plan's workout name (WKT-10); `null` for a free ride and
    /// for a plan-less (pre-v0.2, Q31 = a) ride, which UI-27 prints `—`.
    pub workout_name: Option<String>,
    /// The ride's own base FTP in watts from its header snapshot (DATA-13,
    /// ANA-10) — never today's settings. UI-27's snapshot line.
    pub base_ftp_w: u16,
    /// The ride's own stored start scale `n0` in 1 % steps (100 % + n0 is
    /// the percent, e.g. `n = 0` is 100 %). UI-27's snapshot line.
    pub start_scale_n: i16,
    /// The steps `d` this ride took at its header snapshot; UI-27's snapshot
    /// line prints it as `scale … (n = …)`.
    pub step_count: i16,
    /// The ride's own effective FTP in watts (`baseFtpW` at `n0 + d`,
    /// WKT-19, DATA-13). UI-27's snapshot line.
    pub effective_ftp_w: u16,
    /// The max HR in force for this ride's HR zones; `null` when unset —
    /// UI-27 prints `HR max not set`. Never today's settings (ANA-10).
    pub max_hr_bpm: Option<u8>,
    /// The source word of `maxHrBpm`: `measured` or `estimated`; `null`
    /// together with `maxHrBpm` (ANA-12). UI-27 shows it beside the max HR.
    pub max_hr_source: Option<&'static str>,
    /// The power zone model the ride was scored with (ANA-11, DATA-13);
    /// UI-27's snapshot line (`zones FTP Z1–Z7`).
    pub zone_model: String,
    /// The executed plan's checksum (WKT-10, BE-25) in its wire form
    /// `fnv1a64:<16 hex>`; `null` on a free ride and on a plan-less record.
    /// UI-27 shows the snapshot as recorded, not recomputed.
    pub plan_checksum: Option<String>,
    /// The length of the ride's resolved export series — the sample count
    /// the export contents line (UI-29) and UI-27's export entry show
    /// (`2,997 samples`), never the raw multi-source row count.
    pub sample_count: usize,
    /// The five HR-zone bands with their stored time and per-mille share
    /// (Q35 = b), so the UI does no zone arithmetic: five rows when the
    /// ride's header carried a max HR, empty otherwise and always empty on
    /// the live `summary`. Each band's `sharePermille` is its share of the
    /// ride's total HR-zone time (five shares add up to exactly 1 000, all
    /// zero when the total is zero), so the HR-zone block draws the same
    /// bar + legend + table anatomy as the power-zone block (issue 548).
    /// UI-27's five-band HR-zone time block; UI-28 never renders it.
    pub hr_zone_times: Vec<HrZoneTimeDto>,
    /// The ride's single-ride best-effort (mean-max) power curve (DATA-15,
    /// issue 551): one point per standard duration the ride's stored power
    /// series covers without a gap, in ascending duration order —
    /// `durationS` in seconds, `bestPowerW` in watts. A duration longer than
    /// the ride, or with no gap-free window, has no point (the curve never
    /// bridges a sample gap). Empty when the ride recorded no power source:
    /// no zeros, no curve card. Carried by `ride_detail` and by the post-ride
    /// `summary` alike.
    pub power_curve: Vec<PowerCurvePointDto>,
}

/// One row of the ride detail's five-band HR-zone time block (Q35 = b;
/// UI-27). The band bounds are the ride's own max-HR bands (50–60 / 60–70 /
/// 70–80 / 80–90 / 90–100 % of the max HR the header carried), carried with
/// the stored time and the band's per-mille share so the screen prints them
/// and does no zone arithmetic (ADR-0006).
///
/// The HR block draws the same anatomy as the power-zone block (issue 548)
/// with its own five-band heart-rate palette: the palette key is the band's
/// own index (band 1 … 5 of the HR ramp) and never a power-zone `zone.z*`
/// token (ANA-12).
///
/// Five rows when the ride's header carried a max HR, empty otherwise and
/// always empty on the live `summary` — the live 05 Summary keeps the one
/// power-zone model and shows no HR-zone time (UI-28).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HrZoneTimeDto {
    /// The band index `1` … `5` (50–60 % is 1, 90–100 % is 5); the block's
    /// band word and its HR palette key derive from it.
    pub index: u8,
    /// The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
    pub low_percent: u8,
    /// The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
    pub high_percent: u8,
    /// The band's lower edge in bpm, derived from the ride's own max HR
    /// (UI-27's `lowBpm`–`highBpm` range).
    pub low_bpm: u16,
    /// The band's upper edge in bpm; the top band ends at the stored max HR.
    pub high_bpm: u16,
    /// Time the ride's resolved heart-rate series spent in this band,
    /// milliseconds (UI-27 formats it `mm:ss`); the block's bar segment and
    /// its share track read it.
    pub duration_ms: i64,
    /// This band's share of the ride's total HR-zone time in per-mille
    /// (`0` … `1000`): the five bands of one distribution add up to exactly
    /// `1 000`, and all five are `0` when the ride spent no time in any
    /// band. The screen prints the share text and fills the share track
    /// from it and computes no share itself (ADR-0006, issue 548).
    pub share_permille: u32,
}

/// The post-ride summary as the UI contract carries it (RC-03, WKT-23):
/// BE-05's [`RideSummary`] mapped one-to-one.
///
/// Every statistic whose source the ride was missing stays `null` — never
/// zero; the seven zones are always seven rows; the sync row starts as
/// `notConfigured` for Intervals.icu, the only v0.1 destination, and never an
/// error (WKT-23, Q25 = a) — the shell fills it with the ride's own word
/// through [`apply_ride_sync`] once the destination has a key saved. The
/// summary carries no load figure (Q18 = a), no NP/IF/TSS (DATA-14) and no
/// gap list.
pub fn summary_dto(summary: &RideSummary) -> SummaryDto {
    SummaryDto {
        ride_id: summary.ride_id.as_str().to_owned(),
        started_at_epoch_ms: i64::try_from(summary.started_at_epoch_ms).unwrap_or(i64::MAX),
        ended_at_epoch_ms: i64::try_from(summary.ended_at_epoch_ms).unwrap_or(i64::MAX),
        duration_ms: summary.duration_ms,
        finalised: summary.finalised,
        free_ride: summary.free_ride,
        avg_power_w: summary.avg_power_w.map(|watts| watts.value()),
        max_power_w: summary.max_power_w.map(|watts| watts.value()),
        work_kj: summary.work_kj,
        avg_cadence_rpm: summary.avg_cadence_rpm,
        avg_heart_rate_bpm: summary.avg_heart_rate_bpm,
        zones: summary
            .zones
            .iter()
            .map(|zone| ZoneShareDto {
                zone: zone.zone.word(),
                name: zone.zone.name().to_owned(),
                seconds: zone.seconds,
                share_permille: zone.share_permille,
                avg_power_w: zone.avg_power_w.map(|watts| watts.value()),
                avg_heart_rate_bpm: zone.avg_heart_rate_bpm,
            })
            .collect(),
        sweet_spot: summary.sweet_spot.as_ref().map(|sweet_spot| SweetSpotDto {
            seconds: sweet_spot.seconds,
            share_permille: sweet_spot.share_permille,
        }),
        intervals: summary
            .intervals
            .iter()
            .map(|row| SummaryIntervalDto {
                index: row.index,
                label: row.label.clone(),
                duration_s: row.duration_s,
                target_w: row.target_w.value(),
                avg_power_w: row.avg_power_w.map(|watts| watts.value()),
                avg_cadence_rpm: row.avg_cadence_rpm,
                avg_heart_rate_bpm: row.avg_heart_rate_bpm,
            })
            .collect(),
        graph: RideGraphDto {
            points: summary
                .graph
                .points
                .iter()
                .map(|point| GraphPointDto {
                    t_ms: point.t_ms,
                    power_w: point.power_w.map(|watts| watts.value()),
                    heart_rate_bpm: point.heart_rate_bpm,
                })
                .collect(),
            min_power_w: summary.graph.min_power_w.map(|watts| watts.value()),
            max_power_w: summary.graph.max_power_w.map(|watts| watts.value()),
            min_heart_rate_bpm: summary.graph.min_heart_rate_bpm,
            max_heart_rate_bpm: summary.graph.max_heart_rate_bpm,
        },
        devices: summary.devices.iter().map(ride_device_line).collect(),
        sync: vec![SyncStateDto {
            destination: "Intervals.icu".to_owned(),
            state: "notConfigured",
            next_attempt_at_epoch_ms: None,
        }],
        // RC-10: nothing is uploaded by default; the contract carries an
        // empty list until the stored upload facts fill it.
        uploads: Vec::new(),
        workout_name: summary.workout_name.clone(),
        base_ftp_w: summary.base_ftp_w.value(),
        start_scale_n: summary.start_scale_n,
        step_count: summary.step_count,
        effective_ftp_w: summary.effective_ftp_w.value(),
        max_hr_bpm: summary.max_hr_bpm,
        max_hr_source: summary.max_hr_source.map(MaxHrSource::word),
        zone_model: summary.zone_model.clone(),
        plan_checksum: summary.plan_checksum.map(|checksum| checksum.to_string()),
        // The resolved export series length comes from BE-31's export model
        // and is filled by the ride-detail mapper (`ride_detail_dto`, BE-35);
        // the live summary carries no export.
        sample_count: 0,
        // Q35 = b: the live summary shows no HR-zone time; BE-40 fills the
        // five bands for ride_detail only.
        hr_zone_times: Vec::new(),
        // DATA-15: the curve is computed from the ride's own raw power
        // samples (BE-05's summary), so the post-ride summary and the ride
        // detail carry the same curve.
        power_curve: summary
            .power_curve
            .iter()
            .map(|point| PowerCurvePointDto {
                duration_s: point.duration_s,
                best_power_w: point.best_power_w.value(),
            })
            .collect(),
    }
}

/// The ride detail's [`SummaryDto`] (RC-05, DATA-04, BE-35, BE-40): the same
/// mapping as the live `summary` — every snapshot value of the ride's own
/// header (including `maxHrSource`), the executed plan's `workoutName` and the
/// stored plan's interval table — plus the resolved export series length
/// `sampleCount` from BE-31's export model (`RideDetail.sample_count`) and,
/// for Q35 = b, the five-band HR-zone time block `hrZoneTimes` joined from
/// the stored `ride_hr_zone_times` rows (BE-39) with the ride's own max-HR
/// bands (BE-30). The live `summary`/`ride_summary` keep `sampleCount: 0` and
/// always carry an empty `hrZoneTimes`.
pub fn ride_detail_dto(detail: &RideDetail) -> SummaryDto {
    SummaryDto {
        sample_count: detail.sample_count,
        hr_zone_times: hr_zone_time_dtos(detail),
        ..summary_dto(&detail.summary)
    }
}

/// Join the stored `ride_hr_zone_times` rows (BE-39) with the ride's own
/// max-HR bands (BE-30, from the header's `maxHrBpm`) for the ride-detail
/// HR-zone time block (Q35 = b, issue 548). Empty when the ride had no max HR
/// or no stored rows; five rows in band order otherwise, each carrying the
/// band's percent and bpm bounds with its stored `durationMs` and the band's
/// per-mille share `sharePermille` of the ride's total HR-zone time (the
/// largest-remainder rule of `sb_domain::hr_zone_shares_permille`, so the
/// five shares add up to exactly 1 000 and an empty total gives five zeros).
fn hr_zone_time_dtos(detail: &RideDetail) -> Vec<HrZoneTimeDto> {
    if detail.hr_zone_times.is_empty() {
        return Vec::new();
    }
    let Some(bands) = hr_zones(detail.summary.max_hr_bpm.map(u16::from)) else {
        return Vec::new();
    };
    let stored: [Option<HrZoneTime>; HR_ZONE_BAND_COUNT] = std::array::from_fn(|i| {
        detail
            .hr_zone_times
            .iter()
            .find(|time| time.index == bands[i].index)
            .copied()
    });
    let durations: [i64; HR_ZONE_BAND_COUNT] =
        stored.map(|time| time.map_or(0, |time| time.duration_ms));
    let shares = hr_zone_shares_permille(&durations);
    bands
        .iter()
        .zip(stored)
        .zip(shares)
        .filter_map(|((band, stored), share_permille)| {
            Some(HrZoneTimeDto {
                index: band.index,
                low_percent: band.low_percent,
                high_percent: band.high_percent,
                low_bpm: band.low_bpm,
                high_bpm: band.high_bpm,
                duration_ms: stored?.duration_ms,
                share_permille,
            })
        })
        .collect()
}

/// One ride-header device as the summary's device line (WKT-23, DEV-04,
/// RC-01): the role words of the wire contract, the capabilities the role
/// assignment grants, and `ready` — the devices a stored ride used were
/// connected for its whole length.
fn ride_device_line(device: &RideDevice) -> DeviceLineDto {
    let holds = |role: DeviceRole| device.roles.contains(&role);
    DeviceLineDto {
        id: device.device.as_str().to_owned(),
        name: device.name.clone(),
        role: device
            .roles
            .first()
            .map(|role| device_role_word(*role))
            .unwrap_or("control"),
        state: "ready",
        control: holds(DeviceRole::Control),
        simulation: holds(DeviceRole::Control),
        resistance: holds(DeviceRole::Control),
        power: holds(DeviceRole::Power),
        cadence: holds(DeviceRole::Cadence),
        heart_rate: holds(DeviceRole::HeartRate),
        speed: holds(DeviceRole::Speed),
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}

/// The DEV-04 role word of the wire contract (`heartRate`, not the storage
/// word `heart_rate`).
fn device_role_word(role: DeviceRole) -> &'static str {
    match role {
        DeviceRole::Control => "control",
        DeviceRole::Power => "power",
        DeviceRole::Cadence => "cadence",
        DeviceRole::HeartRate => "heartRate",
        DeviceRole::Speed => "speed",
    }
}

// --- Ride detail and export contract (RC-05, DATA-05, DATA-13) --------------

/// The three export formats of DATA-05: `fit` (primary), `tcx` and `csv`.
/// Serialises as the lower-case word; UI-29's `FORMAT` segment and its
/// `Export FIT`/`TCX`/`CSV` action read it, and the export commands of BE-38
/// (`export_preview`, `pick_export_destination`, `export_ride`) speak it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename_all = "lowercase")]
pub enum ExportFormatDto {
    Fit,
    Tcx,
    Csv,
}

/// What the export flow's choice state renders (UI-29) and what the native
/// save dialog's default name is built from (Q32 = c): the ride's export
/// preview numbers, all from the export model (BE-31) over the stored
/// record's own snapshot — never today's settings (ANA-10).
///
/// Q32 = c: there is no export job and no progress type — the export is a
/// synchronous write to the path the athlete chose in the OS save dialog.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ExportPreviewDto {
    /// The format the preview was requested for (UI-29's `FORMAT` segment).
    pub format: ExportFormatDto,
    /// The ride's duration, milliseconds; UI-29's contents line (`50:00`).
    pub duration_ms: i64,
    /// The resolved export series length — not the raw multi-source row
    /// count (BE-31); UI-29's contents line (`2,997 samples`).
    pub sample_count: usize,
    /// The number of planned laps the export carries (0 on a free ride and
    /// on a plan-less ride, Q31 = a); UI-29's contents line (`6 laps`).
    pub interval_count: usize,
    /// The ride's own effective FTP in watts (DATA-13) — the value the FIT
    /// writer stamps as `threshold_power`; UI-29's contents line (`FTP 225 W`).
    pub ftp_w: u16,
    /// The ride's own max HR in bpm; `null` when the ride carried none —
    /// UI-29 omits the `HR max` part of the contents line.
    pub max_hr_bpm: Option<u8>,
    /// The default file name for the OS save dialog (Q32 = c), computed by
    /// the core: `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>`, `free-ride`
    /// for a free ride and `ride-<id>` for a plan-less legacy ride. Differs
    /// per format; UI-29 passes it to `pick_export_destination` and the
    /// athlete may rename it in the dialog.
    pub suggested_file_name: String,
}

/// The written-state answer of `export_ride` (UI-29): what was written,
/// where, how big and how many samples — so the screen prints the written
/// state without path arithmetic.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ExportResultDto {
    /// The format that was written (UI-29's written state).
    pub format: ExportFormatDto,
    /// The file's name — the last component of `place` (UI-29's written state).
    pub file_name: String,
    /// The file's size in bytes (UI-29's written state prints the size).
    pub byte_count: u64,
    /// The resolved export series length, equal to the preview's
    /// `sampleCount`; UI-29's written state (`2,997 samples`).
    pub sample_count: usize,
    /// The full path actually written — the path the athlete chose in the OS
    /// save dialog; UI-29's written state names it.
    pub place: String,
}

impl From<ExportFormat> for ExportFormatDto {
    fn from(format: ExportFormat) -> Self {
        match format {
            ExportFormat::Fit => Self::Fit,
            ExportFormat::Tcx => Self::Tcx,
            ExportFormat::Csv => Self::Csv,
        }
    }
}

impl From<ExportFormatDto> for ExportFormat {
    fn from(format: ExportFormatDto) -> Self {
        match format {
            ExportFormatDto::Fit => Self::Fit,
            ExportFormatDto::Tcx => Self::Tcx,
            ExportFormatDto::Csv => Self::Csv,
        }
    }
}

/// The export choice state's [`ExportPreviewDto`] (RC-05, BE-38): the export
/// use case's preview — the export model's own numbers and the core's
/// suggested file name — mapped to the contract the UI reads.
pub fn export_preview_dto(preview: &ExportPreview) -> ExportPreviewDto {
    ExportPreviewDto {
        format: preview.format.into(),
        duration_ms: preview.duration_ms,
        sample_count: preview.sample_count,
        interval_count: preview.interval_count,
        ftp_w: preview.ftp_w,
        max_hr_bpm: preview.max_hr_bpm,
        suggested_file_name: preview.suggested_file_name.clone(),
    }
}

/// The written-state [`ExportResultDto`] (RC-05, BE-38): what `export_ride`
/// wrote — the format, the file's name (the last component of `place`), its
/// size in bytes, the resolved export series length (equal to the preview's
/// `sampleCount`) and the full path written.
pub fn export_result_dto(
    format: ExportFormat,
    file_name: &str,
    byte_count: u64,
    sample_count: usize,
    place: &str,
) -> ExportResultDto {
    ExportResultDto {
        format: format.into(),
        file_name: file_name.to_owned(),
        byte_count,
        sample_count,
        place: place.to_owned(),
    }
}

// --- Athlete settings: max HR and the five HR zones (RC-06, ANA-12) --------

/// The athlete settings read behind the minimal `settings` route (UI-30,
/// Q28 = a; PLT-17, ANA-12): the base FTP with its default flag, the stored
/// start scale as a percentage, the effective FTP, the remembered control
/// mode, the athlete's max HR with its source word and the five heart-rate
/// bands derived from it, and — operator request 2026-12-20 — the seven fixed
/// ANA-11 power zones with their `% FTP` and watt ranges at the stored FTP
/// plus the named Sweet Spot band.
///
/// The three WKT-21 audio categories (`audioCountdown`, `audioWorkoutEnd`,
/// `audioNotice`) are **not** part of this contract (operator decision
/// 2026-12-19): they stay the stored athlete values of `sb-ports`'s
/// `AudioCategories`, but no v0.2 screen has a row for them (Q28 = a draws
/// only the athlete and zone block), so they return with the v0.4 settings
/// screen that reads them.
///
/// Max HR is an athlete value like FTP with **no default** (ANA-12): a fresh
/// store answers `maxHrBpm: null`, `maxHrSource: null` and an empty
/// `hrZones` — UI-30 prints `not set` and lists no band — and five bands
/// only once a max HR is stored. The bands are ANA-12's neutral HR bands
/// (never the power-zone palette) and the same five bands UI-27's HR-zone
/// time block uses (Q35 = b).
///
/// The power zones are the seven fixed ANA-11 zones in Z1 → Z7 order with the
/// style-guide §13 `% FTP` rows and the watt ranges at the stored FTP; they
/// need no athlete value beyond the always-present FTP. The Sweet Spot band
/// is a **named band** (`sweetSpot`: 88–94 % FTP with its watt range), never
/// an eighth zone (ANA-11). One listed zone per row keeps the UI free of zone
/// and watt arithmetic (ADR-0006).
///
/// RC-06 is the contract; the builder is [`athlete_settings_dto`] and the
/// `athlete_settings`, `save_max_hr` and `estimate_max_hr` commands land in
/// BE-40.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct AthleteSettingsDto {
    /// The base FTP in whole watts (WKT-16); UI-30's `FTP` row value.
    pub ftp_w: u16,
    /// `true` until an FTP is confirmed for the first time (WKT-16); UI-30
    /// shows its default label while true and clears it after a write.
    pub ftp_is_default: bool,
    /// The stored start scale as an integer percentage (100 = base FTP,
    /// 50–200, WKT-19); UI-30 shows it beside the FTP.
    pub start_scale_percent: u16,
    /// The base FTP at the stored start scale, whole watts (WKT-19); UI-30's
    /// FTP block shows it beside the base FTP as the L02 check does.
    pub effective_ftp_w: u16,
    /// The remembered control mode: `erg` or `sim` (WKT-17); the mode word of
    /// the athlete block UI-30 renders.
    pub control_mode: &'static str,
    /// The athlete's max HR in bpm (`1…=255`); `null` on a fresh store and
    /// until the athlete types or steps it or estimates it from age — never a
    /// default (ANA-12). UI-30's `MAX HEART RATE` row prints `not set` while
    /// null.
    pub max_hr_bpm: Option<u8>,
    /// The source word of `maxHrBpm`: `measured` when typed or stepped,
    /// `estimated` after `Estimate from age`; `null` together with
    /// `maxHrBpm` (ANA-12). UI-30 labels `estimated` as an estimate with the
    /// ±10–12 bpm typical-deviation note.
    pub max_hr_source: Option<&'static str>,
    /// The five heart-rate bands in index order (ANA-12, Q35 = b): **empty**
    /// when `maxHrBpm` is `null` and **five** bands otherwise, each with its
    /// percent and bpm range so UI-30 prints the rows and does no zone
    /// arithmetic (ADR-0006). The same band definition as UI-27's HR-zone
    /// time block.
    pub hr_zones: Vec<HeartRateZoneDto>,
    /// The seven fixed ANA-11 power zones in Z1 → Z7 order (operator request
    /// 2026-12-20): each with its zone word, display name, the `% FTP` range
    /// of style guide §13 and the watt range at the stored FTP, so UI-30
    /// prints the rows and does no zone or watt arithmetic (ADR-0006).
    pub power_zones: Vec<PowerZoneDto>,
    /// The Sweet Spot band of ANA-11 as a named band (88–94 % FTP with its
    /// watt range at the stored FTP) — never an eighth zone; UI-30 prints the
    /// hint under the seven power zones (operator request 2026-12-20).
    pub sweet_spot: PowerBandDto,
    /// The athlete's own display name (operator request 2026-12-20): trimmed,
    /// at most `ATHLETE_NAME_MAX_CHARS` characters; the empty string means
    /// "no name" — there is no default and the navigation rail shows no
    /// athlete line for it. UI-30's `ATHLETE NAME` card and the rail foot read
    /// it.
    pub athlete_name: String,
}

/// One heart-rate band of [`AthleteSettingsDto`]'s `hrZones` (ANA-12,
/// Q35 = b): 50–60 / 60–70 / 70–80 / 80–90 / 90–100 % of the athlete's max
/// HR, with the bpm bounds it maps to. UI-30's five `Heart-rate zones` rows
/// print the percent range with the bpm range in the neutral HR-band chips
/// (never the power-zone palette).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HeartRateZoneDto {
    /// The band index `1` … `5` (50–60 % is 1, 90–100 % is 5); UI-30 prints
    /// the neutral chip from it.
    pub index: u8,
    /// The band's lower edge in percent of max HR (50, 60, 70, 80, 90).
    pub low_percent: u8,
    /// The band's upper edge in percent of max HR (60, 70, 80, 90, 100).
    pub high_percent: u8,
    /// The band's lower edge in bpm, derived from the stored max HR; UI-30's
    /// `lowBpm`–`highBpm` range.
    pub low_bpm: u16,
    /// The band's upper edge in bpm; the top band ends at the stored max HR.
    pub high_bpm: u16,
}

/// One fixed power zone of [`AthleteSettingsDto`]'s `powerZones` (ANA-11,
/// operator request 2026-12-20): the zone word (`z1` … `z7`), its display
/// name, the `% FTP` range of style guide §13 and the watt range at the
/// stored FTP. The ranges are formatted by the core (`< 56 %`, `56–75 %`,
/// `< 126 W`, `126–169 W`, …) so the UI neither computes a boundary nor a
/// watt figure (ADR-0006).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PowerZoneDto {
    /// The ANA-11 zone word `z1` … `z7` (the same word the ride screens use);
    /// UI-30 colours the row's chip from it.
    pub zone: &'static str,
    /// The zone display name of style guide §13 (`Active recovery` …).
    pub name: &'static str,
    /// The `% FTP` row: `< 56 %`, `56–75 %`, … `> 150 %`.
    pub percent_range: String,
    /// The watt range at the stored FTP: `< 126 W`, `126–169 W`, …
    pub watt_range: String,
}

/// The Sweet Spot band of [`AthleteSettingsDto`]'s `sweetSpot` (ANA-11): a
/// **named band** of 88–94 % FTP that straddles Z3/Z4 — never an eighth zone.
/// The core formats both ranges (ADR-0006).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct PowerBandDto {
    /// The band's name (`Sweet Spot`).
    pub name: &'static str,
    /// The `% FTP` range: `88–94 %`.
    pub percent_range: String,
    /// The watt range at the stored FTP: `198–212 W` at 225 W.
    pub watt_range: String,
}

/// The request of `save_max_hr` (BE-40): the measured max HR the athlete
/// types or steps on UI-30's `MAX HEART RATE` row. The core stores it with
/// source `measured` — never `estimated` — and answers with the rebuilt
/// [`AthleteSettingsDto`]. `1…=255` bpm; the bounds are the core's check, not
/// a UI rule, and a fresh store has no value to fall back to (ANA-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SaveMaxHrDto {
    /// The measured max HR in beats per minute.
    pub bpm: u8,
}

/// The request of `estimate_max_hr` (BE-40): the athlete's age in whole years
/// from UI-30's `Estimate from age` action. The core derives `220 − age`
/// (ANA-12), stores it with source `estimated` — never as a measurement — and
/// answers with the rebuilt [`AthleteSettingsDto`]; the age itself is not
/// stored and the valid age range is the core's rule (BE-30).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct EstimateMaxHrDto {
    /// The athlete's age in whole years.
    pub age: u8,
}

/// The request of `save_athlete_name` (operator request 2026-12-20): the
/// athlete's own display name as typed on UI-30's `ATHLETE NAME` dialog. The
/// core trims it, refuses control characters and more than
/// `ATHLETE_NAME_MAX_CHARS` characters, stores it and answers with the rebuilt
/// [`AthleteSettingsDto`]. The empty string clears the name — "no name", never
/// a default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SaveAthleteNameDto {
    /// The typed athlete name; `""` clears it.
    pub name: String,
}

/// The [`AthleteSettingsDto`] of the `athlete_settings`, `save_max_hr`,
/// `estimate_max_hr` and `save_athlete_name` commands (BE-40, UI-30): the use
/// case's read model mapped one-to-one, with the five HR bands in index order
/// and empty when the athlete has no max HR.
pub fn athlete_settings_dto(view: &AthleteSettingsView) -> AthleteSettingsDto {
    AthleteSettingsDto {
        ftp_w: view.ftp_w,
        ftp_is_default: view.ftp_is_default,
        start_scale_percent: view.start_scale_percent,
        effective_ftp_w: view.effective_ftp_w,
        control_mode: view.control_mode,
        max_hr_bpm: view.max_hr_bpm,
        max_hr_source: view.max_hr_source,
        hr_zones: view.hr_zones.iter().map(heart_rate_zone_dto).collect(),
        power_zones: view.power_zones.iter().map(power_zone_dto).collect(),
        sweet_spot: power_band_dto(&view.sweet_spot),
        athlete_name: view.athlete_name.clone(),
    }
}

/// One heart-rate band of [`AthleteSettingsDto::hr_zones`] from BE-30's band.
fn heart_rate_zone_dto(band: &HrZoneBand) -> HeartRateZoneDto {
    HeartRateZoneDto {
        index: band.index,
        low_percent: band.low_percent,
        high_percent: band.high_percent,
        low_bpm: band.low_bpm,
        high_bpm: band.high_bpm,
    }
}

/// One power zone of [`AthleteSettingsDto::power_zones`] from the domain's
/// pre-formatted range.
fn power_zone_dto(range: &PowerZoneRange) -> PowerZoneDto {
    PowerZoneDto {
        zone: range.zone.word(),
        name: range.name,
        percent_range: range.percent_range.clone(),
        watt_range: range.watt_range.clone(),
    }
}

/// The Sweet Spot band of [`AthleteSettingsDto::sweet_spot`].
fn power_band_dto(band: &PowerBandRange) -> PowerBandDto {
    PowerBandDto {
        name: band.name,
        percent_range: band.percent_range.clone(),
        watt_range: band.watt_range.clone(),
    }
}

impl From<&RepeatControl> for RepeatControlDto {
    fn from(control: &RepeatControl) -> Self {
        Self {
            count: control.count,
            min: control.min,
            max: control.max,
        }
    }
}

/// The render-ready profile of a plan (WKT-03, WKT-04, WKT-05).
///
/// `template` supplies the repeat group's position — the plan is the expanded
/// queue and carries no group boundary — and `ftp` is the athlete's FTP in
/// watts, so an absolute target becomes per-mille of FTP here and the
/// renderer does no domain arithmetic (ADR-0006). `ftp` is also stamped as
/// `ftp_w` — the base FTP the heights were computed against — so the full
/// profile can label its watts tick axis without a second conversion
/// (ADR-0008).
pub fn profile_dto(plan: &Plan, template: &WorkoutTemplate, ftp: Watt) -> WorkoutProfileDto {
    let blocks = plan
        .blocks
        .iter()
        .map(|block| {
            let height_permille = block.target.permille_of(ftp);
            let (from_permille, to_permille) = block.target.permille_range_of(ftp);
            ProfileBlockDto {
                index: block.index,
                label: block.label.clone(),
                kind: block.kind.as_str(),
                duration_s: block.duration_s,
                height_permille,
                from_permille,
                to_permille,
                zone: zone_of_permille(height_permille).word(),
                cadence_rpm: block.cadence_rpm,
            }
        })
        .collect();
    WorkoutProfileDto {
        blocks,
        repeat: repeat_dto(plan, template),
        ftp_w: ftp.value(),
    }
}

fn repeat_dto(plan: &Plan, template: &WorkoutTemplate) -> Option<ProfileRepeatDto> {
    let group = template.repeat_group()?;
    let mut first_index = 0usize;
    let mut after = 0usize;
    let mut seen = false;
    for part in &template.parts {
        match part {
            TemplatePart::Segment(_) if seen => after += 1,
            TemplatePart::Segment(_) => first_index += 1,
            TemplatePart::Repeat(_) => seen = true,
        }
    }
    Some(ProfileRepeatDto {
        first_index,
        block_count: plan.blocks.len().saturating_sub(first_index + after),
        times: plan.repeat_count.unwrap_or(group.repeats),
    })
}

/// One library row with its thumbnail profile (WKT-03, WKT-05): the row's
/// own fields plus the profile of `template`'s default plan at `ftp`.
pub fn workout_summary_dto(
    row: &WorkoutRow,
    template: &WorkoutTemplate,
    ftp: Watt,
) -> WorkoutSummaryDto {
    let plan = template
        .default_plan()
        .expect("a validated template builds its default plan");
    WorkoutSummaryDto {
        id: row.id.as_str().to_owned(),
        name: row.name.clone(),
        description: row.description.clone(),
        starter: row.starter,
        slot_minutes: row.slot_minutes,
        duration_s: row.duration_s,
        block_count: row.block_count,
        repeat: row.repeat.as_ref().map(RepeatControlDto::from),
        profile: profile_dto(&plan, template, ftp),
        import_source: None,
        source_removed: false,
    }
}

/// The import provenance one library row carries (SYNC-17, UI-50): the
/// source word and the `source removed` mark, read from the template file's
/// `import` block (BE-86) and keyed by the template's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRowImport {
    /// The source word (`intervals`).
    pub source: &'static str,
    /// The workout was deleted at the source: the row stays in the library
    /// marked `source removed`.
    pub source_removed: bool,
}

/// The import provenance of the library read and whether the import is on
/// (SYNC-17, UI-50): what [`library_dto_with_imports`] stamps onto the rows
/// and the DTO's `importEnabled` flag.
///
/// The default is the library without any imported template and with the
/// `template/library download` switch off — the shipped-defaults picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryImports {
    /// The provenance per imported template id; a starter or the athlete's
    /// own template has no entry.
    pub rows: std::collections::BTreeMap<String, LibraryRowImport>,
    /// The `template/library download` switch is on: the library offers the
    /// import control only then.
    pub enabled: bool,
}

impl LibraryImports {
    /// The provenance of one row, `None` for a local template.
    pub fn row(&self, id: &str) -> Option<&LibraryRowImport> {
        self.rows.get(id)
    }
}

/// One planned entry from the list (WKT-20) with the profile its row draws
/// (WKT-03, WKT-05). The template is resolved against `library`: when it is
/// missing the entry is still rendered — `available: false`, its workout id as
/// the name, zero duration/blocks and an empty profile — so a deleted template
/// stays listed as unavailable instead of disappearing.
pub fn planned_entry_dto(row: &PlannedRow, library: &WorkoutLibrary, ftp: Watt) -> PlannedEntryDto {
    match row.template(library) {
        Some(template) => {
            let plan = template
                .default_plan()
                .expect("a validated template builds its default plan");
            PlannedEntryDto {
                workout_id: row.workout_id.as_str().to_owned(),
                name: template.name.clone(),
                date: row.date.to_string(),
                available: true,
                duration_s: plan.total_duration_s,
                block_count: plan.blocks.len(),
                profile: profile_dto(&plan, template, ftp),
            }
        }
        None => PlannedEntryDto {
            workout_id: row.workout_id.as_str().to_owned(),
            name: row.workout_id.as_str().to_owned(),
            date: row.date.to_string(),
            available: false,
            duration_s: 0,
            block_count: 0,
            profile: WorkoutProfileDto {
                blocks: Vec::new(),
                repeat: None,
                ftp_w: ftp.value(),
            },
        },
    }
}

fn summary_for(
    library: &WorkoutLibrary,
    row: &WorkoutRow,
    ftp: Watt,
    imports: &LibraryImports,
) -> WorkoutSummaryDto {
    let template = library
        .get(row.id.as_str())
        .expect("a library row names one of its templates");
    let mut summary = workout_summary_dto(row, template, ftp);
    if let Some(import) = imports.row(row.id.as_str()) {
        summary.import_source = Some(import.source.to_owned());
        summary.source_removed = import.source_removed;
    }
    summary
}

/// The chooser list (tap 1, PLT-15) with the pre-selected entry highlighted
/// and every row carrying its thumbnail profile (WKT-03). `ftp` is the
/// athlete's FTP in watts; a row that uses `% FTP` only is independent of it,
/// an absolute target is converted to per-mille of it.
///
/// This is the read without any import provenance: no row is marked as
/// imported and `importEnabled` is `false` (the shipped defaults).
pub fn library_dto(
    library: &WorkoutLibrary,
    preselected: Option<&WorkoutId>,
    ftp: Watt,
) -> WorkoutLibraryDto {
    library_dto_with_imports(library, preselected, ftp, &LibraryImports::default())
}

/// The chooser list with the import provenance of the folder library (SYNC-17,
/// UI-50): each imported row carries its source word and `source removed` mark
/// from `imports`, and `importEnabled` says whether the `template/library
/// download` switch is on.
pub fn library_dto_with_imports(
    library: &WorkoutLibrary,
    preselected: Option<&WorkoutId>,
    ftp: Watt,
    imports: &LibraryImports,
) -> WorkoutLibraryDto {
    let listing: LibraryListing = library.list();
    WorkoutLibraryDto {
        your_workouts: listing
            .your_workouts
            .iter()
            .map(|row| summary_for(library, row, ftp, imports))
            .collect(),
        slots: listing
            .slots
            .iter()
            .map(|slot| LibrarySlotDto {
                slot_minutes: slot.slot_minutes,
                workouts: slot
                    .workouts
                    .iter()
                    .map(|row| summary_for(library, row, ftp, imports))
                    .collect(),
            })
            .collect(),
        preselected_id: preselected.map(|id| id.as_str().to_owned()),
        loaded_count: library.loaded_count(),
        failed_count: library.failed_count(),
        import_enabled: imports.enabled,
    }
}

/// The [`StarterRestoreDto`] of one starter restore (WKT-25, BE-74): the
/// re-added and kept starter template ids, unchanged from the use case's answer.
pub fn starter_restore_dto(restore: &AppStarterRestore) -> StarterRestoreDto {
    StarterRestoreDto {
        added: restore.added.clone(),
        kept: restore.kept.clone(),
    }
}

fn target_value_dto(target: Target) -> TargetValueDto {
    match target {
        Target::Absolute(watts) => TargetValueDto::Watts {
            watts: watts.value(),
        },
        Target::PercentFtp(percent) => TargetValueDto::PercentFtp { percent },
    }
}

fn target_dto(spec: &TargetSpec) -> TargetDto {
    match spec {
        TargetSpec::Power(target) => TargetDto::Power {
            value: target_value_dto(*target),
        },
        TargetSpec::Ramp { from, to } => TargetDto::Ramp {
            from: target_value_dto(*from),
            to: target_value_dto(*to),
        },
    }
}

fn block_dto(block: &Block) -> BlockDto {
    BlockDto {
        index: block.index,
        label: block.label.clone(),
        kind: block.kind.as_str(),
        duration_s: block.duration_s,
        target: target_dto(&block.target),
        cadence_rpm: block.cadence_rpm,
    }
}

fn plan_dto(plan: &Plan, total_work_kj: u32) -> PlanDto {
    PlanDto {
        workout_id: plan.workout_id.as_str().to_owned(),
        name: plan.name.clone(),
        repeat_count: plan.repeat_count,
        blocks: plan.blocks.iter().map(block_dto).collect(),
        total_duration_s: plan.total_duration_s,
        total_work_kj,
        checksum: plan.checksum().to_string(),
    }
}

/// What the shell knows beside the chosen plan when it fills the pre-ride
/// check (PLT-15, §8.6, WKT-16, WKT-17, DEV-11): the control mode carried
/// into the ride, the device lines the check shows and whether the FTP in
/// force is the 200 W default. `missingMetrics` is derived from `devices` by
/// [`missing_metrics`], so the §8.6 line and the device rows cannot disagree.
#[derive(Debug, Clone, PartialEq)]
pub struct PreRideContext {
    /// The control mode carried into the ride: `erg` or `sim` (WKT-17).
    pub control_mode: &'static str,
    /// One line per device, as the check and the home screen show it.
    pub devices: Vec<DeviceLineDto>,
    /// Whether the FTP in force is the 200 W default (WKT-16).
    pub ftp_is_default: bool,
}

/// The metrics no ready device line supplies (§8.6 "3 + 1"), in the fixed
/// order `control`, `power`, `cadence`, `heartRate`.
///
/// A capability counts as supplied only by a device line that is `ready`
/// (connected and usable for the ride); an empty list is the primary path,
/// and a named metric is the one extra step the check screen states — GO
/// still starts the ride, so a missing metric is named rather than hidden.
pub fn missing_metrics(devices: &[DeviceLineDto]) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if !supplied(devices, |line| line.control) {
        missing.push("control");
    }
    if !supplied(devices, |line| line.power) {
        missing.push("power");
    }
    if !supplied(devices, |line| line.cadence) {
        missing.push("cadence");
    }
    if !supplied(devices, |line| line.heart_rate) {
        missing.push("heartRate");
    }
    missing
}

fn supplied(devices: &[DeviceLineDto], can: impl Fn(&DeviceLineDto) -> bool) -> bool {
    devices.iter().any(|line| line.ready && can(line))
}

/// The pre-ride check after `Choose` (tap 2, PLT-15).
pub fn pre_ride_dto(view: &PreRideView, context: PreRideContext) -> PreRideDto {
    let missing_metrics = missing_metrics(&context.devices);
    PreRideDto {
        workout_id: view.workout_id.as_str().to_owned(),
        name: view.name.clone(),
        description: view.description.clone(),
        plan: plan_dto(&view.plan, view.total_work_kj),
        profile: profile_dto(&view.plan, &view.template, view.ftp),
        repeat: view.repeat.as_ref().map(RepeatControlDto::from),
        ftp_w: view.ftp.value(),
        ftp_min_w: view.ftp_min_w,
        ftp_max_w: view.ftp_max_w,
        start_scale_percent: view.start_scale_percent,
        effective_ftp_w: view.effective_ftp.value(),
        scale_min_percent: view.scale_min_percent,
        scale_max_percent: view.scale_max_percent,
        control_mode: context.control_mode,
        devices: context.devices,
        missing_metrics,
        ftp_is_default: context.ftp_is_default,
    }
}

/// The flow's state in any of `idle`, `selected`, `running`.
pub fn session_state(snapshot: &SessionSnapshot) -> SessionStateDto {
    SessionStateDto {
        state: snapshot.state.as_str(),
        workout_id: snapshot
            .workout_id
            .as_ref()
            .map(|id| id.as_str().to_owned()),
        name: snapshot.name.clone(),
        description: snapshot.description.clone(),
        plan: snapshot
            .plan
            .as_ref()
            .map(|plan| plan_dto(plan, snapshot.total_work_kj.unwrap_or(0))),
        repeat: snapshot.repeat.as_ref().map(RepeatControlDto::from),
        ride_id: snapshot
            .ride_id
            .as_ref()
            .map(|ride| ride.as_str().to_owned()),
        elapsed_ms: snapshot.elapsed_ms,
        paused: snapshot.paused,
        in_lead_in: snapshot.in_lead_in,
        block_index: snapshot.block_index,
        block_count: snapshot.block_count,
        target_w: snapshot.target_w.map(|watts| watts.value()),
        written_target_w: snapshot.written_target_w.map(|watts| watts.value()),
        setpoint: setpoint_name(snapshot.setpoint),
        enforcing: snapshot.enforcing,
        control_mode: snapshot.control_mode.as_str(),
        samples: snapshot.samples,
        ftp_w: snapshot.ftp.value(),
        start_scale_percent: snapshot.start_scale_percent,
        scale_percent: snapshot.scale_percent,
        effective_ftp_w: snapshot.effective_ftp.value(),
        can_scale_up: snapshot.can_scale_up,
        can_scale_down: snapshot.can_scale_down,
        free_target_min_w: FREE_TARGET_MIN_W,
        free_target_max_w: FREE_TARGET_MAX_W,
        free_target_step_w: FREE_TARGET_STEP_W,
        // The live read model of BE-04: `null` before GO, the readout while
        // the ride runs.
        live: snapshot.live.as_ref().map(live_readout_dto),
        // The device registry (BE-15): one line per device, state per device.
        devices: snapshot.devices.iter().map(device_entry_line).collect(),
    }
}

// --- History: the ride history read contract (RC-04) ------------------------

/// The request of `ride_history` (DATA-03, Q33 = a): the range filter, the
/// template filter and the sort word, all applied by the core — the UI sends
/// the words and does no date arithmetic and no sorting itself (ADR-0006).
///
/// `range` is `30d` (the 30-day preset) or `all`; `workoutId` names the
/// template the template chip selects and is `null` for every template (a
/// plan-less ride only matches the `all` range with no template filter,
/// Q31 = a); `sort` is `newest` or `oldest` — the laptop's `SORT: NEWEST`
/// chip toggles between them, the phone always sends `newest`. The words are
/// the lower-case string literals `30d`, `all`, `newest` and `oldest`, like
/// `setpoint` — never an enum object; any other value is outside the contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryQueryDto {
    /// `30d` (the 30-day window) or `all` (Q33 = a).
    pub range: String,
    /// The template filter: a `workoutId`, or `null` for every template.
    pub workout_id: Option<String>,
    /// `newest` or `oldest` (Q33 = a).
    pub sort: String,
}

/// One row of the ride history (DATA-03; UI-25 phone list, UI-26 laptop L12
/// table).
///
/// The row is one finalised ride read from the finalisation index (BE-34), so
/// listing never recomputes a summary. Every statistic whose source the ride
/// lacked is `null` — `N.A.` on screen, never a zero (WKT-23). A pre-v0.2
/// plan-less ride (Q31 = a) carries `workoutId`/`workoutName` `null` (the UI
/// prints `—`), `hasPlan: false`, and appears only under `all` with no
/// template filter; a free ride carries no plan either.
///
/// `syncState` is the ride's own sync state (PLT-05, D-V4-9): one of the five
/// ride-level words `localOnly`, `pending`, `synced`, `conflict` or `failed`
/// — never the summary's destination [`SyncStateDto`] (that one carries the
/// destination-level words and stays `notConfigured` until a destination is
/// configured).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryRideDto {
    /// The ride id: UI-25 opens this ride's 05 Summary from it, UI-26 opens L11.
    pub ride_id: String,
    /// Wall-clock start of the ride, epoch milliseconds: UI-25's month header
    /// and date line, UI-26's DATE column.
    pub started_at_epoch_ms: i64,
    /// The executed plan's workout id; `null` on a plan-less ride (Q31 = a).
    pub workout_id: Option<String>,
    /// The executed plan's workout name; `null` on a plan-less ride, printed
    /// `—` (UI-25 row line, UI-26 WORKOUT column).
    pub workout_name: Option<String>,
    /// The ride's duration, milliseconds (UI-25 row line, UI-26 DURATION column).
    pub duration_ms: i64,
    /// Work over the ride, kJ; `null` with no power source (`N.A.`), never 0
    /// (UI-25 row line, UI-26 WORK column).
    pub work_kj: Option<u32>,
    /// Average power over the ride, watts; `null` with no power source
    /// (`N.A.`), never 0 (UI-26 AVG W column).
    pub avg_power_w: Option<u16>,
    /// The ride's own sync state (PLT-05, D-V4-9): one of the five ride-level
    /// words `localOnly`, `pending`, `synced`, `conflict` or `failed` — never
    /// the summary's destination [`SyncStateDto`] (UI-25's `local only` row
    /// word, UI-26's SYNC column).
    pub sync_state: &'static str,
    /// The ride was a free ride (WKT-26): no plan and no template.
    pub free_ride: bool,
    /// Whether the ride carries an executed plan (Q31 = a: `false` for a
    /// pre-v0.2 plan-less ride and for a free ride); UI-25 and UI-26 read it
    /// beside `freeRide` to show the template or `—`.
    pub has_plan: bool,
    /// The duplicate ride ids merged into this row (DATA-07); empty unless
    /// merged (BE-41 fills it) — UI-26's merged row names both sources.
    pub merged_from: Vec<String>,
    /// The outbound destinations that hold a remote copy of this ride
    /// (DATA-09, SYNC-13, issue 419): the destination words (`intervals`,
    /// `strava`) whose stored state is `synced` with a non-blank remote id, in
    /// the contract order. The batch delete dialog offers `Also delete in
    /// Intervals.icu (N of M synced)` from it; empty when the ride has no
    /// remote copy. Filled by the shell's `ride_history` read from the
    /// `sb_app::remote_targets` use case — the history port keeps the rows.
    pub remote_targets: Vec<&'static str>,
}

/// One template the history's template chip offers (DATA-03): a distinct
/// workout id and name over the finalised rides (BE-34's `list_workouts`), so
/// UI-25 and UI-26 build the chip from the templates that actually have rides.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryWorkoutDto {
    /// The template's workout id — the value a `HistoryQueryDto.workoutId`
    /// filter sends (UI-25 and UI-26 template chip).
    pub workout_id: String,
    /// The template's workout name as the chip prints it (UI-25, UI-26).
    pub workout_name: String,
}

/// The answer of `ride_history` (DATA-03): the rides matching the query, the
/// templates the filter chip offers and how many rides matched.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryDto {
    /// The matched rows in the query's sort order (UI-25 list, UI-26 table);
    /// empty when nothing matches.
    pub rides: Vec<HistoryRideDto>,
    /// The templates the filter chip offers (UI-25 and UI-26 template chip):
    /// distinct over the finalised rides.
    pub workouts: Vec<HistoryWorkoutDto>,
    /// How many rides the query matched: UI-25 and UI-26 turn their
    /// `No rides match` empty state and list on it. The list is unpaginated
    /// in v0.2, so this is `rides.len()`.
    pub matched_count: usize,
}

// --- Data actions: duplicates, retention and delete (RC-07, DATA-07, DATA-09) ---

/// One detected duplicate pair of finalised rides (DATA-07, Q36 = b): the
/// evidence BE-41's `duplicate_candidates()` answers with, so the v0.4
/// duplicate dialog (DSN-06, deferred with import/sync) can name the start,
/// the device set, the content hash and both sample counts without
/// recomputing anything itself.
///
/// **Q36 = b: v0.2 has no duplicate dialog and no UI surface for a merge.**
/// No screen in UI-25, UI-26, UI-27 or UI-31 renders this type; the fields
/// are carried because RC-07's card lists them and BE-41's detection tests
/// assert them — kept in the v0.2 contract as the BE-41 command interface
/// (operator decision, 2026-12-19, option a).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DuplicateCandidateDto {
    /// The ride kept visible in history — the primary of the pair.
    pub primary_ride_id: String,
    /// The duplicate ride hidden from default history by the merge; it stays
    /// addressable and exportable by id (BE-41).
    pub duplicate_ride_id: String,
    /// Why the pair is a candidate: `sameStartAndDevices` (equal start and
    /// equal device-id set) or `sameContentHash` (equal content hash over the
    /// stored record) — camelCase string literals like `setpoint`, never an
    /// enum object. Q36 = b: no v0.2 screen reads the word; the v0.4 dialog
    /// prints the evidence line.
    pub reason: &'static str,
    /// Wall-clock start of the primary ride, epoch milliseconds — the shared
    /// start of the `sameStartAndDevices` evidence (equal on both rides for
    /// that reason; the primary's start for `sameContentHash`).
    pub started_at_epoch_ms: i64,
    /// The primary ride's recorded device ids, sorted ascending — the device
    /// set both rides share in `sameStartAndDevices`, the primary's set for
    /// `sameContentHash`.
    pub device_ids: Vec<String>,
    /// The primary ride's raw sample row count — the `both sample counts`
    /// evidence of DATA-07, never the resolved export series count.
    pub primary_sample_count: usize,
    /// The duplicate ride's raw sample row count.
    pub duplicate_sample_count: usize,
    /// The primary ride's content hash over the stored record (BE-41): the
    /// evidence for `sameContentHash` and what the delete tombstone records.
    pub content_hash: String,
}

/// The request of `merge_rides` (DATA-07, Q36 = b, BE-41): the primary ride to
/// keep visible and the duplicate ride to fold under it. The core writes one
/// insert-only `ride_merges` row without deleting, copying or resampling
/// either raw log; both records stay readable byte-identical.
///
/// **Q36 = b: no v0.2 screen sends this request** — the merge command has no
/// shell surface until the v0.4 import/sync dialog; BE-41's tests drive it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MergeRidesDto {
    /// The ride that stays listed in history and names the duplicate in
    /// `HistoryRideDto.mergedFrom`.
    pub primary_ride_id: String,
    /// The ride hidden from default history but still addressable/exportable
    /// by id.
    pub duplicate_ride_id: String,
}

/// The answer of `merge_rides` (DATA-07, Q36 = b): the stored `ride_merges`
/// row as the caller named it plus the merge instant — the command's
/// confirmation that the pair is now one history row.
///
/// **Q36 = b: no v0.2 screen reads this answer**; the v0.4 dialog and
/// BE-41's tests do.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MergeResultDto {
    /// The primary ride the merge kept visible.
    pub primary_ride_id: String,
    /// The duplicate ride the merge hid from default history.
    pub duplicate_ride_id: String,
    /// When the merge row was written, epoch milliseconds (the stored
    /// `merged_at_ms`).
    pub merged_at_epoch_ms: i64,
}

/// The retention policy of DATA-09 (Q29 = a): the words `keepForever` (the
/// default — nothing is ever deleted, NFR-15), `months12` and `months6`,
/// serialised as the camelCase string literals the settings table stores and
/// UI-31's policy rows offer. No other value is in the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub enum RetentionPolicyDto {
    KeepForever,
    Months12,
    Months6,
}

/// The wire word back to the port's policy enum: [`RetentionPolicyDto`] is the
/// exact three-literal mirror of `sb_ports::RetentionPolicy` (RC-07, BE-42), so
/// the shell's forwarders take the contract word and hand the core its type
/// without a second parse table.
impl From<RetentionPolicyDto> for RetentionPolicy {
    fn from(policy: RetentionPolicyDto) -> Self {
        match policy {
            RetentionPolicyDto::KeepForever => Self::KeepForever,
            RetentionPolicyDto::Months12 => Self::Months12,
            RetentionPolicyDto::Months6 => Self::Months6,
        }
    }
}

/// The consequence of a retention policy for the stored store (DATA-09,
/// Q29 = a): UI-31's consequence line (`N rides older than 12 months`) and
/// the number its `Delete old rides…` dialog names — **a count only**, never
/// bytes (the store has no per-ride byte measure, §6.6, design gap 6).
///
/// Counting never deletes anything: NFR-15 keeps `keepForever` the default
/// and every deletion behind the explicit confirmation.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RetentionPreviewDto {
    /// The policy this count was computed for (UI-31's selected policy row).
    pub policy: RetentionPolicyDto,
    /// How many finalised rides are older than the policy's window: 0 for
    /// `keepForever`, the rides older than 12 or 6 months for `months12` /
    /// `months6`. UI-31 prints the count in its consequence line and in the
    /// `Delete old rides…` confirmation dialog.
    pub ride_count: usize,
}

/// The stored retention settings as the settings route reads them (DATA-09,
/// Q29 = a): the durable policy and its preview for the stored policy, so
/// UI-31's `PRIVACY & DATA` block renders both without a second call.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RetentionStateDto {
    /// The durable policy the settings table stores (UI-31's three policy
    /// rows, `Keep raw forever` selected on a fresh store).
    pub policy: RetentionPolicyDto,
    /// The consequence preview for `policy` (UI-31's consequence line).
    pub preview: RetentionPreviewDto,
}

/// The answer of the confirmed `delete_ride` (DATA-09, Q29 = a, Q30 = a):
/// the tombstone the core wrote in the same transaction that removed the
/// ride's rows. UI-25 (phone History) and UI-27 (laptop ride detail) drop
/// the row and refresh on it.
///
/// The answer **never carries an export file** (Q29 = a): the delete path
/// offers no export, zip or file — the export lives in the ride detail only
/// and the confirmation states the consequence on this device instead (issue
/// 418).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeleteRideResultDto {
    /// The ride that was tombstoned and deleted (UI-25 removes this row,
    /// UI-27 closes this ride's detail).
    pub ride_id: String,
    /// When the tombstone row was written, epoch milliseconds (the stored
    /// `deleted_at_ms`) — UI-25/UI-27 use it as the confirmation of the
    /// deletion and drop the row from their list.
    pub deleted_at_epoch_ms: i64,
    /// The remote deletes the confirmed delete performed, in request order
    /// (SYNC-13, Q48 = c): empty for the default local delete, one entry per
    /// destination the caller asked for (`intervals`) on a succeeded remote
    /// delete.
    pub remote: Vec<RemoteDeleteDto>,
}

/// One remote delete of a confirmed ride delete (SYNC-13, Q48 = c, issue 417):
/// the destination the delete was sent to, the destination's answer word and
/// the HTTP status when one reached it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RemoteDeleteDto {
    /// The destination word the delete was sent to (`intervals`).
    pub destination: String,
    /// The destination's answer word: `deleted` (2xx), `alreadyGone` (404),
    /// `authRejected`, `rateLimited` or `failed`.
    pub outcome: String,
    /// The HTTP status of the answer, `null` when no HTTP answer arrived.
    pub http_status: Option<u16>,
}

/// One ride of a batch delete that did not go through (DATA-09, SYNC-13, issue
/// 419): the requested ride id and the core's error text. The UI keeps such a
/// row selected and shows the reason over the list; the ride itself is
/// untouched.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BatchItemFailureDto {
    /// The ride the caller asked to delete.
    pub ride_id: String,
    /// The named core error of that ride — for a refused remote delete the
    /// destination and reason, for a failed one `remote delete failed for …`.
    pub message: String,
}

/// The answer of the confirmed `delete_rides` (DATA-09, SYNC-13, issue 419):
/// one [`DeleteRideResultDto`] per deleted ride and one
/// [`BatchItemFailureDto`] per ride that was refused or failed, both in
/// request order — a ride is in exactly one of the two lists, and one failing
/// ride never aborts the others. The answer never carries an export file
/// (Q29 = a).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct BatchDeleteResultDto {
    /// Every ride that was deleted (its remote copy first when the caller
    /// asked in `remote`, then the local tombstone), in request order. UI-26
    /// drops these rows from the list.
    pub deleted: Vec<DeleteRideResultDto>,
    /// Every ride whose delete was refused or failed, in request order. The UI
    /// keeps these rows selected and prints the reason.
    pub failed: Vec<BatchItemFailureDto>,
}

/// One ride a batch manual sync did not queue (SYNC-08 §6, issue 419): the
/// ride id and the named skip word.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncItemSkipDto {
    /// The ride the caller named in `rideIds`.
    pub ride_id: String,
    /// `alreadySynced` (the destination holds the ride), `conflict` (the
    /// remote copy differs or is gone), `merged` (a duplicate merged into a
    /// primary) or `notFound` (no finalised ride with this id — unknown,
    /// unfinished or tombstoned).
    pub reason: &'static str,
}

/// The answer of `sync_rides { rideIds }` (SYNC-08 §6, issue 419): how many
/// rides of the selection are queued after the command, which rides were
/// skipped and why, and whether the batch stopped before evaluating any ride.
///
/// The command queues and resets the backoff only — nothing is uploaded in
/// the call; the runner wakes and uploads the due rows. The invariant of a
/// batch that ran (`stop` is `null`) is
/// `queued + skipped.length == distinct requested ids`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncRidesResultDto {
    /// How many requested rides are queued after the command — newly queued,
    /// repaired or already pending — counted once per ride.
    pub queued: u32,
    /// One entry per ride that is queued at no active destination.
    pub skipped: Vec<SyncItemSkipDto>,
    /// Why the batch stopped instead of queueing: `switchOff` (no outbound
    /// destination has `ride upload` on) or `authRejected` (no usable
    /// credential); `null` when the batch ran. A stopped batch has
    /// `queued: 0` and an empty `skipped`.
    pub stop: Option<&'static str>,
}

/// The history use case's answer (BE-34 use case, BE-35 command) mapped into
/// the RC-04 contract: one [`HistoryRideDto`] per finalised ride in the
/// query's sort order, the distinct templates for the chip, and
/// `matchedCount = rides.len()`. Every field is copied from the use case
/// unchanged — the core already applied the window, the template filter and
/// the sort, and the ride's own sync word (`localOnly`) is the port's.
pub fn history_dto(listing: &HistoryListing) -> HistoryDto {
    HistoryDto {
        rides: listing.rides.iter().map(history_ride_dto).collect(),
        workouts: listing.workouts.iter().map(history_workout_dto).collect(),
        matched_count: listing.matched_count(),
    }
}

fn history_ride_dto(ride: &HistoryRide) -> HistoryRideDto {
    HistoryRideDto {
        ride_id: ride.ride_id.as_str().to_owned(),
        started_at_epoch_ms: i64::try_from(ride.started_at_epoch_ms).unwrap_or(i64::MAX),
        workout_id: ride
            .workout_id
            .as_ref()
            .map(|workout_id| workout_id.as_str().to_owned()),
        workout_name: ride.workout_name.clone(),
        duration_ms: i64::try_from(ride.duration_ms).unwrap_or(i64::MAX),
        work_kj: ride.work_kj,
        avg_power_w: ride.avg_power_w.map(|watts| watts.value()),
        sync_state: ride.sync_state.word(),
        free_ride: ride.free_ride,
        has_plan: ride.has_plan,
        merged_from: ride.merged_from.clone(),
        // The history port answers no sync facts; the shell's `ride_history`
        // fills `remote_targets` from the `sb_app::remote_targets` use case
        // (issue 419) on the same rows it fills `sync_state` on.
        remote_targets: Vec::new(),
    }
}

fn history_workout_dto(workout: &HistoryWorkout) -> HistoryWorkoutDto {
    HistoryWorkoutDto {
        workout_id: workout.workout_id.as_str().to_owned(),
        workout_name: workout.workout_name.clone(),
    }
}

// --- Sync surface mapping (BE-62: sync_status, sync_audit, ride facts) -----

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

/// Map the credential view onto the contract's record (BE-62, RC-11,
/// D-V4-12): `saved`, `lastFour` and `state` — never the key.
pub fn sync_credential_dto(view: &sb_app::CredentialView) -> SyncCredentialDto {
    SyncCredentialDto {
        saved: view.saved(),
        last_four: view.last_four.clone(),
        state: view.state.word(),
    }
}

/// The extras a status read carries beyond the core's [`sb_app::SyncStatusView`]
/// (UI-48, UI-49): the Strava field mapping, the intervals athlete-value state
/// and the Garmin Connect record. A read that carries none of them (the
/// diagnostics summary) passes [`StatusExtras::none`].
pub struct StatusExtras<'a> {
    /// The Strava field mapping (UI-48, SYNC-12).
    pub field_mapping: Option<&'a sb_app::FieldMapping>,
    /// The athlete-value state of the intervals destination (UI-49, SYNC-15).
    pub athlete_values: Option<&'a sb_app::AthleteValueState>,
    /// The Garmin Connect destination record (UI-49, SYNC-10).
    pub garmin_import: Option<&'a sb_app::GarminImportView>,
}

impl<'a> StatusExtras<'a> {
    /// No extras at all — every record reads `null` on the status.
    pub const fn none() -> Self {
        Self {
            field_mapping: None,
            athlete_values: None,
            garmin_import: None,
        }
    }
}

/// Map the sync status view onto the RC-11 `SyncStatusDto` answer (BE-62,
/// SYNC-07, SYNC-09): destination word, aggregate state, last upload instant,
/// counts, earliest wait, the credential record, the four switches, the queue
/// rows oldest first, the destination list of the screen, the mapped
/// destination's field mapping (UI-48, SYNC-12), the athlete-value read
/// (UI-49, SYNC-15) and the Garmin Connect record (UI-49, SYNC-10).
pub fn sync_status_dto(view: &sb_app::SyncStatusView, extras: &StatusExtras<'_>) -> SyncStatusDto {
    SyncStatusDto {
        destination: view.destination,
        state: view.state,
        last_synced_at_epoch_ms: view.last_synced_at_epoch_ms,
        queued_count: view.queued_count,
        conflict_count: view.conflict_count,
        next_attempt_at_epoch_ms: view.next_attempt_at_epoch_ms,
        credential: sync_credential_dto(&view.credential),
        switches: sync_switches_from(view.destination, &view.switches),
        queue: view
            .queue
            .iter()
            .map(|row| SyncQueueRowDto {
                ride_id: row.ride_id.clone(),
                started_at_epoch_ms: row.started_at_epoch_ms,
                workout_name: row.workout_name.clone(),
                destination: row.destination,
                state: row.state,
                attempts: row.attempts,
                next_attempt_at_epoch_ms: row.next_attempt_at_epoch_ms,
                http_status: row.http_status,
                error_text: row.error_text.clone(),
            })
            .collect(),
        destinations: view
            .destinations
            .iter()
            .map(sync_destination_row_dto)
            .collect(),
        field_mapping: extras.field_mapping.map(field_mapping_dto),
        athlete_values: extras.athlete_values.map(athlete_values_dto),
        garmin_import: extras.garmin_import.map(garmin_import_dto),
    }
}

/// Map one destination row of the status view onto the screen's destination
/// list entry (UI-48, SYNC-11, SYNC-12): destination word, state word, upload
/// instant, waiting count and the newest uploaded ride's remote id and ride
/// id.
pub fn sync_destination_row_dto(view: &sb_app::SyncDestinationView) -> SyncDestinationRowDto {
    SyncDestinationRowDto {
        destination: view.destination,
        state: view.state,
        last_synced_at_epoch_ms: view.last_synced_at_epoch_ms,
        queued_count: view.queued_count,
        remote_id: view.remote_id.clone(),
        ride_id: view.ride_id.clone(),
        credential: sync_credential_dto(&view.credential),
    }
}

/// Map one destination's field mapping onto the contract's answer (UI-48,
/// SYNC-12; BE-81): the destination word, the four fields in the DSN-07
/// frame's order with their source values and opt-outs, and the counts the
/// screen prints (`3 of 4`).
pub fn field_mapping_dto(mapping: &sb_app::FieldMapping) -> FieldMappingDto {
    let fields: Vec<FieldMappingFieldDto> = sb_app::FieldMappingField::ALL
        .iter()
        .map(|field| {
            let record = mapping.field(*field);
            FieldMappingFieldDto {
                field: field.word(),
                source: record.source.clone(),
                enabled: record.enabled,
            }
        })
        .collect();
    FieldMappingDto {
        destination: mapping.destination.word(),
        enabled_count: mapping.enabled_count(),
        field_count: u32::try_from(fields.len()).unwrap_or(u32::MAX),
        fields,
    }
}

/// Map the core's athlete-value state onto the contract's `AthleteValuesDto`
/// (UI-49, SYNC-15; BE-84): the destination word, the stored direction word,
/// whether the `metadata` switch is on, the stored FTP, the athlete record, the
/// proposal on the table and the conflict statement — never a credential.
pub fn athlete_values_dto(state: &sb_app::AthleteValueState) -> AthleteValuesDto {
    AthleteValuesDto {
        destination: state.destination.word(),
        direction: state.direction.word(),
        switch_on: state.switch_on,
        local_ftp_w: state.local_ftp_w.value(),
        record: state.record.as_ref().map(|record| AthleteValueRecordDto {
            destination: record.destination.word(),
            ftp_w: record.ftp_w.value(),
            source: record.source.word(),
            at_epoch_ms: record.at_ms,
        }),
        proposal: state
            .proposal
            .as_ref()
            .map(|proposal| AthleteValueProposalDto {
                destination: proposal.destination.word(),
                value_w: proposal.value.value(),
                source: proposal.source.word(),
                fetched_at_epoch_ms: proposal.fetched_at_ms,
                current_local_w: proposal.current_local.value(),
                remote_updated_at_epoch_ms: proposal.remote_updated_at_ms,
            }),
        conflict: state
            .conflict
            .as_ref()
            .map(|conflict| AthleteValueConflictDto {
                local_ftp_w: conflict.local_ftp_w.value(),
                local_source: conflict.local_source.word(),
                local_at_epoch_ms: conflict.local_at_ms,
                remote_ftp_w: conflict.remote_ftp_w.value(),
                remote_at_epoch_ms: conflict.remote_at_ms,
                newer: conflict.newer.word(),
                winner: conflict.winner.word(),
            }),
    }
}

/// Map the core's structured-workout import run onto the contract's
/// [`WorkoutImportRunDto`] (SYNC-17, UI-50): the run's counts and the stop
/// word when it stopped early. **The refused workouts are a count only**
/// (WKT-13) — the run has no per-workout reason to carry and none is added.
pub fn workout_import_run_dto(run: &sb_app::WorkoutImportRun) -> WorkoutImportRunDto {
    WorkoutImportRunDto {
        total: run.total,
        added: run.added,
        updated: run.updated,
        kept_edited: run.kept_edited,
        unchanged: run.unchanged,
        removed: run.removed,
        restored: run.restored,
        refused: run.refused,
        stop: run.stop.map(|stop| stop.word().to_owned()),
    }
}

/// Map one athlete-value run's report and the state read right after it onto
/// the `AthleteValueRunDto` answer of `sync_athlete_values {}` (UI-49,
/// SYNC-15; BE-84): the outcome word, the redacted reason (never a key) and the
/// athlete-value state after the run.
pub fn athlete_value_run_dto(
    report: &sb_app::ValueSyncReport,
    values: AthleteValuesDto,
) -> AthleteValueRunDto {
    AthleteValueRunDto {
        outcome: report.outcome.word(),
        error_text: report.error_text.clone(),
        values,
    }
}

/// Map the core's Garmin Connect record onto the contract's `GarminImportDto`
/// (UI-49, SYNC-10; BE-83): the destination word, the state word, the last
/// import run's instant and its four counts — the pull-only destination tile
/// and its queue row.
pub fn garmin_import_dto(view: &sb_app::GarminImportView) -> GarminImportDto {
    GarminImportDto {
        destination: view.destination,
        state: view.state,
        last_run_at_epoch_ms: view.last_run_at_epoch_ms,
        imported_count: view.imported_count,
        duplicate_count: view.duplicate_count,
        unparsable_count: view.unparsable_count,
        failed_count: view.failed_count,
        credential: sync_credential_dto(&view.credential),
    }
}

/// Map the credential probe view and the status read after it onto the
/// `SyncProbeDto` answer of `probe_credential {}` (Operator finding V17-3,
/// 2026-12-25): the status, the outcome word, the HTTP status and the redacted
/// reason — never a key. The status carries the destination list, the mapped
/// destination's field mapping, the athlete-value read and the Garmin record,
/// exactly as `sync_status {}` answers.
pub fn sync_probe_dto(
    view: &sb_app::CredentialProbeView,
    status: &sb_app::SyncStatusView,
    extras: &StatusExtras<'_>,
) -> SyncProbeDto {
    SyncProbeDto {
        status: sync_status_dto(status, extras),
        outcome: view.outcome_word(),
        http_status: view.http_status,
        error_text: view.error_text.clone(),
    }
}

/// Map the audit view onto the RC-11 `SyncAuditDto` answer (BE-62, SYNC-07):
/// the rows in append order and the total row count of the log.
pub fn sync_audit_dto(view: &sb_app::SyncAuditView) -> SyncAuditDto {
    SyncAuditDto {
        entries: view
            .entries
            .iter()
            .map(|entry| SyncAuditEntryDto {
                at_epoch_ms: entry.at_epoch_ms,
                destination: entry.destination,
                category: entry.category.clone(),
                event: entry.event.clone(),
                outcome: entry.outcome.clone(),
                http_status: entry.http_status,
                error_text: entry.error_text.clone(),
                actor: entry.actor,
            })
            .collect(),
        total_count: view.total_count,
    }
}

/// Map the core's conflict view onto the RC-11 `SyncConflictDto` answer of
/// `sync_conflict { rideId }` (BE-66, SYNC-05): the ride, the destination
/// word, the conflict reason word, the differing fields in recorded order and
/// the detection instant. The values are the evidence as recorded — never a
/// rewrite of the local ride record and never a credential.
pub fn sync_conflict_dto(view: &sb_app::ConflictView) -> SyncConflictDto {
    SyncConflictDto {
        ride_id: view.ride_id.clone(),
        destination: view.destination,
        reason: view.reason.word(),
        fields: view
            .fields
            .iter()
            .map(|field| ConflictFieldDto {
                field: field.field.clone(),
                local_value: field.local_value.clone(),
                remote_value: field.remote_value.clone(),
            })
            .collect(),
        detected_at_epoch_ms: view.detected_at_ms,
    }
}

/// One ride's sync facts on its summary/detail (BE-62, SYNC-01, RC-10): the
/// ride's row state word from the core ([`sb_app::ride_summary_sync_state`] —
/// the destination's `notConfigured` while the destination is unconfigured,
/// else the ride's own word `localOnly`, `pending`, `synced`, `conflict` or
/// `failed`, Operator finding V17-5, 2026-12-25), the queue row's next
/// attempt instant, the recorded remote id and upload instant, and the stable
/// `external_id` the core computed (`statsbiker:<ride id>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideSyncFacts<'a> {
    pub state: &'static str,
    pub next_attempt_at_epoch_ms: Option<i64>,
    pub remote_id: Option<&'a str>,
    pub uploaded_at_epoch_ms: Option<i64>,
    pub external_id: String,
}

/// Fill the summary's `sync` row and `uploads` facts from one ride's stored
/// sync state (BE-62, RC-10, RC-11): the row's destination stays the
/// historical display name `Intervals.icu`, its `state` is the ride's word the
/// core derived (the destination-level `notConfigured` only while the
/// destination is unconfigured, else the ride's own word — `localOnly` for a
/// ride with no stored upload state — Operator finding V17-5, 2026-12-25),
/// and `nextAttemptAtEpochMs` comes from the ride's queue row. `uploads`
/// carries one row (`destination: "intervals"`, the core's `external_id`, the
/// remote id and the upload instant) once an upload has been recorded, and is
/// empty before.
pub fn apply_ride_sync(dto: &mut SummaryDto, facts: &RideSyncFacts<'_>) {
    dto.sync = vec![SyncStateDto {
        destination: "Intervals.icu".to_owned(),
        state: facts.state,
        next_attempt_at_epoch_ms: facts.next_attempt_at_epoch_ms,
    }];
    dto.uploads = if facts.remote_id.is_some() || facts.uploaded_at_epoch_ms.is_some() {
        vec![RideUploadDto {
            destination: "intervals",
            external_id: facts.external_id.clone(),
            remote_id: facts.remote_id.map(str::to_owned),
            uploaded_at_epoch_ms: facts.uploaded_at_epoch_ms,
        }]
    } else {
        Vec::new()
    };
}

/// One duplicate candidate as the RC-07 wire type (BE-41, DATA-07, Q36 = b):
/// the evidence BE-41's `duplicate_candidates()` produces for the v0.4
/// duplicate dialog. No v0.2 screen renders it and no v0.2 command is bound
/// to it.
pub fn duplicate_candidate_dto(candidate: &DuplicateCandidate) -> DuplicateCandidateDto {
    DuplicateCandidateDto {
        primary_ride_id: candidate.primary_ride_id.as_str().to_owned(),
        duplicate_ride_id: candidate.duplicate_ride_id.as_str().to_owned(),
        reason: candidate.reason.word(),
        started_at_epoch_ms: i64::try_from(candidate.started_at_epoch_ms).unwrap_or(i64::MAX),
        device_ids: candidate.device_ids.clone(),
        primary_sample_count: candidate.primary_sample_count,
        duplicate_sample_count: candidate.duplicate_sample_count,
        content_hash: candidate.content_hash.clone(),
    }
}

/// The candidate list of `duplicate_candidates()` mapped to the RC-07 wire
/// types (BE-41, Q36 = b).
pub fn duplicate_candidates_dto(candidates: &[DuplicateCandidate]) -> Vec<DuplicateCandidateDto> {
    candidates.iter().map(duplicate_candidate_dto).collect()
}

/// The answer of `merge_rides` as the RC-07 wire type (BE-41, DATA-07,
/// Q36 = b): the stored `ride_merges` row as the caller named it plus the
/// merge instant.
pub fn merge_result_dto(merge: &RideMerge) -> MergeResultDto {
    MergeResultDto {
        primary_ride_id: merge.merged_into.as_str().to_owned(),
        duplicate_ride_id: merge.ride_id.as_str().to_owned(),
        merged_at_epoch_ms: i64::try_from(merge.merged_at_ms).unwrap_or(i64::MAX),
    }
}

/// The retention policy setting as the RC-07 wire word (BE-42, DATA-09,
/// Q29 = a): `keepForever`, `months12` or `months6` — the same literal the
/// settings table stores and `RetentionPolicyDto` serialises.
pub fn retention_policy_dto(policy: RetentionPolicy) -> RetentionPolicyDto {
    match policy {
        RetentionPolicy::KeepForever => RetentionPolicyDto::KeepForever,
        RetentionPolicy::Months12 => RetentionPolicyDto::Months12,
        RetentionPolicy::Months6 => RetentionPolicyDto::Months6,
    }
}

/// The consequence preview of `retention_preview(policy)` as the RC-07 wire
/// type (BE-42, DATA-09): the policy plus the **count only** — never bytes
/// (§6.6, design gap 6).
pub fn retention_preview_dto(preview: &RetentionPreview) -> RetentionPreviewDto {
    RetentionPreviewDto {
        policy: retention_policy_dto(preview.policy),
        ride_count: preview.ride_count(),
    }
}

/// The stored retention state as the RC-07 wire type (BE-42, DATA-09,
/// Q29 = a): the durable policy word (`Settings::load().retention_policy`)
/// and the preview computed for it, so UI-31 renders both from one answer.
pub fn retention_state_dto(
    policy: RetentionPolicy,
    preview: &RetentionPreview,
) -> RetentionStateDto {
    RetentionStateDto {
        policy: retention_policy_dto(policy),
        preview: retention_preview_dto(preview),
    }
}

/// The answer of the confirmed `delete_ride` as the RC-07 wire type (BE-42,
/// DATA-09, Q29 = a, Q30 = a): the ride id and the tombstone's
/// `deleted_at_epoch_ms`. It never carries an export file — the delete path
/// offers no export, zip or file.
pub fn delete_ride_result_dto(deletion: &RideDeletion) -> DeleteRideResultDto {
    delete_ride_with_remote_result_dto(deletion, &[])
}

/// The answer of the confirmed `delete_ride` with the remote deletes it
/// performed (SYNC-13, Q48 = c, issue 417): the tombstone and one
/// [`RemoteDeleteDto`] per requested destination, in request order. The
/// default local delete ([`delete_ride_result_dto`]) answers the same shape
/// with an empty `remote` list. It never carries an export file.
pub fn delete_ride_with_remote_result_dto(
    deletion: &RideDeletion,
    remote: &[RemoteDeleteRecord],
) -> DeleteRideResultDto {
    DeleteRideResultDto {
        ride_id: deletion.ride_id.as_str().to_owned(),
        deleted_at_epoch_ms: i64::try_from(deletion.deleted_at_ms).unwrap_or(i64::MAX),
        remote: remote
            .iter()
            .map(|record| RemoteDeleteDto {
                destination: record.destination.word().to_owned(),
                outcome: record.outcome.word().to_owned(),
                http_status: record.http_status,
            })
            .collect(),
    }
}

/// The answer of `delete_rides` as the RC-07 wire type (DATA-09, SYNC-13,
/// issue 419): every deleted ride with its remote deletes, in request order,
/// and every failed ride with the core's error text. Never an export file.
pub fn batch_delete_result_dto(outcome: &sb_app::BatchDeleteOutcome) -> BatchDeleteResultDto {
    BatchDeleteResultDto {
        deleted: outcome
            .deleted
            .iter()
            .map(|deleted| delete_ride_with_remote_result_dto(&deleted.deletion, &deleted.remote))
            .collect(),
        failed: outcome
            .failed
            .iter()
            .map(|failure| BatchItemFailureDto {
                ride_id: failure.ride_id.clone(),
                message: failure.message.clone(),
            })
            .collect(),
    }
}

/// The answer of `sync_rides` as the wire type (SYNC-08 §6, issue 419): the
/// queued count, the skipped rides with their skip word and the optional stop
/// word (`switchOff` / `authRejected`).
pub fn sync_rides_result_dto(outcome: &sb_app::SyncRidesOutcome) -> SyncRidesResultDto {
    SyncRidesResultDto {
        queued: outcome.queued,
        skipped: outcome
            .skipped
            .iter()
            .map(|skip| SyncItemSkipDto {
                ride_id: skip.ride_id.clone(),
                reason: skip.reason.word(),
            })
            .collect(),
        stop: outcome.stop.map(|stop| stop.word()),
    }
}

// --- Devices and pairing contract (RC-08: DEV-01, DEV-02, DEV-04, DEV-05) --

/// One device the scan found, as the Pair surface lists it (RC-08, UI-33;
/// `scan_devices { timeoutMs }` answers [`ScanResultDto`]).
///
/// `kind` is the discovery kind word (`trainer`, `heartRate`, `cyclingPower`,
/// `speedCadence`); `controllable` says the device advertises FTMS control
/// (a trainer; Control Point is settled at connect, DEV-01); `paired` says the
/// device is already in the registry or remembered, so the row reads as paired
/// rather than offering `Pair` (DEV-02, DEV-11).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DiscoveredDeviceDto {
    /// The device id the operator's `pair_device { deviceId }` and
    /// `forget_device { deviceId }` take (UI-33's nearby list row).
    pub id: String,
    /// The advertised name the nearby list shows (UI-33).
    pub name: String,
    /// The discovery kind word: `trainer`, `heartRate`, `cyclingPower` or
    /// `speedCadence`. UI-33 labels the row with it.
    pub kind: &'static str,
    /// Whether the device advertises control (FTMS); a sensor is never
    /// controllable (UI-33's `Pair as control` / sensor distinction).
    pub controllable: bool,
    /// Whether the device is already paired (registry or remembered); UI-33
    /// renders it as paired and offers no second pair (DEV-02, DEV-11).
    pub paired: bool,
    /// Whether the paired device is connected right now (HR-Tracker,
    /// B2): the registry entry is in `ready` or `degraded`. A remembered strap
    /// that is asleep reads `paired: true, ready: false`, and the Pair surface
    /// offers `Connect` instead of an inert `Paired`.
    pub ready: bool,
}

/// The answer of `scan_devices { timeoutMs }` (RC-08, A-BLE-5): the devices
/// the manual scan found, in scan order. A scan that finds nothing answers an
/// empty list, not an error (BE-48). The scan connects nothing (D-BLE-4).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ScanResultDto {
    /// The discovered devices, one [`DiscoveredDeviceDto`] each (UI-33's
    /// nearby list; empty is its `nothing found` state).
    pub devices: Vec<DiscoveredDeviceDto>,
}

/// The standard-GATT facts a sensor reported at connect (HR-Tracker):
/// Battery Level (`0x180F` / `0x2A19`) and Body Sensor Location (`0x2A38`).
/// Both fields are nullable because not every model exposes them — the sensor
/// detail panel renders `Not reported` for a `null`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SensorFactsDto {
    /// Battery level in percent (`0…=100`), or `null` when the sensor does not
    /// report it (HR-Tracker).
    pub battery_percent: Option<u8>,
    /// Where the sensor is worn: `other`, `chest`, `wrist`, `finger`, `hand`,
    /// `earLobe`, `foot`, or `null` when not reported or unknown.
    pub body_location: Option<&'static str>,
}

/// One row of the Devices surface table (RC-08, A-BLE-4, UI-34's `L08
/// Devices` and `DSN-01 · Devices — roles and states`).
///
/// A new row type, **not** a widened [`DeviceLineDto`]: the line keeps the
/// contract Home, the pre-ride check and the session snapshot read, so their
/// fixtures do not move. `kind` is the discovery kind word of the device and
/// `signal` is the link signal word (`good`, `fair`, `poor`, `unknown`) the
/// SIGNAL column renders as bars, never as a score number (A-BLE-3). `sensor`
/// carries the standard-GATT facts of a sensor (`null` for a trainer) for the
/// sensor detail panel (HR-Tracker).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceRowDto {
    /// The device's line: id, name, role, state and the capability flags the
    /// row's role and state cells read (UI-34).
    pub line: DeviceLineDto,
    /// The discovery kind word: `trainer`, `heartRate`, `cyclingPower` or
    /// `speedCadence` (UI-34's device-kind label).
    pub kind: &'static str,
    /// The link signal word from the device's RSSI: `good`, `fair`, `poor` or
    /// `unknown` without a reading (UI-34's SIGNAL column, three bars at most,
    /// never a dBm number).
    pub signal: &'static str,
    /// The sensor facts at connect for a sensor kind (`Some` with possible
    /// `null` fields), `null` for a trainer (HR-Tracker).
    pub sensor: Option<SensorFactsDto>,
}

/// One metric's ordered source priority (RC-08, DEV-04, UI-34's priority
/// sheet). `metric` is the word `power`, `cadence`, `heartRate` or `speed`
/// (the same four the session and settings use); `deviceIds` is the ordered
/// list of device ids the athlete put for that metric, first ready source
/// winning. An id the registry does not know stays listed (BE-50).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MetricPriorityDto {
    /// The metric word: `power`, `cadence`, `heartRate` or `speed`.
    pub metric: &'static str,
    /// The ordered device ids for this metric, highest priority first
    /// (UI-34 renders one priority row per id; empty means no preference).
    pub device_ids: Vec<String>,
}

/// The source that actually supplies one metric right now (RC-08, DEV-04,
/// UI-34's resolved-source line). `deviceId` and `deviceName` are `null`
/// where no ready device supplies the metric — the §8.6 `3 + 1` case, an
/// answer not an error.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ResolvedSourceDto {
    /// The metric word: `power`, `cadence`, `heartRate` or `speed`.
    pub metric: &'static str,
    /// The id of the device the resolver picked for this metric, or `null`
    /// when nothing ready supplies it (UI-34's resolved line and UI-33's
    /// 3 + 1 hint).
    pub device_id: Option<String>,
    /// The picked device's name as the registry knows it, or `null` together
    /// with `deviceId` (UI-34 prints the name, never an adapter handle).
    pub device_name: Option<String>,
}

/// The answer of `pair_device { deviceId }`, `forget_device { deviceId }` and
/// `devices_state {}` (RC-08, A-BLE-5, UI-34's `L08 Devices`): one rebuilt
/// read of the whole device surface, so the screen re-renders from the core's
/// answer and keeps no device state of its own.
///
/// `priorities` always carries the four metric rows in the fixed order
/// `power`, `cadence`, `heartRate`, `speed`; `resolved` always carries the
/// four metrics in the same order, `deviceId: null` where nothing ready
/// supplies the metric.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DevicesDto {
    /// What this client can do, read from the runtime probe per call (PLT-12)
    /// — UI-34's capability row and UI-33's capability statement.
    pub capabilities: CapabilitiesDto,
    /// One [`DeviceRowDto`] per device in the registry (UI-34's table; empty
    /// on a fresh shell).
    pub devices: Vec<DeviceRowDto>,
    /// The four metric priority rows in the fixed order `power`, `cadence`,
    /// `heartRate`, `speed` (UI-34's priority sheet and resolved line).
    pub priorities: Vec<MetricPriorityDto>,
    /// The four resolved source rows in the fixed order `power`, `cadence`,
    /// `heartRate`, `speed`, `deviceId: null` / `deviceName: null` where
    /// nothing ready supplies the metric (UI-34's resolved row, UI-33's
    /// 3 + 1 hint).
    pub resolved: Vec<ResolvedSourceDto>,
}

// --- Device pairing mappings (BE-48: DEV-01, DEV-02, DEV-05, DEV-11) -------

/// Fill one [`DiscoveredDeviceDto`] from a scan's discovery record (BE-48).
/// The words are the contract's own: `kind` is the discovery kind word, the
/// flags are the scan's answer and the registry/remembered paired state.
pub fn discovered_device_dto(device: &sb_app::DiscoveredDevice) -> DiscoveredDeviceDto {
    DiscoveredDeviceDto {
        id: device.id.as_str().to_owned(),
        name: device.name.clone(),
        kind: device.kind.word(),
        controllable: device.controllable,
        paired: device.paired,
        ready: device.ready,
    }
}

/// The answer of `scan_devices { timeoutMs }` (BE-48, RC-08): the scan order
/// kept; a scan that found nothing is an empty list, never an error.
pub fn scan_result_dto(devices: &[sb_app::DiscoveredDevice]) -> ScanResultDto {
    ScanResultDto {
        devices: devices.iter().map(discovered_device_dto).collect(),
    }
}

/// Map the port's sensor facts onto the wire type (HR-Tracker). Both
/// fields stay nullable: a fact the strap did not report is `null`.
pub fn sensor_facts_dto(facts: sb_app::SensorFacts) -> SensorFactsDto {
    SensorFactsDto {
        battery_percent: facts.battery_percent,
        body_location: facts.body_location.map(sb_app::BodyLocation::word),
    }
}

/// The shared `DevicesDto` mapper (BE-48, BE-50, RC-08): the `sb-app`
/// [`sb_app::DevicesState`] read (one entry per registry entry with its kind
/// word and signal word from `sb_domain::signal_word`, never a dBm number; the
/// four priority rows in the fixed metric order `power`, `cadence`,
/// `heartRate`, `speed`; the four resolved-source rows in the same order with
/// `deviceId`/`deviceName` null where nothing ready supplies the metric; and
/// the host capability probe's answer read per call) projected onto the wire.
/// The platform word is the shell's `std::env::consts::OS`.
pub fn devices_dto(state: &sb_app::DevicesState, platform: &str) -> DevicesDto {
    DevicesDto {
        capabilities: CapabilitiesDto {
            ble: state.capabilities.ble,
            ant: state.capabilities.ant,
            platform: platform.to_owned(),
        },
        devices: state
            .devices
            .iter()
            .map(|entry| DeviceRowDto {
                line: device_entry_line(entry),
                kind: entry.kind.word(),
                signal: sb_domain::signal_word(entry.rssi).word(),
                sensor: match entry.kind {
                    sb_app::DeviceKind::Trainer => None,
                    _ => Some(sensor_facts_dto(entry.capabilities.sensor)),
                },
            })
            .collect(),
        priorities: state
            .priorities
            .iter()
            .map(|row| MetricPriorityDto {
                metric: row.metric.word(),
                device_ids: row
                    .device_ids
                    .iter()
                    .map(|id| id.as_str().to_owned())
                    .collect(),
            })
            .collect(),
        resolved: state
            .resolved
            .iter()
            .map(|row| ResolvedSourceDto {
                metric: row.metric.word(),
                device_id: row.device_id.as_ref().map(|id| id.as_str().to_owned()),
                device_name: row.device_name.clone(),
            })
            .collect(),
    }
}

// --- Device readings contract (E1–E6) ---------------------------------------

/// One metric's last reading of a device row (`DeviceReadingRowDto.readings`,
/// §3 of the device overview): the newest value this device delivered for the metric, its
/// age on the monotonic clock and whether the age reached the staleness
/// threshold (LIVE-06). `value: null` / `ageMs: null` / `stale: false` when
/// the device has not delivered the metric yet — never a zero.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceMetricReadingDto {
    /// The metric word: `power`, `cadence`, `heartRate` or `speed`.
    pub metric: &'static str,
    /// The newest value observed for this device and metric, or `null` when
    /// none arrived yet.
    pub value: Option<u16>,
    /// Age of that observation in milliseconds against the monotonic clock,
    /// `null` without a value.
    pub age_ms: Option<i64>,
    /// The age reached the staleness threshold (2 000 ms, LIVE-06): the screen
    /// shows `—` and `STALE <age>` instead of the frozen number.
    pub stale: bool,
}

/// One device row of the device overview's live read (§3): the
/// registry entry in registration order with its DEV-05 state and the
/// readings of exactly the metrics its capabilities name — a metric the device
/// does not advertise carries no reading row.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceReadingRowDto {
    /// The device the row belongs to (the registry's `DeviceId`).
    pub device_id: String,
    /// The DEV-05 state word (`idle`, `scanning`, `connecting`, `ready`,
    /// `degraded`, `reconnecting`, `lost`, `closed`): the same vocabulary as
    /// `DeviceLineDto.state`, so a mismatch with the rendered table is
    /// detectable.
    pub state: &'static str,
    /// One reading per metric the device supplies, in the fixed order power,
    /// cadence, heart rate, speed.
    pub readings: Vec<DeviceMetricReadingDto>,
}

/// One value-type cell of the device overview (E5, E6): the value
/// of one of the five value types, the device that resolves it and — for the
/// four measured types — the age and staleness of its last observation.
///
/// `valueType` is `power`, `cadence`, `heartRate`, `speed` or `target`. `mode`
/// is set for the target only (`erg` or `sim`) and `null` for the measured
/// types. A type without a source is `value: null`, `deviceId: null`,
/// `deviceName: null`, `ageMs: null`, `stale: false`; a stale type keeps its
/// last value and age so the screen can say `—` and `STALE <age>` (E4).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ValueReadingDto {
    /// The value-type word: `power`, `cadence`, `heartRate`, `speed` or
    /// `target` (always these five, in this order, target last).
    pub value_type: &'static str,
    /// The value: watts, rpm, bpm and km/h for the measured types, watts
    /// (ERG) or the SIM gear `0..=9` (SIM) for the target; `null` when absent.
    pub value: Option<u16>,
    /// The device the value type resolves to: the resolved source of the
    /// metric, the control device for the target; `null` when nothing
    /// supplies the type.
    pub device_id: Option<String>,
    /// The resolving device's name as the registry knows it, or `null`
    /// together with `deviceId`.
    pub device_name: Option<String>,
    /// Age of the last observation in milliseconds (measured types only);
    /// `null` for the target and for a type without a value.
    pub age_ms: Option<i64>,
    /// The age reached the staleness threshold (LIVE-06); `false` for the
    /// target and for a type without a value.
    pub stale: bool,
    /// `erg` (the written ERG target in watts) or `sim` (the SIM gear `0..=9`)
    /// for the target; `null` for the four measured types and without a ride.
    pub mode: Option<&'static str>,
}

/// The answer of `device_readings {}` (E1–E6): one rebuilt read of
/// the device surface's live values, so the Device overview polls **one**
/// command while its route is open.
///
/// It is not `devices_state`: the drain it performs is destructive (it consumes
/// the port's pending samples), so `devices_state` stays the pure structural
/// read and this read serves the live numbers. `devices` carries one row per
/// registry entry with the values that device delivers; `values` always
/// carries the five value types in the fixed order power, cadence, heart
/// rate, speed, target; `ergRegulatesOn` is the `<device>:power` key of the
/// control device the ERG loop regulates on (DEV-04), the same spelling as
/// `LiveReadoutDto.ergRegulatesOn`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceReadingsDto {
    /// One row per device in the registry, in registration order; empty when
    /// no device is registered.
    pub devices: Vec<DeviceReadingRowDto>,
    /// The five value types in the fixed order power, cadence, heart rate,
    /// speed, target.
    pub values: Vec<ValueReadingDto>,
    /// The device whose own power the ERG loop regulates on, as
    /// `<device>:power` (DEV-04): the control device while it is ready and
    /// measures power; `null` otherwise. With no Power Match the resolved
    /// power source may differ — the screen states this one beside it.
    pub erg_regulates_on: Option<String>,
}

/// Map the `sb-app` readings read (§4.3 of the device-readings specification)
/// onto the wire:
/// [`sb_app::DeviceReadings`] one-to-one — one row per device with its metric
/// words, the five value types in their fixed order and the ERG-regulates key
/// as `<device>:power`.
pub fn device_readings_dto(readings: &sb_app::DeviceReadings) -> DeviceReadingsDto {
    DeviceReadingsDto {
        devices: readings
            .devices
            .iter()
            .map(|row| DeviceReadingRowDto {
                device_id: row.device_id.as_str().to_owned(),
                state: device_state_name(row.state),
                readings: row
                    .readings
                    .iter()
                    .map(|reading| DeviceMetricReadingDto {
                        metric: reading.metric.word(),
                        value: reading.value,
                        age_ms: reading.age_ms,
                        stale: reading.stale,
                    })
                    .collect(),
            })
            .collect(),
        values: readings
            .values
            .iter()
            .map(|value| ValueReadingDto {
                value_type: value.value_type.word(),
                value: value.value,
                device_id: value.device_id.as_ref().map(|id| id.as_str().to_owned()),
                device_name: value.device_name.clone(),
                age_ms: value.age_ms,
                stale: value.stale,
                mode: value.mode.map(sb_app::TargetMode::word),
            })
            .collect(),
        erg_regulates_on: readings
            .erg_regulates_on
            .as_ref()
            .map(|device| sb_domain::SourceId::new(device.clone(), sb_domain::Metric::Power).key()),
    }
}

// --- Connection-log export contract (RC-09: DEV-10, PLT-10) -----------------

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

/// The newest recorded migration run (BE-70, PLT-09, DSN-08 item 7): the
/// `Migrated — <date>, v<from> → v<to>` line's facts. The instant is epoch
/// milliseconds — the screen formats the date and time from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaMigrationDto {
    /// `user_version` as the run found it — `0` on a fresh store.
    pub from_version: u32,
    /// The version the run ended at.
    pub to_version: u32,
    /// The epoch-millisecond instant the run committed.
    pub migrated_at_epoch_ms: i64,
}

/// The newest pre-migration backup a rollback restores (BE-70, PLT-09,
/// DSN-08 item 7): the `Roll back to version <n> — restores the v<n> store ·
/// <N> rides` facts — the version the backup holds and how many rides the
/// backup file itself contains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaBackupDto {
    /// The schema version the backup holds — the version a rollback restores.
    pub version: u32,
    /// How many rides the backup contains (tombstoned rides excluded).
    pub rides: u32,
}

/// The answer of `schema_status {}` (BE-70, PLT-09, DSN-08 item 7): the
/// current schema version, the last migration run's facts, the newest
/// pre-migration backup and whether a rollback is offered. Without a backup
/// `backup` is `null`, `rollbackAvailable` is `false` and
/// `rollbackUnavailableReason` names the reason — the screen disables the
/// action and says why, it never hides the row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaStatusDto {
    /// The schema version the open store runs at.
    pub version: u32,
    /// The newest recorded migration run, `null` when the store's journal
    /// carries no row.
    pub last_migration: Option<SchemaMigrationDto>,
    /// The newest pre-migration backup, `null` when the store holds none.
    pub backup: Option<SchemaBackupDto>,
    /// Whether a rollback is offered (exactly when a backup exists).
    pub rollback_available: bool,
    /// Why the rollback is not offered; `null` while it is offered.
    pub rollback_unavailable_reason: Option<String>,
}

/// The [`SchemaStatusDto`] of one status read: the current version, the last
/// migration's facts, the newest backup with its ride count, and the rollback
/// availability with its reason.
pub fn schema_status_dto(view: &SchemaStatusView) -> SchemaStatusDto {
    SchemaStatusDto {
        version: view.version,
        last_migration: view.last_migration.as_ref().map(|run| SchemaMigrationDto {
            from_version: run.from_version,
            to_version: run.to_version,
            migrated_at_epoch_ms: run.migrated_at_epoch_ms,
        }),
        backup: view.backup.as_ref().map(|backup| SchemaBackupDto {
            version: backup.version,
            rides: backup.rides,
        }),
        rollback_available: view.rollback_available,
        rollback_unavailable_reason: view.rollback_unavailable_reason.map(str::to_owned),
    }
}

/// The answer of `rollback_schema { confirmed }` (BE-70, PLT-09): the schema
/// version the store now runs at — the version of the backup that was put
/// back over the database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SchemaRollbackDto {
    /// The schema version the store reads after the rollback.
    pub version: u32,
}

/// The [`SchemaRollbackDto`] of one rollback: the restored schema version.
pub fn schema_rollback_dto(version: u32) -> SchemaRollbackDto {
    SchemaRollbackDto { version }
}

// --- Diagnostics and capability contract (RC-12: PLT-10, PLT-12) -------------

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
/// route, the version, the failure time and the boot phase trail. No path, no
/// secret and no ride data — what the process itself says.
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
}

// --- Setup contract (RC-13: PLT-21) -----------------------------------------

/// One permission row of the setup screen (`SetupDto.permissionRows`, RC-13,
/// PLT-21, §8.11, DSN-08 `08 Setup` / `L06 Setup`): the row word, the state
/// the platform reports and the short purpose line the screen prints under
/// the row label.
///
/// `row` is one of the five permission rows PLT-21 names: `bluetoothScan`,
/// `location`, `notifications`, `backgroundActivity`, `batteryExemption`.
/// `state` is one of the three setup words: `notAsked`, `granted`, `denied`.
/// There is **no fourth word** for a permission a platform cannot raise: the
/// list carries only the rows the platform actually raises (Q47 = a), so a
/// client with nothing to ask answers an **empty** `permissionRows` list —
/// the Linux laptop, which never shows a checkbox for a permission it cannot
/// request — rather than rows in an invented state. `purpose` is the purpose
/// line §8.11 states for the row ("find and control the trainer, the pedals
/// and the straps"; "keep recording when the screen is locked"), built by the
/// core so UI-47 prints the core's sentence and no UI string duplicates it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetupPermissionRowDto {
    /// The permission row word: `bluetoothScan`, `location`, `notifications`,
    /// `backgroundActivity` or `batteryExemption` (PLT-21) — UI-47's row
    /// label and the `row` the `ask_permission { row }` command names.
    pub row: &'static str,
    /// The setup state word: `notAsked`, `granted` or `denied` — UI-47's row
    /// tick, exclamation mark and status word.
    pub state: &'static str,
    /// The short purpose line §8.11 states for the row — UI-47's purpose
    /// line under the row label; a denied row prints what stops working.
    pub purpose: &'static str,
}

/// One [`SetupPermissionRowDto`] row of the setup screen (RC-13, PLT-21,
/// BE-79): the row word, the state the platform reports and the purpose line.
pub fn setup_permission_row_dto(
    row: &'static str,
    state: &'static str,
    purpose: &'static str,
) -> SetupPermissionRowDto {
    SetupPermissionRowDto {
        row,
        state,
        purpose,
    }
}

/// The athlete block of the setup screen (`SetupDto.athlete`, RC-13, PLT-21,
/// §8.11, `YOUR NUMBERS` of `08 Setup` / `L06 Setup`): the two athlete values
/// a ride needs, with their defaults visible — the same values
/// [`AthleteSettingsDto`] carries, so the setup screen and the settings block
/// cannot disagree about them.
///
/// FTP is entered by hand and **defaults to 200 W** while
/// `ftpIsDefault` is `true`, which it stays until an FTP is confirmed for the
/// first time (WKT-16); UI-47 shows its default label while true. Max HR has
/// **no default** (ANA-12): a fresh store answers `maxHrBpm: null` and
/// `maxHrSource: null` — UI-47 prints `not set` — and `maxHrSource` is the
/// source word of a stored value: `measured` when typed or stepped,
/// `estimated` after `Estimate from age` (220 − age).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetupAthleteDto {
    /// The base FTP in whole watts (WKT-16); `200` while `ftpIsDefault` is
    /// true — UI-47's `FTP` stepper value.
    pub ftp_w: u16,
    /// `true` until an FTP is confirmed for the first time (WKT-16); UI-47
    /// shows its default label while true.
    pub ftp_is_default: bool,
    /// The athlete's max HR in bpm (`1…=255`); `null` on a fresh store and
    /// until the athlete types or steps it or estimates it from age — never a
    /// default (ANA-12). UI-47's `MAX HEART RATE` row prints `not set` while
    /// null.
    pub max_hr_bpm: Option<u8>,
    /// The source word of `maxHrBpm`: `measured` when typed or stepped,
    /// `estimated` after `Estimate from age`; `null` together with
    /// `maxHrBpm` (ANA-12). UI-47 labels an estimate as an estimate with the
    /// ±10–12 bpm typical-deviation note.
    pub max_hr_source: Option<&'static str>,
}

/// The answer of `setup_state {}` (RC-13, PLT-21, §8.11, DSN-08 `08 Setup` /
/// `L06 Setup`, BE-79): the first-run flag, the permission rows the platform
/// raises and the athlete block. The first-run step renders this answer in
/// both compositions.
///
/// `firstRun` is `true` until `complete_setup` has run once (BE-79's
/// `first_run_done` setting): the setup screen is the first-run step, a
/// second start answers `firstRun: false`, and the screen is reachable again
/// from Settings. `permissionRows` carries **only the rows the platform
/// actually raises** (Q47 = a): on the Linux laptop that is the empty list
/// (`[]`), and UI-47 then renders the athlete block and `Continue` and no
/// checkbox for a permission it cannot request; a platform that raises
/// dialogs answers its rows in PLT-21's order, each with its purpose line.
/// There is no row for a permission a platform cannot request and no word
/// invented for one: the list is empty or it is real.
///
/// Commands fixed by RC-13: `setup_state {}` answers this DTO;
/// `ask_permission { row }` raises that one system dialog and answers the
/// rebuilt `SetupDto` (that row's state moved to `granted` or `denied`; on a
/// platform with no dialog the rows do not change); `complete_setup { ftpW,
/// maxHrBpm, maxHrSource }` validates through the existing settings rules of
/// WK-16/ANA-12, writes FTP and max HR through the settings paths and marks
/// the first run done, answering the rebuilt `SetupDto` with
/// `firstRun: false`. No job, progress or cancel type: every command is one
/// synchronous answer or an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetupDto {
    /// `true` until `complete_setup` has run once — the flag that makes the
    /// `setup` route the first-run step; `false` on every later start.
    pub first_run: bool,
    /// The permission rows the platform actually raises, in PLT-21's order —
    /// the empty list on a platform with no OS permission dialogs (Q47 = a,
    /// the Linux laptop); UI-47's permission rows.
    pub permission_rows: Vec<SetupPermissionRowDto>,
    /// The athlete block: FTP with its default flagged and max HR with its
    /// source — UI-47's `YOUR NUMBERS` block.
    pub athlete: SetupAthleteDto,
}

/// The [`SetupDto`] of the `setup_state`, `ask_permission` and
/// `complete_setup` commands (RC-13, PLT-21, BE-79): the first-run flag, the
/// permission rows the platform raises (possibly none, Q47 = a) and the
/// athlete block.
pub fn setup_dto(
    first_run: bool,
    permission_rows: Vec<SetupPermissionRowDto>,
    athlete: SetupAthleteDto,
) -> SetupDto {
    SetupDto {
        first_run,
        permission_rows,
        athlete,
    }
}

/// Map the setup use case's [`sb_app::SetupView`] onto the RC-13 [`SetupDto`]
/// (BE-79, PLT-21): the first-run flag, the permission rows the platform
/// probe reports (possibly none, Q47 = a) and the athlete block. The mapper
/// is the one place the view's words become the wire fields — no logic and no
/// arithmetic above the core (ADR-0006).
pub fn setup_view_dto(view: &sb_app::SetupView) -> SetupDto {
    setup_dto(
        view.first_run,
        view.permission_rows
            .iter()
            .map(|row| setup_permission_row_dto(row.row, row.state, row.purpose))
            .collect(),
        SetupAthleteDto {
            ftp_w: view.athlete.ftp_w,
            ftp_is_default: view.athlete.ftp_is_default,
            max_hr_bpm: view.athlete.max_hr_bpm,
            max_hr_source: view.athlete.max_hr_source,
        },
    )
}
