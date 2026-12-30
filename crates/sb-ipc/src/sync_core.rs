//! Sync core contract (RC-11: SYNC-02, SYNC-05, SYNC-07, SYNC-09)

use crate::{RideUploadDto, SummaryDto, SyncStateDto, SyncSwitchesDto, sync_switches_from};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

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

/// The cluster link state of one destination (CLU-20, CLU-21; plan §10.3):
/// the device whose keystore holds the destination's credential — the only
/// device that talks to the destination.
///
/// `ownerDeviceId`/`ownerDeviceName` are `null` while no link record exists
/// or the record is unowned. `connectedThroughCluster` names a **paired peer**
/// of this device that is not this device (`Connected through cluster ·
/// <Device name>` — the wording is copy, `ui/src/copy/strings.ts`, not data);
/// `ownedHere` names this device as the owner; `canConnectHere` is
/// `!ownedHere` and is what offers `Connect on this device`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SyncLinkDto {
    /// The owner device id the link record names; `null` while unowned.
    pub owner_device_id: Option<String>,
    /// The owner device name the link record names; `null` while unowned.
    pub owner_device_name: Option<String>,
    /// The record names a paired peer of this device that is not this device.
    pub connected_through_cluster: bool,
    /// The record names this device: it holds the key and runs the requests.
    pub owned_here: bool,
    /// This device may take the link over (`Connect on this device`).
    pub can_connect_here: bool,
}

/// One destination row of the sync screen's destination list (UI-48, SYNC-11,
/// SYNC-12; DSN-07 2026-12-12 `DESTINATIONS`): the destination word, its
/// aggregate state word, the last successful upload instant of that
/// destination, how many rides wait and the newest uploaded ride's identity
/// facts — the remote id the destination recorded (Strava: the upload id) and
/// the ride it belongs to (`upload 2847193642 · ride 8f3c2a1b`).
///
/// `state` is the destination-level word of D-V4-9; `remoteId` and `rideId`
/// are `null` before the first upload of that destination. `link` is the
/// cluster link state of the destination (CLU-20, CLU-21) and is always
/// present.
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
    /// The cluster link state of the destination — who holds its key.
    pub link: SyncLinkDto,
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
/// instant, waiting count, the newest uploaded ride's remote id and ride id
/// and the cluster link state of the destination (CLU-20, CLU-21).
pub fn sync_destination_row_dto(view: &sb_app::SyncDestinationView) -> SyncDestinationRowDto {
    SyncDestinationRowDto {
        destination: view.destination,
        state: view.state,
        last_synced_at_epoch_ms: view.last_synced_at_epoch_ms,
        queued_count: view.queued_count,
        remote_id: view.remote_id.clone(),
        ride_id: view.ride_id.clone(),
        credential: sync_credential_dto(&view.credential),
        link: sync_link_dto(&view.link),
    }
}

/// Map the core's link state of one destination onto the contract's
/// [`SyncLinkDto`] (CLU-20, CLU-21; plan §10.3).
pub fn sync_link_dto(view: &sb_app::SyncLinkView) -> SyncLinkDto {
    SyncLinkDto {
        owner_device_id: view.owner_device_id.clone(),
        owner_device_name: view.owner_device_name.clone(),
        connected_through_cluster: view.connected_through_cluster,
        owned_here: view.owned_here,
        can_connect_here: view.can_connect_here,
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
