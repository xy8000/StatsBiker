//! The sync run (BE-60, BE-80, SYNC-02, SYNC-06, SYNC-07, SYNC-09, SYNC-11,
//! D-V4-10).
//!
//! One pass over the queue of **one destination** — the Intervals.icu
//! destination of D-V4-2 or the Strava destination of BE-80, named by
//! [`SyncRunPorts::destination`], each with its own switches row, its own
//! credential under `statsbiker.sync.<destination>` and its own upload adapter
//! (one `UploadPort` per destination, wired in the shell) — plus the two
//! enqueue paths a finished ride takes:
//!
//! * [`enqueue_if_enabled`] — the finish path: queues a finalised ride (its own
//!   start time and its content hash, SYNC-02) only while `ride upload` is on
//!   (SYNC-16, D-V4-8); with the switch off nothing is queued, nothing is
//!   written and no port is asked beyond the switch read. One queue row, the
//!   `queued` state row and one audit row.
//! * [`earlier_ride_count`] / [`enqueue_earlier_rides`] — the switch-on branch
//!   of Q50 = c: turning `ride upload` on asks once `Upload the N earlier
//!   rides?` (`Upload` / `Keep local`). The count is the earlier rides the
//!   prompt names — the finalised rides that have no sync state for the
//!   destination yet — and the answer decides for that switch-on only: `Upload`
//!   queues them oldest first (actor `manual`), `Keep local` queues none.
//! * [`run_due`] — the due run: the switch first (Q51 = a: while `ride upload`
//!   is off the queue rows are kept and no attempt is made), then the
//!   credential (a `none` or `rejected` credential makes no request and stops,
//!   SYNC-09), then the due jobs oldest first (BE-58's `due`). A job whose
//!   ride carries a tombstone (deleted after it was queued — BE-67, SYNC-13)
//!   is skipped with no request, no state move and no audit row; its stale
//!   working sync rows are dropped. Each remaining job is
//!   marked `uploading`, uploaded through the BE-56 path (the FIT bytes are
//!   derived from the stored ride, the `external_id` is the stable
//!   `statsbiker:<ride id>` on every attempt) and its `UploadReport` is mapped
//!   to the queue state, the audit row and the next wait:
//!
//!   - `Uploaded` / `AlreadySynced` → `synced` with the remote id and the upload
//!     instant (the remote id of the already-synced answer is recorded too), the
//!     queue row is dropped (D-V4-7);
//!   - `AuthRejected` → the credential turns `rejected`, the destination stops
//!     at once (one audit row, no further request), and the queue row **stays
//!     queued** with no next attempt — replacing the key resumes the same row
//!     with its original timestamp and the same `external_id` (SYNC-09);
//!   - `RateLimited` / `Retryable` / `Unreachable` → `failed` for this attempt
//!     with the next wait: the longer of the ladder step for the attempt and
//!     the destination's `Retry-After` hint (D-V4-10, SYNC-06);
//!   - `Permanent` → `failed` with no automatic next attempt; the ride is
//!     retried only by hand or by repair (D-V4-10).
//!
//! **Duplicate suppression before an attempt (BE-63, SYNC-04)** — asked for
//! every job before its `attempts` counter moves and before any port call
//! other than the queue read ([`crate::sync_dedupe::suppress_duplicate`]): a
//! ride whose own state is already `synced` makes no request and keeps its
//! state (a stale queue row is cleared); another ride of the destination
//! already `synced` with the same content hash suppresses this one — recorded
//! `synced` naming that ride's remote id and one audit row `sameContentHash`
//! / `suppressed` — with zero requests; the server's own all-dups answer
//! (`AlreadySynced`) is recorded as `synced` with the remote id of the answer
//! and the audit outcome `alreadySynced`, claiming no new remote activity.
//! Suppressed rows are counted in [`SyncRunReport::suppressed`]; an attempted
//! upload also needs the remote id of a successful answer (D-V4-7).
//!
//! The pure rules — the run state from an outcome, whether the queue stops, the
//! next wait, the ladder itself and the ride-level word — live in `sb-domain`'s
//! sync vocabulary; this module orchestrates ports and owns no technology: no
//! clock (every instant is passed in), no socket, no adapter type. The key
//! crosses only as a [`Secret`] and never reaches a state row, an audit row or
//! an error line (D-V4-12).

use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_AUTH, AUDIT_EVENT_QUEUE, AUDIT_EVENT_UPLOAD,
    AUDIT_OUTCOME_FAILED, AUDIT_OUTCOME_QUEUED, RideId, SyncCredentialState, SyncState,
    UploadOutcome, next_wait, retry_after, state_for_outcome, stops_queue,
};
use sb_ports::{
    HistoryPort, HistoryRange, HistorySort, PortError, RideFilePort, RideHistoryQuery, RideLogPort,
    Secret, SecretPort, SyncActor, SyncAuditEntry, SyncDestination, SyncFailure,
    SyncFieldMappingPort, SyncJob, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort, UploadPort,
};

use crate::error::AppError;
use crate::sync_dedupe::suppress_duplicate;
use crate::sync_upload::upload_finalised_ride;

/// The keystore reference the Intervals.icu key lives under (D-V4-12):
/// `statsbiker.sync.<destination>` — the Intervals.icu form of
/// [`crate::credential_reference`]. Every destination has its own reference
/// (`statsbiker.sync.strava` for the Strava destination, BE-80).
pub const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";

/// The destination's credential as one sync run sees it (BE-60, SYNC-09,
/// D-V4-12): the state word of the stored credential record — `none`, `saved`
/// or `rejected` — and nothing else. The key itself lives in [`SecretPort`]
/// under the destination's reference (`statsbiker.sync.<destination>`) and is
/// read only when the state is `saved`.
///
/// The run never stores a credential; it reports a refused key by turning
/// `state` to `rejected` and stopping ([`RunStop::CredentialRejected`] /
/// [`RunStop::AuthRejected`]) — the credential record of BE-61 persists the
/// word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunCredential {
    /// The stored credential state word (`none`, `saved` or `rejected`).
    pub state: SyncCredentialState,
}

impl RunCredential {
    /// A credential in the given state.
    pub fn new(state: SyncCredentialState) -> Self {
        Self { state }
    }

    /// No credential saved yet: the run makes no request.
    pub fn none() -> Self {
        Self::new(SyncCredentialState::None)
    }

    /// A saved credential: the run reads the key from the keystore.
    pub fn saved() -> Self {
        Self::new(SyncCredentialState::Saved)
    }

    /// A credential the destination refused earlier: the run makes no request.
    pub fn rejected() -> Self {
        Self::new(SyncCredentialState::Rejected)
    }

    /// Whether this credential lets a run attempt the queue at all.
    pub fn allows_attempt(&self) -> bool {
        self.state == SyncCredentialState::Saved
    }
}

/// The ports one sync run works over — the run of **one** destination
/// (BE-60, BE-80): `destination` names the queue and state rows and the
/// keystore reference, and `upload` is that destination's adapter, one
/// `UploadPort` per destination wired in the shell (SYNC-11).
pub struct SyncRunPorts<'a> {
    /// The destination this run is for: its switches row, its queue and state
    /// rows, its audit rows and its keystore reference
    /// (`statsbiker.sync.<destination>`).
    pub destination: SyncDestination,
    /// The four switches: `ride upload` off means zero attempts and the queue
    /// rows are kept (Q51 = a, SYNC-16).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The destination's field mapping (SYNC-12, BE-81): each attempt reads
    /// the stored mapping, so a changed mapping applies to the next attempt.
    pub field_mapping: &'a dyn SyncFieldMappingPort,
    /// The queue, the per-ride state and the append-only audit log (BE-58).
    pub queue: &'a mut dyn SyncQueuePort,
    /// The keystore the credential is read from (BE-59).
    pub secrets: &'a dyn SecretPort,
    /// The stored ride the FIT bytes are derived from (BE-31, BE-56).
    pub log: &'a dyn RideLogPort,
    /// The finalisation index and the merge rows (BE-34, BE-41).
    pub history: &'a dyn HistoryPort,
    /// The ride-file renderer of the upload bytes (BE-56).
    pub file: &'a dyn RideFilePort,
    /// The destination client of this run's destination (BE-55, BE-80): the
    /// Intervals.icu adapter or the Strava adapter, chosen by the shell.
    pub upload: &'a dyn UploadPort,
}

/// Why a due run stopped instead of (or after) attempting the queue (BE-60,
/// D-V4-10, Q51 = a, SYNC-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStop {
    /// `ride upload` is off: the queue rows are kept and nothing was attempted.
    SwitchOff,
    /// No credential is saved (or the keystore holds no key): nothing was
    /// attempted.
    NoCredential,
    /// The saved credential was refused earlier (`rejected`): nothing is
    /// attempted until the key is replaced (SYNC-09).
    CredentialRejected,
    /// The keystore is unavailable on this build: nothing was attempted.
    KeystoreUnavailable,
    /// An attempt answered `AuthRejected` (401/403): the credential is
    /// `rejected`, the destination stopped and no further request was made.
    AuthRejected,
}

/// What one due run did (BE-60).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncRunReport {
    /// How many upload attempts this run started.
    pub attempted: u32,
    /// How many rides reached the destination (`Uploaded` or `AlreadySynced`).
    pub synced: u32,
    /// How many due rides were suppressed before any request (BE-63): the
    /// ride was already `synced`, or another ride of the destination was
    /// already `synced` with the same content hash (recorded `synced`, but
    /// no request was made and no new remote activity is claimed).
    pub suppressed: u32,
    /// How many attempts failed — a rate limit, a transient failure, a
    /// permanent answer, a refused path and the auth-rejected attempt itself.
    pub failed: u32,
    /// Why the run stopped, if it did.
    pub stop: Option<RunStop>,
}

/// The answer to the switch-on prompt `Upload the N earlier rides?` (Q50 = c):
/// the athlete decides for this switch-on only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlierRidesAnswer {
    /// Queue the earlier rides the prompt named.
    Upload,
    /// Leave the earlier rides local; nothing is queued.
    KeepLocal,
}

/// Queue one finalised ride for `destination` when that destination's
/// `ride upload` is on (BE-60, BE-80, SYNC-02, SYNC-16, D-V4-8).
///
/// The switch is read first: when `ride upload` is off the call answers `false`
/// and nothing is written — no queue row, no state row, no audit row, no other
/// port call. Otherwise the ride's finalisation index row and stored record
/// are the gate (an unknown, unfinished or tombstoned ride is the non-retryable
/// [`AppError::RideNotFound`]) and the ride is queued with its own start time
/// as `queued_at_ms` and its stored content hash: one `sync_queue` row, the
/// `queued` state row and one audit row (`queue` / `queued`, actor
/// `automatic`). A ride already queued or already `synced` is not queued again
/// and writes no second audit row (`false`).
///
/// Every destination has its own switches row and its own queue rows (BE-58,
/// BE-80): the shell calls this once per destination of [`SyncDestination::ALL`].
pub fn enqueue_if_enabled(
    destination: SyncDestination,
    log: &dyn RideLogPort,
    switches: &dyn SyncSwitchesPort,
    queue: &mut dyn SyncQueuePort,
    ride_id: &str,
    now_ms: i64,
) -> Result<bool, AppError> {
    let stored = switches.sync_switches(destination)?;
    if !stored.is_on(SyncSwitchKind::RideUpload) {
        return Ok(false);
    }
    let ride = RideId::new(ride_id)?;
    enqueue_ride(destination, log, queue, &ride, now_ms, SyncActor::Automatic)
}

/// The earlier rides the switch-on prompt asks about (Q50 = c, BE-80): every
/// finalised ride that has no stored sync state for `destination` yet — the
/// rides finished while that destination's `ride upload` was off. Merged
/// duplicates and tombstoned rides are excluded by the history read port.
pub fn earlier_ride_count(
    destination: SyncDestination,
    history: &dyn HistoryPort,
    queue: &dyn SyncQueuePort,
) -> Result<u32, AppError> {
    let count = earlier_rides(destination, history, queue)?.len();
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

/// Apply the athlete's answer to `Upload the N earlier rides?` (Q50 = c, BE-80)
/// for `destination` and answer how many rides were queued.
///
/// `KeepLocal` queues nothing. `Upload` queues every earlier ride oldest first
/// — one queue row, the `queued` state row and one audit row (actor `manual`)
/// each — and answers the count. Nothing is queued while that destination's
/// `ride upload` is off: the switch rule of SYNC-16 holds for the switch-on
/// branch too.
pub fn enqueue_earlier_rides(
    destination: SyncDestination,
    answer: EarlierRidesAnswer,
    log: &dyn RideLogPort,
    history: &dyn HistoryPort,
    switches: &dyn SyncSwitchesPort,
    queue: &mut dyn SyncQueuePort,
    now_ms: i64,
) -> Result<u32, AppError> {
    if answer == EarlierRidesAnswer::KeepLocal {
        return Ok(0);
    }
    let stored = switches.sync_switches(destination)?;
    if !stored.is_on(SyncSwitchKind::RideUpload) {
        return Ok(0);
    }
    let mut queued = 0u32;
    for ride in earlier_rides(destination, history, queue)? {
        if enqueue_ride(destination, log, queue, &ride, now_ms, SyncActor::Manual)? {
            queued = queued.saturating_add(1);
        }
    }
    Ok(queued)
}

/// One due run of the destination's queue (BE-60, SYNC-02, SYNC-06, SYNC-07,
/// SYNC-09).
///
/// The order is the contract: the switch (Q51 = a: off keeps the rows and
/// makes no attempt), the credential (`none`, `rejected` and an unavailable or
/// empty keystore make no request and stop), then the due jobs oldest first —
/// each checked for a duplicate before any attempt (BE-63: already `synced`,
/// same content hash) — marked `uploading` and uploaded through the BE-56
/// path with their `UploadReport` mapped to state, audit and next wait as the
/// module docs describe. `now_ms` is the core's instant; the run reads no
/// clock.
///
/// A 401/403 turns `credential.state` to `rejected`, records the auth stop and
/// stops the loop at once; the rows stay queued with no next attempt, so a
/// later run with a replaced key resumes them with the same `external_id`.
pub fn run_due(
    ports: SyncRunPorts<'_>,
    credential: &mut RunCredential,
    now_ms: i64,
) -> Result<SyncRunReport, AppError> {
    run(
        ports,
        credential,
        now_ms,
        Selection::Due,
        SyncActor::Automatic,
    )
}

/// The manual run of `sync_now` (BE-62, SYNC-07): attempts **every** queue
/// row of the destination regardless of its wait (`next_attempt_at_ms` is
/// ignored — `sync_now` is the athlete's immediate attempt) and records the
/// audit rows with actor `manual`. The switch (Q51 = a) and the credential
/// rules of [`run_due`] still hold: with `ride upload` off or no usable
/// credential nothing is attempted.
pub fn run_now(
    ports: SyncRunPorts<'_>,
    credential: &mut RunCredential,
    now_ms: i64,
) -> Result<SyncRunReport, AppError> {
    run(ports, credential, now_ms, Selection::All, SyncActor::Manual)
}

/// The manual attempt of one ride (`repair_ride`, BE-62, SYNC-07): attempts
/// that ride's queue row now regardless of its wait and records the audit
/// rows with actor `manual`. A ride with no queue row (never queued or
/// already synced) makes no attempt; the switch and credential rules of
/// [`run_due`] still hold.
pub fn attempt_ride_now(
    ports: SyncRunPorts<'_>,
    credential: &mut RunCredential,
    ride_id: &str,
    now_ms: i64,
) -> Result<SyncRunReport, AppError> {
    let ride = RideId::new(ride_id)?;
    run(
        ports,
        credential,
        now_ms,
        Selection::Ride(ride),
        SyncActor::Manual,
    )
}

/// Which queue rows one run attempts (BE-60, BE-62).
enum Selection {
    /// The automatic run: rows due at `now_ms` (BE-58's `due`).
    Due,
    /// `sync_now`: every queue row regardless of its wait.
    All,
    /// `repair_ride`: one ride's queue row regardless of its wait.
    Ride(RideId),
}

/// How the shared switch-and-credential prelude of an attempt path ended
/// (BE-60, BE-64): the key to upload with, or why nothing may be attempted.
pub enum Prelude {
    /// A saved credential's key — the attempt may be sent.
    Ready(Secret),
    /// Nothing may be attempted; the destination stopped for this reason.
    Stopped(RunStop),
}

/// The prelude every attempt path shares (BE-60, BE-62, BE-64, BE-80): the
/// switch first (Q51 = a, SYNC-16 — off keeps the rows and attempts nothing),
/// then the credential state (`none`/`rejected` make no request, SYNC-09),
/// then the key read from the keystore under the destination's reference
/// (D-V4-12). The key crosses as a [`Secret`] and never reaches a state row,
/// an audit row or an error line.
pub fn attempt_prelude(
    destination: SyncDestination,
    switches: &dyn SyncSwitchesPort,
    secrets: &dyn SecretPort,
    credential: &RunCredential,
) -> Result<Prelude, AppError> {
    let stored = switches.sync_switches(destination)?;
    if !stored.is_on(SyncSwitchKind::RideUpload) {
        return Ok(Prelude::Stopped(RunStop::SwitchOff));
    }
    match credential.state {
        SyncCredentialState::None => return Ok(Prelude::Stopped(RunStop::NoCredential)),
        SyncCredentialState::Rejected => {
            return Ok(Prelude::Stopped(RunStop::CredentialRejected));
        }
        SyncCredentialState::Saved => {}
    }
    let key = match secrets.read(&crate::sync_credential::credential_reference(destination)) {
        Ok(Some(key)) => key,
        Ok(None) => return Ok(Prelude::Stopped(RunStop::NoCredential)),
        Err(PortError::SecretUnavailable) => {
            return Ok(Prelude::Stopped(RunStop::KeystoreUnavailable));
        }
        Err(error) => return Err(AppError::Port(error)),
    };
    Ok(Prelude::Ready(key))
}

/// What one attempted job left the run with (BE-60, BE-64): `Synced` and
/// `Failed` let the run continue with the next row; `AuthRejected` stops the
/// destination's queue (401/403, SYNC-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attempted {
    /// The destination holds the ride (`Uploaded` or `AlreadySynced`).
    Synced,
    /// The attempt failed or was refused before the request; the row keeps
    /// its recorded state and wait.
    Failed,
    /// The destination refused the credential (401/403): `credential.state`
    /// is `rejected`, the queue row stays queued with no next attempt and no
    /// further request is made (SYNC-09).
    AuthRejected,
}

/// Attempt one queue row: mark it `uploading`, upload through the BE-56 path
/// (the FIT bytes are derived from the stored ride, the `external_id` is the
/// stable `statsbiker:<ride id>` on every attempt) and record the answer on
/// the queue row, the per-ride state and the audit log with `actor` (BE-60,
/// BE-64). The mapping is the run's contract:
///
/// - `Uploaded` / `AlreadySynced` → `synced` with the remote id and `now_ms`,
///   the queue row dropped; a successful answer that names no remote id is a
///   failed attempt (the same `external_id` answers "already synced" with
///   it);
/// - `AuthRejected` → [`Attempted::AuthRejected`]: the credential is
///   `rejected`, one `auth` audit row, the queue row stays queued with no
///   next attempt;
/// - `RateLimited` / `Retryable` / `Unreachable` → `failed` with the next
///   wait: the longer of the ladder step for the attempt and the
///   destination's `Retry-After` hint (D-V4-10, SYNC-06);
/// - `Permanent` → `failed` with no automatic next attempt;
/// - a path refusal (a tombstoned or merged ride, a failed render) is a
///   failed attempt with no HTTP status.
#[allow(clippy::too_many_arguments)]
pub(crate) fn attempt_job(
    destination: SyncDestination,
    queue: &mut dyn SyncQueuePort,
    log: &dyn RideLogPort,
    history: &dyn HistoryPort,
    switches: &dyn SyncSwitchesPort,
    field_mapping: &dyn SyncFieldMappingPort,
    file: &dyn RideFilePort,
    upload: &dyn UploadPort,
    credential: &mut RunCredential,
    key: &Secret,
    job: &SyncJob,
    now_ms: i64,
    actor: SyncActor,
) -> Result<Attempted, AppError> {
    let attempt = job.attempts.saturating_add(1);
    queue.mark_uploading(&job.ride_id, destination, attempt, now_ms)?;

    let answer = upload_finalised_ride(
        destination,
        log,
        history,
        switches,
        field_mapping,
        file,
        upload,
        job.ride_id.as_str(),
        key,
    );
    let answer = match answer {
        Ok(answer) => answer,
        Err(error) => {
            // The attempt could not be sent at all (a tombstoned ride, a
            // merge, a failed render): recorded as a failed attempt, never
            // left `uploading`.
            record_path_failure(
                destination,
                queue,
                &job.ride_id,
                attempt,
                &error,
                now_ms,
                actor,
            )?;
            return Ok(Attempted::Failed);
        }
    };

    let outcome = answer.outcome;
    match state_for_outcome(outcome) {
        SyncState::Synced => {
            let Some(remote_id) = answer.remote_id.as_deref() else {
                // A successful answer that names no remote id cannot be
                // recorded as synced (D-V4-7): retry — the same
                // `external_id` answers "already synced" with the id.
                let error_text = "the destination's answer named no remote id";
                record_upload_failure(job.ride_id.as_str(), sb_ports::ERROR_CLASS_APP, error_text);
                queue.record_failure(
                    &job.ride_id,
                    destination,
                    &SyncFailure {
                        attempt,
                        next_attempt_at_ms: wait_instant(
                            now_ms,
                            attempt,
                            outcome,
                            answer.retry_after_s,
                        ),
                        http_status: answer.http_status,
                        error_text: Some(error_text),
                        at_ms: now_ms,
                    },
                )?;
                append_audit(
                    destination,
                    queue,
                    &job.ride_id,
                    AuditDraft {
                        at_ms: now_ms,
                        event: AUDIT_EVENT_UPLOAD,
                        outcome: AUDIT_OUTCOME_FAILED,
                        http_status: answer.http_status,
                        error_text: Some(error_text),
                        actor,
                    },
                )?;
                return Ok(Attempted::Failed);
            };
            queue.record_uploaded(&job.ride_id, destination, remote_id, now_ms)?;
            append_audit(
                destination,
                queue,
                &job.ride_id,
                AuditDraft {
                    at_ms: now_ms,
                    event: AUDIT_EVENT_UPLOAD,
                    outcome: outcome.audit_word(),
                    http_status: answer.http_status,
                    error_text: answer.error_text.as_deref(),
                    actor,
                },
            )?;
            Ok(Attempted::Synced)
        }
        SyncState::Failed => {
            if stops_queue(outcome) {
                // 401/403: the destination stops, the credential is reported
                // rejected and the queue row stays queued with no next
                // attempt (SYNC-06, SYNC-09, D-V4-10).
                record_upload_failure(
                    job.ride_id.as_str(),
                    sb_ports::ERROR_CLASS_APP,
                    answer.error_text.as_deref().unwrap_or_default(),
                );
                queue.record_auth_stop(
                    &job.ride_id,
                    destination,
                    attempt,
                    answer.http_status,
                    answer.error_text.as_deref(),
                    now_ms,
                )?;
                credential.state = SyncCredentialState::Rejected;
                append_audit(
                    destination,
                    queue,
                    &job.ride_id,
                    AuditDraft {
                        at_ms: now_ms,
                        event: AUDIT_EVENT_AUTH,
                        outcome: outcome.audit_word(),
                        http_status: answer.http_status,
                        error_text: answer.error_text.as_deref(),
                        actor,
                    },
                )?;
                return Ok(Attempted::AuthRejected);
            }
            record_upload_failure(
                job.ride_id.as_str(),
                sb_ports::ERROR_CLASS_APP,
                answer.error_text.as_deref().unwrap_or_default(),
            );
            queue.record_failure(
                &job.ride_id,
                destination,
                &SyncFailure {
                    attempt,
                    next_attempt_at_ms: wait_instant(
                        now_ms,
                        attempt,
                        outcome,
                        answer.retry_after_s,
                    ),
                    http_status: answer.http_status,
                    error_text: answer.error_text.as_deref(),
                    at_ms: now_ms,
                },
            )?;
            append_audit(
                destination,
                queue,
                &job.ride_id,
                AuditDraft {
                    at_ms: now_ms,
                    event: AUDIT_EVENT_UPLOAD,
                    outcome: outcome.audit_word(),
                    http_status: answer.http_status,
                    error_text: answer.error_text.as_deref(),
                    actor,
                },
            )?;
            Ok(Attempted::Failed)
        }
        SyncState::Queued | SyncState::Uploading | SyncState::Conflict => {
            unreachable!("an upload answer never leaves a ride queued, uploading or in conflict")
        }
    }
}

/// One run shared by the automatic and the manual paths: the switch and
/// credential prelude, the key read, the job selection and the outcome
/// mapping with the run's `actor` on every audit row.
fn run(
    ports: SyncRunPorts<'_>,
    credential: &mut RunCredential,
    now_ms: i64,
    selection: Selection,
    actor: SyncActor,
) -> Result<SyncRunReport, AppError> {
    let SyncRunPorts {
        destination,
        switches,
        field_mapping,
        queue,
        secrets,
        log,
        history,
        file,
        upload,
    } = ports;
    let mut report = SyncRunReport::default();

    let key = match attempt_prelude(destination, switches, secrets, credential)? {
        Prelude::Ready(key) => key,
        Prelude::Stopped(stop) => {
            report.stop = Some(stop);
            return Ok(report);
        }
    };

    let jobs = match selection {
        Selection::Due => queue.due(destination, now_ms)?,
        Selection::All => queue.queue_rows(destination)?,
        Selection::Ride(ride) => queue.queue_row(&ride, destination)?.into_iter().collect(),
    };
    for job in jobs {
        // A ride that was deleted after it reached the queue is never
        // attempted or replayed (BE-67, SYNC-13): its confirmed delete clears
        // the queue/state rows in the same transaction as the tombstone, and
        // this guard drops a stale row if one ever reaches the runner. No
        // request, no state move and no audit row for a tombstoned ride.
        if log.finalisation(&job.ride_id)?.is_none() {
            queue.forget_ride(&job.ride_id, destination)?;
            continue;
        }
        // BE-63, SYNC-04: duplicate suppression before the attempt. A ride
        // already `synced` is never uploaded twice; another ride already
        // `synced` with the same content hash suppresses this one with zero
        // requests (recorded `synced` naming that ride's remote id and one
        // audit row `sameContentHash` / `suppressed`).
        if suppress_duplicate(queue, &job, now_ms, actor)?.is_some() {
            report.suppressed = report.suppressed.saturating_add(1);
            continue;
        }
        report.attempted = report.attempted.saturating_add(1);
        match attempt_job(
            destination,
            queue,
            log,
            history,
            switches,
            field_mapping,
            file,
            upload,
            credential,
            &key,
            &job,
            now_ms,
            actor,
        )? {
            Attempted::Synced => report.synced = report.synced.saturating_add(1),
            Attempted::Failed => report.failed = report.failed.saturating_add(1),
            Attempted::AuthRejected => {
                report.failed = report.failed.saturating_add(1);
                report.stop = Some(RunStop::AuthRejected);
                break;
            }
        }
    }
    Ok(report)
}

/// The earlier rides of the switch-on prompt for `destination`: finalised
/// rides (oldest first) that carry no stored sync state for the destination
/// yet.
fn earlier_rides(
    destination: SyncDestination,
    history: &dyn HistoryPort,
    queue: &dyn SyncQueuePort,
) -> Result<Vec<RideId>, AppError> {
    let listing = history.list_rides(&RideHistoryQuery {
        range: HistoryRange::All,
        cutoff_epoch_ms: None,
        workout_id: None,
        sort: HistorySort::Oldest,
    })?;
    let mut earlier = Vec::new();
    for ride in listing {
        if queue.ride_state(&ride.ride_id, destination)?.is_none() {
            earlier.push(ride.ride_id);
        }
    }
    Ok(earlier)
}

/// Queue one finalised ride for `destination`: one queue row (its own start
/// time as `queued_at_ms`, its stored content hash), the `queued` state row
/// and one audit row with `actor`. Answers whether anything was queued — a
/// ride already queued or already `synced` is left as it is (BE-63).
pub(crate) fn enqueue_ride(
    destination: SyncDestination,
    log: &dyn RideLogPort,
    queue: &mut dyn SyncQueuePort,
    ride: &RideId,
    now_ms: i64,
    actor: SyncActor,
) -> Result<bool, AppError> {
    let not_found = || AppError::RideNotFound(ride.as_str().to_owned());
    let Some(finalised) = log.finalisation(ride)? else {
        return Err(not_found());
    };
    let Some(record) = log.read_record(ride)? else {
        return Err(not_found());
    };
    if queue.queue_row(ride, destination)?.is_some() {
        return Ok(false);
    }
    if queue
        .ride_state(ride, destination)?
        .is_some_and(|state| state.state == SyncState::Synced)
    {
        return Ok(false);
    }
    let started_at_ms = i64::try_from(record.header.started_at_epoch_ms).map_err(|_| {
        AppError::Port(PortError::Store(
            "the ride start time is outside the supported epoch-millisecond range".to_string(),
        ))
    })?;
    queue.enqueue(ride, destination, started_at_ms, &finalised.content_hash)?;
    append_audit(
        destination,
        queue,
        ride,
        AuditDraft {
            at_ms: now_ms,
            event: AUDIT_EVENT_QUEUE,
            outcome: AUDIT_OUTCOME_QUEUED,
            http_status: None,
            error_text: None,
            actor,
        },
    )?;
    Ok(true)
}

/// Record a failed attempt whose request never reached the destination (a
/// refused ride, a failed render, a port error): a retryable error schedules
/// the ladder step, a permanent one schedules nothing, and no request was made
/// so `http_status` stays `None`.
fn record_path_failure(
    destination: SyncDestination,
    queue: &mut dyn SyncQueuePort,
    ride: &RideId,
    attempt: u32,
    error: &AppError,
    now_ms: i64,
    actor: SyncActor,
) -> Result<(), AppError> {
    let next_attempt_at_ms = if error.is_retryable() {
        Some(instant_after(now_ms, retry_after(attempt)))
    } else {
        None
    };
    let error_text = error.to_string();
    let error_class = match error {
        AppError::Port(port) => port.short_word(),
        _ => sb_ports::ERROR_CLASS_APP,
    };
    record_upload_failure(ride.as_str(), error_class, &error_text);
    queue.record_failure(
        ride,
        destination,
        &SyncFailure {
            attempt,
            next_attempt_at_ms,
            http_status: None,
            error_text: Some(error_text.as_str()),
            at_ms: now_ms,
        },
    )?;
    append_audit(
        destination,
        queue,
        ride,
        AuditDraft {
            at_ms: now_ms,
            event: AUDIT_EVENT_UPLOAD,
            outcome: AUDIT_OUTCOME_FAILED,
            http_status: None,
            error_text: Some(error_text.as_str()),
            actor,
        },
    )?;
    Ok(())
}

/// Record one failed upload attempt in the generic failure ring (issue 781):
/// scope `sync`, operation `upload`, the given error class, the exact error
/// text of the queue row and the ride entity. The queue row and the audit row
/// stay unchanged.
fn record_upload_failure(ride_id: &str, error_class: &'static str, error_text: &str) {
    sb_ports::record_failure(
        sb_ports::FailureRecord::new(
            sb_ports::FailureScope::Sync,
            sb_ports::FailureOperation::Upload,
            error_class,
        )
        .detail(error_text)
        .entity("ride", ride_id),
    );
}

/// The core-computed instant of the next attempt: `now_ms` plus the next wait
/// of `outcome` at `attempt` (D-V4-10), or `None` when none is scheduled.
fn wait_instant(
    now_ms: i64,
    attempt: u32,
    outcome: UploadOutcome,
    retry_after_s: Option<u32>,
) -> Option<i64> {
    let wait = next_wait(attempt, outcome, retry_after_s)?;
    Some(instant_after(now_ms, wait))
}

/// `now_ms` plus `wait`, saturating at the edge of the range.
fn instant_after(now_ms: i64, wait: std::time::Duration) -> i64 {
    let millis = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
    now_ms.saturating_add(millis)
}

/// One audit row to append: the shape the three writers share.
struct AuditDraft<'a> {
    at_ms: i64,
    event: &'a str,
    outcome: &'a str,
    http_status: Option<u16>,
    error_text: Option<&'a str>,
    actor: SyncActor,
}

/// Append one ride-upload audit row of `destination` to the append-only log
/// (BE-58, SYNC-07, BE-80).
fn append_audit(
    destination: SyncDestination,
    queue: &mut dyn SyncQueuePort,
    ride: &RideId,
    draft: AuditDraft<'_>,
) -> Result<(), AppError> {
    queue.audit_append(&SyncAuditEntry {
        ride_id: Some(ride.clone()),
        at_ms: draft.at_ms,
        destination,
        category: AUDIT_CATEGORY_RIDE_UPLOAD.to_string(),
        event: draft.event.to_string(),
        outcome: draft.outcome.to_string(),
        http_status: draft.http_status,
        error_text: draft.error_text.map(str::to_owned),
        actor: draft.actor,
    })?;
    Ok(())
}
