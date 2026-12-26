//! The structured-workout import source port (SYNC-17, BE-86).
//!
//! SYNC-17 reads the athlete's structured workouts from Intervals.icu — the
//! documented planned-workout events read with their `workout_doc` (§8.10) —
//! and the domain converts them **once** into the native template model
//! (BE-85, [`sb_domain::ImportedWorkout`]). This port is that read: one call,
//! one request, the whole list of structured workouts the source holds in the
//! window, each one as a domain [`ImportedWorkout`] the reconciliation of
//! BE-85 works on.
//!
//! **Read-only.** The client issues `GET` and nothing else: nothing is
//! created, updated or deleted remotely, and no structured workout is pushed.
//!
//! **The credential never leaves the call.** It crosses only as a [`Secret`]
//! (`Debug`/`Display` print `••••`); the adapter strips the `Authorization`
//! value, the `API_KEY:<key>` pair and the raw key out of every `error_text`,
//! exactly as the upload and athlete-value clients do (D-V4-12, §2.3 item 12
//! — no key in a report, an audit row, a log line or a failure message).
//!
//! **What the source could not express is the domain's decision.** The
//! adapter parses the wire document into [`sb_domain::ImportedStep`]s with the
//! shapes the domain defines for "the native model cannot hold this"
//! ([`sb_domain::ImportedDuration::DistanceMeters`],
//! [`sb_domain::ImportedTarget::NonPower`],
//! [`sb_domain::ImportedCadence::Range`]) — it never drops, flattens or
//! truncates a construct itself. The workout is refused whole by the
//! conversion and the import run counts it (WKT-13's count-only wording).

use std::fmt;

use sb_domain::ImportedWorkout;

use crate::error::PortError;
use crate::secret::Secret;
use crate::sync::SyncDestination;

/// One read of the source's structured workouts (BE-86, SYNC-17).
///
/// `oldest` and `newest` are the documented `yyyy-MM-dd` local dates of the
/// events read (§8.10 — the endpoint is a calendar read and requires the
/// window). The window is the caller's: it must cover every workout the
/// source could still hold, because a workout missing from the answered list
/// is what marks an imported template `source removed`.
pub struct WorkoutImportRequest {
    /// The source destination these workouts come from.
    pub destination: SyncDestination,
    /// The first local date of the events read, `yyyy-MM-dd`.
    pub oldest: String,
    /// The last local date of the events read, `yyyy-MM-dd`.
    pub newest: String,
    /// The credential, redacted by [`Secret`].
    pub api_key: Secret,
}

impl fmt::Debug for WorkoutImportRequest {
    /// Prints the shape of the request, never its credential (§2.3 item 12).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkoutImportRequest")
            .field("destination", &self.destination)
            .field("oldest", &self.oldest)
            .field("newest", &self.newest)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// What one structured-workout read answered (BE-86, SYNC-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkoutReadOutcome {
    /// The list arrived (`workouts` is the source's answer, possibly empty —
    /// the source holds no structured workout in the window).
    Read,
    /// 401/403: the credential was refused; the run stops and marks it.
    AuthRejected,
    /// 429: the source asked the client to wait (`retry_after_s`).
    RateLimited,
    /// Any other answer or none at all (5xx, an unreadable body, a transport
    /// failure): the run stops with the redacted reason.
    Failed,
}

impl WorkoutReadOutcome {
    /// The contract's lower-case word for the outcome.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::AuthRejected => "authRejected",
            Self::RateLimited => "rateLimited",
            Self::Failed => "failed",
        }
    }
}

/// What the structured-workout read reported (BE-86, SYNC-17).
///
/// No field can carry the credential: `error_text` is the adapter's redacted
/// status line plus the answer's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutImportReport {
    /// What the read answered.
    pub outcome: WorkoutReadOutcome,
    /// The HTTP status when one arrived.
    pub http_status: Option<u16>,
    /// The structured workouts the source holds in the window, in the order
    /// the source listed them.
    pub workouts: Vec<ImportedWorkout>,
    /// The source's wait in seconds on a rate limit (the `Retry-After`
    /// header), when one was given.
    pub retry_after_s: Option<u32>,
    /// The redacted status line and message of a refusal or a failure.
    pub error_text: Option<String>,
}

/// Where the structured workouts of a source are read (BE-86, SYNC-17).
///
/// One call is one request; there is no retry and no sleep in the adapter.
pub trait WorkoutImportSourcePort {
    /// Read every structured workout the source holds in the request's
    /// window — the planned-workout events with their structured document
    /// (§8.10), each as an [`ImportedWorkout`].
    ///
    /// A source that refused the credential or could not be read answers a
    /// report with that outcome (`Ok`), not an error: the run decides what to
    /// record. An `Err` is a port failure of the adapter itself.
    fn read_structured_workouts(
        &self,
        request: &WorkoutImportRequest,
    ) -> Result<WorkoutImportReport, PortError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_debug_prints_the_window_and_never_the_credential() {
        let request = WorkoutImportRequest {
            destination: SyncDestination::Intervals,
            oldest: "2000-01-01".to_string(),
            newest: "2099-12-31".to_string(),
            api_key: Secret::new("test-key-not-real"),
        };
        let printed = format!("{request:?}");
        assert!(printed.contains("2000-01-01"));
        assert!(printed.contains("2099-12-31"));
        assert!(printed.contains("Intervals"));
        assert!(
            !printed.contains("test-key-not-real"),
            "the key is never printed"
        );
        assert!(printed.contains("••••"));
    }

    #[test]
    fn every_outcome_has_its_contract_word() {
        assert_eq!(WorkoutReadOutcome::Read.word(), "read");
        assert_eq!(WorkoutReadOutcome::AuthRejected.word(), "authRejected");
        assert_eq!(WorkoutReadOutcome::RateLimited.word(), "rateLimited");
        assert_eq!(WorkoutReadOutcome::Failed.word(), "failed");
    }
}
