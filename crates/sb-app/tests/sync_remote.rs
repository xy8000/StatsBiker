//! BE-65 — the remote check and the conflict record (SYNC-05, D-V4-9,
//! D-V4-11, Q51 = a).
//!
//! Every test drives `sb_app::check_remote` / `sb_app::check_remote_rides` over
//! the testkit doubles — `InMemoryLog` (ride log, history), `InMemorySyncQueue`
//! (queue, state, conflict record, audit log), `InMemorySyncSwitches`,
//! `InMemorySecrets` and `FakeRemoteActivity` — no network, no adapter, no wall
//! clock. The local record is compared before and after every check: the
//! remote check never rewrites it (ADR-0004, SYNC-05).

use sb_app::{
    CREDENTIAL_REFERENCE, RemoteCheckOutcome, RemoteCheckPorts, RemoteCheckSkip, RunCredential,
    check_remote, check_remote_rides,
};
use sb_domain::{
    AUDIT_EVENT_CONFLICT, ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric,
    Millis, RemoteActivity, RideDevice, RideHeader, RideId, RideIntervention, RidePlanSnapshot,
    Sample, SourceId, StartModeSource, SyncConflictField, SyncConflictReason, SyncCredentialState,
    SyncState, Watt, build_plan, ride_export, starter_templates,
};
use sb_ports::{
    PortError, RideLogPort, Secret, SecretPort, SyncDestination, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_testkit::{
    FakeRemoteActivity, InMemoryLog, InMemorySecrets, InMemorySyncQueue, InMemorySyncSwitches,
};

const START_MS: u64 = 1_797_444_000_000;
const NOW_MS: i64 = 1_797_953_405_000;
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

fn header(ride: &RideId) -> RideHeader {
    RideHeader::at_start(
        ride.clone(),
        START_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![device()])
}

fn end_and_finalise(log: &mut InMemoryLog, ride: &RideId, at_ms: i64) {
    log.append_intervention(
        ride,
        &RideIntervention::new(
            Millis::from_millis(at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(ride).unwrap();
}

/// A finalised planned ride executing the Sweet Spot starter template; its
/// activity name is the plan's workout name.
fn seed_planned(log: &mut InMemoryLog, id: &str) -> (RideId, String) {
    let ride = RideId::new(id).unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let name = snapshot.workout_name.clone();
    let planned = header(&ride).with_plan_checksum(plan.checksum());
    log.open_planned_ride(&planned, &snapshot).unwrap();
    log.append(&ride, &[sample(1, 0, 200), sample(2, 1_000, 210)])
        .unwrap();
    end_and_finalise(log, &ride, 2_000);
    (ride, name)
}

/// A finalised free ride (`free_ride = true`, no plan): activity name
/// `Free ride`, start `START_MS`, duration 2 s.
fn seed_free(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
    log.open_ride(&header(&ride).with_free_ride()).unwrap();
    log.append(&ride, &[sample(1, 0, 200), sample(2, 1_000, 205)])
        .unwrap();
    end_and_finalise(log, &ride, 2_000);
    ride
}

/// The doubles and the recorded calls, one harness per test.
struct Harness {
    log: InMemoryLog,
    switches: InMemorySyncSwitches,
    queue: InMemorySyncQueue,
    secrets: InMemorySecrets,
    remote: FakeRemoteActivity,
}

impl Harness {
    fn new() -> Self {
        let mut switches = InMemorySyncSwitches::new();
        switches
            .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
            .unwrap();
        let mut secrets = InMemorySecrets::new();
        secrets
            .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
            .unwrap();
        Self {
            log: InMemoryLog::default(),
            switches,
            queue: InMemorySyncQueue::new(),
            secrets,
            remote: FakeRemoteActivity::new(),
        }
    }

    fn credential(&self) -> RunCredential {
        RunCredential::saved()
    }

    /// Put a ride into the store and the queue as `synced` with `remote_id`.
    fn mark_synced(&mut self, ride: &RideId, remote_id: &str) {
        self.queue
            .enqueue(ride, DESTINATION, START_MS as i64, "h")
            .unwrap();
        self.queue
            .record_uploaded(ride, DESTINATION, remote_id, START_MS as i64 + 500)
            .unwrap();
    }

    fn audit_len(&self) -> usize {
        self.queue.audit_read(None).unwrap().entries.len()
    }

    fn check(&mut self, ride: &RideId, now_ms: i64) -> RemoteCheckOutcome {
        let credential = self.credential();
        let ports = RemoteCheckPorts {
            switches: &self.switches,
            queue: &mut self.queue,
            secrets: &self.secrets,
            log: &self.log,
            remote: &self.remote,
        };
        check_remote(ports, &credential, ride.as_str(), now_ms).expect("the check answers")
    }
}

fn unchanged(_activity_id: &str, name: &str, start_ms: u64, duration_ms: i64) -> RemoteActivity {
    RemoteActivity {
        exists: true,
        name: Some(name.to_string()),
        start_epoch_ms: Some(i64::try_from(start_ms).unwrap()),
        duration_ms: Some(duration_ms),
    }
}

#[test]
fn an_unchanged_remote_copy_leaves_the_ride_synced_and_writes_nothing() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-unchanged");
    h.mark_synced(&ride, "i55751783");
    h.remote
        .push_activity(unchanged("i55751783", "Free ride", START_MS, 2_000));
    let record_before = h.log.read_record(&ride).unwrap();
    let state_before = h.queue.ride_state(&ride, DESTINATION).unwrap();
    let audit_before = h.audit_len();

    let outcome = h.check(&ride, NOW_MS);

    assert_eq!(outcome, RemoteCheckOutcome::Unchanged);
    assert_eq!(h.remote.call_count(), 1, "one read of the remote copy");
    let request = h.remote.last_request().expect("the read is recorded");
    assert_eq!(request.destination, DESTINATION);
    assert_eq!(request.remote_id, "i55751783");
    assert_eq!(request.api_key.expose(), DUMMY_KEY);
    assert_eq!(
        h.queue.ride_state(&ride, DESTINATION).unwrap(),
        state_before,
        "the state row is untouched"
    );
    assert_eq!(h.queue.conflict(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.audit_len(), audit_before, "no audit row is written");
    assert_eq!(
        h.log.read_record(&ride).unwrap(),
        record_before,
        "the local record is untouched"
    );
}

#[test]
fn a_differing_name_start_and_duration_record_remote_edited_with_the_fields() {
    let mut h = Harness::new();
    let (ride, workout_name) = seed_planned(&mut h.log, "ride-edited");
    h.mark_synced(&ride, "i55751784");
    let local_start = i64::try_from(START_MS).unwrap();
    h.remote.push_activity(RemoteActivity {
        exists: true,
        name: Some("Sweet Spot (edited)".to_string()),
        start_epoch_ms: Some(local_start + 90_000),
        duration_ms: Some(2_000 + 120_000),
    });
    let record_before = h.log.read_record(&ride).unwrap();
    let export_before = ride_export(record_before.as_ref().expect("the stored record"));

    let outcome = h.check(&ride, NOW_MS);

    let expected_fields = vec![
        SyncConflictField {
            field: "name".to_string(),
            local_value: workout_name.clone(),
            remote_value: "Sweet Spot (edited)".to_string(),
        },
        SyncConflictField {
            field: "startTime".to_string(),
            local_value: "2026-12-16T18:00:00Z".to_string(),
            remote_value: "2026-12-16T18:01:30Z".to_string(),
        },
        SyncConflictField {
            field: "duration".to_string(),
            local_value: "00:00:02".to_string(),
            remote_value: "00:02:02".to_string(),
        },
    ];
    assert_eq!(
        outcome,
        RemoteCheckOutcome::Conflict {
            reason: SyncConflictReason::RemoteEdited,
            fields: expected_fields.clone(),
        }
    );

    // The state row is `conflict`, the remote id and upload instant stay, and
    // the queue row is gone (a conflicted ride is not attempted).
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Conflict);
    assert_eq!(state.remote_id.as_deref(), Some("i55751784"));
    assert!(!state.remote_missing);
    assert_eq!(
        state.uploaded_at_epoch_ms,
        Some(i64::try_from(START_MS).unwrap() + 500)
    );
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);

    // The conflict record carries the differing fields in order and is open.
    let conflict = h
        .queue
        .conflict(&ride, DESTINATION)
        .unwrap()
        .expect("the conflict record is written");
    assert_eq!(conflict.reason, SyncConflictReason::RemoteEdited);
    assert_eq!(conflict.fields, expected_fields);
    assert_eq!(conflict.detected_at_ms, NOW_MS);
    assert_eq!(conflict.resolved_at_ms, None);
    assert_eq!(conflict.resolution, None);
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 1);

    // One audit row: category rideUpload, event conflict, outcome the reason
    // word, the read's HTTP status, actor automatic — never the key.
    let log = h.queue.audit_read(Some(&ride)).unwrap();
    assert_eq!(log.entries.len(), 1);
    let entry = &log.entries[0];
    assert_eq!(entry.ride_id.as_ref(), Some(&ride));
    assert_eq!(entry.at_ms, NOW_MS);
    assert_eq!(entry.destination, DESTINATION);
    assert_eq!(entry.category, "rideUpload");
    assert_eq!(entry.event, AUDIT_EVENT_CONFLICT);
    assert_eq!(entry.outcome, "remoteEdited");
    assert_eq!(entry.http_status, Some(200));
    assert_eq!(entry.error_text, None);
    assert_eq!(entry.actor.word(), "automatic");
    assert!(!format!("{entry:?}").contains(DUMMY_KEY));

    // The local record and its export are byte-identical: never an overwrite.
    let record_after = h.log.read_record(&ride).unwrap();
    assert_eq!(record_after, record_before);
    assert_eq!(ride_export(&record_after.unwrap()), export_before);
}

#[test]
fn a_404_remote_copy_records_remote_missing_with_no_fields() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-gone");
    h.mark_synced(&ride, "i55751785");
    h.remote.push_activity(RemoteActivity {
        exists: false,
        name: None,
        start_epoch_ms: None,
        duration_ms: None,
    });
    let record_before = h.log.read_record(&ride).unwrap();

    let outcome = h.check(&ride, NOW_MS);

    assert_eq!(
        outcome,
        RemoteCheckOutcome::Conflict {
            reason: SyncConflictReason::RemoteMissing,
            fields: Vec::new(),
        }
    );
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Conflict);
    assert!(state.remote_missing, "the remoteMissing flag is set");
    let conflict = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(conflict.reason, SyncConflictReason::RemoteMissing);
    assert!(conflict.fields.is_empty());
    assert_eq!(conflict.detected_at_ms, NOW_MS);
    let log = h.queue.audit_read(Some(&ride)).unwrap();
    assert_eq!(log.entries.len(), 1);
    assert_eq!(log.entries[0].event, AUDIT_EVENT_CONFLICT);
    assert_eq!(log.entries[0].outcome, "remoteMissing");
    assert_eq!(log.entries[0].http_status, Some(404));
    assert_eq!(log.entries[0].actor, sb_ports::SyncActor::Automatic);
    assert_eq!(h.log.read_record(&ride).unwrap(), record_before);
}

#[test]
fn a_second_check_on_a_recorded_conflict_makes_no_request_and_writes_nothing() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-once");
    h.mark_synced(&ride, "i55751786");
    h.remote
        .push_activity(unchanged("i55751786", "Renamed", START_MS, 2_000));
    assert!(matches!(
        h.check(&ride, NOW_MS),
        RemoteCheckOutcome::Conflict { .. }
    ));
    let conflict = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(conflict.fields.len(), 1);
    let audit_len = h.audit_len();

    // A second check — with the remote still edited, still missing, or back to
    // unchanged — records nothing: the conflict row and its fields are written
    // once per detection.
    h.remote
        .push_activity(unchanged("i55751786", "Renamed again", START_MS, 2_000));
    let again = h.check(&ride, NOW_MS + 3_600_000);
    assert_eq!(
        again,
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::AlreadyRecorded)
    );
    h.remote
        .push_activity(unchanged("i55751786", "Free ride", START_MS, 2_000));
    assert_eq!(
        h.check(&ride, NOW_MS + 7_200_000),
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::AlreadyRecorded)
    );

    assert_eq!(h.remote.call_count(), 1, "no request after the conflict");
    assert_eq!(h.audit_len(), audit_len, "no second audit row");
    assert_eq!(
        h.queue.conflict(&ride, DESTINATION).unwrap().unwrap(),
        conflict,
        "the conflict record is unchanged"
    );
}

#[test]
fn a_ride_that_is_not_synced_is_skipped_before_any_request() {
    let mut h = Harness::new();
    let queued = seed_free(&mut h.log, "ride-queued");
    h.queue
        .enqueue(&queued, DESTINATION, START_MS as i64, "h")
        .unwrap();
    let audit_len = h.audit_len();

    assert_eq!(
        h.check(&queued, NOW_MS),
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::NotSynced),
        "a queued ride has no remote copy to compare"
    );
    let unknown = RideId::new("ride-never-heard-of").unwrap();
    assert_eq!(
        h.check(&unknown, NOW_MS),
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::NotSynced),
        "a ride with no sync state was never uploaded"
    );
    assert_eq!(h.remote.call_count(), 0);
    assert_eq!(h.audit_len(), audit_len);
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);
}

#[test]
fn the_switch_or_credential_prelude_stops_the_check_before_any_request() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-gated");
    h.mark_synced(&ride, "i55751787");
    h.remote
        .push_activity(unchanged("i55751787", "Renamed", START_MS, 2_000));

    // `ride upload` off: no request, nothing written (Q51 = a, SYNC-16).
    h.switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, false)
        .unwrap();
    assert_eq!(
        h.check(&ride, NOW_MS),
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::Stopped(sb_app::RunStop::SwitchOff))
    );
    h.switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .unwrap();

    // No credential, a rejected credential, a missing key and an unavailable
    // keystore each stop before the read.
    let cases = [
        (
            RunCredential::none(),
            sb_app::RunStop::NoCredential,
            "present",
        ),
        (
            RunCredential::rejected(),
            sb_app::RunStop::CredentialRejected,
            "present",
        ),
        (
            RunCredential::saved(),
            sb_app::RunStop::NoCredential,
            "missing",
        ),
        (
            RunCredential::saved(),
            sb_app::RunStop::KeystoreUnavailable,
            "unavailable",
        ),
    ];
    for (credential, expected_stop, key_state) in cases {
        let mut secrets = if key_state == "unavailable" {
            InMemorySecrets::unavailable()
        } else {
            InMemorySecrets::new()
        };
        if key_state == "present" {
            secrets
                .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
                .unwrap();
        }
        let ports = RemoteCheckPorts {
            switches: &h.switches,
            queue: &mut h.queue,
            secrets: &secrets,
            log: &h.log,
            remote: &h.remote,
        };
        let outcome = check_remote(ports, &credential, ride.as_str(), NOW_MS).unwrap();
        assert_eq!(
            outcome,
            RemoteCheckOutcome::Skipped(RemoteCheckSkip::Stopped(expected_stop)),
            "{credential:?} with key state = {key_state}"
        );
    }

    assert_eq!(h.remote.call_count(), 0, "the prelude made no request");
    assert_eq!(h.queue.conflict(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.audit_len(), 0);
    assert_eq!(
        h.queue
            .ride_state(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Synced
    );
}

#[test]
fn a_failed_read_writes_nothing_and_leaves_the_ride_synced() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-unreachable");
    h.mark_synced(&ride, "i55751788");
    h.remote.push_error(PortError::RemoteRead(
        "500 Internal Server Error".to_string(),
    ));

    let outcome = h.check(&ride, NOW_MS);

    match outcome {
        RemoteCheckOutcome::ReadFailed(text) => {
            assert!(text.contains("500 Internal Server Error"), "{text}");
            assert!(!text.contains(DUMMY_KEY), "{text}");
        }
        other => panic!("expected a failed read, got {other:?}"),
    }
    assert_eq!(h.remote.call_count(), 1);
    assert_eq!(h.queue.conflict(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);
    assert_eq!(h.audit_len(), 0);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i55751788"));
}

#[test]
fn a_synced_ride_without_a_local_record_is_skipped_without_a_request() {
    let mut h = Harness::new();
    let ghost = RideId::new("ride-tombstoned").unwrap();
    h.mark_synced(&ghost, "i55751789");

    let outcome = h.check(&ghost, NOW_MS);

    assert_eq!(
        outcome,
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::NoLocalRecord)
    );
    assert_eq!(h.remote.call_count(), 0);
    assert_eq!(h.queue.conflict(&ghost, DESTINATION).unwrap(), None);
    assert_eq!(h.audit_len(), 0);
}

#[test]
fn the_remote_check_pass_checks_every_synced_ride_and_counts_the_outcomes() {
    let mut h = Harness::new();
    let same = seed_free(&mut h.log, "ride-pass-same");
    h.mark_synced(&same, "i55751790");
    let edited = seed_free(&mut h.log, "ride-pass-edited");
    h.mark_synced(&edited, "i55751791");
    let queued = seed_free(&mut h.log, "ride-pass-queued");
    h.queue
        .enqueue(&queued, DESTINATION, START_MS as i64, "h")
        .unwrap();
    let recorded = seed_free(&mut h.log, "ride-pass-recorded");
    h.mark_synced(&recorded, "i55751792");
    h.queue
        .record_conflict(
            &recorded,
            DESTINATION,
            SyncConflictReason::RemoteEdited,
            &[SyncConflictField {
                field: "name".to_string(),
                local_value: "Free ride".to_string(),
                remote_value: "Renamed".to_string(),
            }],
            NOW_MS - 60_000,
        )
        .unwrap();
    // The athlete closed that conflict with `keepLocal` (BE-66's shape: the
    // row resolved, the ride back to `synced`): the pass still must not check
    // it again — the decision stands.
    h.queue
        .resolve_conflict_row(
            &recorded,
            DESTINATION,
            sb_domain::ConflictResolution::KeepLocal,
            NOW_MS - 30_000,
        )
        .unwrap();
    h.queue
        .record_uploaded(&recorded, DESTINATION, "i55751792", NOW_MS - 20_000)
        .unwrap();
    let audit_before = h.audit_len();

    // The pass reads the synced rides in ride-id order: `ride-pass-edited`
    // (i55751791) first, then `ride-pass-same` (i55751790).
    h.remote.push_activity(unchanged(
        "i55751791",
        "Free ride (edited)",
        START_MS,
        2_000,
    ));
    h.remote
        .push_activity(unchanged("i55751790", "Free ride", START_MS, 2_000));
    let credential = h.credential();
    let ports = RemoteCheckPorts {
        switches: &h.switches,
        queue: &mut h.queue,
        secrets: &h.secrets,
        log: &h.log,
        remote: &h.remote,
    };
    let report = check_remote_rides(ports, &credential, NOW_MS).unwrap();

    assert_eq!(report.checked, 2);
    assert_eq!(report.unchanged, 1);
    assert_eq!(report.conflicts, 1);
    assert_eq!(report.failed, 0);
    assert_eq!(
        report.skipped, 1,
        "the already-recorded conflict is skipped"
    );
    assert_eq!(report.stop, None);
    assert_eq!(h.remote.call_count(), 2);
    let remote_ids: Vec<String> = h
        .remote
        .requests()
        .iter()
        .map(|request| request.remote_id.clone())
        .collect();
    assert_eq!(remote_ids, vec!["i55751791", "i55751790"]);
    assert_eq!(
        h.queue.audit_read(None).unwrap().entries.len(),
        audit_before + 1,
        "one audit row for the one detected conflict"
    );
    assert_eq!(
        h.queue.conflict_count(DESTINATION).unwrap(),
        1,
        "the resolved conflict is closed; only the new one is open"
    );
    assert_eq!(h.queue.conflict(&same, DESTINATION).unwrap(), None);
    assert_eq!(
        h.queue
            .conflict(&edited, DESTINATION)
            .unwrap()
            .unwrap()
            .reason,
        SyncConflictReason::RemoteEdited
    );
    assert_eq!(
        h.queue
            .conflict(&recorded, DESTINATION)
            .unwrap()
            .unwrap()
            .detected_at_ms,
        NOW_MS - 60_000,
        "the recorded conflict keeps its first detection instant"
    );
}

#[test]
fn the_pass_stops_before_any_read_when_the_switch_or_credential_stops_it() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-pass-off");
    h.mark_synced(&ride, "i55751793");
    h.switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, false)
        .unwrap();
    let credential = h.credential();
    let ports = RemoteCheckPorts {
        switches: &h.switches,
        queue: &mut h.queue,
        secrets: &h.secrets,
        log: &h.log,
        remote: &h.remote,
    };
    let report = check_remote_rides(ports, &credential, NOW_MS).unwrap();
    assert_eq!(report.stop, Some(sb_app::RunStop::SwitchOff));
    assert_eq!(report.checked, 0);
    assert_eq!(report.conflicts, 0);
    assert_eq!(h.remote.call_count(), 0);

    let rejected = RunCredential::rejected();
    h.switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .unwrap();
    let ports = RemoteCheckPorts {
        switches: &h.switches,
        queue: &mut h.queue,
        secrets: &h.secrets,
        log: &h.log,
        remote: &h.remote,
    };
    let report = check_remote_rides(ports, &rejected, NOW_MS).unwrap();
    assert_eq!(report.stop, Some(sb_app::RunStop::CredentialRejected));
    assert_eq!(h.remote.call_count(), 0);
}

#[test]
fn one_failed_read_does_not_stop_the_other_rides_of_the_pass() {
    let mut h = Harness::new();
    let broken = seed_free(&mut h.log, "ride-pass-a-broken");
    h.mark_synced(&broken, "i55751794");
    let fine = seed_free(&mut h.log, "ride-pass-b-fine");
    h.mark_synced(&fine, "i55751795");
    h.remote
        .push_error(PortError::RemoteRead("503 Service Unavailable".to_string()));
    h.remote
        .push_activity(unchanged("i55751795", "Free ride", START_MS, 2_000));

    let credential = h.credential();
    let ports = RemoteCheckPorts {
        switches: &h.switches,
        queue: &mut h.queue,
        secrets: &h.secrets,
        log: &h.log,
        remote: &h.remote,
    };
    let report = check_remote_rides(ports, &credential, NOW_MS).unwrap();

    assert_eq!(report.checked, 2);
    assert_eq!(report.failed, 1);
    assert_eq!(report.unchanged, 1);
    assert_eq!(report.conflicts, 0);
    assert_eq!(report.stop, None);
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);
    assert_eq!(h.audit_len(), 0);
    assert_eq!(
        h.queue
            .ride_state(&broken, DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Synced
    );
}

#[test]
fn the_key_never_reaches_a_conflict_field_a_state_row_or_an_audit_row() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-no-key");
    h.mark_synced(&ride, "i55751796");
    // The destination echoes the credential into the activity name — the name
    // lands in a conflict field, and the key must not be the fixture either.
    h.remote
        .push_activity(unchanged("i55751796", "Free ride", START_MS, 2_000));
    assert_eq!(h.check(&ride, NOW_MS), RemoteCheckOutcome::Unchanged);
    h.remote
        .push_activity(unchanged("i55751796", "renamed", START_MS, 2_000));
    let _ = h.check(&ride, NOW_MS + 3_600_000);
    assert_eq!(
        h.check(&ride, NOW_MS + 7_200_000),
        RemoteCheckOutcome::Skipped(RemoteCheckSkip::AlreadyRecorded)
    );

    let conflict = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert!(!format!("{conflict:?}").contains(DUMMY_KEY));
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert!(!format!("{state:?}").contains(DUMMY_KEY));
    let log = h.queue.audit_read(None).unwrap();
    assert!(!format!("{log:?}").contains(DUMMY_KEY));
    let credential = h.credential();
    assert_eq!(credential.state, SyncCredentialState::Saved);
}

#[test]
fn an_empty_ride_id_is_refused_loudly() {
    let mut h = Harness::new();
    let credential = RunCredential::saved();
    let ports = RemoteCheckPorts {
        switches: &h.switches,
        queue: &mut h.queue,
        secrets: &h.secrets,
        log: &h.log,
        remote: &h.remote,
    };
    let error = check_remote(ports, &credential, "", NOW_MS).expect_err("an empty ride id");
    assert!(error.to_string().contains("ride"), "{error}");
    assert_eq!(h.remote.call_count(), 0);
}
