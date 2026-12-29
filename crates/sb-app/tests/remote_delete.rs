//! SYNC-13, Q48 = c (issue 417) — deleting a ride at its sync destination:
//! the `delete_ride_with_remote` use case over the testkit doubles.
//!
//! The fachliche rules this file secures:
//!
//! * the default delete (`remote = []`) makes **zero** remote calls and keeps
//!   the local tombstone delete exactly as before;
//! * a requested Intervals.icu remote delete calls `RemoteDeletePort` once
//!   with the stored remote id and the saved credential, appends **one**
//!   audit row (`rideUpload` / `delete` / `remoteDeleted`) and only then
//!   removes the ride locally; a 404 counts as `remoteDeleted`;
//! * a failed remote delete (auth refused, rate limited, server/transport
//!   failure) is a named error and leaves the ride, its `synced` state, its
//!   queue rows and the tombstone table untouched — one `remoteDeleteFailed`
//!   audit row records the attempt, and the key never reaches it;
//! * Strava and Garmin are never remote-delete targets, an unknown word is
//!   refused, a ride that is not synced at the destination (or has no usable
//!   credential) is refused before any request, and a missing confirmation
//!   never calls the port.

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, HistoryQuery, RemoteDeletePorts, RideWithRemoteDeletion,
    delete_ride_with_remote, ride_history,
};
use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_DELETE, AUDIT_OUTCOME_REMOTE_DELETE_FAILED,
    AUDIT_OUTCOME_REMOTE_DELETED, ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind,
    Metric, Millis, RemoteDeleteOutcome, RideDevice, RideHeader, RideId, RideIntervention, Sample,
    SourceId, StartModeSource, SyncState, Watt,
};
use sb_ports::{
    DeletionReason, HistoryRange, HistorySort, RetentionPort, RideDeletion, RideLogPort, Secret,
    SecretPort, SyncActor, SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_testkit::{
    FakeRemoteDelete, InMemoryLog, InMemorySecrets, InMemorySyncCredentials, InMemorySyncSwitches,
    ManualClock,
};

const NOW_MS: u64 = 1_800_000_000_000;
const START_MS: u64 = 1_797_444_000_000;
const REMOTE_ID: &str = "i55751783";
const DUMMY_KEY: &str = "test-key-not-real";
const DESTINATION: SyncDestination = SyncDestination::Intervals;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::Cadence],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Seed one finalised free ride into the log so the retention port can delete
/// it (the same shape the retention tests seed).
fn seed_ride(log: &mut InMemoryLog, raw: &str) {
    let ride = RideId::new(raw).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        START_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![device()])
    .with_free_ride();
    log.open_ride(&header).unwrap();
    log.append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 215)])
        .unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(2_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();
}

/// Everything one remote-delete scenario needs: the one store double (it is
/// the retention port and the sync queue at once, as the SQLite adapter is),
/// the switches, the credential record, the keystore, the fake remote-delete
/// port and a manual clock.
struct Fixture {
    log: InMemoryLog,
    switches: InMemorySyncSwitches,
    records: InMemorySyncCredentials,
    secrets: InMemorySecrets,
    remote: FakeRemoteDelete,
    clock: ManualClock,
}

impl Fixture {
    fn new() -> Self {
        Self {
            log: InMemoryLog::default(),
            switches: InMemorySyncSwitches::new(),
            records: InMemorySyncCredentials::new(),
            secrets: InMemorySecrets::new(),
            remote: FakeRemoteDelete::new(),
            clock: ManualClock::new(NOW_MS),
        }
    }

    /// A finalised ride that is `synced` at `destination` with a remote id, the
    /// `ride upload` switch on and a saved, readable credential.
    fn synced(ride: &str, destination: SyncDestination) -> Self {
        let mut fixture = Self::new();
        seed_ride(&mut fixture.log, ride);
        let id = RideId::new(ride).unwrap();
        fixture
            .log
            .record_uploaded(&id, destination, REMOTE_ID, 1)
            .unwrap();
        fixture
            .switches
            .set_sync_switch(destination, SyncSwitchKind::RideUpload, true)
            .unwrap();
        fixture
            .records
            .save_credential_record(destination, CREDENTIAL_REFERENCE, "7f2a", 1)
            .unwrap();
        fixture
            .secrets
            .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
            .unwrap();
        fixture
    }

    fn delete(
        &mut self,
        ride: &str,
        confirmed: bool,
        remote: &[&str],
    ) -> Result<RideWithRemoteDeletion, AppError> {
        let words: Vec<String> = remote.iter().map(|word| (*word).to_string()).collect();
        let ports = RemoteDeletePorts {
            store: &mut self.log,
            switches: &self.switches,
            records: &self.records,
            secrets: &self.secrets,
            remote_delete: &self.remote,
        };
        delete_ride_with_remote(ports, &self.clock, ride, confirmed, &words)
    }

    fn deletion(&self, ride: &str) -> Option<RideDeletion> {
        self.log.ride_deletion(&RideId::new(ride).unwrap()).unwrap()
    }

    fn stored(&self, ride: &str) -> bool {
        self.log
            .read_record(&RideId::new(ride).unwrap())
            .unwrap()
            .is_some()
    }

    fn history_count(&self) -> usize {
        let query = HistoryQuery {
            range: HistoryRange::All,
            workout_id: None,
            sort: HistorySort::Newest,
        };
        ride_history(&self.log, &self.clock, &query)
            .map(|listing| listing.rides.len())
            .unwrap_or(0)
    }
}

/// SYNC-13, Q48 = c: the default delete path (no `remote` word) makes zero
/// remote calls and still writes the athlete tombstone and removes the ride.
#[test]
fn sync13_the_default_delete_makes_zero_remote_calls() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);

    let outcome = fixture
        .delete("ride-1f2a", true, &[])
        .expect("the confirmed local delete succeeds");

    assert!(outcome.remote.is_empty());
    assert_eq!(outcome.deletion.ride_id.as_str(), "ride-1f2a");
    assert_eq!(outcome.deletion.deleted_at_ms, NOW_MS);
    assert_eq!(outcome.deletion.reason, DeletionReason::Athlete);
    assert_eq!(
        fixture.remote.call_count(),
        0,
        "the default delete path makes zero remote calls"
    );
    assert!(
        fixture.log.audit_read(None).unwrap().entries.is_empty(),
        "no remote delete was attempted, so no audit row was written"
    );
    assert!(!fixture.stored("ride-1f2a"), "the ride rows are gone");
    assert!(fixture.deletion("ride-1f2a").is_some());
    assert_eq!(
        fixture
            .log
            .ride_state(&RideId::new("ride-1f2a").unwrap(), DESTINATION)
            .unwrap(),
        None,
        "the working sync rows go with the ride"
    );
    assert_eq!(fixture.history_count(), 0);
}

/// SYNC-13, Q48 = c: a requested Intervals.icu remote delete calls the port
/// once with the stored remote id and the saved key, appends one audit row
/// (`rideUpload` / `delete` / `remoteDeleted`, actor `manual`) and then removes
/// the ride locally; the audit row outlives the local delete.
#[test]
fn sync13_a_remote_delete_removes_the_remote_copy_then_the_ride() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);

    let outcome = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect("the remote and local delete succeed");

    assert_eq!(fixture.remote.call_count(), 1);
    let call = fixture
        .remote
        .last_request()
        .expect("one call was recorded");
    assert_eq!(call.destination, DESTINATION);
    assert_eq!(call.remote_id, REMOTE_ID);
    assert_eq!(call.api_key.expose(), DUMMY_KEY);

    assert_eq!(outcome.remote.len(), 1);
    assert_eq!(outcome.remote[0].destination, DESTINATION);
    assert_eq!(outcome.remote[0].outcome, RemoteDeleteOutcome::Deleted);
    assert_eq!(outcome.remote[0].http_status, Some(200));

    // The local delete ran after the remote one: tombstone, rows and sync
    // rows gone, history empty.
    assert_eq!(outcome.deletion.deleted_at_ms, NOW_MS);
    assert_eq!(outcome.deletion.reason, DeletionReason::Athlete);
    assert!(fixture.deletion("ride-1f2a").is_some());
    assert!(!fixture.stored("ride-1f2a"));
    let ride = RideId::new("ride-1f2a").unwrap();
    assert_eq!(fixture.log.ride_state(&ride, DESTINATION).unwrap(), None);
    assert_eq!(fixture.history_count(), 0);

    // Exactly one audit row, and it survives the local delete.
    let audit = fixture.log.audit_read(Some(&ride)).unwrap();
    assert_eq!(audit.entries.len(), 1);
    let entry = &audit.entries[0];
    assert_eq!(entry.ride_id.as_ref(), Some(&ride));
    assert_eq!(entry.at_ms, NOW_MS as i64);
    assert_eq!(entry.destination, DESTINATION);
    assert_eq!(entry.category, AUDIT_CATEGORY_RIDE_UPLOAD);
    assert_eq!(entry.event, AUDIT_EVENT_DELETE);
    assert_eq!(entry.outcome, AUDIT_OUTCOME_REMOTE_DELETED);
    assert_eq!(entry.http_status, Some(200));
    assert_eq!(entry.error_text, None);
    assert_eq!(entry.actor, SyncActor::Manual);
    let text = format!("{audit:?}");
    assert!(
        !text.contains(DUMMY_KEY),
        "the audit log never carries the key"
    );
}

/// SYNC-13, Q48 = c: the destination's 404 ("already gone") counts as a
/// succeeded remote delete — the audit row says `remoteDeleted` with the 404
/// status and the ride is removed locally.
#[test]
fn sync13_a_404_remote_delete_counts_as_remote_deleted() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);
    fixture
        .remote
        .script_outcome(RemoteDeleteOutcome::AlreadyGone, Some(404), None);

    let outcome = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect("a 404 is a succeeded remote delete");

    assert_eq!(outcome.remote[0].outcome, RemoteDeleteOutcome::AlreadyGone);
    assert_eq!(outcome.remote[0].http_status, Some(404));
    assert!(!fixture.stored("ride-1f2a"));
    assert!(fixture.deletion("ride-1f2a").is_some());

    let ride = RideId::new("ride-1f2a").unwrap();
    let audit = fixture.log.audit_read(Some(&ride)).unwrap();
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].outcome, AUDIT_OUTCOME_REMOTE_DELETED);
    assert_eq!(audit.entries[0].http_status, Some(404));
}

/// SYNC-13, Q48 = c: a failed remote delete (5xx) is a named error and leaves
/// the ride, its `synced` state, its remote id and the tombstone table
/// untouched; the one audit row says `remoteDeleteFailed` with the status and
/// the redacted error text.
#[test]
fn sync13_a_failed_remote_delete_keeps_the_ride_and_records_remote_delete_failed() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);
    fixture.remote.script_outcome(
        RemoteDeleteOutcome::Failed,
        Some(500),
        Some("500 Internal Server Error: boom (API_KEY:test-key-not-real)"),
    );

    let error = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("a failed remote delete is an error");

    match &error {
        AppError::RemoteDeleteFailed {
            destination,
            reason,
        } => {
            assert_eq!(destination, "intervals");
            assert_eq!(*reason, "failed");
        }
        other => panic!("expected RemoteDeleteFailed, got {other:?}"),
    }
    assert!(error.is_retryable(), "the athlete may retry the delete");

    // The ride is fully there, still synced with its remote id, no tombstone.
    assert!(fixture.stored("ride-1f2a"));
    assert_eq!(fixture.deletion("ride-1f2a"), None);
    let ride = RideId::new("ride-1f2a").unwrap();
    let state = fixture
        .log
        .ride_state(&ride, DESTINATION)
        .unwrap()
        .expect("the per-ride state row stays");
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(REMOTE_ID));
    assert_eq!(fixture.history_count(), 1);

    // One audit row names the attempt; the key is scrubbed from its text.
    let audit = fixture.log.audit_read(Some(&ride)).unwrap();
    assert_eq!(audit.entries.len(), 1);
    let entry = &audit.entries[0];
    assert_eq!(entry.category, AUDIT_CATEGORY_RIDE_UPLOAD);
    assert_eq!(entry.event, AUDIT_EVENT_DELETE);
    assert_eq!(entry.outcome, AUDIT_OUTCOME_REMOTE_DELETE_FAILED);
    assert_eq!(entry.http_status, Some(500));
    assert_eq!(entry.actor, SyncActor::Manual);
    let text = entry.error_text.as_deref().expect("the error text is kept");
    assert!(text.contains("500"), "the reason stays readable: {text}");
    assert!(
        !text.contains(DUMMY_KEY),
        "the audit error text never carries the key: {text}"
    );
    assert!(text.contains("••••"), "the key is replaced: {text}");
}

/// SYNC-13, Q48 = c: an auth refusal (401) and a rate limit (429) are named
/// errors too — the ride stays untouched with one `remoteDeleteFailed` row.
#[test]
fn sync13_an_auth_refused_or_rate_limited_remote_delete_keeps_the_ride() {
    for (outcome, status, reason) in [
        (RemoteDeleteOutcome::AuthRejected, 401, "authRejected"),
        (RemoteDeleteOutcome::RateLimited, 429, "rateLimited"),
    ] {
        let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);
        fixture
            .remote
            .script_outcome(outcome, Some(status), Some("destination refused"));

        let error = fixture
            .delete("ride-1f2a", true, &["intervals"])
            .expect_err("the failed remote delete is an error");
        match &error {
            AppError::RemoteDeleteFailed {
                destination,
                reason: got,
            } => {
                assert_eq!(destination, "intervals");
                assert_eq!(*got, reason);
            }
            other => panic!("expected RemoteDeleteFailed, got {other:?}"),
        }

        assert!(fixture.stored("ride-1f2a"), "{reason}: ride stays");
        assert_eq!(
            fixture.deletion("ride-1f2a"),
            None,
            "{reason}: no tombstone"
        );
        let ride = RideId::new("ride-1f2a").unwrap();
        assert_eq!(
            fixture
                .log
                .ride_state(&ride, DESTINATION)
                .unwrap()
                .unwrap()
                .state,
            SyncState::Synced,
            "{reason}: the state stays synced"
        );
        let audit = fixture.log.audit_read(Some(&ride)).unwrap();
        assert_eq!(audit.entries.len(), 1);
        assert_eq!(audit.entries[0].outcome, AUDIT_OUTCOME_REMOTE_DELETE_FAILED);
        assert_eq!(audit.entries[0].http_status, Some(status));
    }
}

/// SYNC-13, Q48 = c: a transport failure (no HTTP answer) is `Failed` with no
/// status, and the audit row carries the redacted error text, never the key.
#[test]
fn sync13_a_transport_failure_is_failed_with_no_status_and_a_redacted_error_line() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);
    fixture.remote.script_outcome(
        RemoteDeleteOutcome::Failed,
        None,
        Some("delete request failed: timeout; Authorization: Basic QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA== API_KEY:test-key-not-real"),
    );

    let error = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("a transport failure is an error");
    match &error {
        AppError::RemoteDeleteFailed { reason, .. } => assert_eq!(*reason, "failed"),
        other => panic!("expected RemoteDeleteFailed, got {other:?}"),
    }
    let ride = RideId::new("ride-1f2a").unwrap();
    let audit = fixture.log.audit_read(Some(&ride)).unwrap();
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].http_status, None);
    let text = audit.entries[0].error_text.clone().expect("error text");
    assert!(!text.contains(DUMMY_KEY), "key leaked: {text}");
    assert!(
        !text.contains("QVBJX0tFWTp0ZXN0LWtleS1ub3QtcmVhbA=="),
        "credentials leaked: {text}"
    );
    assert!(fixture.stored("ride-1f2a"));
    assert_eq!(fixture.deletion("ride-1f2a"), None);
}

/// SYNC-13, Q48 = c: Strava (no delete-activity operation) and Garmin (pull
/// only) are never remote-delete targets — the request is refused before any
/// call or write, even when the ride is `synced` on Strava.
#[test]
fn sync13_strava_and_garmin_are_never_remote_delete_targets() {
    for word in ["strava", "garmin"] {
        let mut fixture = Fixture::synced("ride-1f2a", SyncDestination::Strava);
        let error = fixture
            .delete("ride-1f2a", true, &[word])
            .expect_err("the destination cannot delete remotely");
        match &error {
            AppError::RemoteDeleteUnavailable {
                destination,
                reason,
            } => {
                assert_eq!(destination, word);
                assert_eq!(*reason, "the destination offers no remote delete");
            }
            other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
        }
        assert!(!error.is_retryable(), "{word}: a refusal is not retryable");
        assert_eq!(fixture.remote.call_count(), 0, "{word}: zero remote calls");
        assert!(fixture.stored("ride-1f2a"), "{word}: the ride stays");
        assert_eq!(fixture.deletion("ride-1f2a"), None, "{word}: no tombstone");
        assert!(
            fixture.log.audit_read(None).unwrap().entries.is_empty(),
            "{word}: nothing was attempted, so no audit row"
        );
    }
}

/// SYNC-13, Q48 = c: an unknown `remote` word is refused before any request or
/// write.
#[test]
fn sync13_an_unknown_remote_word_is_refused_before_any_write() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);

    let error = fixture
        .delete("ride-1f2a", true, &["dropbox"])
        .expect_err("an unknown destination word is refused");
    match &error {
        AppError::RemoteDeleteUnavailable {
            destination,
            reason,
        } => {
            assert_eq!(destination, "dropbox");
            assert_eq!(*reason, "unknown sync destination");
        }
        other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
    }
    assert_eq!(fixture.remote.call_count(), 0);
    assert!(fixture.stored("ride-1f2a"));
    assert_eq!(fixture.deletion("ride-1f2a"), None);
    assert!(fixture.log.audit_read(None).unwrap().entries.is_empty());
}

/// SYNC-13, Q48 = c: a ride that is not `synced` at the destination (never
/// uploaded, queued only, or no remote id) is refused without a request — the
/// ride and its state stay exactly as they were.
#[test]
fn sync13_a_ride_not_synced_at_the_destination_is_refused_without_a_request() {
    // Never uploaded, only locally stored.
    let mut fixture = Fixture::new();
    seed_ride(&mut fixture.log, "ride-1f2a");
    fixture
        .switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .unwrap();
    fixture
        .records
        .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "7f2a", 1)
        .unwrap();
    fixture
        .secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .unwrap();

    let error = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("a ride not synced at intervals has no remote copy");
    match &error {
        AppError::RemoteDeleteUnavailable {
            destination,
            reason,
        } => {
            assert_eq!(destination, "intervals");
            assert_eq!(*reason, "the ride is not synced at this destination");
        }
        other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
    }
    assert_eq!(fixture.remote.call_count(), 0);
    assert!(fixture.stored("ride-1f2a"));
    assert_eq!(fixture.deletion("ride-1f2a"), None);
    assert!(fixture.log.audit_read(None).unwrap().entries.is_empty());

    // Queued only (no remote id yet): the same refusal.
    let mut queued = Fixture::new();
    seed_ride(&mut queued.log, "ride-1f2a");
    let ride = RideId::new("ride-1f2a").unwrap();
    queued
        .log
        .enqueue(&ride, DESTINATION, 1, "fnv1a64:0123456789abcdef")
        .unwrap();
    queued
        .switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .unwrap();
    queued
        .records
        .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "7f2a", 1)
        .unwrap();
    queued
        .secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .unwrap();
    let error = queued
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("a queued ride has no remote id");
    assert!(matches!(error, AppError::RemoteDeleteUnavailable { .. }));
    assert_eq!(queued.remote.call_count(), 0);
    assert!(queued.stored("ride-1f2a"));
    assert_eq!(queued.deletion("ride-1f2a"), None);
    assert_eq!(
        queued
            .log
            .ride_state(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Queued,
        "the queued state stays"
    );
}

/// SYNC-13, Q48 = c: without a usable credential (no record, rejected record,
/// or a keystore entry that is gone) the remote delete makes no request and
/// the ride is untouched.
#[test]
fn sync13_without_a_usable_credential_no_request_is_made() {
    // No credential record at all.
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);
    fixture.records = InMemorySyncCredentials::new();
    fixture.secrets = InMemorySecrets::new();
    let error = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("no credential: no request");
    match &error {
        AppError::RemoteDeleteUnavailable { reason, .. } => {
            assert_eq!(*reason, "no credential is saved");
        }
        other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
    }
    assert_eq!(fixture.remote.call_count(), 0);
    assert_eq!(fixture.deletion("ride-1f2a"), None);

    // A rejected credential record.
    let mut rejected = Fixture::synced("ride-1f2a", DESTINATION);
    rejected
        .records
        .mark_rejected(DESTINATION)
        .expect("the record can be marked rejected");
    let error = rejected
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("a rejected credential: no request");
    match &error {
        AppError::RemoteDeleteUnavailable { reason, .. } => {
            assert_eq!(*reason, "the saved credential was rejected");
        }
        other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
    }
    assert_eq!(rejected.remote.call_count(), 0);
    assert_eq!(rejected.deletion("ride-1f2a"), None);

    // The record is saved, the keystore holds no key for it.
    let mut missing_key = Fixture::synced("ride-1f2a", DESTINATION);
    missing_key.secrets = InMemorySecrets::new();
    let error = missing_key
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("no stored key: no request");
    match &error {
        AppError::RemoteDeleteUnavailable { reason, .. } => {
            assert_eq!(*reason, "no credential is saved");
        }
        other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
    }
    assert_eq!(missing_key.remote.call_count(), 0);
    assert_eq!(missing_key.deletion("ride-1f2a"), None);
}

/// SYNC-13, Q48 = c: with `ride upload` off the remote delete makes no third-
/// party call (SYNC-16: no request by default) and the ride stays.
#[test]
fn sync13_with_ride_upload_off_no_remote_call_is_made() {
    let mut fixture = Fixture::new();
    seed_ride(&mut fixture.log, "ride-1f2a");
    let ride = RideId::new("ride-1f2a").unwrap();
    fixture
        .log
        .record_uploaded(&ride, DESTINATION, REMOTE_ID, 1)
        .unwrap();
    fixture
        .records
        .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "7f2a", 1)
        .unwrap();
    fixture
        .secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .unwrap();
    // The `ride upload` switch is left off.

    let error = fixture
        .delete("ride-1f2a", true, &["intervals"])
        .expect_err("ride upload off: no request");
    match &error {
        AppError::RemoteDeleteUnavailable { reason, .. } => {
            assert_eq!(*reason, "ride upload is off");
        }
        other => panic!("expected RemoteDeleteUnavailable, got {other:?}"),
    }
    assert_eq!(fixture.remote.call_count(), 0);
    assert!(fixture.stored("ride-1f2a"));
    assert_eq!(fixture.deletion("ride-1f2a"), None);
}

/// SYNC-13, Q48 = c: an unconfirmed delete never calls the remote port and
/// writes nothing — the confirmation gate comes first.
#[test]
fn sync13_an_unconfirmed_delete_never_calls_the_remote() {
    let mut fixture = Fixture::synced("ride-1f2a", DESTINATION);

    let error = fixture
        .delete("ride-1f2a", false, &["intervals"])
        .expect_err("the unconfirmed delete is refused");
    assert!(matches!(error, AppError::DeleteRefused { .. }));
    assert_eq!(fixture.remote.call_count(), 0);
    assert!(fixture.stored("ride-1f2a"));
    assert_eq!(fixture.deletion("ride-1f2a"), None);
    assert!(fixture.log.audit_read(None).unwrap().entries.is_empty());
}

/// SYNC-13, Q48 = c: the request names the destination once even if the word
/// is repeated, and a synced Strava ride can still be deleted locally with the
/// default path (no remote call) — there is no Strava remote path at all.
#[test]
fn sync13_a_strava_synced_ride_deletes_locally_and_a_repeated_word_calls_once() {
    let mut strava = Fixture::synced("ride-1f2a", SyncDestination::Strava);
    let outcome = strava
        .delete("ride-1f2a", true, &[])
        .expect("the local delete works for a Strava-synced ride");
    assert_eq!(strava.remote.call_count(), 0);
    assert!(outcome.remote.is_empty());
    assert!(!strava.stored("ride-1f2a"));
    assert!(strava.deletion("ride-1f2a").is_some());

    let mut repeated = Fixture::synced("ride-1f2a", DESTINATION);
    let outcome = repeated
        .delete("ride-1f2a", true, &["intervals", "intervals"])
        .expect("a repeated word is one request");
    assert_eq!(repeated.remote.call_count(), 1, "one call per destination");
    assert_eq!(outcome.remote.len(), 1);
    assert_eq!(repeated.log.audit_read(None).unwrap().entries.len(), 1);
}
