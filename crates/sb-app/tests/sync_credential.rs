//! BE-61 — the credential record and rotation (SYNC-09, D-V4-12, Q41 = a,
//! Q42 = a): saved → `state: saved` with the last four characters, the key in
//! the keystore under `statsbiker.sync.intervals` and never in the record, a
//! key shorter than four characters refused, the unavailable keystore refused
//! with nothing written, `mark_rejected` persists the rejected word and the
//! next run stops, and replacing the key keeps the queue so the queued ride
//! uploads with the new key and the same `external_id`.
//!
//! The doubles are the testkit's: `InMemorySecrets`, `InMemorySyncCredentials`,
//! `InMemorySyncSwitches`, `InMemorySyncQueue`, `InMemoryLog`, `FakeRideFile`
//! and `FakeUpload` — no network, no adapter, no wall clock.

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, CredentialView, RunCredential, RunStop, SyncRunPorts,
    credential_reference, credential_state, enqueue_if_enabled, mark_rejected, run_due,
    set_credential,
};
use sb_domain::ride_export;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, ExportFormat, InterventionKind, Metric, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource,
    SyncCredentialState, SyncState, Watt,
};
use sb_ports::{
    KeystoreAvailability, PortError, RideLogPort, Secret, SecretPort, SyncCredentialRecord,
    SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
    UploadOutcome,
};
use sb_testkit::{
    FakeRideFile, FakeUpload, InMemoryLog, InMemorySecrets, InMemorySyncCredentials,
    InMemorySyncQueue, InMemorySyncSwitches,
};

const START_MS: u64 = 1_797_444_000_000;
const DUMMY_KEY: &str = "test-key-not-real";
const ROTATED_KEY: &str = "test-key-rotated-9f3c";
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

/// A finalised free ride starting at `start_ms`.
fn seed_free_ride(log: &mut InMemoryLog, id: &str, start_ms: u64, power_w: u16) -> RideId {
    let ride = RideId::new(id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        start_ms,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![device()])
    .with_free_ride();
    log.open_ride(&header).unwrap();
    log.append(&ride, &[sample(1, 0, power_w), sample(2, 1_000, power_w)])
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
    ride
}

fn auth_rejected_answer() -> UploadOutcome {
    UploadOutcome::AuthRejected
}

#[test]
fn a_fresh_record_reads_none_and_saving_stores_the_reference_and_last_four_in_the_keystore_not_the_record()
 {
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();

    // A fresh store reads no credential (`state: none`, no last four).
    assert_eq!(
        credential_state(&records, &secrets).unwrap(),
        CredentialView::none()
    );
    let fresh = credential_state(&records, &secrets).unwrap();
    assert_eq!(fresh.state, SyncCredentialState::None);
    assert_eq!(fresh.last_four, None);
    assert!(!fresh.saved());

    let now_ms = 1_797_444_010_000;
    let view = set_credential(&mut secrets, &mut records, &Secret::new(DUMMY_KEY), now_ms)
        .expect("save the key");
    assert_eq!(
        view,
        CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("real".to_string()),
        },
        "lastFour is the last four characters of the dummy key"
    );
    assert!(view.saved());
    assert_eq!(credential_state(&records, &secrets).unwrap(), view);

    // The key is in the keystore under `statsbiker.sync.intervals` and the
    // record holds the reference plus the last four only.
    assert_eq!(secrets.references(), vec![CREDENTIAL_REFERENCE.to_string()]);
    let stored = secrets
        .read(CREDENTIAL_REFERENCE)
        .unwrap()
        .expect("the key is stored under the reference");
    assert_eq!(stored.expose(), DUMMY_KEY);
    let record = records.credential_record(DESTINATION).unwrap().unwrap();
    assert_eq!(
        record,
        SyncCredentialRecord {
            destination: DESTINATION,
            secret_ref: CREDENTIAL_REFERENCE.to_string(),
            last_four: "real".to_string(),
            saved_at_ms: now_ms,
            state: SyncCredentialState::Saved,
        }
    );
    let debug = format!("{record:?}");
    assert!(debug.contains(CREDENTIAL_REFERENCE), "{debug}");
    assert!(
        !debug.contains(DUMMY_KEY),
        "the record never carries the key: {debug}"
    );

    // Rotation is the same call: the keystore entry is replaced under the same
    // reference, the record is overwritten with the new last four and instant.
    let rotated = set_credential(
        &mut secrets,
        &mut records,
        &Secret::new(ROTATED_KEY),
        1_797_444_020_000,
    )
    .expect("replace the key");
    assert_eq!(
        rotated,
        CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("9f3c".to_string()),
        }
    );
    assert_eq!(secrets.references(), vec![CREDENTIAL_REFERENCE.to_string()]);
    assert_eq!(
        secrets
            .read(CREDENTIAL_REFERENCE)
            .unwrap()
            .unwrap()
            .expose(),
        ROTATED_KEY
    );
    let record = records.credential_record(DESTINATION).unwrap().unwrap();
    assert_eq!(record.last_four, "9f3c");
    assert_eq!(record.saved_at_ms, 1_797_444_020_000);
    assert_eq!(record.state, SyncCredentialState::Saved);
}

#[test]
fn an_unavailable_keystore_refuses_the_save_and_nothing_is_written() {
    let mut secrets = InMemorySecrets::unavailable();
    let mut records = InMemorySyncCredentials::new();
    assert_eq!(secrets.availability(), KeystoreAvailability::Unavailable);

    let err = set_credential(
        &mut secrets,
        &mut records,
        &Secret::new(DUMMY_KEY),
        1_797_444_010_000,
    )
    .expect_err("no keystore: the key is not saved (Q41 = a)");
    assert!(
        matches!(err, AppError::Port(PortError::SecretUnavailable)),
        "got {err:?}"
    );
    assert!(!err.is_retryable(), "the refusal is non-retryable");
    assert!(!err.to_string().contains(DUMMY_KEY), "{err}");
    assert!(
        secrets.references().is_empty(),
        "the keystore holds nothing"
    );
    assert_eq!(records.credential_record(DESTINATION).unwrap(), None);
    assert_eq!(
        credential_state(&records, &secrets).unwrap(),
        CredentialView::none(),
        "the state stays none"
    );

    // A keystore that disappears after a save reads `none` (the key is asked
    // for again), and returns when the keystore is back.
    let mut secrets = InMemorySecrets::new();
    set_credential(&mut secrets, &mut records, &Secret::new(DUMMY_KEY), 1_000).unwrap();
    secrets.set_available(false);
    assert_eq!(
        credential_state(&records, &secrets).unwrap(),
        CredentialView::none()
    );
    secrets.set_available(true);
    assert_eq!(
        credential_state(&records, &secrets).unwrap().state,
        SyncCredentialState::Saved
    );
}

#[test]
fn a_key_shorter_than_four_characters_is_refused_non_retryably_and_writes_nothing() {
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    for key in ["abc", "äöü", ""] {
        let err = set_credential(&mut secrets, &mut records, &Secret::new(key), 1_000)
            .expect_err("a key shorter than four characters is refused");
        assert!(matches!(err, AppError::ApiKeyTooShort), "{key:?}: {err:?}");
        assert!(!err.is_retryable());
        let text = err.to_string();
        assert!(
            !text.contains("abc") && !text.contains("äöü"),
            "the error never echoes the key: {text}"
        );
    }
    assert!(secrets.references().is_empty());
    assert_eq!(records.credential_record(DESTINATION).unwrap(), None);
    assert_eq!(
        credential_state(&records, &secrets).unwrap(),
        CredentialView::none()
    );

    // Exactly four characters is accepted, and the last four counts
    // characters (not bytes): a non-ASCII key keeps four characters.
    let view = set_credential(
        &mut secrets,
        &mut records,
        &Secret::new("test-key-äöü"),
        1_000,
    )
    .expect("four non-ASCII characters are four characters");
    assert_eq!(view.last_four.as_deref(), Some("-äöü"));
    assert_eq!(
        view.last_four.as_deref().map(|four| four.chars().count()),
        Some(4)
    );

    let four = set_credential(&mut secrets, &mut records, &Secret::new("abcd"), 2_000)
        .expect("a four-character key is saved");
    assert_eq!(four.last_four.as_deref(), Some("abcd"));
}

#[test]
fn a_restored_reference_without_its_keystore_entry_reads_none() {
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    set_credential(&mut secrets, &mut records, &Secret::new(DUMMY_KEY), 1_000).unwrap();
    assert_eq!(
        credential_state(&records, &secrets).unwrap().state,
        SyncCredentialState::Saved
    );

    // The record stays (a copied or restored store) but the key is gone from
    // the keystore: the surface reads `state: none` and asks for the key again.
    secrets.delete(CREDENTIAL_REFERENCE).unwrap();
    assert_eq!(
        credential_state(&records, &secrets).unwrap(),
        CredentialView::none()
    );
    assert!(records.credential_record(DESTINATION).unwrap().is_some());
}

#[test]
fn mark_rejected_persists_the_word_and_replacing_the_key_uploads_the_queued_ride_with_the_new_key()
{
    let mut log = InMemoryLog::default();
    let mut switches = InMemorySyncSwitches::new();
    let mut queue = InMemorySyncQueue::new();
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();

    let ride = seed_free_ride(&mut log, "ride-1797444000000", START_MS, 200);
    let record = log.read_record(&ride).unwrap().expect("stored");
    let model = ride_export(&record);
    switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .unwrap();
    let enqueue_ms = 1_797_444_010_000;
    assert!(
        enqueue_if_enabled(&log, &switches, &mut queue, ride.as_str(), enqueue_ms).unwrap(),
        "the ride is queued"
    );

    // Save the credential: the record is `saved` and the key is in the
    // keystore.
    let saved = set_credential(&mut secrets, &mut records, &Secret::new(DUMMY_KEY), 1_100).unwrap();
    assert_eq!(saved.state, SyncCredentialState::Saved);
    assert_eq!(
        credential_state(&records, &secrets)
            .unwrap()
            .last_four
            .as_deref(),
        Some("real")
    );

    // The destination refuses the key: the run stops with `AuthRejected`, the
    // queue row stays queued, and `mark_rejected` persists the rejected word.
    upload.push_answer(sb_ports::UploadReport {
        outcome: auth_rejected_answer(),
        http_status: Some(401),
        remote_id: None,
        retry_after_s: None,
        error_text: Some("401 Unauthorized: API_KEY:•••• rejected".to_string()),
    });
    let mut credential = RunCredential::new(saved.state);
    let run_ms = 1_797_444_020_000;
    let report = run_due(
        SyncRunPorts {
            switches: &switches,
            queue: &mut queue,
            secrets: &secrets,
            log: &log,
            history: &log,
            file: &file,
            upload: &upload,
        },
        &mut credential,
        run_ms,
    )
    .expect("the due run answers a report");
    assert_eq!(report.stop, Some(RunStop::AuthRejected));
    assert_eq!(report.attempted, 1);
    assert_eq!(report.failed, 1);
    assert_eq!(credential.state, SyncCredentialState::Rejected);
    assert_eq!(upload.call_count(), 1);
    assert_eq!(upload.requests()[0].api_key.expose(), DUMMY_KEY);

    let rejected = mark_rejected(&mut records).expect("persist the rejected word");
    assert_eq!(
        rejected,
        CredentialView {
            state: SyncCredentialState::Rejected,
            last_four: Some("real".to_string()),
        }
    );
    assert_eq!(credential_state(&records, &secrets).unwrap(), rejected);
    let record = records.credential_record(DESTINATION).unwrap().unwrap();
    assert_eq!(record.state, SyncCredentialState::Rejected);
    assert_eq!(record.last_four, "real");
    let row = queue
        .queue_row(&ride, DESTINATION)
        .unwrap()
        .expect("the queue row stays queued after the auth stop");
    assert_eq!(row.state, SyncState::Queued);
    assert_eq!(row.next_attempt_at_ms, None);
    assert_eq!(row.attempts, 1);

    // The next run with the rejected word makes no request.
    let mut rejected_credential = RunCredential::new(rejected.state);
    let stopped = run_due(
        SyncRunPorts {
            switches: &switches,
            queue: &mut queue,
            secrets: &secrets,
            log: &log,
            history: &log,
            file: &file,
            upload: &upload,
        },
        &mut rejected_credential,
        1_797_444_030_000,
    )
    .unwrap();
    assert_eq!(stopped.stop, Some(RunStop::CredentialRejected));
    assert_eq!(stopped.attempted, 0);
    assert_eq!(upload.call_count(), 1, "no request while rejected");

    // Replacing the key is the same `set_credential` call: the record is
    // `saved` again with the new last four, the queue row is still there, and
    // the next run uploads the same ride with the new key and the same
    // `external_id` (SYNC-09, no duplicate).
    let rotated = set_credential(
        &mut secrets,
        &mut records,
        &Secret::new(ROTATED_KEY),
        1_797_444_040_000,
    )
    .unwrap();
    assert_eq!(
        rotated,
        CredentialView {
            state: SyncCredentialState::Saved,
            last_four: Some("9f3c".to_string()),
        }
    );
    assert_eq!(
        secrets
            .read(CREDENTIAL_REFERENCE)
            .unwrap()
            .unwrap()
            .expose(),
        ROTATED_KEY
    );
    let record = records.credential_record(DESTINATION).unwrap().unwrap();
    assert_eq!(record.state, SyncCredentialState::Saved);
    assert_eq!(record.saved_at_ms, 1_797_444_040_000);
    assert_eq!(
        queue.queue_row(&ride, DESTINATION).unwrap().unwrap().state,
        SyncState::Queued,
        "rotation keeps the queue rows"
    );

    let mut replaced = RunCredential::new(rotated.state);
    let run_ms = 1_797_444_050_000;
    let synced = run_due(
        SyncRunPorts {
            switches: &switches,
            queue: &mut queue,
            secrets: &secrets,
            log: &log,
            history: &log,
            file: &file,
            upload: &upload,
        },
        &mut replaced,
        run_ms,
    )
    .unwrap();
    assert_eq!(synced.attempted, 1);
    assert_eq!(synced.synced, 1);
    assert_eq!(synced.stop, None);
    let requests = upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].api_key.expose(), DUMMY_KEY);
    assert_eq!(requests[1].api_key.expose(), ROTATED_KEY);
    assert_eq!(
        requests[0].external_id, requests[1].external_id,
        "the same external_id on every attempt: no duplicate remote activity"
    );
    assert_eq!(requests[1].external_id, "statsbiker:ride-1797444000000");
    assert_eq!(
        requests[1].fit_bytes,
        FakeRideFile::rendered_bytes(&model, ExportFormat::Fit)
    );
    assert_eq!(queue.queue_row(&ride, DESTINATION).unwrap(), None);
    let state = queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.uploaded_at_epoch_ms, Some(run_ms));

    // Every audit row is free of key material.
    for entry in queue.audit_read(None).unwrap().entries {
        assert!(!entry.outcome.contains(DUMMY_KEY));
        if let Some(text) = entry.error_text {
            assert!(!text.contains(DUMMY_KEY), "{text}");
            assert!(!text.contains(ROTATED_KEY), "{text}");
        }
    }

    // The rejected word belongs to a stored record: with no record it is a
    // loud, permanent refusal.
    records.clear_credential_record(DESTINATION).unwrap();
    let err = mark_rejected(&mut records).expect_err("no record to reject");
    assert!(
        matches!(err, AppError::Port(PortError::Store(_))),
        "{err:?}"
    );
    assert!(!err.is_retryable());
}

#[test]
fn the_reference_rule_is_the_one_crate_constant() {
    assert_eq!(credential_reference(DESTINATION), CREDENTIAL_REFERENCE);
    assert_eq!(
        credential_reference(DESTINATION),
        "statsbiker.sync.intervals"
    );
}
