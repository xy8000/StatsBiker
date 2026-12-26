//! The import-source ports (SYNC-10, BE-83): the pull-only Garmin Connect
//! client behind [`ImportSourcePort`], the import's own audit log and
//! watermark behind [`ImportAuditPort`], and the switch rule that keeps the
//! pull silent by default.
//!
//! **Pull-only.** Garmin Connect is a source, not a destination: nothing is
//! uploaded, nothing is queued, there is no field mapping and no conflict. The
//! client lists the athlete's activities since the last import and fetches one
//! as JSON or as the original FIT file; the adapter parses whatever the wire
//! format carried into the domain's one [`ImportedActivity`] (BE-82), which
//! the use case converts **once** into the native ride record (DATA-11).
//!
//! **The credential never leaves the call.** It crosses only as a [`Secret`]
//! (`Debug`/`Display` print `••••`); the adapter exchanges it for its access
//! token inside the call and strips it out of every `error_text`, exactly as
//! the upload clients do (D-V4-12, §2.3 item 12 — no key in a report, an audit
//! row, a log line or a failure message).
//!
//! **The switch.** No destination calls a third party by default (PLT-11,
//! NFR-60): the Garmin destination has its own four-switch row (all off at
//! first run) and the import run asks [`import_enabled`] before it makes a
//! single request. `ride upload` does not apply to a pull source — turning it
//! on alone starts nothing here.
//!
//! **The audit log and the watermark.** One row per activity the run pulled
//! (`import_audit`, migration 33): what became of it — imported, duplicate by
//! the source activity id or by the start and device set (DATA-07), unparsable
//! or failed — and the newest activity start a completed run listed
//! (`import_state`), which is the `since` of the next list call. The log is
//! append-only (ADR-0023); neither table can hold a credential.

use std::fmt;

use sb_domain::{ImportFormat, ImportedActivity, RideDevice, RideId};

use crate::error::PortError;
use crate::secret::Secret;
use crate::sync::{SyncActor, SyncDestination, SyncSwitches};

/// Whether the pull-only import may make a request (SYNC-16, PLT-11, BE-83).
///
/// The Garmin destination has its own four-switch row, all off at first run. A
/// pull-only source downloads: the switches that name a download — `metadata`,
/// `plannedWorkouts` and `templateLibrary` — open the pull, and **`ride upload`
/// alone does not**: a pull-only source uploads nothing, so that switch has no
/// path here. With every switch off (the fresh-store default) the run makes
/// zero requests.
pub const fn import_enabled(switches: &SyncSwitches) -> bool {
    switches.metadata || switches.planned_workouts || switches.template_library
}

/// One listing request (BE-83, SYNC-10): the pull-only destination, the
/// `since` instant of the last completed import (`None` on the very first
/// run, so nothing is missed on a fresh install) and the credential, redacted
/// by [`Secret`].
pub struct ImportListRequest {
    /// The pull-only destination to list from.
    pub destination: SyncDestination,
    /// Lower bound of the listing in epoch milliseconds — the newest activity
    /// start the last completed import saw; `None` lists from the beginning.
    pub since_epoch_ms: Option<i64>,
    /// The credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for ImportListRequest {
    /// Prints the shape of the request, never its credential (§2.3 item 12).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportListRequest")
            .field("destination", &self.destination)
            .field("since_epoch_ms", &self.since_epoch_ms)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// One activity the source listed (BE-83, SYNC-10): the source's activity id,
/// the activity's own start instant, the device identity the source names for
/// the recording (SYNC-10: the device identity survives the import) and the
/// formats the source can deliver it in, in the order the run should try them
/// (FIT first — the original file — then JSON).
///
/// The listing is the activity's metadata: the fetch of either format is
/// placed relative to this start and stored under this device identity, so the
/// two formats of one activity name the same ride, the same start and the same
/// device set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteImportActivity {
    /// The activity id at the source, exactly as the source delivered it.
    pub activity_id: String,
    /// The activity's own start, epoch milliseconds, as the source recorded it.
    pub started_at_epoch_ms: i64,
    /// The device identity the source names for the recording (id and display
    /// name; the adapter fills the roles from the metrics the stream carries).
    pub device: RideDevice,
    /// The formats this activity can be fetched in; at least one.
    pub formats: Vec<ImportFormat>,
}

/// What one listing call answered (BE-83, SYNC-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportListOutcome {
    /// The listing arrived (`activities` is the source's answer, possibly
    /// empty — nothing new since the last import).
    Listed,
    /// 401/403: the credential was refused; the run stops and marks it.
    AuthRejected,
    /// 429: the source asked the client to wait (`retry_after_s`).
    RateLimited,
    /// Any other answer or none at all (5xx, a transport failure): the run
    /// stops with the redacted reason.
    Failed,
}

impl ImportListOutcome {
    /// The contract's lower-case word for the outcome.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Listed => "listed",
            Self::AuthRejected => "authRejected",
            Self::RateLimited => "rateLimited",
            Self::Failed => "failed",
        }
    }
}

/// What the listing call reported (BE-83, SYNC-10).
///
/// No field can carry the credential: `error_text` is the adapter's redacted
/// status line plus the answer's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportListReport {
    pub outcome: ImportListOutcome,
    pub http_status: Option<u16>,
    pub activities: Vec<RemoteImportActivity>,
    pub retry_after_s: Option<u32>,
    pub error_text: Option<String>,
}

/// One fetch of one activity (BE-83, SYNC-10): the activity the listing named
/// (its id and its own start) and the format to fetch it in, with the
/// credential redacted by [`Secret`].
///
/// The start travels in the request because the listing is the activity's
/// metadata: the samples of either format are placed relative to it and the
/// record's start is the source's own instant, never the import's clock.
pub struct ImportActivityRequest {
    /// The pull-only destination to fetch from.
    pub destination: SyncDestination,
    /// The source activity id the listing named.
    pub activity_id: String,
    /// The activity's own start, epoch milliseconds (from the listing).
    pub started_at_epoch_ms: i64,
    /// The device identity the listing named for the recording.
    pub device: RideDevice,
    /// The wire format to fetch: the original FIT file or the JSON representation.
    pub format: ImportFormat,
    /// The credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for ImportActivityRequest {
    /// Prints the shape of the fetch, never its credential (§2.3 item 12).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportActivityRequest")
            .field("destination", &self.destination)
            .field("activity_id", &self.activity_id)
            .field("started_at_epoch_ms", &self.started_at_epoch_ms)
            .field("format", &self.format)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// What one fetch answered (BE-83, SYNC-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportActivityOutcome {
    /// The activity arrived and parsed into [`ImportedActivity`]: it may be
    /// converted (BE-82) and stored.
    Imported,
    /// The source delivered the activity in a shape this build cannot read
    /// (a truncated FIT file, a JSON body without a usable stream): the
    /// activity is counted and refused whole — never a partly stored ride.
    Unparsable,
    /// 401/403: the credential was refused; the run stops and marks it.
    AuthRejected,
    /// 429: the source asked the client to wait (`retry_after_s`).
    RateLimited,
    /// Any other answer or none at all (5xx, a transport failure): counted and
    /// the run stops with the redacted reason.
    Failed,
}

impl ImportActivityOutcome {
    /// The contract's lower-case word for the outcome.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Imported => "imported",
            Self::Unparsable => "unparsable",
            Self::AuthRejected => "authRejected",
            Self::RateLimited => "rateLimited",
            Self::Failed => "failed",
        }
    }
}

/// What the fetch of one activity reported (BE-83, SYNC-10).
///
/// `activity` is set exactly when the outcome is [`ImportActivityOutcome::Imported`];
/// no field can carry the credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportActivityReport {
    pub outcome: ImportActivityOutcome,
    pub http_status: Option<u16>,
    pub activity: Option<ImportedActivity>,
    pub retry_after_s: Option<u32>,
    pub error_text: Option<String>,
}

/// The pull-only import source (SYNC-10, BE-83): list the activities since the
/// last import and fetch one as JSON or FIT.
///
/// Synchronous like every port (ADR-0005): the adapter owns its blocking HTTP
/// client and its timeout. The trait speaks domain and port types only — no
/// HTTP type, no serde, and no `PortError` for an HTTP answer: every status and
/// every transport failure is a report with an outcome. `Err(PortError)` is
/// reserved for a request this build cannot even attempt (an empty base URL,
/// a destination that is not the pull source).
pub trait ImportSourcePort {
    /// List the activities the source holds since `since_epoch_ms` (all of
    /// them on the first run). Never retries and never sleeps.
    fn list_activities(&self, request: &ImportListRequest) -> Result<ImportListReport, PortError>;

    /// Fetch one activity in one format and parse it into the domain's
    /// [`ImportedActivity`]. Never retries and never sleeps.
    fn fetch_activity(
        &self,
        request: &ImportActivityRequest,
    ) -> Result<ImportActivityReport, PortError>;
}

/// What became of one activity the import run pulled (BE-83, SYNC-10) — the
/// outcome column of `import_audit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportAuditOutcome {
    /// The activity became a new local ride (DATA-11).
    Imported,
    /// The activity is already held locally (DATA-07): the row's detail names
    /// the rule that recognised it.
    Duplicate,
    /// The source delivered the activity in a shape this build cannot read.
    Unparsable,
    /// The fetch of the activity failed at the source.
    Failed,
}

impl ImportAuditOutcome {
    /// Every outcome word, in the order the contract lists them.
    pub const ALL: [ImportAuditOutcome; 4] = [
        ImportAuditOutcome::Imported,
        ImportAuditOutcome::Duplicate,
        ImportAuditOutcome::Unparsable,
        ImportAuditOutcome::Failed,
    ];

    /// The stored word: `imported`, `duplicate`, `unparsable` or `failed`.
    pub const fn word(self) -> &'static str {
        match self {
            ImportAuditOutcome::Imported => sb_domain::IMPORT_OUTCOME_IMPORTED,
            ImportAuditOutcome::Duplicate => sb_domain::IMPORT_OUTCOME_DUPLICATE,
            ImportAuditOutcome::Unparsable => sb_domain::IMPORT_OUTCOME_UNPARSABLE,
            ImportAuditOutcome::Failed => sb_domain::IMPORT_OUTCOME_FAILED,
        }
    }

    /// Parse a stored word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|outcome| outcome.word() == word)
    }
}

/// One row of the append-only import audit log (`import_audit`, migration 33,
/// BE-83, SYNC-10): the activity the run pulled, what became of it and — for
/// an activity that became a ride — the ride it became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportAuditEntry {
    /// When the row was written, epoch milliseconds.
    pub at_ms: i64,
    /// The pull-only destination the activity came from.
    pub destination: SyncDestination,
    /// The source activity id.
    pub activity_id: String,
    /// The activity's own start when the source named one; `None` for an
    /// activity the listing carried without an instant.
    pub started_at_epoch_ms: Option<i64>,
    /// The local ride the activity became or was already held as; `None` when
    /// nothing was stored (unparsable, failed).
    pub ride_id: Option<RideId>,
    /// The event word ([`sb_domain::IMPORT_EVENT_ACTIVITY`]).
    pub event: String,
    /// What became of the activity.
    pub outcome: ImportAuditOutcome,
    /// The duplicate rule word for a `duplicate` row (`sameActivityId` or
    /// `sameStartAndDevices`), the redacted reason line otherwise; `None` for
    /// an imported activity.
    pub detail: Option<String>,
    /// Who acted: `automatic` (the import run) or `manual`.
    pub actor: SyncActor,
}

/// One read of the import audit log: the rows in append order and how many
/// rows the log holds in total.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportAuditLog {
    pub entries: Vec<ImportAuditEntry>,
    pub total_count: u32,
}

/// The import's audit log and watermark (BE-83, SYNC-10): one append-only row
/// per activity the run pulled and the newest activity start a completed run
/// listed.
///
/// The watermark is the `since` of the next listing: a run that completed
/// stores the newest `started_at_epoch_ms` it listed, so the next listing
/// starts there and a re-listing of the same activity is caught by the
/// de-duplication instead of being stored twice. A run that stopped early
/// (a refused credential, a failed listing) stores no watermark.
///
/// One call is one durable SQLite transaction (ADR-0007): an append committed
/// before the request that wrote it returns, so an interrupted import never
/// leaves a ride without its audit row or the other way round.
pub trait ImportAuditPort {
    /// Append one audit row; the log is append-only (there is no update and no
    /// delete).
    fn append_import_audit(&mut self, entry: &ImportAuditEntry) -> Result<(), PortError>;

    /// Read the whole audit log in append order.
    fn import_audit(&self) -> Result<ImportAuditLog, PortError>;

    /// The newest activity start of a completed import run, epoch
    /// milliseconds; `None` before the first completed run.
    fn import_watermark(&self, destination: SyncDestination) -> Result<Option<i64>, PortError>;

    /// Store the watermark of a completed run: the newest activity start it
    /// listed and when it ran. A later call replaces the stored instant (the
    /// watermark only ever moves forward).
    fn record_import_run(
        &mut self,
        destination: SyncDestination,
        last_activity_started_at_epoch_ms: i64,
        at_ms: i64,
    ) -> Result<(), PortError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::SyncSwitchKind;

    #[test]
    fn the_import_runs_only_when_a_download_switch_of_its_own_row_is_on() {
        assert!(
            !import_enabled(&SyncSwitches::ALL_OFF),
            "all four switches off: zero requests (PLT-11)"
        );
        let only_upload = SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true);
        assert!(
            !import_enabled(&only_upload),
            "ride upload does not apply to a pull-only source"
        );
        for kind in [
            SyncSwitchKind::Metadata,
            SyncSwitchKind::PlannedWorkouts,
            SyncSwitchKind::TemplateLibrary,
        ] {
            let switches = SyncSwitches::ALL_OFF.with(kind, true);
            assert!(
                import_enabled(&switches),
                "{} opens the pull source",
                kind.word()
            );
        }
    }

    #[test]
    fn a_request_never_prints_its_credential() {
        let request = ImportListRequest {
            destination: SyncDestination::Garmin,
            since_epoch_ms: Some(1_000),
            api_key: Secret::new("dummy-key-never-printed"),
        };
        let printed = format!("{request:?}");
        assert!(!printed.contains("dummy-key-never-printed"), "{printed}");
        let request = ImportActivityRequest {
            destination: SyncDestination::Garmin,
            activity_id: "1".to_string(),
            started_at_epoch_ms: 1_000,
            device: RideDevice::new(sb_domain::DeviceId::new("garmin-1"), "Garmin", []),
            format: ImportFormat::Fit,
            api_key: Secret::new("dummy-key-never-printed"),
        };
        let printed = format!("{request:?}");
        assert!(!printed.contains("dummy-key-never-printed"), "{printed}");
    }

    #[test]
    fn the_outcome_words_are_the_contract_literals() {
        assert_eq!(ImportListOutcome::Listed.word(), "listed");
        assert_eq!(ImportListOutcome::AuthRejected.word(), "authRejected");
        assert_eq!(ImportListOutcome::RateLimited.word(), "rateLimited");
        assert_eq!(ImportListOutcome::Failed.word(), "failed");
        assert_eq!(ImportActivityOutcome::Imported.word(), "imported");
        assert_eq!(ImportActivityOutcome::Unparsable.word(), "unparsable");
        assert_eq!(ImportActivityOutcome::AuthRejected.word(), "authRejected");
        assert_eq!(ImportActivityOutcome::RateLimited.word(), "rateLimited");
        assert_eq!(ImportActivityOutcome::Failed.word(), "failed");
    }
}
