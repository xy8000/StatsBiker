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
//! The words are the contract's lower-case literals (RC-10): the destination
//! `intervals` and the kinds `metadata`, `plannedWorkouts`, `templateLibrary`,
//! `rideUpload`. An unknown word is a loud [`PortError::Store`], never a
//! silent fallback to a default.
//!
//! [`UploadPort`] is the one way a finished ride leaves the client: one call
//! is one upload attempt of one (ride, destination). The port carries the
//! domain and the request only — no serde, no HTTP type, no time arithmetic
//! and no retry: the adapter sends the request and maps the destination's
//! answer to an [`UploadReport`] with an [`UploadOutcome`]. The retry policy,
//! the ladder and the state transition belong to the use case and the policy
//! crate (D-V4-10), not to the transport.

use std::fmt;

use sb_domain::{ExportFormat, ExportModel, RideId};

use crate::error::PortError;
use crate::secret::Secret;

/// The one destination of the v0.4 slice (D-V4-2, Q43 = a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncDestination {
    /// Intervals.icu — the only destination of this slice.
    Intervals,
}

impl SyncDestination {
    /// Every destination in the fixed order the contract lists them.
    pub const ALL: [SyncDestination; 1] = [SyncDestination::Intervals];

    /// The contract's lower-case destination word: `intervals`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncDestination::Intervals => "intervals",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "intervals" => Some(SyncDestination::Intervals),
            _ => None,
        }
    }

    /// Parse the stored/wire word, answering an unknown word as a loud,
    /// permanent [`PortError::Store`] — never a silent default.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown sync destination {word:?} (expected \"intervals\")"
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

/// What one upload attempt answered (SYNC-01, SYNC-03, D-V4-6, D-V4-10,
/// BE-55).
///
/// The words are the port's own vocabulary — no serde, no wire literal — so
/// the use case maps an outcome to a state without knowing the destination's
/// HTTP status codes:
///
/// - `Uploaded` — the destination created the activity (201); `remote_id` is
///   the activity's id;
/// - `AlreadySynced` — the destination already held the activity (200, all
///   duplicates); `remote_id` is the existing remote id when the answer names
///   it, so a retry after a timed-out-but-accepted upload records it (SYNC-03);
/// - `AuthRejected` — 401/403: the credential was refused; stop the queue and
///   report the credential without printing the key (SYNC-09, D-V4-10) — no
///   retry hint is carried;
/// - `RateLimited` — 429: honour `Retry-After` when the answer carried one;
/// - `Retryable` — 5xx: the destination failed transiently;
/// - `Permanent` — any other answer (other 4xx, an unexpected 2xx/3xx): this
///   ride stops retrying until the athlete repairs it by hand (D-V4-10);
/// - `Unreachable` — no HTTP answer at all: a timeout, a refused connection,
///   a DNS/TLS/transport failure. Retried like `Retryable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UploadOutcome {
    Uploaded,
    AlreadySynced,
    AuthRejected,
    RateLimited,
    Retryable,
    Permanent,
    Unreachable,
}

/// One upload attempt of one ride to one destination (BE-55, D-V4-7).
///
/// `external_id` is the stable `statsbiker:<ride id>` the use case built from
/// the one rule; `ride_id` is the domain ride; `fit_bytes` are the ride's FIT
/// file bytes rendered from the stored record (never read from disk);
/// `file_name` is the multipart file name; `name` is the activity name the
/// destination shows; `api_key` is the credential, redacted by [`Secret`].
pub struct UploadRequest {
    pub destination: SyncDestination,
    pub ride_id: RideId,
    pub external_id: String,
    pub file_name: String,
    pub fit_bytes: Vec<u8>,
    pub name: String,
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
            .field("name", &self.name)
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
            name: "Sweet spot".to_string(),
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
        assert_eq!(SyncDestination::ALL, [SyncDestination::Intervals]);
        assert_eq!(SyncDestination::Intervals.word(), "intervals");
        assert_eq!(
            SyncDestination::parse("intervals"),
            Some(SyncDestination::Intervals)
        );
        assert_eq!(SyncDestination::parse("strava"), None);
        assert_eq!(
            SyncDestination::from_word("intervals").unwrap(),
            SyncDestination::Intervals
        );
        let err = SyncDestination::from_word("strava").expect_err("unknown destination");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("strava"), "{err}");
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
}
