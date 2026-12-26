//! The Intervals.icu structured-workout import run (SYNC-17, BE-86).
//!
//! One call of [`run_workout_import`] is one import run of the structured
//! workouts of the intervals destination:
//!
//! 1. **The switch first — `template/library download`.** SYNC-17 runs behind
//!    that one switch of the destination's four-switch row (SYNC-16), off at
//!    first run. With it off the run makes **zero requests**, writes no audit
//!    row and adds nothing: no imported template appears in the library
//!    ([`WorkoutImportStop::SwitchOff`]). The other three switches do not open
//!    this path.
//! 2. **The credential.** Its record state (`none` / `saved` / `rejected`,
//!    checked against the keystore, D-V4-12) and the key read from
//!    [`SecretPort`] under `statsbiker.sync.intervals`. A `none` or `rejected`
//!    credential (or a keystore that is unavailable, Q41 = a) makes **zero
//!    requests**: the run stops before the read and writes no audit row.
//! 3. **The read.** One call of [`WorkoutImportSourcePort`] over the whole
//!    calendar window ([`WORKOUT_IMPORT_OLDEST`] .. [`WORKOUT_IMPORT_NEWEST`])
//!    — the window must cover every workout the source could still hold,
//!    because a workout missing from the answered list is what marks an
//!    imported template `source removed`. A refused credential is marked
//!    `rejected` (SYNC-09); a rate limit or a failed read stops the run with
//!    the redacted reason on the audit row and **changes no template**.
//! 4. **The one reconciliation policy (BE-85).** The library as the folder
//!    holds it ([`ImportedTemplatePort::library_templates`]) and the batch the
//!    source delivered go through [`reconcile_workout_import`]:
//!    - a workout the library does not hold yet is **added** with its source,
//!      source workout id and revision [`sb_domain::FIRST_IMPORT_REVISION`];
//!    - a re-import of an **unedited** imported template updates it in place
//!      and bumps its revision — never a second template, never by name;
//!    - a template **edited locally** is kept byte-identical and counted as
//!      kept ([`WorkoutImportRun::kept_edited`]: the incoming structure is a
//!      proposal, PLT-17) — nothing is written for it;
//!    - a workout the source no longer holds stays in the library, marked
//!      `source removed`; one back at the source has the mark cleared;
//!    - a workout the native model cannot express is **refused whole** and
//!      counted ([`WorkoutImportRun::refused`]) — the count only, no
//!      per-workout reason (WKT-13, SYNC-17).
//! 5. **One audit row per run** that made a request (`sync_audit_log`,
//!    category [`WORKOUT_IMPORT_AUDIT_CATEGORY`], event
//!    [`WORKOUT_IMPORT_AUDIT_EVENT`], destination `intervals`, actor
//!    `automatic`): the outcome word, the HTTP status when one arrived and the
//!    redacted reason of a refusal or a failure. No field of it can hold the
//!    key (D-V4-12). A run that made no request (the switch off, no usable
//!    credential) writes no row — nothing happened at the destination. The
//!    counts are the run's answer, not an audit field.
//!
//! No wall clock of its own: `now_ms` is passed in (ManualClock in every
//! test). No adapter type is named here — the switches, the credential
//! record, the keystore, the workout source, the library folder and the audit
//! log are ports.

use sb_domain::{
    SyncCredentialState, TemplateDecision, WorkoutImportSource, reconcile_workout_import,
};
use sb_ports::{
    ImportedTemplatePort, PortError, SecretPort, SyncActor, SyncAuditEntry, SyncCredentialsPort,
    SyncDestination, SyncQueuePort, SyncSwitchesPort, WorkoutImportRequest,
    WorkoutImportSourcePort, WorkoutReadOutcome,
};

use crate::error::AppError;
use crate::sync_credential::{credential_reference, credential_state_for, mark_rejected_for};

/// The destination whose structured workouts this run imports (SYNC-17).
pub const DESTINATION: SyncDestination = SyncDestination::Intervals;

/// The audit log's category word of a structured-workout import run.
pub const WORKOUT_IMPORT_AUDIT_CATEGORY: &str = "workoutImport";

/// The audit log's event word of a structured-workout import run.
pub const WORKOUT_IMPORT_AUDIT_EVENT: &str = "import";

/// The first local date of the events read, `yyyy-MM-dd`: the whole calendar,
/// so an old imported template can never fall out of the read and be marked
/// `source removed` by a narrower window (the `/events` read is a calendar
/// read with a required window, §8.10).
pub const WORKOUT_IMPORT_OLDEST: &str = "2000-01-01";

/// The last local date of the events read, `yyyy-MM-dd`: the future end of
/// the calendar — a planned workout dated next season is imported too.
pub const WORKOUT_IMPORT_NEWEST: &str = "2099-12-31";

/// Why a structured-workout import run stopped early (BE-86). `None` on the
/// run means the read answered and every decision was applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkoutImportStop {
    /// `template/library download` is off: zero requests, nothing written.
    SwitchOff,
    /// No credential is saved (or the keystore does not hold its key).
    NoCredential,
    /// The credential record says `rejected`: no request is made until the
    /// key is replaced (SYNC-09).
    CredentialRejected,
    /// The keystore is unavailable: the key cannot be read (Q41 = a).
    KeystoreUnavailable,
    /// The source refused the credential (401/403): the record is marked
    /// `rejected` and the run stops.
    AuthRejected,
    /// The source asked the client to wait (429).
    RateLimited,
    /// The read failed (5xx, an unreadable answer, a transport failure).
    ReadFailed,
}

impl WorkoutImportStop {
    /// The lower-case word of the stop reason; it is the audit row's outcome
    /// word too.
    pub const fn word(self) -> &'static str {
        match self {
            WorkoutImportStop::SwitchOff => "switchOff",
            WorkoutImportStop::NoCredential => "noCredential",
            WorkoutImportStop::CredentialRejected => "credentialRejected",
            WorkoutImportStop::KeystoreUnavailable => "keystoreUnavailable",
            WorkoutImportStop::AuthRejected => "authRejected",
            WorkoutImportStop::RateLimited => "rateLimited",
            WorkoutImportStop::ReadFailed => "failed",
        }
    }
}

/// What one structured-workout import run did (SYNC-17, BE-86): the counts
/// the run reports, plus the reason when it stopped early.
///
/// **`refused` is a count only** (WKT-13, SYNC-17): a refused workout has no
/// template and no per-workout reason in this answer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkoutImportRun {
    /// How many structured workouts the source delivered in the window.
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
    /// The reason the run stopped early; `None` when the read answered and
    /// every decision was applied.
    pub stop: Option<WorkoutImportStop>,
}

impl WorkoutImportRun {
    fn stopped(stop: WorkoutImportStop) -> Self {
        Self {
            stop: Some(stop),
            ..Self::default()
        }
    }
}

/// The ports one structured-workout import run reads and writes (BE-86).
pub struct WorkoutImportPorts<'a> {
    /// The destination's four-switch row (all off at first run).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The credential record (state, reference, last four — never the key).
    pub records: &'a mut dyn SyncCredentialsPort,
    /// The OS keystore: the key itself.
    pub secrets: &'a dyn SecretPort,
    /// The structured-workout source client (BE-86's Intervals.icu client in
    /// production).
    pub source: &'a dyn WorkoutImportSourcePort,
    /// The library folder: the templates and their provenance.
    pub library: &'a dyn ImportedTemplatePort,
    /// The append-only sync audit log (one row per run that made a request).
    pub audit: &'a mut dyn SyncQueuePort,
}

/// Run one structured-workout import against the intervals destination
/// (SYNC-17, BE-86).
///
/// `now_ms` is the run's instant (the audit row's timestamp); nothing here
/// reads a clock.
pub fn run_workout_import(
    ports: &mut WorkoutImportPorts<'_>,
    now_ms: i64,
) -> Result<WorkoutImportRun, AppError> {
    // 1. The template/library download switch first: off means zero requests
    //    and no imported template added or shown (SYNC-16, SYNC-17, PLT-11).
    let switches = ports.switches.sync_switches(DESTINATION)?;
    if !switches.template_library {
        return Ok(WorkoutImportRun::stopped(WorkoutImportStop::SwitchOff));
    }

    // 2. The credential: its record's state, then the key from the keystore.
    let credential = credential_state_for(DESTINATION, ports.records, ports.secrets)?;
    match credential.state {
        SyncCredentialState::None => {
            return Ok(WorkoutImportRun::stopped(WorkoutImportStop::NoCredential));
        }
        SyncCredentialState::Rejected => {
            return Ok(WorkoutImportRun::stopped(
                WorkoutImportStop::CredentialRejected,
            ));
        }
        SyncCredentialState::Saved => {}
    }
    let key = match ports.secrets.read(&credential_reference(DESTINATION)) {
        Ok(Some(key)) => key,
        Ok(None) => return Ok(WorkoutImportRun::stopped(WorkoutImportStop::NoCredential)),
        Err(PortError::SecretUnavailable) => {
            return Ok(WorkoutImportRun::stopped(
                WorkoutImportStop::KeystoreUnavailable,
            ));
        }
        Err(error) => return Err(AppError::Port(error)),
    };

    // 3. The read: the whole calendar, one request, read-only.
    let report = ports
        .source
        .read_structured_workouts(&WorkoutImportRequest {
            destination: DESTINATION,
            oldest: WORKOUT_IMPORT_OLDEST.to_string(),
            newest: WORKOUT_IMPORT_NEWEST.to_string(),
            api_key: key.clone(),
        })?;
    let read_stop = match report.outcome {
        WorkoutReadOutcome::Read => None,
        WorkoutReadOutcome::AuthRejected => {
            mark_rejected_for(DESTINATION, ports.records)?;
            Some(WorkoutImportStop::AuthRejected)
        }
        WorkoutReadOutcome::RateLimited => Some(WorkoutImportStop::RateLimited),
        WorkoutReadOutcome::Failed => Some(WorkoutImportStop::ReadFailed),
    };
    if let Some(stop) = read_stop {
        // A refused or unreadable answer changes no template: nothing is
        // marked `source removed` by a read that did not answer.
        append_audit(
            ports.audit,
            now_ms,
            stop.word(),
            report.http_status,
            report.error_text.as_deref(),
        )?;
        return Ok(WorkoutImportRun::stopped(stop));
    }

    // 4. The library as the folder holds it, then the one reconciliation
    //    policy of BE-85 and the writes it decided.
    let existing = ports.library.library_templates()?;
    let outcome =
        reconcile_workout_import(WorkoutImportSource::Intervals, &existing, &report.workouts);
    let mut run = WorkoutImportRun {
        total: u32::try_from(outcome.total).unwrap_or(u32::MAX),
        refused: u32::try_from(outcome.refused).unwrap_or(u32::MAX),
        ..WorkoutImportRun::default()
    };
    for decision in outcome.decisions {
        match decision {
            TemplateDecision::Added(imported) => {
                ports.library.write_imported_template(&imported)?;
                run.added += 1;
            }
            TemplateDecision::Updated(imported) => {
                ports.library.write_imported_template(&imported)?;
                run.updated += 1;
            }
            TemplateDecision::KeptEdited { .. } => run.kept_edited += 1,
            TemplateDecision::Unchanged(_) => run.unchanged += 1,
            TemplateDecision::SourceRemoved(imported) => {
                ports.library.write_imported_template(&imported)?;
                run.removed += 1;
            }
            TemplateDecision::SourceRestored(imported) => {
                ports.library.write_imported_template(&imported)?;
                run.restored += 1;
            }
        }
    }

    // 5. One audit row for the completed run.
    append_audit(
        ports.audit,
        now_ms,
        WORKOUT_IMPORT_OUTCOME_IMPORTED,
        report.http_status,
        None,
    )?;
    Ok(run)
}

/// The audit row's outcome word of a run that read and applied its batch.
pub const WORKOUT_IMPORT_OUTCOME_IMPORTED: &str = "imported";

fn append_audit(
    audit: &mut dyn SyncQueuePort,
    now_ms: i64,
    outcome: &str,
    http_status: Option<u16>,
    error_text: Option<&str>,
) -> Result<(), AppError> {
    audit
        .audit_append(&SyncAuditEntry {
            ride_id: None,
            at_ms: now_ms,
            destination: DESTINATION,
            category: WORKOUT_IMPORT_AUDIT_CATEGORY.to_string(),
            event: WORKOUT_IMPORT_AUDIT_EVENT.to_string(),
            outcome: outcome.to_string(),
            http_status,
            error_text: error_text.map(str::to_string),
            actor: SyncActor::Automatic,
        })
        .map_err(AppError::Port)
}
