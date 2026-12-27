//! The Garmin Connect activity import run (BE-83, SYNC-10, DATA-11, DATA-07).
//!
//! One call of [`run_import`] is one import run of the pull-only Garmin
//! destination:
//!
//! 1. **The destination's switch first.** The Garmin destination has its own
//!    four-switch row, all off at first run; [`sb_ports::import_enabled`]
//!    decides whether the pull may make a request ([`ImportRunStop::SwitchOff`]
//!    — zero requests, zero audit rows, nothing stored). `ride upload` does not
//!    apply to a pull source.
//! 2. **The credential.** Its record state (`none` / `saved` / `rejected`,
//!    checked against the keystore, D-V4-12) and the key read from
//!    [`SecretPort`] under `statsbiker.sync.garmin`. The key crosses only as a
//!    [`sb_ports::Secret`]; no record, no audit row and no error line can hold
//!    it. A `none` or `rejected` credential makes no request (SYNC-09).
//! 3. **The listing since the last import.** The watermark stored by the last
//!    completed run ([`sb_ports::ImportAuditPort::import_watermark`]) is the
//!    `since` of the list call; the very first run lists from the beginning.
//! 4. **Per activity: de-duplicate, fetch, convert, store.**
//!    - **By the source activity id** (DATA-07): the ride id of an imported
//!      activity is derived from the provenance alone (BE-82's
//!      `import-<source>-<activity id>`), so a ride already stored under that
//!      id means the activity is already held — no fetch, no second ride, one
//!      audit row `duplicate · sameActivityId` naming that ride.
//!    - **Fetch**: the formats the listing offered, in its order (FIT first,
//!      then JSON). A format the source delivers in a shape this build cannot
//!      read is counted and the next format is tried; the run continues with
//!      the next activity — one malformed activity never stops the batch.
//!    - **Convert once** through BE-82's `imported_ride_record` (DATA-11) — the
//!      samples at their own timestamps, the source's gap marks, the
//!      provenance on the header, no plan and no FTP snapshot.
//!    - **By the start and the device set** (DATA-07): a local ride that starts
//!      at the same instant with the same device set means the activity is
//!      already local — it is not imported twice, one audit row
//!      `duplicate · sameStartAndDevices` names that ride.
//!    - **Store** the new ride as any ride is stored: the header first, the
//!      samples in one append, the gap marks, then the finalise (the ride
//!      tables stay insert-only, ADR-0004) — with its original timestamps.
//!    - **One audit row per activity** (`import_audit`, migration 33): what
//!      became of it — `imported`, `duplicate` (the rule in `detail`),
//!      `unparsable` or `failed`.
//! 5. **The watermark** of a completed run: the newest activity start the
//!    listing returned, stored so the next run starts there. A run that stopped
//!    early (a refused credential, a rate limit, a failed listing) stores no
//!    watermark and the next run lists the same window again — the
//!    de-duplication above makes that repeat harmless.
//!
//! No wall clock of its own: `now_ms` is passed in (ManualClock in every test).
//! No adapter type is named here — switches, credential record, keystore, the
//! import source, the audit log and the ride log are ports.

use sb_domain::{
    IMPORT_DUPLICATE_SAME_ID, IMPORT_DUPLICATE_SAME_START_AND_DEVICES, IMPORT_EVENT_ACTIVITY,
    ImportFormat, ImportProvenance, ImportSource, ImportedActivity, RideId, RideRecord,
    SyncCredentialState, import_ride_id, imported_ride_record,
};
use sb_ports::{
    HistoryPort, HistoryRange, HistorySort, ImportActivityOutcome, ImportActivityRequest,
    ImportAuditEntry, ImportAuditOutcome, ImportAuditPort, ImportListOutcome, ImportListRequest,
    ImportSourcePort, PortError, RideHistoryQuery, RideLogPort, Secret, SecretPort, SyncActor,
    SyncCredentialsPort, SyncDestination, SyncSwitchesPort, import_enabled,
};

use crate::error::AppError;
use crate::sync_credential::{credential_reference, credential_state_for, mark_rejected_for};

/// The pull-only destination this run pulls from (SYNC-10, BE-83).
pub const DESTINATION: SyncDestination = SyncDestination::Garmin;

/// Why an import run stopped early (BE-83). `None` on the report means the run
/// went through every listed activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportRunStop {
    /// The destination's switches are all off (or only `ride upload` is on):
    /// zero requests, nothing listed.
    SwitchOff,
    /// No credential is saved (or the keystore does not hold its key).
    NoCredential,
    /// The credential record says `rejected`: the key was refused before, no
    /// request is made until it is replaced (SYNC-09).
    CredentialRejected,
    /// The keystore is unavailable: the key cannot be read (Q41 = a, no
    /// plain-text fallback).
    KeystoreUnavailable,
    /// The source refused the credential (401/403): the record is marked
    /// `rejected` and the run stops.
    AuthRejected,
    /// The source asked the client to wait (429) or the listing failed.
    ListingFailed,
}

impl ImportRunStop {
    /// The lower-case word of the stop reason.
    pub const fn word(self) -> &'static str {
        match self {
            ImportRunStop::SwitchOff => "switchOff",
            ImportRunStop::NoCredential => "noCredential",
            ImportRunStop::CredentialRejected => "credentialRejected",
            ImportRunStop::KeystoreUnavailable => "keystoreUnavailable",
            ImportRunStop::AuthRejected => "authRejected",
            ImportRunStop::ListingFailed => "listingFailed",
        }
    }
}

/// What one import run did (BE-83): the counts the athlete sees, plus the
/// reason when the run stopped early.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportRunReport {
    /// How many activities the listing returned.
    pub listed: u32,
    /// How many became a new local ride.
    pub imported: u32,
    /// How many were already held locally (by id or by start and devices).
    pub duplicates: u32,
    /// How many the source delivered in a shape this build could not read.
    pub unparsable: u32,
    /// How many fetches failed at the source.
    pub failed: u32,
    /// The reason the run stopped early; `None` when it went through the
    /// whole listing.
    pub stop: Option<ImportRunStop>,
}

impl ImportRunReport {
    fn stopped(stop: ImportRunStop) -> Self {
        Self {
            stop: Some(stop),
            ..Self::default()
        }
    }
}

/// The Garmin Connect destination's read model for the sync screen (UI-49,
/// SYNC-10, BE-83): the pull-only destination's state word, the instant of the
/// last import run and that run's counts, derived from the stored credential
/// record and the append-only import audit log. Nothing is requested and
/// nothing is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GarminImportView {
    /// The destination word: `garmin`.
    pub destination: &'static str,
    /// The destination-level state word (D-V4-9): `notConfigured` (no
    /// credential and nothing imported yet), `synced` (a credential is saved or
    /// a run recorded at least one ride or duplicate) or `failed` (the
    /// credential was refused, or the last run's rows all failed or could not
    /// be read).
    pub state: &'static str,
    /// The instant of the newest import audit row — the last run — epoch
    /// milliseconds; `None` before the first run.
    pub last_run_at_epoch_ms: Option<i64>,
    /// How many activities the last run imported as rides.
    pub imported_count: u32,
    /// How many the last run found already held locally (the DATA-07 rules).
    pub duplicate_count: u32,
    /// How many activities the last run could not read.
    pub unparsable_count: u32,
    /// How many activity fetches the last run failed.
    pub failed_count: u32,
    /// The Garmin destination's own credential record (state, lastFour —
    /// never the key), read from `statsbiker.sync.garmin` (#455).
    pub credential: crate::CredentialView,
}

/// The Garmin Connect destination's state for the sync screen's Garmin tile and
/// its queue row (UI-49, SYNC-10, BE-83): the credential record (checked
/// against the keystore) and the append-only import audit log — no request, no
/// write, no clock. A fresh store reads `notConfigured`; a saved credential
/// reads `synced`; a refused credential or a last run whose rows all failed or
/// could not be read reads `failed`.
pub fn garmin_import_state(
    records: &dyn SyncCredentialsPort,
    secrets: &dyn SecretPort,
    audit: &dyn ImportAuditPort,
) -> Result<GarminImportView, AppError> {
    let credential = credential_state_for(DESTINATION, records, secrets)?;
    let log = audit.import_audit()?;
    let entries: Vec<&ImportAuditEntry> = log
        .entries
        .iter()
        .filter(|entry| entry.destination == DESTINATION)
        .collect();
    let last_run_at_epoch_ms = entries.iter().map(|entry| entry.at_ms).max();
    let mut imported_count = 0_u32;
    let mut duplicate_count = 0_u32;
    let mut unparsable_count = 0_u32;
    let mut failed_count = 0_u32;
    if let Some(last) = last_run_at_epoch_ms {
        for entry in entries.iter().filter(|entry| entry.at_ms == last) {
            match entry.outcome {
                ImportAuditOutcome::Imported => imported_count += 1,
                ImportAuditOutcome::Duplicate => duplicate_count += 1,
                ImportAuditOutcome::Unparsable => unparsable_count += 1,
                ImportAuditOutcome::Failed => failed_count += 1,
            }
        }
    }
    let last_run_failed = last_run_at_epoch_ms.is_some()
        && imported_count + duplicate_count == 0
        && unparsable_count + failed_count > 0;
    let state = if credential.state == SyncCredentialState::Rejected || last_run_failed {
        "failed"
    } else if credential.state == SyncCredentialState::Saved || last_run_at_epoch_ms.is_some() {
        "synced"
    } else {
        crate::diagnostics::NOT_CONFIGURED_STATE
    };
    Ok(GarminImportView {
        destination: DESTINATION.word(),
        state,
        last_run_at_epoch_ms,
        imported_count,
        duplicate_count,
        unparsable_count,
        failed_count,
        credential,
    })
}

/// The ride log one import run needs: the insert-only log
/// ([`RideLogPort`]) and the read of the local rides it de-duplicates against
/// ([`HistoryPort`]) — one store, one borrow (the SQLite store and the
/// testkit's `InMemoryLog` implement both).
pub trait ImportRideLog: RideLogPort + HistoryPort {}

impl<T: RideLogPort + HistoryPort> ImportRideLog for T {}

/// The ports one import run reads and writes (BE-83).
pub struct ImportRunPorts<'a> {
    /// The destination's four-switch row (all off at first run).
    pub switches: &'a dyn SyncSwitchesPort,
    /// The credential record (state, reference, last four — never the key).
    pub records: &'a mut dyn SyncCredentialsPort,
    /// The OS keystore: the key itself.
    pub secrets: &'a dyn SecretPort,
    /// The pull-only source client (BE-83's Garmin adapter in production).
    pub source: &'a dyn ImportSourcePort,
    /// The append-only import audit log and the watermark.
    pub audit: &'a mut dyn ImportAuditPort,
    /// The insert-only ride log and the local-ride read.
    pub log: &'a mut dyn ImportRideLog,
}

/// Run one import against the pull-only destination (BE-83, SYNC-10).
///
/// `now_ms` is the run's instant (the audit rows' timestamp and the
/// watermark's `last_run_at_ms`); nothing here reads a clock.
pub fn run_import(
    ports: &mut ImportRunPorts<'_>,
    now_ms: i64,
) -> Result<ImportRunReport, AppError> {
    // 1. The destination's own switch row first: all off (or only ride upload
    //    on) means zero requests (PLT-11, SYNC-16).
    let stored_switches = ports.switches.sync_switches(DESTINATION)?;
    if !import_enabled(&stored_switches) {
        return Ok(ImportRunReport::stopped(ImportRunStop::SwitchOff));
    }

    // 2. The credential: its record's state, then the key from the keystore.
    let credential = credential_state_for(DESTINATION, ports.records, ports.secrets)?;
    match credential.state {
        SyncCredentialState::None => {
            return Ok(ImportRunReport::stopped(ImportRunStop::NoCredential));
        }
        SyncCredentialState::Rejected => {
            return Ok(ImportRunReport::stopped(ImportRunStop::CredentialRejected));
        }
        SyncCredentialState::Saved => {}
    }
    let key = match ports.secrets.read(&credential_reference(DESTINATION)) {
        Ok(Some(key)) => key,
        Ok(None) => return Ok(ImportRunReport::stopped(ImportRunStop::NoCredential)),
        Err(PortError::SecretUnavailable) => {
            return Ok(ImportRunReport::stopped(ImportRunStop::KeystoreUnavailable));
        }
        Err(error) => return Err(AppError::Port(error)),
    };

    // 3. The listing since the last completed import.
    let since = ports.audit.import_watermark(DESTINATION)?;
    let listing = ports.source.list_activities(&ImportListRequest {
        destination: DESTINATION,
        since_epoch_ms: since,
        api_key: key.clone(),
    })?;
    match listing.outcome {
        ImportListOutcome::Listed => {}
        ImportListOutcome::AuthRejected => {
            mark_rejected_for(DESTINATION, ports.records)?;
            return Ok(ImportRunReport::stopped(ImportRunStop::AuthRejected));
        }
        ImportListOutcome::RateLimited | ImportListOutcome::Failed => {
            return Ok(ImportRunReport::stopped(ImportRunStop::ListingFailed));
        }
    }

    let mut report = ImportRunReport {
        listed: listing.activities.len() as u32,
        ..ImportRunReport::default()
    };
    let mut newest_start: Option<i64> = None;

    for activity in &listing.activities {
        newest_start = Some(match newest_start {
            Some(current) => current.max(activity.started_at_epoch_ms),
            None => activity.started_at_epoch_ms,
        });

        // 4a. De-duplicate by the source activity id: the ride id is derived
        //     from the provenance alone, so an existing ride under that id
        //     means the activity is already held.
        let candidate_format = activity
            .formats
            .first()
            .copied()
            .unwrap_or(ImportFormat::Fit);
        let provenance = match ImportProvenance::new(
            ImportSource::Garmin,
            activity.activity_id.clone(),
            candidate_format,
        ) {
            Ok(provenance) => provenance,
            Err(error) => {
                // The source delivered an activity id the domain refuses: the
                // activity is counted and refused whole.
                append_audit(
                    ports.audit,
                    now_ms,
                    &activity.activity_id,
                    Some(activity.started_at_epoch_ms),
                    None,
                    ImportAuditOutcome::Unparsable,
                    Some(&error.to_string()),
                )?;
                report.unparsable += 1;
                continue;
            }
        };
        let ride_id = import_ride_id(&provenance)?;
        if ports.log.read_record(&ride_id)?.is_some() {
            append_audit(
                ports.audit,
                now_ms,
                &activity.activity_id,
                Some(activity.started_at_epoch_ms),
                Some(&ride_id),
                ImportAuditOutcome::Duplicate,
                Some(IMPORT_DUPLICATE_SAME_ID),
            )?;
            report.duplicates += 1;
            continue;
        }

        // 4b. Fetch: the listed formats in order; an unreadable one is
        //     counted and the next format is tried.
        let fetched = fetch_one(ports.source, activity, &key)?;
        let activity_value = match fetched {
            FetchOutcome::Activity(activity_value) => activity_value,
            FetchOutcome::Unparsable(reason) => {
                append_audit(
                    ports.audit,
                    now_ms,
                    &activity.activity_id,
                    Some(activity.started_at_epoch_ms),
                    None,
                    ImportAuditOutcome::Unparsable,
                    Some(&reason),
                )?;
                report.unparsable += 1;
                continue;
            }
            FetchOutcome::AuthRejected(reason) => {
                append_audit(
                    ports.audit,
                    now_ms,
                    &activity.activity_id,
                    Some(activity.started_at_epoch_ms),
                    None,
                    ImportAuditOutcome::Failed,
                    Some(&reason),
                )?;
                report.failed += 1;
                mark_rejected_for(DESTINATION, ports.records)?;
                report.stop = Some(ImportRunStop::AuthRejected);
                return Ok(report);
            }
            FetchOutcome::Failed(reason) => {
                append_audit(
                    ports.audit,
                    now_ms,
                    &activity.activity_id,
                    Some(activity.started_at_epoch_ms),
                    None,
                    ImportAuditOutcome::Failed,
                    Some(&reason),
                )?;
                report.failed += 1;
                report.stop = Some(ImportRunStop::ListingFailed);
                return Ok(report);
            }
        };

        // 4c. Convert once through BE-82 (DATA-11). An activity the conversion
        //     refuses (a sequence or a timestamp the log refuses) is counted
        //     like an unreadable one — never a partly stored ride.
        let record = match imported_ride_record(&activity_value) {
            Ok(record) => record,
            Err(error) => {
                append_audit(
                    ports.audit,
                    now_ms,
                    &activity.activity_id,
                    Some(activity.started_at_epoch_ms),
                    None,
                    ImportAuditOutcome::Unparsable,
                    Some(&error.to_string()),
                )?;
                report.unparsable += 1;
                continue;
            }
        };

        // 4d. De-duplicate by the start and the device set (DATA-07).
        if let Some(local) = local_duplicate(ports.log, &record)? {
            append_audit(
                ports.audit,
                now_ms,
                &activity.activity_id,
                Some(activity.started_at_epoch_ms),
                Some(&local),
                ImportAuditOutcome::Duplicate,
                Some(IMPORT_DUPLICATE_SAME_START_AND_DEVICES),
            )?;
            report.duplicates += 1;
            continue;
        }

        // 4e. Store the new ride as any ride is stored (insert-only, ADR-0004)
        //     and write its audit row.
        store_ride(ports.log, &record)?;
        append_audit(
            ports.audit,
            now_ms,
            &activity.activity_id,
            Some(activity.started_at_epoch_ms),
            Some(&record.header.ride_id),
            ImportAuditOutcome::Imported,
            None,
        )?;
        report.imported += 1;
    }

    // 5. The watermark of a completed run: the newest start it listed.
    if let Some(newest) = newest_start {
        ports.audit.record_import_run(DESTINATION, newest, now_ms)?;
    }
    Ok(report)
}

/// The fetch of one listed activity across its formats (BE-83): the first
/// format that parses wins; a credential refusal or a transport failure stops
/// the run at once.
enum FetchOutcome {
    Activity(ImportedActivity),
    Unparsable(String),
    AuthRejected(String),
    Failed(String),
}

fn fetch_one(
    source: &dyn ImportSourcePort,
    activity: &sb_ports::RemoteImportActivity,
    key: &Secret,
) -> Result<FetchOutcome, AppError> {
    let mut last_reason = String::from("the listing offered no format");
    for format in &activity.formats {
        let report = source.fetch_activity(&ImportActivityRequest {
            destination: DESTINATION,
            activity_id: activity.activity_id.clone(),
            started_at_epoch_ms: activity.started_at_epoch_ms,
            device: activity.device.clone(),
            format: *format,
            api_key: key.clone(),
        })?;
        match report.outcome {
            ImportActivityOutcome::Imported => {
                let some = report
                    .activity
                    .ok_or(AppError::Port(PortError::Unavailable(
                        "the import source reported an activity without an activity",
                    )))?;
                return Ok(FetchOutcome::Activity(some));
            }
            ImportActivityOutcome::Unparsable => {
                last_reason = report
                    .error_text
                    .unwrap_or_else(|| "the activity could not be parsed".to_string());
            }
            ImportActivityOutcome::AuthRejected => {
                return Ok(FetchOutcome::AuthRejected(
                    report
                        .error_text
                        .unwrap_or_else(|| "the credential was refused".to_string()),
                ));
            }
            ImportActivityOutcome::RateLimited | ImportActivityOutcome::Failed => {
                return Ok(FetchOutcome::Failed(
                    report
                        .error_text
                        .unwrap_or_else(|| "the activity fetch failed".to_string()),
                ));
            }
        }
    }
    Ok(FetchOutcome::Unparsable(last_reason))
}

/// The **device set** of a record: its device ids in a stable order (DATA-07's
/// "same device set" — the set, not the order).
fn device_set(record: &RideRecord) -> Vec<&str> {
    let mut ids: Vec<&str> = record
        .header
        .devices
        .iter()
        .map(|device| device.device.as_str())
        .collect();
    ids.sort_unstable();
    ids
}

/// The local ride the imported activity duplicates by the start and the device
/// set (DATA-07): a ride that starts at the same instant with the same set of
/// device ids. `None` when the recording is new here.
fn local_duplicate(
    log: &dyn ImportRideLog,
    imported: &RideRecord,
) -> Result<Option<RideId>, AppError> {
    let query = RideHistoryQuery {
        range: HistoryRange::All,
        cutoff_epoch_ms: None,
        workout_id: None,
        sort: HistorySort::Newest,
    };
    let wanted_set = device_set(imported);
    for ride in log.list_rides(&query)? {
        if ride.started_at_epoch_ms != imported.header.started_at_epoch_ms {
            continue;
        }
        let Some(local) = log.read_record(&ride.ride_id)? else {
            continue;
        };
        if device_set(&local) == wanted_set {
            return Ok(Some(ride.ride_id));
        }
    }
    Ok(None)
}

/// Store one converted record as any ride is stored (BE-83, DATA-11): the
/// header first, the samples in one append (their own sequence and timestamps,
/// no resampling), the gap marks, then the finalise. The ride tables stay
/// insert-only (ADR-0004).
fn store_ride(log: &mut dyn RideLogPort, record: &RideRecord) -> Result<(), AppError> {
    log.open_ride(&record.header)?;
    log.append(&record.header.ride_id, &record.samples)?;
    for gap in &record.gaps {
        log.append_gap(&record.header.ride_id, gap)?;
    }
    log.finalise(&record.header.ride_id)?;
    Ok(())
}

/// Append one import audit row (BE-83): the event is `activity`, the actor
/// `automatic` (the run), the detail the duplicate rule or the redacted
/// reason — never a credential.
fn append_audit(
    audit: &mut dyn ImportAuditPort,
    at_ms: i64,
    activity_id: &str,
    started_at_epoch_ms: Option<i64>,
    ride_id: Option<&RideId>,
    outcome: ImportAuditOutcome,
    detail: Option<&str>,
) -> Result<(), AppError> {
    let entry = ImportAuditEntry {
        at_ms,
        destination: DESTINATION,
        activity_id: activity_id.to_string(),
        started_at_epoch_ms,
        ride_id: ride_id.cloned(),
        event: IMPORT_EVENT_ACTIVITY.to_string(),
        outcome,
        detail: detail.map(str::to_string),
        actor: SyncActor::Automatic,
    };
    audit.append_import_audit(&entry)?;
    Ok(())
}
