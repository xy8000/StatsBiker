//! The sync ports: the four switches (SYNC-16, PLT-11, BE-53, D-V4-8) and the
//! activity upload (SYNC-01, SYNC-03, BE-55, D-V4-4/D-V4-6/D-V4-10).
//!
//! The four independent switches of one sync destination live in the client's
//! local store and are readable and writable with no network and no credential
//! present: `metadata`, `plannedWorkouts`, `templateLibrary` and `rideUpload`.
//! **All four are off at first run** and a missing stored row reads as all off
//! — never an invented on. Turning a switch off is what keeps the app silent
//! by default (NFR-60, PLT-11): `ride upload off` means zero upload attempts
//! and nothing queued, enforced by the upload use case before any port call.
//!
//! The words are the contract's lower-case literals (RC-10, BE-80): the
//! destinations `intervals` and `strava` and the kinds `metadata`,
//! `plannedWorkouts`, `templateLibrary`, `rideUpload`. An unknown word is a
//! loud [`PortError::Store`], never a silent fallback to a default.
//!
//! [`UploadPort`] is the one way a finished ride leaves the client: one call
//! is one upload attempt of one (ride, destination). The port carries the
//! domain and the request only — no serde, no HTTP type, no time arithmetic
//! and no retry: the adapter sends the request and maps the destination's
//! answer to an [`UploadReport`] with an [`UploadOutcome`]. The retry policy,
//! the ladder and the state transition belong to the use case and the policy
//! crate (D-V4-10), not to the transport.

use std::fmt;

use sb_domain::{
    ExportFormat, ExportModel, RemoteDeleteOutcome, RideId, SyncConflictReason,
    SyncCredentialState, SyncState, UploadOutcome, Watt,
};

use crate::error::PortError;
use crate::secret::Secret;

/// The sync destinations of v0.4 (D-V4-2, Q43 = a; BE-80, SYNC-11; BE-83,
/// SYNC-10): the Intervals.icu ride upload of the first slice, the Strava ride
/// upload behind the same queue, and the pull-only Garmin Connect activity
/// import. Every destination has its own four-switch row, its own credential
/// (keystore reference `statsbiker.sync.<destination>`) and its own client;
/// the queue and the per-ride state rows are keyed by `(ride, destination)`
/// (BE-58) and belong to the two **outbound** destinations only — a
/// pull-only source uploads nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncDestination {
    /// Intervals.icu — the first destination (D-V4-2, Q43 = a).
    Intervals,
    /// Strava — the second outbound destination (BE-80, SYNC-11).
    Strava,
    /// Garmin Connect — the pull-only activity source (SYNC-10, BE-83): it
    /// has its own switch row and its own credential, pulls activities
    /// (JSON and FIT) and never uploads a ride.
    Garmin,
}

impl SyncDestination {
    /// Every **outbound** destination in the fixed order the contract lists
    /// them — the sync screen's destination list (UI-48): Intervals.icu first,
    /// then Strava. The pull-only Garmin source ([`SyncDestination::Garmin`],
    /// BE-83) uploads nothing and is therefore not in this list.
    pub const ALL: [SyncDestination; 2] = [SyncDestination::Intervals, SyncDestination::Strava];

    /// Every destination, outbound or pull-only, in the contract's order —
    /// the list a contract suite sweeps over the tables every destination has
    /// (its switch row, its credential record).
    pub const EVERY: [SyncDestination; 3] = [
        SyncDestination::Intervals,
        SyncDestination::Strava,
        SyncDestination::Garmin,
    ];

    /// The contract's lower-case destination word: `intervals`, `strava` or
    /// `garmin`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncDestination::Intervals => "intervals",
            SyncDestination::Strava => "strava",
            SyncDestination::Garmin => "garmin",
        }
    }

    /// Whether this destination is an outbound upload destination (it sends
    /// rides, it has a queue and a field mapping) rather than a pull-only
    /// import source (BE-83, SYNC-10).
    pub const fn is_outbound(self) -> bool {
        match self {
            SyncDestination::Intervals | SyncDestination::Strava => true,
            SyncDestination::Garmin => false,
        }
    }

    /// Whether this destination offers an activity **delete** endpoint the app
    /// may call when the athlete asks for a remote delete (SYNC-13, Q48 = c,
    /// issue 417): only Intervals.icu (`DELETE /api/v1/activity/{id}`).
    ///
    /// Strava is `false`: its public API v3 has no delete-activity operation
    /// ("Remove delete activity endpoint", changelog 2017-01-17) and Garmin is
    /// a pull-only import source (BE-83) that uploads nothing. The use case
    /// refuses a `remote` word naming a destination this answers `false` for
    /// before any write or request.
    pub const fn supports_remote_delete(self) -> bool {
        match self {
            SyncDestination::Intervals => true,
            SyncDestination::Strava | SyncDestination::Garmin => false,
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "intervals" => Some(SyncDestination::Intervals),
            "strava" => Some(SyncDestination::Strava),
            "garmin" => Some(SyncDestination::Garmin),
            _ => None,
        }
    }

    /// Parse the stored/wire word, answering an unknown word as a loud,
    /// permanent [`PortError::Store`] — never a silent default.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown sync destination {word:?} (expected \"intervals\", \"strava\" or \"garmin\")"
            ))
        })
    }
}

/// One of the destination's four independent switches (SYNC-16, D-V4-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncSwitchKind {
    /// Athlete metadata (SYNC-15).
    Metadata,
    /// Planned workouts.
    PlannedWorkouts,
    /// Template library.
    TemplateLibrary,
    /// Ride uploads (SYNC-01; the one built path of this slice).
    RideUpload,
}

impl SyncSwitchKind {
    /// The four switches in the fixed order the contract carries them.
    pub const ALL: [SyncSwitchKind; 4] = [
        SyncSwitchKind::Metadata,
        SyncSwitchKind::PlannedWorkouts,
        SyncSwitchKind::TemplateLibrary,
        SyncSwitchKind::RideUpload,
    ];

    /// The contract's lower-case literal: `metadata`, `plannedWorkouts`,
    /// `templateLibrary` or `rideUpload`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncSwitchKind::Metadata => "metadata",
            SyncSwitchKind::PlannedWorkouts => "plannedWorkouts",
            SyncSwitchKind::TemplateLibrary => "templateLibrary",
            SyncSwitchKind::RideUpload => "rideUpload",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "metadata" => Some(SyncSwitchKind::Metadata),
            "plannedWorkouts" => Some(SyncSwitchKind::PlannedWorkouts),
            "templateLibrary" => Some(SyncSwitchKind::TemplateLibrary),
            "rideUpload" => Some(SyncSwitchKind::RideUpload),
            _ => None,
        }
    }

    /// Parse the stored/wire word, answering an unknown word as a loud,
    /// permanent [`PortError::Store`] — never a silent fallback.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown sync switch kind {word:?} (expected \"metadata\", \
                 \"plannedWorkouts\", \"templateLibrary\" or \"rideUpload\")"
            ))
        })
    }
}

/// One destination's four switch values. [`Default`] is all four `false`
/// (SYNC-16: all off at first run; a missing row reads as all off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncSwitches {
    pub metadata: bool,
    pub planned_workouts: bool,
    pub template_library: bool,
    pub ride_upload: bool,
}

impl SyncSwitches {
    /// All four switches off — the fresh-store default.
    pub const ALL_OFF: Self = Self {
        metadata: false,
        planned_workouts: false,
        template_library: false,
        ride_upload: false,
    };

    /// Whether the named switch is on.
    pub const fn is_on(&self, kind: SyncSwitchKind) -> bool {
        match kind {
            SyncSwitchKind::Metadata => self.metadata,
            SyncSwitchKind::PlannedWorkouts => self.planned_workouts,
            SyncSwitchKind::TemplateLibrary => self.template_library,
            SyncSwitchKind::RideUpload => self.ride_upload,
        }
    }

    /// Flip one switch in place, leaving the other three unchanged.
    pub fn set(&mut self, kind: SyncSwitchKind, enabled: bool) {
        match kind {
            SyncSwitchKind::Metadata => self.metadata = enabled,
            SyncSwitchKind::PlannedWorkouts => self.planned_workouts = enabled,
            SyncSwitchKind::TemplateLibrary => self.template_library = enabled,
            SyncSwitchKind::RideUpload => self.ride_upload = enabled,
        }
    }

    /// The same record with one switch set, leaving the other three unchanged.
    pub fn with(mut self, kind: SyncSwitchKind, enabled: bool) -> Self {
        self.set(kind, enabled);
        self
    }
}

/// The four sync switches of one destination (SYNC-16, BE-53).
///
/// One [`SyncSwitchesPort::set_sync_switch`] call is one durable write: the
/// store creates the destination's row with the value written or updates the
/// one column, commits, and returns the stored record. A missing row reads
/// as [`SyncSwitches::ALL_OFF`].
pub trait SyncSwitchesPort {
    /// Read the destination's four switches; a missing row reads as all off.
    fn sync_switches(&self, destination: SyncDestination) -> Result<SyncSwitches, PortError>;

    /// Write one switch and return the stored record after commit. The other
    /// three switches keep their stored value.
    fn set_sync_switch(
        &mut self,
        destination: SyncDestination,
        kind: SyncSwitchKind,
        enabled: bool,
    ) -> Result<SyncSwitches, PortError>;
}

/// One of the four fields a destination's field mapping covers (SYNC-12,
/// BE-81): the name, the description, the privacy and the sport type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldMappingField {
    /// The activity's name.
    Name,
    /// The activity's description.
    Description,
    /// The activity's privacy (private).
    Privacy,
    /// The activity's sport type.
    SportType,
}

impl FieldMappingField {
    /// The four fields in the fixed order the DSN-07 frame draws them.
    pub const ALL: [FieldMappingField; 4] = [
        FieldMappingField::Name,
        FieldMappingField::Description,
        FieldMappingField::Privacy,
        FieldMappingField::SportType,
    ];

    /// The contract's lower-case word: `name`, `description`, `privacy` or
    /// `sportType`.
    pub const fn word(self) -> &'static str {
        match self {
            FieldMappingField::Name => "name",
            FieldMappingField::Description => "description",
            FieldMappingField::Privacy => "privacy",
            FieldMappingField::SportType => "sportType",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "name" => Some(FieldMappingField::Name),
            "description" => Some(FieldMappingField::Description),
            "privacy" => Some(FieldMappingField::Privacy),
            "sportType" => Some(FieldMappingField::SportType),
            _ => None,
        }
    }

    /// Parse the stored/wire word, answering an unknown word as a loud,
    /// permanent [`PortError::Store`] — never a silent fallback.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown field mapping field {word:?} (expected \"name\", \"description\", \
                 \"privacy\" or \"sportType\")"
            ))
        })
    }
}

/// The drawn source values of the DSN-07 frame (`DSN-07 · Field mapping —
/// Strava — phone`: Name `Ride title`, Description `Ride notes`, Privacy
/// `Private`, Sport type `Ride`). They are the per-destination defaults the
/// mapping writes and what the screen lists beside each field.
pub const FIELD_SOURCE_RIDE_TITLE: &str = "Ride title";
/// The description's drawn source value (`Ride notes`).
pub const FIELD_SOURCE_RIDE_NOTES: &str = "Ride notes";
/// The privacy's drawn source value (`Private`).
pub const FIELD_SOURCE_PRIVATE: &str = "Private";
/// The sport type's drawn source value (`Ride`).
pub const FIELD_SOURCE_RIDE: &str = "Ride";

/// One mapped field (SYNC-12, BE-81): its source value and its opt-out.
///
/// `enabled == false` is the opt-out: the field is absent from the upload
/// request the adapter sends (never sent empty). The source value is what the
/// core writes to the destination field when it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedField {
    /// The source value written to the destination field when it is on.
    pub source: String,
    /// Whether the field is sent; `false` = opted out.
    pub enabled: bool,
}

/// One destination's field mapping (SYNC-12, BE-81): the four fields a ride
/// upload carries to an outbound destination — name, description, privacy,
/// sport type — each with its source value and an opt-out, and per-destination
/// defaults.
///
/// Only outbound destinations are mapped (Intervals.icu and Strava); a
/// pull-only source (Garmin Connect) has no field mapping. The defaults are
/// the ones the DSN-07 frame draws: Name `Ride title` on, Description `Ride
/// notes` **off**, Privacy `Private` on, Sport type `Ride` on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldMapping {
    /// The destination the mapping belongs to.
    pub destination: SyncDestination,
    /// The activity name field.
    pub name: MappedField,
    /// The activity description field.
    pub description: MappedField,
    /// The activity privacy field.
    pub privacy: MappedField,
    /// The activity sport type field.
    pub sport_type: MappedField,
}

impl FieldMapping {
    /// The per-destination defaults of the DSN-07 frame: Name `Ride title`
    /// on, Description `Ride notes` off, Privacy `Private` on, Sport type
    /// `Ride` on.
    pub fn defaults(destination: SyncDestination) -> Self {
        Self {
            destination,
            name: MappedField {
                source: FIELD_SOURCE_RIDE_TITLE.to_string(),
                enabled: true,
            },
            description: MappedField {
                source: FIELD_SOURCE_RIDE_NOTES.to_string(),
                enabled: false,
            },
            privacy: MappedField {
                source: FIELD_SOURCE_PRIVATE.to_string(),
                enabled: true,
            },
            sport_type: MappedField {
                source: FIELD_SOURCE_RIDE.to_string(),
                enabled: true,
            },
        }
    }

    /// The named field's record.
    pub fn field(&self, field: FieldMappingField) -> &MappedField {
        match field {
            FieldMappingField::Name => &self.name,
            FieldMappingField::Description => &self.description,
            FieldMappingField::Privacy => &self.privacy,
            FieldMappingField::SportType => &self.sport_type,
        }
    }

    /// Whether the named field is on (not opted out).
    pub fn is_enabled(&self, field: FieldMappingField) -> bool {
        self.field(field).enabled
    }

    /// Opt the named field in or out, leaving the other three unchanged.
    pub fn set_enabled(&mut self, field: FieldMappingField, enabled: bool) {
        match field {
            FieldMappingField::Name => self.name.enabled = enabled,
            FieldMappingField::Description => self.description.enabled = enabled,
            FieldMappingField::Privacy => self.privacy.enabled = enabled,
            FieldMappingField::SportType => self.sport_type.enabled = enabled,
        }
    }

    /// How many of the four fields are on — the count the entry row prints
    /// (`Field mapping · Strava · 3 of 4`).
    pub fn enabled_count(&self) -> u32 {
        FieldMappingField::ALL
            .iter()
            .filter(|field| self.is_enabled(**field))
            .count() as u32
    }
}

/// The per-destination field mapping (SYNC-12, BE-81).
///
/// One call is one durable SQLite transaction: the store creates the
/// destination's row with the defaults written and the one changed opt-out,
/// or updates the one named column, commits and returns the stored mapping. A
/// destination with no row reads as [`FieldMapping::defaults`]. The source
/// values are stored beside the opt-out flags, so the mapping survives a
/// restart.
pub trait SyncFieldMappingPort {
    /// The destination's stored mapping; a missing row reads as the
    /// per-destination defaults (`FieldMapping::defaults`).
    fn field_mapping(&self, destination: SyncDestination) -> Result<FieldMapping, PortError>;

    /// Write one field's opt-out and return the stored mapping after commit;
    /// the other three fields keep their stored values.
    fn set_field_enabled(
        &mut self,
        destination: SyncDestination,
        field: FieldMappingField,
        enabled: bool,
    ) -> Result<FieldMapping, PortError>;
}

/// The bytes of one ride export for the upload (BE-56, D-V4-7).
///
/// The upload never reads a file from disk: the use case builds the ride's
/// [`ExportModel`] from the stored record and asks this port to render it in
/// one [`ExportFormat`]. The adapter behind it is `sb-adapter-export`'s
/// existing `export(model, format)` — the one writer every export shares, so
/// the uploaded FIT file and the athlete's own FIT export cannot disagree.
///
/// Synchronous and pure from the caller's view (ADR-0005): the use case
/// holds no file handle and names no export type.
pub trait RideFilePort {
    /// Render `model` in `format`. One call is one render; the bytes are
    /// returned as they are written to a file or sent as the multipart part.
    fn render(&self, model: &ExportModel, format: ExportFormat) -> Result<Vec<u8>, PortError>;
}

// `UploadOutcome` (SYNC-01, SYNC-03, D-V4-6, D-V4-10, BE-55) is stated in
// `sb-domain`'s sync vocabulary and re-exported here under the same name: the
// transition rules of BE-60 (`state_for_outcome`, `stops_queue`, `next_wait`)
// need the outcome vocabulary, and a use case may not name an adapter. One
// definition, no copy.

// `RemoteActivity`, `SyncConflictField` and `ConflictResolution` (BE-65,
// SYNC-05) follow the same rule: the pure comparison (`compare_remote_activity`)
// and the conflict vocabulary live in `sb-domain`, and the ports that carry
// them re-export the one definition.
pub use sb_domain::{ConflictResolution, RemoteActivity, SyncConflictField};

// The athlete-value vocabulary (SYNC-15, NFR-45, BE-84) lives in `sb-domain`
// with its one pure rule (`compare_athlete_value`) and is re-exported here
// under the same names: the ports that carry the stored record and the adapter
// report cannot be a second definition of the words or of the winner rule.
pub use sb_domain::{
    AthleteValueConflict, AthleteValueDirection, AthleteValueNewer, AthleteValueSource,
    AthleteValueWinner, LocalAthleteValue, RemoteAthleteValue, compare_athlete_value,
};

/// The mapped fields an upload request carries (SYNC-12, BE-81).
///
/// One field is `None` exactly when the destination's [`FieldMapping`] opted
/// it out: an opted-out field is absent from the request the adapter sends,
/// never sent empty. A field that is on carries the source value the core
/// mapped it to:
///
/// - `name` — the ride title (the activity name rule of D-V4-6);
/// - `description` — the ride notes (built from the stored ride, see
///   `sb-app`'s `sync_upload`);
/// - `private` — `Some(true)` when the `privacy` field is on (the activity is
///   marked private), `None` when it is opted out;
/// - `sport_type` — the sport type word, e.g. `Ride` (the mapping's source
///   value of the DSN-07 frame).
///
/// The adapters place the fields the destination's documented endpoint
/// accepts: Intervals.icu reads `name` and `description` as query parameters;
/// Strava reads its multipart form fields (`name`, `description`, the
/// privacy switch and `sport_type`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadFields {
    /// The activity name (the ride title); `None` when opted out.
    pub name: Option<String>,
    /// The activity description (the ride notes); `None` when opted out.
    pub description: Option<String>,
    /// `Some(true)` when the `privacy` field is on; `None` when opted out.
    pub private: Option<bool>,
    /// The sport type word (e.g. `Ride`); `None` when opted out.
    pub sport_type: Option<String>,
}

/// One upload attempt of one ride to one destination (BE-55, D-V4-7).
///
/// `external_id` is the stable `statsbiker:<ride id>` the use case built from
/// the one rule; `ride_id` is the domain ride; `fit_bytes` are the ride's FIT
/// file bytes rendered from the stored record (never read from disk);
/// `file_name` is the multipart file name; `fields` are the destination's
/// mapped fields (SYNC-12, BE-81 — each `None` when opted out); `api_key` is
/// the credential, redacted by [`Secret`].
pub struct UploadRequest {
    pub destination: SyncDestination,
    pub ride_id: RideId,
    pub external_id: String,
    pub file_name: String,
    pub fit_bytes: Vec<u8>,
    pub fields: UploadFields,
    pub api_key: Secret,
}

impl fmt::Debug for UploadRequest {
    /// Prints the shape of the request, never its credential and never the
    /// FIT bytes: `api_key` prints redacted (`Secret(••••)`), the bytes as
    /// their length (§2.3 item 12, D-V4-17).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadRequest")
            .field("destination", &self.destination)
            .field("ride_id", &self.ride_id)
            .field("external_id", &self.external_id)
            .field("file_name", &self.file_name)
            .field("fit_bytes_len", &self.fit_bytes.len())
            .field("fields", &self.fields)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// What the destination answered to one upload attempt — the port's whole
/// report (BE-55).
///
/// `http_status` is the status code of an HTTP answer and `None` when no HTTP
/// answer arrived (`Unreachable`); `remote_id` is the remote activity id of an
/// `Uploaded`/`AlreadySynced` answer; `retry_after_s` is the adapter's parsing
/// of the `Retry-After` header (delta-seconds or an HTTP-date) into seconds —
/// the port carries no time arithmetic; `error_text` is the status line plus
/// the answer's message for every non-success outcome, with the
/// `Authorization` value (and the key) stripped.
///
/// No field can carry the credential: the report holds strings the adapter
/// sanitised, never the request's [`Secret`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadReport {
    pub outcome: UploadOutcome,
    pub http_status: Option<u16>,
    pub remote_id: Option<String>,
    pub retry_after_s: Option<u32>,
    pub error_text: Option<String>,
}

/// The activity upload port (SYNC-01, SYNC-03, BE-55): one call is one upload
/// attempt of one (ride, destination).
///
/// Synchronous like every port (ADR-0005): the adapter owns its blocking HTTP
/// client and its timeout. The trait speaks domain and port types only — no
/// HTTP type, no serde, no `PortError` for an HTTP answer: every status and
/// every transport failure is an [`UploadReport`] with an [`UploadOutcome`].
/// `Err(PortError)` is reserved for a request this build cannot even attempt
/// (an empty base URL, an unavailable adapter).
pub trait UploadPort {
    /// Upload one ride's FIT file to the request's destination and map the
    /// answer to an [`UploadReport`]. Never retries and never sleeps: the
    /// caller owns the retry ladder (D-V4-10).
    fn upload(&self, request: &UploadRequest) -> Result<UploadReport, PortError>;
}

/// One read of the remote copy of a synced activity (BE-65, SYNC-05): the
/// destination, the remote activity id the store recorded and the credential.
///
/// The credential travels with the call for the same reason as in
/// [`UploadRequest`]: the adapter holds no credential and the key crosses only
/// as a [`Secret`], which prints redacted in `Debug` (§2.3 item 12, D-V4-12).
/// The card's shorthand `fetch_activity(destination, remote_id)` is realised
/// as this request struct so the call can authenticate without the adapter
/// keeping a key.
pub struct ActivityRequest {
    /// The destination the activity lives at.
    pub destination: SyncDestination,
    /// The remote activity id the store recorded for the ride (e.g. `i55751783`).
    pub remote_id: String,
    /// The credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for ActivityRequest {
    /// Prints the shape of the read, never its credential: `api_key` prints
    /// redacted (`Secret(••••)`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActivityRequest")
            .field("destination", &self.destination)
            .field("remote_id", &self.remote_id)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// The remote activity read (BE-65, SYNC-05): the destination's documented
/// single-activity read behind a port, so the remote check of a synced ride
/// names no adapter and no HTTP type.
///
/// A sibling of [`UploadPort`] rather than a method on it: the upload path and
/// the remote check are two different jobs of the same client, and a test
/// double that scripts uploads does not have to answer reads.
///
/// The mapping is the adapter's: 200 → the [`RemoteActivity`] the destination
/// reports (the fields the app set), 404 → `exists: false` (the remote copy is
/// gone, `remoteMissing`), and any other answer or transport failure → `Err`
/// (the read failed; nothing is written and the ride keeps its stored state).
/// Synchronous like every port (ADR-0005); one call is one request.
pub trait RemoteActivityPort {
    /// Read the remote copy of one activity (the 200/404/error mapping above).
    fn fetch_activity(&self, request: &ActivityRequest) -> Result<RemoteActivity, PortError>;
}

/// What the destination answered to one remote delete attempt (SYNC-13,
/// Q48 = c, issue 417) — the port's whole report.
///
/// `http_status` is the status code of an HTTP answer and `None` when no HTTP
/// answer arrived; `error_text` is the status line plus the answer's message
/// for every failed outcome, with the `Authorization` value (and the key)
/// stripped. No field can carry the credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDeleteReport {
    /// What the destination's answer means (2xx `Deleted`, 404 `AlreadyGone`,
    /// 401/403 `AuthRejected`, 429 `RateLimited`, else `Failed`).
    pub outcome: RemoteDeleteOutcome,
    /// The HTTP status of an answer, `None` when no HTTP answer arrived.
    pub http_status: Option<u16>,
    /// The redacted status line plus the answer's message, if any.
    pub error_text: Option<String>,
}

/// The remote delete port (SYNC-13, Q48 = c, issue 417): one call is one
/// `DELETE` of one uploaded activity at the request's destination.
///
/// A sibling of [`UploadPort`] and [`RemoteActivityPort`]: the destination
/// that can delete remotely is Intervals.icu only
/// ([`SyncDestination::supports_remote_delete`]); the Strava client does not
/// implement this port. Synchronous like every port (ADR-0005); one call is
/// one request, never retried and never queued — the athlete confirmed the
/// delete and waits for the answer.
pub trait RemoteDeletePort {
    /// Delete the remote activity named by the request and map the answer to
    /// a [`RemoteDeleteReport`]. Never retries and never sleeps.
    fn delete_activity(&self, request: &ActivityRequest) -> Result<RemoteDeleteReport, PortError>;
}

/// One credential probe (Operator finding V17-3, 2026-12-25): a lightweight
/// authenticated read of the destination with the stored key — no ride is
/// uploaded, no state is written, nothing but the answer is returned.
///
/// The credential crosses only as a [`Secret`], which prints redacted in
/// `Debug` (§2.3 item 12, D-V4-12).
pub struct CredentialProbeRequest {
    /// The destination to reach.
    pub destination: SyncDestination,
    /// The stored credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for CredentialProbeRequest {
    /// Prints the destination only, never the credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CredentialProbeRequest")
            .field("destination", &self.destination)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// What the credential probe found (Operator finding V17-3, 2026-12-25).
///
/// `Accepted` — the destination answered a 2xx for the key; `AuthRejected` —
/// 401/403 (the key is refused); `Failed` — any other answer or no answer at
/// all (network, timeout, 5xx, an unexpected status), with the redacted
/// error text naming the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialProbeOutcome {
    /// The destination accepted the key (2xx).
    Accepted,
    /// The destination refused the key (401/403).
    AuthRejected,
    /// Any other answer or no answer at all: the connection failed.
    Failed,
}

impl CredentialProbeOutcome {
    /// The contract word the status view and the probe answer carry:
    /// `accepted`, `rejected` or `failed`.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::AuthRejected => "rejected",
            Self::Failed => "failed",
        }
    }

    /// Every outcome word, in the contract's order.
    pub const ALL: [CredentialProbeOutcome; 3] = [Self::Accepted, Self::AuthRejected, Self::Failed];
}

/// The answer of one credential probe: the outcome word, the HTTP status when
/// one reached the server and the redacted error line for a refusal or
/// failure. No field can carry the credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialProbeReport {
    /// What the destination answer means.
    pub outcome: CredentialProbeOutcome,
    /// The HTTP status of an answer, `None` when no HTTP answer arrived.
    pub http_status: Option<u16>,
    /// The status line plus the answer's message (redacted), if any.
    pub error_text: Option<String>,
}

/// The credential probe port (Operator finding V17-3, 2026-12-25): the one
/// lightweight read the sync screen makes right after a key is saved — over
/// the same client and destination as [`UploadPort`], with no upload.
///
/// A sibling of [`UploadPort`] rather than a method on it: the probe never
/// renders a ride, never touches the queue and a double that scripts uploads
/// does not have to answer probes. Every HTTP status and every transport
/// failure is a [`CredentialProbeReport`]; `Err(PortError)` is reserved for a
/// request this build cannot even attempt (an empty base URL).
/// Synchronous like every port (ADR-0005); one call is one request.
pub trait CredentialProbePort {
    /// Probe the destination with the request's credential and map the answer.
    fn probe_credential(
        &self,
        request: &CredentialProbeRequest,
    ) -> Result<CredentialProbeReport, PortError>;
}

/// The facts of one failed attempt ([`SyncQueuePort::record_failure`],
/// BE-58): the attempt number, the core-computed next attempt instant
/// (`None` = no automatic next attempt), the HTTP status of the answer when
/// one reached the server, the error line the adapter reported (stored only
/// after [`redact_credentials`] scrubbed it) and the failure instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncFailure<'a> {
    /// The attempt number the queue row records.
    pub attempt: u32,
    /// When the next attempt may run, epoch milliseconds; `None` when no
    /// automatic attempt is scheduled (a permanent failure or an auth stop).
    pub next_attempt_at_ms: Option<i64>,
    /// The HTTP status that answered, when one reached the server.
    pub http_status: Option<u16>,
    /// The error line to store (redacted before it is written); never a key.
    pub error_text: Option<&'a str>,
    /// When the failure was recorded, epoch milliseconds.
    pub at_ms: i64,
}

/// One queue row of one destination (`sync_queue`, migration 0021, BE-58,
/// SYNC-02, SYNC-07): the work waiting for one ride at one destination.
///
/// `queued_at_ms` is the ride's own start time, written on the first enqueue
/// (BE-60: the queue row carries the ride start — the `startedAtEpochMs` of
/// the queue row) and never changes: a restart or a retry uploads the ride
/// with its original timestamp (SYNC-02). `attempts` counts the attempts
/// started so far; `next_attempt_at_ms` is the core-computed instant of the
/// next attempt (`None` when none is scheduled — a permanent failure, an auth
/// stop or a fresh row) and `state` is the stored word of D-V4-9.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncJob {
    /// The queued ride.
    pub ride_id: RideId,
    /// The destination the ride waits for.
    pub destination: SyncDestination,
    /// When the ride was queued (its own start time), epoch milliseconds —
    /// never rewritten.
    pub queued_at_ms: i64,
    /// How many attempts this queue row has started.
    pub attempts: u32,
    /// When the next attempt may run, epoch milliseconds; `None` when no
    /// automatic attempt is scheduled or the row is due now.
    pub next_attempt_at_ms: Option<i64>,
    /// The stored destination-level state word (D-V4-9).
    pub state: SyncState,
    /// The content hash the ride was enqueued with (BE-41's hash, kept so
    /// duplicate suppression can compare it — BE-63).
    pub content_hash: String,
}

/// The stored per-ride, per-destination sync state (`ride_sync_state`,
/// migration 0021, BE-58): what the screens read for one ride.
///
/// `state` is the stored word of D-V4-9; `remote_id` and
/// `uploaded_at_epoch_ms` are written once on the first successful upload
/// (D-V4-7); `http_status` and the redacted `error_text` describe the last
/// failed attempt; `remote_missing` is the `remoteMissing` conflict flag
/// (BE-65); `content_hash` is the hash of the ride content captured at
/// enqueue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideSyncRecord {
    /// The ride the state belongs to.
    pub ride_id: RideId,
    /// The destination the state belongs to.
    pub destination: SyncDestination,
    /// The stored destination-level state word (D-V4-9).
    pub state: SyncState,
    /// The destination's activity id, once uploaded; never overwritten by a
    /// retry of a synced ride (D-V4-7).
    pub remote_id: Option<String>,
    /// When the ride reached the destination, epoch milliseconds; `None`
    /// before the first successful upload.
    pub uploaded_at_epoch_ms: Option<i64>,
    /// The content hash captured at enqueue, when the ride was queued.
    pub content_hash: Option<String>,
    /// The HTTP status of the last attempt that reached the server.
    pub http_status: Option<u16>,
    /// The redacted last error line; never a key or an `Authorization` value.
    pub error_text: Option<String>,
    /// Whether the remote copy is gone (`remoteMissing`, BE-65).
    pub remote_missing: bool,
    /// When this row was last written, epoch milliseconds.
    pub updated_at_ms: i64,
}

/// The stored conflict record of one (ride, destination) (`ride_sync_conflicts`
/// and its insert-only `ride_sync_conflict_fields`, migration 0023, BE-65,
/// SYNC-05, D-V4-11): why the remote check flagged the ride, the differing
/// fields `(field, local, remote)` as evidence and how (or whether) the athlete
/// closed it.
///
/// `resolved_at_ms` and `resolution` are both `None` while the conflict is
/// open; [`SyncQueuePort::resolve_conflict_row`] and
/// [`SyncQueuePort::apply_conflict_resolution`] set both once (BE-66) and
/// never rewrite them. The field rows are insert-only evidence: a later
/// detection never rewrites the recorded values (D-V4-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncConflictRecord {
    /// The conflicted ride.
    pub ride_id: RideId,
    /// The destination the conflict belongs to.
    pub destination: SyncDestination,
    /// Why the ride is in conflict: `remoteEdited` or `remoteMissing`.
    pub reason: SyncConflictReason,
    /// The differing fields in the order they were recorded (`name`,
    /// `startTime`, `duration`); empty for `remoteMissing`.
    pub fields: Vec<SyncConflictField>,
    /// When the remote check detected the conflict, epoch milliseconds.
    pub detected_at_ms: i64,
    /// When the athlete closed the conflict, epoch milliseconds; `None` while
    /// it is open.
    pub resolved_at_ms: Option<i64>,
    /// How the athlete closed the conflict (`keepLocal`,
    /// `keepRemoteMetadata` or `detach`); `None` while it is open.
    pub resolution: Option<ConflictResolution>,
}

impl SyncConflictRecord {
    /// Whether the conflict is still open (`resolved_at_ms` is `None`).
    pub fn is_open(&self) -> bool {
        self.resolved_at_ms.is_none()
    }
}

/// Who caused an audit row (D-V4-9, SYNC-07): the automatic runner
/// (`automatic`) or the athlete's own action — manual re-sync, repair, a
/// conflict resolution (`manual`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncActor {
    /// The background runner or a due instant.
    Automatic,
    /// A manual command (`sync_now`, repair, resolve_conflict).
    Manual,
}

impl SyncActor {
    /// Every actor word.
    pub const ALL: [SyncActor; 2] = [SyncActor::Automatic, SyncActor::Manual];

    /// The stored/wire word: `automatic` or `manual`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncActor::Automatic => "automatic",
            SyncActor::Manual => "manual",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "automatic" => Some(SyncActor::Automatic),
            "manual" => Some(SyncActor::Manual),
            _ => None,
        }
    }

    /// Parse the stored word, answering an unknown word as a loud, permanent
    /// [`PortError::Store`] — never a silent default.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown sync audit actor {word:?} (expected \"automatic\" or \"manual\")"
            ))
        })
    }
}

/// One row of the append-only sync audit log (`sync_audit_log`, migration
/// 0021, BE-58, SYNC-07).
///
/// `ride_id` is the ride the row names (`None` for a destination-level row);
/// `category`, `event` and `outcome` are the core's own words;
/// `error_text` is stored after [`redact_credentials`] scrubbed credential
/// material out of it — never a key. The log is append-only: there is no
/// update and no delete (ADR-0023, D-V4-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuditEntry {
    /// The ride the row belongs to, or `None` for a destination-level row.
    pub ride_id: Option<RideId>,
    /// When the event happened, epoch milliseconds.
    pub at_ms: i64,
    /// The destination the row belongs to.
    pub destination: SyncDestination,
    /// The category word (e.g. `rideUpload`).
    pub category: String,
    /// The event word (e.g. `upload`, `repair`, `resolve`).
    pub event: String,
    /// What happened (e.g. `uploaded`, `alreadySynced`, `authRejected`).
    pub outcome: String,
    /// The HTTP status of the attempt when one reached the server.
    pub http_status: Option<u16>,
    /// The redacted error line, if any.
    pub error_text: Option<String>,
    /// Who acted: `automatic` or `manual`.
    pub actor: SyncActor,
}

/// One read of the audit log (BE-58): the rows in append order (all of them,
/// or only one ride's when `audit_read` was given a ride id) and how many
/// rows the log holds in total across every ride (the audit screen's count,
/// UI-40).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncAuditLog {
    pub entries: Vec<SyncAuditEntry>,
    pub total_count: u32,
}

/// The sync queue, the per-ride sync state and the append-only audit log
/// (BE-58, SYNC-02, SYNC-07, D-V4-11, ADR-0023).
///
/// One call is one durable SQLite transaction (ADR-0007, NFR-32/NFR-33): the
/// queue row, the per-ride state row and the audit row a method writes are
/// committed together and read back only after commit. The adapter reads no
/// clock and does no time arithmetic — every instant is passed in by the use
/// case (`queued_at_ms`, `at_ms`, `now_ms`, `next_attempt_at_ms`).
///
/// **The queue is mutable working state** (D-V4-11): the runner inserts,
/// updates and deletes queue rows; `record_uploaded` writes the `synced` state
/// with the remote id and the upload instant once and drops the queue row,
/// and a second call changes nothing; `record_conflict` writes the `conflict`
/// state and drops the queue row. `sync_audit_log` is **append-only** — the
/// store refuses every UPDATE and DELETE with an aborting trigger (ADR-0023).
///
/// **No credential.** No method takes a key, and every `error_text` is stored
/// after [`redact_credentials`] scrubbed credential material out of it
/// (D-V4-12, §2.3 item 12).
pub trait SyncQueuePort {
    /// Queue one ride for one destination: one `sync_queue` row (`queued`,
    /// zero attempts, no next attempt) and the per-ride state row `queued`,
    /// both carrying `content_hash`. Queuing a (ride, destination) that
    /// already has a queue row keeps its original `queued_at_ms`, attempts
    /// and wait; a ride whose per-ride state is already `synced` is not
    /// queued again (the call changes nothing — BE-63: a synced ride is never
    /// uploaded twice).
    fn enqueue(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
    ) -> Result<(), PortError>;

    /// The queue rows that may be attempted now: those with
    /// `next_attempt_at_ms IS NULL OR <= now_ms`, oldest `queued_at_ms` first
    /// (ties by ride id), never a `synced` or `conflict` row.
    fn due(&self, destination: SyncDestination, now_ms: i64) -> Result<Vec<SyncJob>, PortError>;

    /// Start an upload attempt: bump the queue row's `attempts` (never lower
    /// it, at least to `attempt`) and mark the queue row and the per-ride
    /// state `uploading` at `at_ms`. A (ride, destination) with no queue row
    /// is a loud [`PortError::Store`].
    fn mark_uploading(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        attempt: u32,
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// Record a successful upload: write state `synced`, the remote id and
    /// `at_ms` to the per-ride state row and drop the queue row, in one
    /// transaction. Once the ride is `synced` with a remote id a second call
    /// changes nothing but clears a stale queue row (D-V4-7: the remote id and
    /// the time are written once); a conflict state is replaced with the new
    /// remote id (repair, BE-64). A manual re-sync that answers with the same
    /// remote id keeps the upload instant of the first upload; a new remote id
    /// (the `remoteMissing` repair, SYNC-05) is recorded with its own instant.
    fn record_uploaded(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        remote_id: &str,
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// Record a failed attempt: set the queue row's `attempts` to
    /// `failure.attempt`, its `next_attempt_at_ms` and state `failed`, and
    /// the per-ride state `failed` with `failure.http_status` and the redacted
    /// `failure.error_text` at `failure.at_ms`. `next_attempt_at_ms = None`
    /// means no automatic next attempt (a permanent failure; an auth stop is
    /// [`SyncQueuePort::record_auth_stop`]). A (ride, destination) with no
    /// queue row is a loud [`PortError::Store`].
    fn record_failure(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        failure: &SyncFailure<'_>,
    ) -> Result<(), PortError>;

    /// Record an authentication refusal (401/403, D-V4-10, SYNC-06, SYNC-09,
    /// BE-60): the queue row **stays queued** with no next attempt
    /// (`next_attempt_at_ms = NULL`, `attempts` at least `attempt` and its
    /// original `queued_at_ms` kept), and the per-ride state goes back to
    /// `queued` with `http_status` and the redacted `error_text` at `at_ms`.
    ///
    /// The destination's `rejected` credential is what stops the attempts, so
    /// replacing the key resumes the same row with its original timestamp and
    /// the same `external_id` (SYNC-09) — the row is due again as soon as a
    /// run is allowed to attempt it. A (ride, destination) with no queue row
    /// is a loud [`PortError::Store`].
    fn record_auth_stop(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        attempt: u32,
        http_status: Option<u16>,
        error_text: Option<&str>,
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// Record a conflict with its differing fields (BE-65, SYNC-05, D-V4-11,
    /// migration 0023): one transaction — drop any queue row, make the per-ride
    /// state `conflict` at `at_ms` (with `remote_missing` set for
    /// [`SyncConflictReason::RemoteMissing`] and cleared otherwise), and write
    /// the conflict row of `ride_sync_conflicts` together with its `fields` in
    /// the insert-only `ride_sync_conflict_fields`.
    ///
    /// A conflict row is written once per detection:
    ///
    /// - no row yet → the conflict row (`reason`, `detected_at_ms = at_ms`, no
    ///   resolution), every field row in the given order and the state at
    ///   `at_ms`;
    /// - an open row (`resolved_at_ms` is `None`) → the call changes nothing
    ///   (the first detection stands: its `detected_at_ms`, reason, fields and
    ///   the state's `updated_at_ms` keep their values and no field row is
    ///   duplicated);
    /// - a resolved row → a fresh detection replaces it (`reason`,
    ///   `detected_at_ms = at_ms`, resolution cleared), adds every field the
    ///   ride has no row for (`INSERT OR IGNORE`: the field table is
    ///   insert-only, so earlier field rows stay as recorded evidence) and
    ///   sets the state `conflict` at `at_ms`.
    fn record_conflict(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        reason: SyncConflictReason,
        fields: &[SyncConflictField],
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// The stored conflict record of (ride, destination), open or resolved,
    /// with its differing fields in the order they were recorded; `None` when
    /// the remote check never flagged the ride.
    fn conflict(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncConflictRecord>, PortError>;

    /// Close the open conflict of (ride, destination) with the athlete's
    /// choice (BE-65's schema half of BE-66, SYNC-05): set `resolved_at_ms` and
    /// `resolution` in one transaction. The conflict row and its field rows
    /// stay as the record; the per-ride state row is not touched here. A
    /// (ride, destination) with no conflict row, or one already resolved, is a
    /// loud, permanent [`PortError::Store`] — a conflict is resolved once.
    fn resolve_conflict_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// Close the open conflict of (ride, destination) **and** settle the
    /// ride's sync state for the athlete's choice (BE-66, SYNC-05) in one
    /// durable transaction:
    ///
    /// - the conflict row is closed once exactly as
    ///   [`SyncQueuePort::resolve_conflict_row`] does it (`resolved_at_ms =
    ///   at_ms`, `resolution = choice`, the insert-only field rows stay as the
    ///   recorded evidence of the remote values — for `keepRemoteMetadata`
    ///   this is the recorded remote metadata kept beside the state);
    /// - **`keepLocal` / `keepRemoteMetadata`** — the per-ride state row
    ///   returns to `synced` with its existing `remote_id` and upload instant
    ///   untouched, `http_status`/`error_text` cleared and `updated_at_ms =
    ///   at_ms`. The `remote_missing` marker is left as stored: a
    ///   `remoteMissing` conflict keeps the ride marked remote-missing while
    ///   local stays authoritative (only a repair re-uploads it and records a
    ///   new remote id, BE-64). The conflict state row must exist;
    /// - **`detach`** — the link to the remote copy is dropped: the per-ride
    ///   state row and any queue row are deleted (the remote id and upload
    ///   instant are gone and the ride reads `localOnly` / not tracked; a
    ///   manual repair is the only path that queues it again), the conflict row
    ///   and its fields stay resolved with `detach`.
    ///
    /// A (ride, destination) with no conflict row, or one already resolved, is
    /// a loud, permanent [`PortError::Store`] and changes nothing (also when
    /// the state row is missing for `keepLocal`/`keepRemoteMetadata`).
    fn apply_conflict_resolution(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        choice: ConflictResolution,
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// How many conflicts of `destination` are open: a ride in the `conflict`
    /// state whose conflict record carries no resolution yet (`state =
    /// 'conflict'` and `resolved_at_ms IS NULL`) — the `conflictCount` of the
    /// sync status view (`SyncStatusDto`). A detected conflict is written to
    /// both records at once; either closing the row (BE-66) or the ride
    /// leaving the `conflict` state (a repair that re-uploads, BE-64) ends it.
    fn conflict_count(&self, destination: SyncDestination) -> Result<u32, PortError>;

    /// Every ride of `destination` whose stored state is `synced` and which
    /// carries a remote id, ordered by ride id — the rides the remote check
    /// looks at (BE-65, SYNC-05).
    fn synced_rides(&self, destination: SyncDestination) -> Result<Vec<RideSyncRecord>, PortError>;

    /// One queue row, if the (ride, destination) is queued.
    fn queue_row(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<SyncJob>, PortError>;

    /// Every queue row of `destination` in the queue's order — oldest
    /// `queued_at_ms` first, ties by ride id — with no wait or state filter
    /// (a permanently failed row with no next attempt stays listed). The sync
    /// status view (BE-62, UI-37) renders one row per entry and `sync_now`
    /// attempts them all regardless of their wait; `due` remains the
    /// automatic runner's filtered read.
    fn queue_rows(&self, destination: SyncDestination) -> Result<Vec<SyncJob>, PortError>;

    /// One ride's stored per-destination state, if it has one (`None` = never
    /// queued, the destination-level `notConfigured` word).
    fn ride_state(
        &self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<Option<RideSyncRecord>, PortError>;

    /// How many queue rows wait for `destination` (the destination's pending
    /// count).
    fn pending_count(&self, destination: SyncDestination) -> Result<u32, PortError>;

    /// Drop the queue row of (ride, destination) without touching the
    /// per-ride state row (BE-63). A ride already `synced` whose queue row
    /// survived is taken out of the queue and keeps its `synced` state and
    /// remote id (the contract of `record_uploaded` writes the remote id and
    /// the upload instant once). Deleting an absent row is a no-op.
    fn clear_queue_row(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError>;

    /// Drop every working sync row of one tombstoned ride at one destination
    /// in one transaction (BE-67, SYNC-13): its `sync_queue` row, its
    /// `ride_sync_state` row, its `ride_sync_conflicts` row and its insert-only
    /// conflict-field evidence. Used by the runner when it meets a queue row
    /// whose ride carries a tombstone (a deleted ride is never attempted or
    /// replayed); the confirmed `RetentionPort::delete_ride` clears every
    /// destination of the ride in its own transaction. The `sync_audit_log`
    /// rows remain — the audit is the history of the ride's sync. The ride
    /// must already carry its tombstone (the conflict-field trigger of
    /// migration 24 permits the DELETE only then); deleting absent rows is a
    /// no-op.
    fn forget_ride(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
    ) -> Result<(), PortError>;

    /// Put a ride back into the queue for a manual re-sync and repair (BE-64,
    /// SYNC-08): one queue row in state `queued` with `attempts = 0`,
    /// `next_attempt_at_ms = NULL` and the given content hash — the backoff
    /// reset of D-V4-10 — and the per-ride state row `queued` at `at_ms` with
    /// the last attempt's facts cleared (`http_status`, `error_text`,
    /// `remote_missing`), keeping `remote_id` and `uploaded_at_epoch_ms` so
    /// the answer can tell a re-sync of the same remote activity from a new
    /// one. `queued_at_ms` is the ride's own start time: a row that already
    /// exists keeps its stored `queued_at_ms` (SYNC-02 — never rewritten).
    ///
    /// Unlike [`SyncQueuePort::enqueue`], this deliberately re-queues a ride
    /// whose state is already `synced` — the manual re-sync of SYNC-08 — and
    /// overrides a failed row's wait and attempt count. One durable
    /// transaction; a ride with no state row yet gets both rows created.
    fn reset_for_repair(
        &mut self,
        ride_id: &RideId,
        destination: SyncDestination,
        queued_at_ms: i64,
        content_hash: &str,
        at_ms: i64,
    ) -> Result<(), PortError>;

    /// Another ride already `synced` at `destination` with the same content
    /// hash (BE-63, SYNC-04): the ride whose remote activity this ride's
    /// duplicate suppression names. `excluding` is the ride being attempted
    /// and is never answered; only a `synced` row carrying a remote id
    /// matches. The earliest upload (`uploaded_at_epoch_ms`, then the ride
    /// id) wins, so the answer is deterministic.
    fn synced_with_content_hash(
        &self,
        destination: SyncDestination,
        content_hash: &str,
        excluding: &RideId,
    ) -> Result<Option<RideSyncRecord>, PortError>;

    /// Append one row to the audit log. Append-only: the store has no update
    /// and no delete for this table.
    fn audit_append(&mut self, entry: &SyncAuditEntry) -> Result<(), PortError>;

    /// Read the audit log: every row in append order, or only the rows of
    /// `ride_id` when given, together with the total row count across the
    /// whole log.
    fn audit_read(&self, ride_id: Option<&RideId>) -> Result<SyncAuditLog, PortError>;
}

/// The remote-check cadence stamp of one destination (`sync_remote_checks`,
/// migration 25, BE-65 follow-up, SYNC-05).
///
/// BE-65's remote check runs for the destination's `synced` rides when the
/// core's cadence is due (`remote_check_due(last_checked_at_ms, now_ms)`,
/// `REMOTE_CHECK_INTERVAL_MS` = 1 h). The instant of the last pass is the one
/// piece of cadence state the cadence owner needs to keep, so it lives beside
/// the destination's switches and credential record —
/// [`SyncRemoteCheckPort::remote_check_last_checked_at`] answers `None` when no
/// pass has run yet, [`SyncRemoteCheckPort::record_remote_check`] stores the
/// instant of a pass that ran.
///
/// The port takes the instant as an argument and reads no clock: the caller
/// passes the core's `now_ms` (ADR-0005).
pub trait SyncRemoteCheckPort {
    /// The instant of the destination's last remote-check pass, epoch
    /// milliseconds; `None` when no pass has run yet (the first run checks).
    fn remote_check_last_checked_at(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<i64>, PortError>;

    /// Record that the destination's remote-check pass ran at `at_ms`: one
    /// durable write replacing the stored instant, and the stored instant read
    /// back only after commit.
    fn record_remote_check(
        &mut self,
        destination: SyncDestination,
        at_ms: i64,
    ) -> Result<i64, PortError>;
}

/// One destination's stored credential record (`sync_credentials`, migration
/// 0022, BE-61, SYNC-09, D-V4-12): the reference into the OS keystore and the
/// key's last four characters — never the key.
///
/// `secret_ref` is `statsbiker.sync.<destination>` and the key itself lives
/// only in [`SecretPort`](crate::SecretPort); `last_four` is the last four
/// characters of the saved key (what the screen prints as `•••• 7f2a`);
/// `saved_at_ms` is the instant the record was written; `state` is `saved`
/// (no refusal known) or `rejected` (a 401/403 stopped the destination's
/// queue until the key is replaced). No record at all
/// ([`SyncCredentialsPort::credential_record`] answers `None`) is the
/// contract's `state: none`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncCredentialRecord {
    /// The destination the record belongs to.
    pub destination: SyncDestination,
    /// The keystore reference the key is stored under.
    pub secret_ref: String,
    /// The last four characters of the key; never the key.
    pub last_four: String,
    /// When the record was written, epoch milliseconds.
    pub saved_at_ms: i64,
    /// `saved` or `rejected` (`none` is the absence of a record).
    pub state: SyncCredentialState,
}

/// The stored credential record of one destination (BE-61, SYNC-09, D-V4-12,
/// migration 0022).
///
/// **No column can hold the key.** The port carries the keystore reference
/// and the last four characters only; the key is written to and read from
/// [`SecretPort`](crate::SecretPort) under the record's `secret_ref` by the
/// use case, and never reaches the store, an audit row, an error text or a
/// DTO.
///
/// `save_credential_record` is the one write for both a first save and a
/// rotation (SYNC-09): it records the reference, the last four characters,
/// the instant and state `saved`, replacing any earlier record under the same
/// destination while the queue rows and every ride stay untouched.
/// `mark_rejected` turns the stored state `rejected` (after a 401/403).
/// `clear_credential_record` deletes the record — the credential half of
/// Q42 = a's `Disconnect`: the caller deletes the keystore entry through
/// `SecretPort::delete` and returns the four switches to off; rides and queue
/// rows stay.
pub trait SyncCredentialsPort {
    /// The destination's stored credential record; `None` when no credential
    /// is saved (the contract's `state: none`).
    fn credential_record(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<SyncCredentialRecord>, PortError>;

    /// Save (or rotate) the destination's credential record with state
    /// `saved`; a record already stored for the destination is replaced.
    /// `last_four` must be exactly four characters and `secret_ref` non-empty
    /// — anything else is a loud, permanent [`PortError::Store`] and changes
    /// nothing.
    fn save_credential_record(
        &mut self,
        destination: SyncDestination,
        secret_ref: &str,
        last_four: &str,
        at_ms: i64,
    ) -> Result<SyncCredentialRecord, PortError>;

    /// Mark the destination's credential `rejected` (the destination answered
    /// 401/403, SYNC-09); the reference, the last four characters and the
    /// saved instant stay. A destination with no record is a loud, permanent
    /// [`PortError::Store`].
    fn mark_rejected(
        &mut self,
        destination: SyncDestination,
    ) -> Result<SyncCredentialRecord, PortError>;

    /// Delete the destination's credential record (Q42 = a: the record half of
    /// `Disconnect`); deleting an absent record is a no-op. Rides and queue
    /// rows are untouched.
    fn clear_credential_record(&mut self, destination: SyncDestination) -> Result<(), PortError>;
}

/// One destination's stored athlete-value record (SYNC-15, BE-84):
/// **the athlete record** — the FTP the app holds on the athlete's behalf, the
/// source the value came from and the instant it names, plus the last value a
/// `twoWay` push sent to the destination.
///
/// The record is written by the two paths that put a value into the store and
/// by nothing else:
///
/// * a locally confirmed FTP (WKT-16) → `source` [`AthleteValueSource::Local`],
///   `at_ms` = the confirmation instant;
/// * an accepted proposal → `source` [`AthleteValueSource::Intervals`],
///   `at_ms` = the proposal's `fetched_at_ms` (the time of the value).
///
/// A destination with no record reads `None`: the store still holds the 200 W
/// default of WKT-16, and no source or time is named for a value that was never
/// confirmed or imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteValueRecord {
    /// The destination the record belongs to.
    pub destination: SyncDestination,
    /// The FTP the record holds, in watts.
    pub ftp_w: Watt,
    /// Where the value came from: `local` or `intervals`.
    pub source: AthleteValueSource,
    /// The instant the value names, epoch milliseconds.
    pub at_ms: i64,
    /// The FTP the last `twoWay` push sent, when one ever succeeded.
    pub pushed_ftp_w: Option<Watt>,
    /// When that push succeeded, epoch milliseconds.
    pub pushed_at_ms: Option<i64>,
}

/// The proposal on the table for one destination (SYNC-15, NFR-45, BE-84): the
/// remote value with its source and timestamp and the local value it was
/// compared against — **never a write**.
///
/// The card's read model
/// (`AthleteValueProposal { value, source, fetched_at_ms, current_local }`) is
/// exactly `value`, `source`, `fetched_at_ms` and `current_local`; the stored
/// row also carries the destination, the destination's own `updated` instant
/// (the identity of the remote value, so a declined proposal does not come back
/// while the destination still holds the same value) and the `declined` flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteValueProposal {
    /// The destination the remote value was read from.
    pub destination: SyncDestination,
    /// The remote FTP in watts (`value`).
    pub value: Watt,
    /// Where the value came from — [`AthleteValueSource::Intervals`].
    pub source: AthleteValueSource,
    /// When the value was fetched, epoch milliseconds (the run's `now_ms`).
    pub fetched_at_ms: i64,
    /// The local FTP the remote value was compared against (`current_local`).
    pub current_local: Watt,
    /// The destination's own `updated` instant of the value, when it exposes
    /// one — the identity a decline is recorded against.
    pub remote_updated_at_ms: Option<i64>,
    /// Whether the athlete declined this proposal. A declined proposal is still
    /// stored (the identity is what stops a second proposal of the same remote
    /// value); it is not offered again and it never wrote anything.
    pub declined: bool,
}

/// The per-destination athlete-value direction, the athlete record and the
/// proposal on the table (SYNC-15, NFR-45, BE-84).
///
/// One call is one durable SQLite transaction (NFR-32, NFR-33): a write commits
/// and returns the stored row read back after commit. The port reads no clock —
/// every instant is passed in by the use case.
///
/// **The direction is off by default**: a destination with no row reads
/// [`AthleteValueDirection::Off`], and turning the direction off **deletes
/// nothing** — the record and the proposal stay as they are (SYNC-15: "turning
/// the setting off stops both directions, keeps what was already imported and
/// deletes nothing").
///
/// The store is keyed by destination and stores the direction, the athlete
/// record and the proposal of each destination separately; the value path is
/// Intervals.icu's alone (SYNC-15) and the use case refuses the other
/// destinations — the port keeps one table for every destination word so a
/// later destination adds no migration.
///
/// **No credential.** No method takes a key: a key lives only in the keystore
/// ([`SecretPort`](crate::SecretPort)) under the destination's `secret_ref`
/// (D-V4-12), never in a row of this table.
pub trait SyncAthleteValuesPort {
    /// The destination's stored direction; a missing row reads
    /// [`AthleteValueDirection::Off`] — never an invented on (SYNC-15).
    fn athlete_value_direction(
        &self,
        destination: SyncDestination,
    ) -> Result<AthleteValueDirection, PortError>;

    /// Write the destination's direction (creating the row when it does not
    /// exist yet) and return the stored word after commit. Nothing else is
    /// touched: turning the direction off keeps the record and the proposal
    /// (SYNC-15 — it deletes nothing).
    fn set_athlete_value_direction(
        &mut self,
        destination: SyncDestination,
        direction: AthleteValueDirection,
    ) -> Result<AthleteValueDirection, PortError>;

    /// The destination's athlete record; `None` when no value was ever
    /// confirmed locally or accepted from the destination (the store then holds
    /// the 200 W default of WKT-16).
    fn athlete_value_record(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<AthleteValueRecord>, PortError>;

    /// Write the athlete record — the value the app now holds with its source
    /// and time — and return the stored record after commit. The `pushed_*`
    /// columns keep their stored value (a new confirmation does not forget what
    /// was pushed before; the use case compares the two). The direction and any
    /// stored proposal are untouched: whether a proposal is closed is the use
    /// case's separate call.
    fn save_athlete_value_record(
        &mut self,
        destination: SyncDestination,
        ftp_w: Watt,
        source: AthleteValueSource,
        at_ms: i64,
    ) -> Result<AthleteValueRecord, PortError>;

    /// Record that a `twoWay` push of the locally confirmed FTP succeeded at
    /// `at_ms` and return the stored record after commit. A destination with no
    /// athlete record is a loud, permanent [`PortError::Store`] and changes
    /// nothing (only a confirmed local value is ever pushed, WKT-16); a stored
    /// record whose source is not `local` is refused the same way.
    fn record_athlete_value_pushed(
        &mut self,
        destination: SyncDestination,
        ftp_w: Watt,
        at_ms: i64,
    ) -> Result<AthleteValueRecord, PortError>;

    /// The proposal stored for the destination (offered or declined), or `None`
    /// when the destination has none.
    fn athlete_value_proposal(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<AthleteValueProposal>, PortError>;

    /// Store `proposal` as the destination's proposal (replacing any earlier
    /// one) and return the stored row after commit. A proposal whose `source`
    /// is not `intervals` is a loud, permanent [`PortError::Store`] and changes
    /// nothing — a remote value is the one source a proposal has.
    fn save_athlete_value_proposal(
        &mut self,
        proposal: &AthleteValueProposal,
    ) -> Result<AthleteValueProposal, PortError>;

    /// Mark the destination's stored proposal declined and return it after
    /// commit. The proposal stays stored with its identity (value, fetched
    /// instant, the destination's own `updated` instant) so the same remote
    /// value is not offered again while the destination still holds it. A
    /// destination with no proposal is a loud, permanent [`PortError::Store`]
    /// and changes nothing.
    fn mark_athlete_value_proposal_declined(
        &mut self,
        destination: SyncDestination,
    ) -> Result<AthleteValueProposal, PortError>;

    /// Drop the destination's stored proposal (the athlete accepted it, or the
    /// destination now holds the local value). Deleting an absent proposal is a
    /// no-op. The athlete record and the direction are untouched.
    fn clear_athlete_value_proposal(
        &mut self,
        destination: SyncDestination,
    ) -> Result<(), PortError>;
}

/// One read of the destination's athlete value (SYNC-15, BE-84): the
/// destination and the credential, redacted by [`Secret`].
pub struct AthleteValueRequest {
    /// The destination to read from.
    pub destination: SyncDestination,
    /// The stored credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for AthleteValueRequest {
    /// Prints the destination only, never the credential (§2.3 item 12).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AthleteValueRequest")
            .field("destination", &self.destination)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// What one athlete-value read means (SYNC-15, BE-84): the destination answered
/// with a value (`Ok` — the `value` field may still be `None` when the
/// destination holds no FTP settings for a ride), refused the key
/// (`AuthRejected`, 401/403) or failed for any other reason (`Failed`: another
/// status, a transport failure, an answer that is not the documented athlete).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AthleteValueReadOutcome {
    /// The destination answered; `value` carries the read value when it had
    /// one.
    Ok,
    /// The destination refused the credential (401/403).
    AuthRejected,
    /// Any other status, no answer at all or an unreadable answer.
    Failed,
}

impl AthleteValueReadOutcome {
    /// The contract's word: `ok`, `authRejected` or `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            AthleteValueReadOutcome::Ok => "ok",
            AthleteValueReadOutcome::AuthRejected => "authRejected",
            AthleteValueReadOutcome::Failed => "failed",
        }
    }

    /// Every outcome word.
    pub const ALL: [AthleteValueReadOutcome; 3] = [
        AthleteValueReadOutcome::Ok,
        AthleteValueReadOutcome::AuthRejected,
        AthleteValueReadOutcome::Failed,
    ];
}

/// The answer of one athlete-value read: the outcome, the HTTP status when one
/// reached the destination, the remote value when the destination holds one and
/// the redacted reason line for a refusal or failure. No field can carry the
/// credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteValueRead {
    /// What the destination's answer means.
    pub outcome: AthleteValueReadOutcome,
    /// The HTTP status of an answer, `None` when none arrived.
    pub http_status: Option<u16>,
    /// The remote value the destination holds, when it holds one.
    pub value: Option<RemoteAthleteValue>,
    /// The status line plus the answer's message (redacted), if any.
    pub error_text: Option<String>,
}

/// One `twoWay` push of a locally confirmed FTP (SYNC-15, BE-84): the
/// destination, the confirmed value and the credential, redacted by [`Secret`].
pub struct AthleteFtpPushRequest {
    /// The destination to push to.
    pub destination: SyncDestination,
    /// The locally confirmed FTP in watts.
    pub ftp_w: Watt,
    /// The stored credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for AthleteFtpPushRequest {
    /// Prints the destination and the value only, never the credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AthleteFtpPushRequest")
            .field("destination", &self.destination)
            .field("ftp_w", &self.ftp_w)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// What one push of the confirmed FTP means (SYNC-15, BE-84): the destination
/// stored the value (`Pushed`), refused the key (`AuthRejected`, 401/403) or
/// failed for any other reason (`Failed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AthleteFtpPushOutcome {
    /// The destination took the value (a 2xx answer).
    Pushed,
    /// The destination refused the credential (401/403).
    AuthRejected,
    /// Any other status, no answer at all or an unreadable answer.
    Failed,
}

impl AthleteFtpPushOutcome {
    /// The contract's word: `pushed`, `authRejected` or `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            AthleteFtpPushOutcome::Pushed => "pushed",
            AthleteFtpPushOutcome::AuthRejected => "authRejected",
            AthleteFtpPushOutcome::Failed => "failed",
        }
    }

    /// Every outcome word.
    pub const ALL: [AthleteFtpPushOutcome; 3] = [
        AthleteFtpPushOutcome::Pushed,
        AthleteFtpPushOutcome::AuthRejected,
        AthleteFtpPushOutcome::Failed,
    ];
}

/// The answer of one push of the confirmed FTP. No field can carry the
/// credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteFtpPushReport {
    /// What the destination's answer means.
    pub outcome: AthleteFtpPushOutcome,
    /// The HTTP status of an answer, `None` when none arrived.
    pub http_status: Option<u16>,
    /// The status line plus the answer's message (redacted), if any.
    pub error_text: Option<String>,
}

/// The destination's athlete-value read and the confirmed-FTP push (SYNC-15,
/// BE-84): the two calls of the athlete-value path that leave the app.
///
/// A sibling of [`UploadPort`] rather than a method on it: the value path reads
/// the athlete's settings and never uploads a ride, and a double that scripts
/// uploads does not have to answer athlete reads. Both calls are synchronous
/// like every port (ADR-0005).
///
/// The adapter owns the destination's documented endpoints and the mapping of
/// every answer: no HTTP status is an `Err` — an answer is an
/// [`AthleteValueRead`] / [`AthleteFtpPushReport`] — and `Err(PortError)` is
/// reserved for a request this build cannot even attempt (an empty base URL, a
/// destination the client does not serve).
pub trait AthleteValuePort {
    /// Read the destination's athlete value (the FTP and the zone boundaries it
    /// exposes). One call is one request; never a write.
    fn read_athlete_value(
        &self,
        request: &AthleteValueRequest,
    ) -> Result<AthleteValueRead, PortError>;

    /// Push the locally confirmed FTP to the destination's ride settings. One
    /// call is one push of one already-confirmed value; never a fetch of the
    /// local value and never a write of anything else.
    fn push_athlete_ftp(
        &self,
        request: &AthleteFtpPushRequest,
    ) -> Result<AthleteFtpPushReport, PortError>;
}

/// What [`SyncQueuePort`] stores in place of the credential in an error text.
pub(crate) const REDACTED_VALUE: &str = "••••";

/// Scrub credential material out of an error line before it is stored
/// (D-V4-12, §2.3 item 12): an `Authorization:` value (with its `Basic` /
/// `Bearer` scheme word), an `API_KEY:` / `api_key=` / `apikey=` value and a
/// bare `Basic <token>` / `Bearer <token>` each collapse to `••••`.
///
/// The store never sees the key, so it cannot compare against it; this
/// pattern guard is what turns an error text that slipped a key into the
/// status line or the body message into one that cannot hold it. Applied by
/// every `error_text` write (and by the testkit double).
pub fn redact_credentials(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some((marker, kind)) = marker_at(bytes, i) {
            out.push_str(&text[i..i + marker.len()]);
            i += marker.len();
            match kind {
                MarkerKind::Header => {
                    copy_spaces(text, &mut i, &mut out);
                    if let Some(scheme) = scheme_at(bytes, i) {
                        out.push_str(&text[i..i + scheme.len()]);
                        i += scheme.len();
                        copy_spaces(text, &mut i, &mut out);
                    }
                    redact_token(text, &mut i, &mut out);
                }
                MarkerKind::KeyValue | MarkerKind::Scheme => {
                    copy_spaces(text, &mut i, &mut out);
                    redact_token(text, &mut i, &mut out);
                }
            }
        } else {
            let ch = text[i..]
                .chars()
                .next()
                .expect("i is always a char boundary while scanning");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// How the marker that was matched redacts what follows it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkerKind {
    /// `Authorization:` — a value with an optional scheme word before the
    /// token.
    Header,
    /// `API_KEY:` / `api_key=` — one token follows the marker.
    KeyValue,
    /// `Basic ` / `Bearer ` — one token follows the scheme word.
    Scheme,
}

/// The credential-bearing markers this guard knows: `(marker, kind)`. The
/// match is ASCII case-insensitive.
const MARKERS: [(&str, MarkerKind); 8] = [
    ("authorization:", MarkerKind::Header),
    ("api_key:", MarkerKind::KeyValue),
    ("api_key=", MarkerKind::KeyValue),
    ("apikey:", MarkerKind::KeyValue),
    ("apikey=", MarkerKind::KeyValue),
    ("api-key:", MarkerKind::KeyValue),
    ("basic ", MarkerKind::Scheme),
    ("bearer ", MarkerKind::Scheme),
];

/// The marker starting at byte `i`, if any. The scheme markers need a word
/// boundary in front so `basically ` is not mistaken for `Basic `.
fn marker_at(bytes: &[u8], i: usize) -> Option<(&'static str, MarkerKind)> {
    for (marker, kind) in MARKERS {
        let m = marker.as_bytes();
        if i + m.len() > bytes.len() || !bytes[i..i + m.len()].eq_ignore_ascii_case(m) {
            continue;
        }
        if kind == MarkerKind::Scheme && i > 0 && bytes[i - 1].is_ascii_alphanumeric() {
            continue;
        }
        return Some((marker, kind));
    }
    None
}

/// The `Basic ` / `Bearer ` scheme word starting at `i` (after an
/// `Authorization:` marker), if any.
fn scheme_at(bytes: &[u8], i: usize) -> Option<&'static str> {
    for scheme in ["basic ", "bearer "] {
        let s = scheme.as_bytes();
        if i + s.len() <= bytes.len() && bytes[i..i + s.len()].eq_ignore_ascii_case(s) {
            return Some(scheme);
        }
    }
    None
}

/// Copy the spaces and tabs at `i` to the output.
fn copy_spaces(text: &str, i: &mut usize, out: &mut String) {
    while let Some(ch) = text[*i..].chars().next() {
        if ch != ' ' && ch != '\t' {
            break;
        }
        out.push(ch);
        *i += ch.len_utf8();
    }
}

/// Replace the credential token at `i` (everything up to the next delimiter)
/// with `••••`; an empty token is left alone.
fn redact_token(text: &str, i: &mut usize, out: &mut String) {
    let start = *i;
    let mut end = start;
    for ch in text[start..].chars() {
        if is_token_delimiter(ch) {
            break;
        }
        end += ch.len_utf8();
    }
    if end == start {
        return;
    }
    out.push_str(REDACTED_VALUE);
    *i = end;
}

/// Where a credential token ends inside an error line.
fn is_token_delimiter(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '"' | '\'' | ',' | ';' | ')' | ']' | '&' | '}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_request_debug_prints_the_key_redacted_and_the_bytes_as_a_length() {
        let key = "test-key-not-real";
        let request = UploadRequest {
            destination: SyncDestination::Intervals,
            ride_id: RideId::new("ride-0001").unwrap(),
            external_id: "statsbiker:ride-0001".to_string(),
            file_name: "2026-12-22_1530_sweet-spot.fit".to_string(),
            fit_bytes: vec![0x0e, 0x10, 0x00, 0x06],
            fields: UploadFields {
                name: Some("Sweet spot".to_string()),
                description: Some("Sweet spot · 45 min".to_string()),
                private: Some(true),
                sport_type: None,
            },
            api_key: Secret::new(key),
        };
        let debug = format!("{request:?}");
        assert!(debug.contains("UploadRequest"), "{debug}");
        assert!(debug.contains("statsbiker:ride-0001"), "{debug}");
        assert!(debug.contains("fit_bytes_len: 4"), "{debug}");
        assert!(debug.contains("Sweet spot"), "{debug}");
        assert!(!debug.contains(key), "{debug}");
        assert!(debug.contains(crate::secret::REDACTED), "{debug}");
        assert_eq!(request.api_key.expose(), key);
    }

    #[test]
    fn the_field_mapping_defaults_are_the_drawn_ones_with_description_off() {
        for destination in SyncDestination::ALL {
            let mapping = FieldMapping::defaults(destination);
            assert_eq!(mapping.destination, destination);
            assert_eq!(
                mapping.name,
                MappedField {
                    source: "Ride title".to_string(),
                    enabled: true,
                }
            );
            assert_eq!(
                mapping.description,
                MappedField {
                    source: "Ride notes".to_string(),
                    enabled: false,
                },
                "Description is off by default (DSN-07 frame)"
            );
            assert_eq!(
                mapping.privacy,
                MappedField {
                    source: "Private".to_string(),
                    enabled: true,
                }
            );
            assert_eq!(
                mapping.sport_type,
                MappedField {
                    source: "Ride".to_string(),
                    enabled: true,
                }
            );
            assert_eq!(mapping.enabled_count(), 3, "three of four fields are on");
            for field in FieldMappingField::ALL {
                assert_eq!(
                    mapping.is_enabled(field),
                    field != FieldMappingField::Description,
                    "{}",
                    field.word()
                );
            }
        }
    }

    #[test]
    fn opting_a_field_out_changes_only_that_field_and_the_count_follows() {
        let defaults = FieldMapping::defaults(SyncDestination::Strava);
        for field in FieldMappingField::ALL {
            let mut mapping = defaults.clone();
            let target = !mapping.is_enabled(field);
            mapping.set_enabled(field, target);
            for other in FieldMappingField::ALL {
                assert_eq!(
                    mapping.is_enabled(other),
                    if other == field {
                        target
                    } else {
                        defaults.is_enabled(other)
                    },
                    "after setting {} the field {} reads as expected",
                    field.word(),
                    other.word()
                );
            }
            let expected_count = if field == FieldMappingField::Description {
                4
            } else {
                2
            };
            assert_eq!(mapping.enabled_count(), expected_count, "{}", field.word());
        }
    }

    #[test]
    fn mapping_field_words_round_trip_in_the_drawn_order_and_unknown_words_are_loud() {
        let words: Vec<&str> = FieldMappingField::ALL
            .iter()
            .map(|field| field.word())
            .collect();
        assert_eq!(words, ["name", "description", "privacy", "sportType"]);
        for field in FieldMappingField::ALL {
            assert_eq!(FieldMappingField::parse(field.word()), Some(field));
            assert_eq!(FieldMappingField::from_word(field.word()).unwrap(), field);
        }
        assert_eq!(FieldMappingField::parse("sport_type"), None);
        let err = FieldMappingField::from_word("sport_type").expect_err("unknown field word");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("sport_type"), "{err}");
    }

    #[test]
    fn an_athlete_value_request_and_push_debug_print_the_key_redacted() {
        let key = "test-key-not-real";
        let read = AthleteValueRequest {
            destination: SyncDestination::Intervals,
            api_key: Secret::new(key),
        };
        let debug = format!("{read:?}");
        assert!(debug.contains("AthleteValueRequest"), "{debug}");
        assert!(debug.contains("Intervals"), "{debug}");
        assert!(!debug.contains(key), "{debug}");
        assert!(debug.contains(crate::secret::REDACTED), "{debug}");
        let push = AthleteFtpPushRequest {
            destination: SyncDestination::Intervals,
            ftp_w: Watt::new(250).unwrap(),
            api_key: Secret::new(key),
        };
        let debug = format!("{push:?}");
        assert!(debug.contains("AthleteFtpPushRequest"), "{debug}");
        assert!(debug.contains("250"), "{debug}");
        assert!(!debug.contains(key), "{debug}");
        assert_eq!(push.api_key.expose(), key);
        assert_eq!(read.api_key.expose(), key);
    }

    #[test]
    fn athlete_value_outcome_words_round_trip() {
        assert_eq!(
            AthleteValueReadOutcome::ALL.map(AthleteValueReadOutcome::word),
            ["ok", "authRejected", "failed"]
        );
        assert_eq!(
            AthleteFtpPushOutcome::ALL.map(AthleteFtpPushOutcome::word),
            ["pushed", "authRejected", "failed"]
        );
        for outcome in AthleteValueReadOutcome::ALL {
            assert!(!outcome.word().is_empty());
        }
        for outcome in AthleteFtpPushOutcome::ALL {
            assert!(!outcome.word().is_empty());
        }
    }

    #[test]
    fn an_upload_report_carries_the_outcome_and_no_credential() {
        let report = UploadReport {
            outcome: UploadOutcome::Uploaded,
            http_status: Some(201),
            remote_id: Some("i55751783".to_string()),
            retry_after_s: None,
            error_text: None,
        };
        assert_eq!(report, report.clone());
        assert_eq!(report.outcome, UploadOutcome::Uploaded);
        let debug = format!("{report:?}");
        assert!(debug.contains("i55751783"), "{debug}");
        assert!(!debug.contains("test-key-not-real"), "{debug}");
        assert_ne!(UploadOutcome::Uploaded, UploadOutcome::AlreadySynced);
        assert_ne!(UploadOutcome::RateLimited, UploadOutcome::Retryable);
        assert_ne!(UploadOutcome::Unreachable, UploadOutcome::Permanent);
    }

    #[test]
    fn destination_words_round_trip_and_unknown_words_are_a_loud_store_error() {
        assert_eq!(
            SyncDestination::ALL,
            [SyncDestination::Intervals, SyncDestination::Strava]
        );
        assert_eq!(SyncDestination::Intervals.word(), "intervals");
        assert_eq!(SyncDestination::Strava.word(), "strava");
        for destination in SyncDestination::ALL {
            assert_eq!(
                SyncDestination::parse(destination.word()),
                Some(destination),
                "{}",
                destination.word()
            );
            assert_eq!(
                SyncDestination::from_word(destination.word()).unwrap(),
                destination,
                "{}",
                destination.word()
            );
        }
        assert_eq!(
            SyncDestination::parse("intervals"),
            Some(SyncDestination::Intervals)
        );
        assert_eq!(
            SyncDestination::parse("strava"),
            Some(SyncDestination::Strava)
        );
        assert_eq!(
            SyncDestination::parse("garmin"),
            Some(SyncDestination::Garmin),
            "the pull-only Garmin source is a destination word (BE-83)"
        );
        assert!(!SyncDestination::Garmin.is_outbound());
        assert!(SyncDestination::Intervals.is_outbound());
        assert!(SyncDestination::Strava.is_outbound());
        assert_eq!(
            SyncDestination::EVERY.map(SyncDestination::word),
            ["intervals", "strava", "garmin"]
        );
        assert_eq!(
            SyncDestination::ALL.map(SyncDestination::word),
            ["intervals", "strava"],
            "the outbound list is the two upload destinations"
        );
        assert_eq!(SyncDestination::parse("Strava"), None);
        let err = SyncDestination::from_word("wahoo").expect_err("unknown destination");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("wahoo"), "{err}");
    }

    #[test]
    fn switch_kinds_round_trip_in_the_fixed_order() {
        let words: Vec<&str> = SyncSwitchKind::ALL.iter().map(|kind| kind.word()).collect();
        assert_eq!(
            words,
            [
                "metadata",
                "plannedWorkouts",
                "templateLibrary",
                "rideUpload"
            ]
        );
        for kind in SyncSwitchKind::ALL {
            assert_eq!(SyncSwitchKind::parse(kind.word()), Some(kind));
            assert_eq!(SyncSwitchKind::from_word(kind.word()).unwrap(), kind);
        }
        assert_eq!(SyncSwitchKind::parse("bogus"), None);
        let err = SyncSwitchKind::from_word("bogus").expect_err("unknown switch kind");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("bogus"), "{err}");
    }

    #[test]
    fn default_is_all_off_and_each_switch_flips_independently() {
        let off = SyncSwitches::default();
        assert_eq!(off, SyncSwitches::ALL_OFF);
        for kind in SyncSwitchKind::ALL {
            assert!(!off.is_on(kind), "{} must be off at first run", kind.word());
        }
        for kind in SyncSwitchKind::ALL {
            let on = SyncSwitches::ALL_OFF.with(kind, true);
            for other in SyncSwitchKind::ALL {
                assert_eq!(on.is_on(other), other == kind, "{}", other.word());
            }
            let mut toggled = on;
            toggled.set(kind, false);
            assert_eq!(toggled, SyncSwitches::ALL_OFF);
        }
    }

    #[test]
    fn audit_actor_words_round_trip_and_unknown_words_are_a_loud_store_error() {
        let words: Vec<&str> = SyncActor::ALL.iter().map(|actor| actor.word()).collect();
        assert_eq!(words, ["automatic", "manual"]);
        for actor in SyncActor::ALL {
            assert_eq!(SyncActor::parse(actor.word()), Some(actor));
            assert_eq!(SyncActor::from_word(actor.word()).unwrap(), actor);
        }
        assert_eq!(SyncActor::parse("auto"), None);
        let err = SyncActor::from_word("robot").expect_err("unknown actor");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("robot"), "{err}");
    }

    #[test]
    fn redact_credentials_scrubs_a_slipped_key_from_an_error_line() {
        let key = "test-key-not-real";
        let cases = [
            format!("401 Unauthorized: API_KEY:{key} rejected"),
            format!("401 Unauthorized: api_key={key} rejected"),
            format!("401 Unauthorized: Authorization: Basic {key}"),
            format!("401 Unauthorized: authorization:bearer {key}"),
            format!("401 Unauthorized: Basic {key}"),
            format!("401 Unauthorized: apikey={key} (budget)"),
            format!("401 Unauthorized: api-key: {key}"),
            format!("401 Unauthorized: authorization: {key}"),
        ];
        for case in &cases {
            let scrubbed = redact_credentials(case);
            assert!(
                !scrubbed.contains(key),
                "the key must not survive redaction: {scrubbed}"
            );
            assert!(scrubbed.contains(REDACTED_VALUE), "{scrubbed}");
            assert!(scrubbed.contains("401 Unauthorized"), "{scrubbed}");
        }
        assert_eq!(
            redact_credentials(&format!("401: Authorization: Basic {key}")),
            "401: Authorization: Basic ••••"
        );
        assert_eq!(
            redact_credentials("429 Too Many Requests"),
            "429 Too Many Requests",
            "an error line without credential material is unchanged"
        );
        assert_eq!(
            redact_credentials("basically fine"),
            "basically fine",
            "the scheme marker needs a word boundary"
        );
        assert_eq!(
            redact_credentials("API_KEY: rejected"),
            "API_KEY: ••••",
            "the token after the marker is redacted whatever it is"
        );
        assert_eq!(
            redact_credentials("401 Unauthorized: API_KEY:"),
            "401 Unauthorized: API_KEY:",
            "a marker with no token after it is left alone"
        );
    }

    #[test]
    fn sync13_only_intervals_offers_a_remote_delete() {
        assert!(SyncDestination::Intervals.supports_remote_delete());
        assert!(
            !SyncDestination::Strava.supports_remote_delete(),
            "Strava has no delete-activity operation in its public API"
        );
        assert!(
            !SyncDestination::Garmin.supports_remote_delete(),
            "Garmin is a pull-only import source"
        );
        let supported: Vec<&str> = SyncDestination::EVERY
            .iter()
            .filter(|destination| destination.supports_remote_delete())
            .map(|destination| destination.word())
            .collect();
        assert_eq!(supported, vec!["intervals"]);
    }
}
