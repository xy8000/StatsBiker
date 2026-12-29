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
    credential_reference, credential_state, credential_state_for, enqueue_if_enabled,
    mark_rejected, run_due, set_credential, set_credential_for, sync_disconnect,
    sync_disconnect_for, sync_status,
};
use sb_domain::ride_export;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, ExportFormat, InterventionKind, Metric, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource,
    SyncCredentialState, SyncState, Watt, projected_ride_sync_word,
};
use sb_ports::{
    HistoryPort, HistoryRange, HistorySort, KeystoreAvailability, PortError, RideHistoryQuery,
    RideLogPort, Secret, SecretPort, SyncCredentialRecord, SyncCredentialsPort, SyncDestination,
    SyncQueuePort, SyncSwitchKind, SyncSwitchesPort, UploadOutcome,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRideFile, FakeUpload, InMemoryClusterReplication,
    InMemoryClusterTrust, InMemoryLog, InMemorySecrets, InMemorySyncCredentials, InMemorySyncQueue,
    InMemorySyncSwitches,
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
        enqueue_if_enabled(
            DESTINATION,
            &log,
            &switches,
            &mut queue,
            ride.as_str(),
            enqueue_ms
        )
        .unwrap(),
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
            destination: DESTINATION,
            switches: &switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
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
            destination: DESTINATION,
            switches: &switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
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
            destination: DESTINATION,
            switches: &switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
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
fn sync_disconnect_deletes_the_key_clears_the_record_turns_all_four_switches_off_and_keeps_the_queue_and_every_ride()
 {
    let mut log = InMemoryLog::default();
    let mut switches = InMemorySyncSwitches::new();
    let mut queue = InMemorySyncQueue::new();
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    let file = FakeRideFile::new();
    let upload = FakeUpload::new();

    let ride = seed_free_ride(&mut log, "ride-1797444000000", START_MS, 200);
    for kind in SyncSwitchKind::ALL {
        switches
            .set_sync_switch(DESTINATION, kind, true)
            .expect("all four switches on");
    }
    let enqueue_ms = 1_797_444_010_000;
    assert!(
        enqueue_if_enabled(
            DESTINATION,
            &log,
            &switches,
            &mut queue,
            ride.as_str(),
            enqueue_ms
        )
        .expect("the ride is queued")
    );
    let saved = set_credential(&mut secrets, &mut records, &Secret::new(DUMMY_KEY), 1_100)
        .expect("save the key");
    assert_eq!(saved.state, SyncCredentialState::Saved);
    assert_eq!(
        secrets.references(),
        vec![CREDENTIAL_REFERENCE.to_string()],
        "the key is in the keystore under the one reference"
    );

    // Snapshot what must survive the disconnect: the queue row, the ride and
    // every audit row.
    let row_before = queue
        .queue_row(&ride, DESTINATION)
        .expect("the queue row reads")
        .expect("the ride is queued");
    let audit_before = queue.audit_read(None).expect("the audit log reads");
    assert!(!audit_before.entries.is_empty());
    let ride_before = log.read_record(&ride).expect("the ride reads");
    assert!(ride_before.is_some());

    let view = sync_disconnect(&mut secrets, &mut records, &mut switches).expect("disconnect");
    assert_eq!(view, CredentialView::none());
    assert!(
        secrets.references().is_empty(),
        "the key is gone from the keystore double"
    );
    assert!(
        secrets
            .read(CREDENTIAL_REFERENCE)
            .expect("the keystore answers")
            .is_none()
    );
    assert_eq!(
        records
            .credential_record(DESTINATION)
            .expect("the record port answers"),
        None,
        "the credential record is cleared"
    );
    assert_eq!(
        credential_state(&records, &secrets).expect("the state reads"),
        CredentialView::none()
    );
    for kind in SyncSwitchKind::ALL {
        assert!(
            !switches
                .sync_switches(DESTINATION)
                .expect("the switches read")
                .is_on(kind),
            "switch {kind:?} is off"
        );
    }

    // The queue row, its state row, every audit row and every ride stay.
    assert_eq!(
        queue.queue_row(&ride, DESTINATION).expect("reads"),
        Some(row_before.clone())
    );
    let state_row = queue
        .ride_state(&ride, DESTINATION)
        .expect("the state reads")
        .expect("the state row stays");
    assert_eq!(state_row.state, SyncState::Queued);
    assert_eq!(
        queue.audit_read(None).expect("the audit log reads"),
        audit_before,
        "no audit row is deleted"
    );
    assert_eq!(log.read_record(&ride).expect("the ride reads"), ride_before);
    let rides = log
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .expect("the history lists");
    assert_eq!(rides.len(), 1, "no ride is deleted");

    // The status view reads the credential `none`, all four switches off and
    // the queue row still listed.
    let status = sync_status(sb_app::SyncStatusPorts {
        switches: &switches,
        queue: &queue,
        records: &records,
        secrets: &secrets,
        log: &log,
        links: &InMemoryClusterReplication::new(),
        trust: &InMemoryClusterTrust::new(),
    })
    .expect("status reads");
    assert_eq!(status.credential.state, SyncCredentialState::None);
    assert_eq!(status.credential.last_four, None);
    for kind in SyncSwitchKind::ALL {
        assert!(!status.switches.is_on(kind));
    }
    assert_eq!(status.queued_count, 1);
    assert_eq!(status.queue.len(), 1);
    assert_eq!(status.queue[0].ride_id, ride.as_str());

    // A due run after the disconnect makes zero requests (switch off and
    // credential none) and the ride projects `localOnly`.
    let mut credential = RunCredential::new(status.credential.state);
    let due_ms = 1_797_444_020_000;
    let report = run_due(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut queue,
            secrets: &secrets,
            log: &log,
            history: &log,
            file: &file,
            upload: &upload,
        },
        &mut credential,
        due_ms,
    )
    .expect("the due run answers");
    assert_eq!(report.attempted, 0);
    assert_eq!(upload.call_count(), 0, "zero requests while disconnected");
    assert_eq!(
        projected_ride_sync_word(
            status.switches.is_on(SyncSwitchKind::RideUpload),
            Some(SyncState::Queued)
        )
        .word(),
        "localOnly"
    );

    // Reconnect: switch ride upload back on and set the key again; the pending
    // ride uploads with its original timestamp and the same `external_id`.
    switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .expect("ride upload on again");
    let resaved = set_credential(
        &mut secrets,
        &mut records,
        &Secret::new(ROTATED_KEY),
        1_797_444_030_000,
    )
    .expect("the key saves again");
    assert_eq!(resaved.state, SyncCredentialState::Saved);
    let pending = queue
        .queue_row(&ride, DESTINATION)
        .expect("reads")
        .expect("the pending row is still there");
    assert_eq!(
        pending.queued_at_ms, row_before.queued_at_ms,
        "the pending row keeps its original timestamp"
    );
    let mut credential = RunCredential::new(resaved.state);
    let run_ms = 1_797_444_040_000;
    let synced = run_due(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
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
    .expect("the reconnect run answers");
    assert_eq!(synced.attempted, 1);
    assert_eq!(synced.synced, 1);
    assert_eq!(upload.call_count(), 1);
    let requests = upload.requests();
    assert_eq!(requests[0].api_key.expose(), ROTATED_KEY);
    assert_eq!(
        requests[0].external_id,
        format!("statsbiker:{}", ride.as_str())
    );
    let state_after = queue
        .ride_state(&ride, DESTINATION)
        .expect("the state reads")
        .expect("the state row reads");
    assert_eq!(state_after.state, SyncState::Synced);
    assert_eq!(state_after.uploaded_at_epoch_ms, Some(run_ms));

    // The key appears in no audit row and in no DTO.
    for entry in queue.audit_read(None).expect("the audit log reads").entries {
        let text = format!("{entry:?}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains(ROTATED_KEY), "{text}");
    }
    let debug = format!("{status:?}");
    assert!(!debug.contains(DUMMY_KEY), "{debug}");
    assert!(!debug.contains(ROTATED_KEY), "{debug}");
}

#[test]
fn sync_disconnect_without_a_keystore_still_clears_the_record_and_the_switches_and_a_refused_delete_changes_nothing()
 {
    let mut secrets = InMemorySecrets::unavailable();
    let mut records = InMemorySyncCredentials::new();
    let mut switches = InMemorySyncSwitches::new();
    records
        .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "7f2a", 1_000)
        .expect("a restored record");
    for kind in SyncSwitchKind::ALL {
        switches
            .set_sync_switch(DESTINATION, kind, true)
            .expect("switches on");
    }
    let view = sync_disconnect(&mut secrets, &mut records, &mut switches)
        .expect("no keystore: nothing to delete, the local half still clears");
    assert_eq!(view, CredentialView::none());
    assert_eq!(records.credential_record(DESTINATION).expect("reads"), None);
    assert_eq!(
        switches.sync_switches(DESTINATION).expect("reads"),
        sb_ports::SyncSwitches::ALL_OFF
    );

    // An available keystore that refuses the delete aborts before any change.
    struct RefusingSecrets;
    impl SecretPort for RefusingSecrets {
        fn availability(&self) -> KeystoreAvailability {
            KeystoreAvailability::Available
        }
        fn store(&mut self, _reference: &str, _secret: &Secret) -> Result<(), PortError> {
            Ok(())
        }
        fn read(&self, _reference: &str) -> Result<Option<Secret>, PortError> {
            Ok(None)
        }
        fn delete(&mut self, _reference: &str) -> Result<(), PortError> {
            Err(PortError::Store(
                "the keystore refused the delete".to_string(),
            ))
        }
    }
    let mut refusing = RefusingSecrets;
    records
        .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "7f2a", 1_000)
        .expect("a saved record");
    let error = sync_disconnect(&mut refusing, &mut records, &mut switches)
        .expect_err("a refused delete aborts the disconnect");
    assert!(
        matches!(error, AppError::Port(PortError::Store(_))),
        "{error:?}"
    );
    assert!(
        records
            .credential_record(DESTINATION)
            .expect("reads")
            .is_some(),
        "the record stays when the key could not be deleted"
    );
}

#[test]
fn per_destination_credentials_and_disconnect_touch_only_their_own_destination() {
    let mut secrets = InMemorySecrets::new();
    let mut records = InMemorySyncCredentials::new();
    let mut switches = InMemorySyncSwitches::new();
    let keys = [
        (SyncDestination::Intervals, "intervals-key-1111"),
        (SyncDestination::Strava, "strava-token-2222"),
        (SyncDestination::Garmin, "garmin-key-3333"),
    ];
    for (destination, key) in keys {
        let view = set_credential_for(
            destination,
            &mut secrets,
            &mut records,
            &Secret::new(key),
            1_000,
        )
        .expect("the key saves for its destination");
        assert_eq!(view.state, SyncCredentialState::Saved);
        assert_eq!(view.last_four.as_deref(), Some(&key[key.len() - 4..]));
        for kind in SyncSwitchKind::ALL {
            switches
                .set_sync_switch(destination, kind, true)
                .expect("the destination's switches turn on");
        }
    }
    for (destination, _) in keys {
        assert_eq!(
            credential_state_for(destination, &records, &secrets)
                .expect("the credential reads")
                .state,
            SyncCredentialState::Saved
        );
        assert!(
            secrets
                .read(&credential_reference(destination))
                .expect("the keystore reads")
                .is_some(),
            "each destination has its own keystore entry"
        );
    }

    // Disconnect Strava only: its key, record and switches clear; Intervals
    // and Garmin keep their keys, records and switches.
    let view = sync_disconnect_for(
        SyncDestination::Strava,
        &mut secrets,
        &mut records,
        &mut switches,
    )
    .expect("disconnect answers");
    assert_eq!(view, CredentialView::none());
    assert_eq!(
        credential_state_for(SyncDestination::Strava, &records, &secrets)
            .expect("the credential reads"),
        CredentialView::none()
    );
    assert!(
        secrets
            .read(&credential_reference(SyncDestination::Strava))
            .expect("the keystore reads")
            .is_none(),
        "only Strava's keystore entry is deleted"
    );
    for kind in SyncSwitchKind::ALL {
        assert!(
            !switches
                .sync_switches(SyncDestination::Strava)
                .expect("the switches read")
                .is_on(kind),
            "Strava switch {kind:?} is off"
        );
    }
    for other in [SyncDestination::Intervals, SyncDestination::Garmin] {
        let view = credential_state_for(other, &records, &secrets).expect("the credential reads");
        assert_eq!(view.state, SyncCredentialState::Saved);
        assert!(
            secrets
                .read(&credential_reference(other))
                .expect("the keystore reads")
                .is_some(),
            "the other destination's key stays"
        );
        for kind in SyncSwitchKind::ALL {
            assert!(
                switches
                    .sync_switches(other)
                    .expect("the switches read")
                    .is_on(kind),
                "the other destination's switch {kind:?} stays on"
            );
        }
    }
}

#[test]
fn the_reference_rule_is_the_one_crate_constant() {
    assert_eq!(credential_reference(DESTINATION), CREDENTIAL_REFERENCE);
    assert_eq!(
        credential_reference(DESTINATION),
        "statsbiker.sync.intervals"
    );
}
