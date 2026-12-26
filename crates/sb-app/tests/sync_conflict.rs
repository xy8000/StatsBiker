//! BE-66 — conflict resolution: keep local, keep remote metadata, detach
//! (SYNC-05, SYNC-08, ADR-0004).
//!
//! Every test drives `sb_app::resolve` / `sb_app::sync_conflict` over the
//! testkit doubles — `InMemoryLog` (ride log, history), `InMemorySyncQueue`
//! (queue, state, conflict record, audit log), `InMemorySyncSwitches`,
//! `InMemorySecrets`, `FakeRideFile` and `FakeUpload` — no network, no adapter,
//! no wall clock. The local ride record and its summary are compared before
//! and after every resolution: no choice rewrites the ride record (ADR-0004).

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, ConflictView, ResolvedConflict, RunCredential, RunStop,
    SyncRunPorts, check_remote_rides, repair, resolve, run_now, sync_conflict,
};
use sb_domain::{
    AUDIT_EVENT_RESOLVE, ConflictResolution, ControlMode, DeviceId, DeviceRole, EndedBy,
    InterventionKind, Metric, Millis, RemoteActivity, RideDevice, RideHeader, RideId,
    RideIntervention, Sample, SourceId, StartModeSource, SyncConflictField, SyncConflictReason,
    SyncState, Watt, summarize_ride,
};
use sb_ports::{
    PortError, RideLogPort, Secret, SecretPort, SyncDestination, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRemoteActivity, FakeRideFile, FakeUpload, InMemoryLog,
    InMemorySecrets, InMemorySyncQueue, InMemorySyncSwitches,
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

/// A finalised free ride (`Free ride`, start `START_MS`, duration 2 s).
fn seed_free(log: &mut InMemoryLog, id: &str) -> RideId {
    let ride = RideId::new(id).unwrap();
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
    log.append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 205)])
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

/// The doubles and the recorded calls, one harness per test.
struct Harness {
    log: InMemoryLog,
    switches: InMemorySyncSwitches,
    queue: InMemorySyncQueue,
    secrets: InMemorySecrets,
    file: FakeRideFile,
    upload: FakeUpload,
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
            file: FakeRideFile::new(),
            upload: FakeUpload::new(),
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

    /// Record a `remoteEdited` conflict with one differing name field.
    fn record_edited(&mut self, ride: &RideId) -> SyncConflictField {
        let field = SyncConflictField {
            field: "name".to_string(),
            local_value: "Free ride".to_string(),
            remote_value: "Free ride (edited)".to_string(),
        };
        self.queue
            .record_conflict(
                ride,
                DESTINATION,
                SyncConflictReason::RemoteEdited,
                std::slice::from_ref(&field),
                NOW_MS - 60_000,
            )
            .unwrap();
        field
    }

    /// Record a `remoteMissing` conflict (no fields).
    fn record_missing(&mut self, ride: &RideId) {
        self.queue
            .record_conflict(
                ride,
                DESTINATION,
                SyncConflictReason::RemoteMissing,
                &[],
                NOW_MS - 60_000,
            )
            .unwrap();
    }

    fn resolve(
        &mut self,
        ride_id: &str,
        choice: &str,
        now_ms: i64,
    ) -> Result<ResolvedConflict, AppError> {
        resolve(&mut self.queue, ride_id, DESTINATION, choice, now_ms)
    }

    fn audit_rows(&self) -> Vec<sb_ports::SyncAuditEntry> {
        self.queue.audit_read(None).unwrap().entries
    }

    fn ports(&mut self) -> SyncRunPorts<'_> {
        SyncRunPorts {
            destination: DESTINATION,
            switches: &self.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut self.queue,
            secrets: &self.secrets,
            log: &self.log,
            history: &self.log,
            file: &self.file,
            upload: &self.upload,
        }
    }
}

#[test]
fn keep_local_closes_the_conflict_returns_the_ride_to_synced_and_writes_one_audit_row() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-keep-local");
    h.mark_synced(&ride, "i55751783");
    let field = h.record_edited(&ride);
    let record_before = h.log.read_record(&ride).unwrap();
    let summary_before = summarize_ride(record_before.as_ref().unwrap(), None, true);
    let state_before = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();

    let outcome = h
        .resolve(ride.as_str(), "keepLocal", NOW_MS)
        .expect("keepLocal resolves the conflict");
    assert_eq!(
        outcome,
        ResolvedConflict {
            ride_id: ride.as_str().to_owned(),
            destination: DESTINATION,
            choice: ConflictResolution::KeepLocal,
            resolved_at_ms: NOW_MS,
        }
    );

    // The conflict is closed with the choice; the evidence stays.
    let closed = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(closed.resolved_at_ms, Some(NOW_MS));
    assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
    assert_eq!(closed.fields, vec![field]);
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);

    // The ride returns to `synced` with the existing remote id and upload
    // instant; local stays authoritative and no request is made.
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id, state_before.remote_id);
    assert_eq!(state.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(
        state.uploaded_at_epoch_ms,
        state_before.uploaded_at_epoch_ms
    );
    assert_eq!(state.updated_at_ms, NOW_MS);
    assert!(!state.remote_missing);
    assert_eq!(h.upload.call_count(), 0, "keepLocal sends no upload");
    assert_eq!(h.remote.call_count(), 0, "keepLocal reads no remote copy");

    // One audit row: event resolve, outcome the choice word, actor manual.
    let rows = h.audit_rows();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.ride_id.as_ref(), Some(&ride));
    assert_eq!(row.at_ms, NOW_MS);
    assert_eq!(row.destination, DESTINATION);
    assert_eq!(row.category, "rideUpload");
    assert_eq!(row.event, AUDIT_EVENT_RESOLVE);
    assert_eq!(row.outcome, "keepLocal");
    assert_eq!(row.http_status, None);
    assert_eq!(row.error_text, None);
    assert_eq!(row.actor.word(), "manual");

    // The local record and its summary are untouched (ADR-0004).
    let record_after = h.log.read_record(&ride).unwrap();
    assert_eq!(record_after, record_before);
    assert_eq!(
        summarize_ride(record_after.as_ref().unwrap(), None, true),
        summary_before
    );

    // A second resolve on the closed conflict is refused non-retryably and
    // writes nothing: no audit row, the decision stands.
    let refused = h
        .resolve(ride.as_str(), "detach", NOW_MS + 1_000)
        .expect_err("a closed conflict is resolved once");
    assert!(!refused.is_retryable(), "{refused:?}");
    assert_eq!(
        h.audit_rows().len(),
        1,
        "no audit row for a refused resolve"
    );
    assert_eq!(
        h.queue.conflict(&ride, DESTINATION).unwrap().unwrap(),
        closed
    );
    assert_eq!(
        h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap(),
        state
    );
}

#[test]
fn keep_remote_metadata_keeps_the_ride_record_and_records_the_remote_value_beside_the_state() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-keep-remote");
    h.mark_synced(&ride, "i55751784");
    let field = h.record_edited(&ride);
    let record_before = h.log.read_record(&ride).unwrap();
    let summary_before = summarize_ride(record_before.as_ref().unwrap(), None, true);
    let state_before = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();

    let outcome = h
        .resolve(ride.as_str(), "keepRemoteMetadata", NOW_MS)
        .expect("keepRemoteMetadata resolves the conflict");
    assert_eq!(outcome.choice, ConflictResolution::KeepRemoteMetadata);

    // The ride stays `synced` with its remote id; the remote value is kept on
    // the conflict evidence beside the state as the recorded remote metadata.
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i55751784"));
    assert_eq!(
        state.uploaded_at_epoch_ms,
        state_before.uploaded_at_epoch_ms
    );
    assert_eq!(state.updated_at_ms, NOW_MS);
    let closed = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(
        closed.resolution,
        Some(ConflictResolution::KeepRemoteMetadata)
    );
    assert_eq!(closed.resolved_at_ms, Some(NOW_MS));
    assert_eq!(closed.fields, vec![field.clone()]);
    assert_eq!(closed.fields[0].remote_value, "Free ride (edited)");
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);

    // The stored ride record is byte-identical and the summary is identical:
    // keepRemoteMetadata never rewrites the ride (ADR-0004).
    let record_after = h.log.read_record(&ride).unwrap();
    assert_eq!(record_after, record_before);
    assert_eq!(
        summarize_ride(record_after.as_ref().unwrap(), None, true),
        summary_before
    );
    let record = record_after.expect("the ride record is still stored");
    assert!(record.header.free_ride);

    // One audit row naming the choice and the manual actor.
    let rows = h.audit_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].event, AUDIT_EVENT_RESOLVE);
    assert_eq!(rows[0].outcome, "keepRemoteMetadata");
    assert_eq!(rows[0].actor.word(), "manual");
    assert_eq!(rows[0].http_status, None);
}

#[test]
fn detach_clears_the_remote_link_and_the_ride_is_not_uploaded_until_a_manual_repair() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-detach");
    h.mark_synced(&ride, "i55751785");
    let field = h.record_edited(&ride);
    let record_before = h.log.read_record(&ride).unwrap();

    let outcome = h
        .resolve(ride.as_str(), "detach", NOW_MS)
        .expect("detach resolves the conflict");
    assert_eq!(outcome.choice, ConflictResolution::Detach);

    // The conflict row and its fields stay as the closed record.
    let closed = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(closed.resolution, Some(ConflictResolution::Detach));
    assert_eq!(closed.resolved_at_ms, Some(NOW_MS));
    assert_eq!(closed.fields, vec![field]);
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);

    // The link is dropped: no state row, no remote id, no queue row and no
    // synced-ride listing — the ride reads local-only and is not tracked.
    assert_eq!(h.queue.ride_state(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert!(h.queue.synced_rides(DESTINATION).unwrap().is_empty());
    assert_eq!(h.upload.call_count(), 0);

    // A due run and the remote-check pass neither upload nor read it.
    let mut credential = h.credential();
    let report = run_now(h.ports(), &mut credential, NOW_MS + 1_000).expect("run_now answers");
    assert_eq!(report.attempted, 0);
    assert_eq!(h.upload.call_count(), 0);
    let check = check_remote_rides(
        sb_app::RemoteCheckPorts {
            switches: &h.switches,
            queue: &mut h.queue,
            secrets: &h.secrets,
            log: &h.log,
            remote: &h.remote,
        },
        &credential,
        NOW_MS + 2_000,
    )
    .expect("the remote check answers");
    assert_eq!(check.checked, 0);
    assert_eq!(h.remote.call_count(), 0);

    // The local record is untouched and one audit row records the choice.
    assert_eq!(h.log.read_record(&ride).unwrap(), record_before);
    let rows = h.audit_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].event, AUDIT_EVENT_RESOLVE);
    assert_eq!(rows[0].outcome, "detach");
    assert_eq!(rows[0].actor.word(), "manual");

    // A manual repair is the only path that queues and re-uploads it again;
    // it records the remote id the destination answers.
    let repaired =
        repair(h.ports(), &mut credential, ride.as_str(), NOW_MS + 3_000).expect("repair answers");
    assert_eq!(repaired.attempted, 1);
    assert_eq!(repaired.synced, 1);
    assert_eq!(repaired.stop, None);
    assert_eq!(h.upload.call_count(), 1);
    assert_eq!(
        h.upload.requests()[0].external_id,
        format!("statsbiker:{}", ride.as_str())
    );
    let restored = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(restored.state, SyncState::Synced);
    assert!(restored.remote_id.is_some());
    assert_eq!(h.log.read_record(&ride).unwrap(), record_before);
}

#[test]
fn remote_missing_keep_local_keeps_the_marker_marks_it_closed_and_only_a_repair_reuploads_a_new_id()
{
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-missing");
    h.mark_synced(&ride, "i55751786");
    h.record_missing(&ride);
    let record_before = h.log.read_record(&ride).unwrap();

    let outcome = h
        .resolve(ride.as_str(), "keepLocal", NOW_MS)
        .expect("keepLocal resolves the remoteMissing conflict");
    assert_eq!(outcome.choice, ConflictResolution::KeepLocal);

    let closed = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(closed.reason, SyncConflictReason::RemoteMissing);
    assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
    assert_eq!(closed.resolved_at_ms, Some(NOW_MS));
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert!(
        state.remote_missing,
        "the remoteMissing conflict is closed with the marker kept"
    );
    assert_eq!(state.remote_id.as_deref(), Some("i55751786"));
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);

    // No run re-uploads it: the ride is synced, no queue row exists.
    let mut credential = h.credential();
    let report = run_now(h.ports(), &mut credential, NOW_MS + 1_000).expect("run_now answers");
    assert_eq!(report.attempted, 0);
    assert_eq!(h.upload.call_count(), 0);

    // The conflict is already resolved, so the remote check does not reopen it.
    h.remote.push_activity(RemoteActivity {
        exists: false,
        name: None,
        start_epoch_ms: None,
        duration_ms: None,
    });
    let check = check_remote_rides(
        sb_app::RemoteCheckPorts {
            switches: &h.switches,
            queue: &mut h.queue,
            secrets: &h.secrets,
            log: &h.log,
            remote: &h.remote,
        },
        &credential,
        NOW_MS + 2_000,
    )
    .expect("the remote check answers");
    assert_eq!(check.checked, 0);
    assert_eq!(h.remote.call_count(), 0, "the resolved decision stands");
    assert_eq!(h.queue.conflict_count(DESTINATION).unwrap(), 0);

    // One audit row names the choice; the record is untouched.
    let rows = h.audit_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].event, AUDIT_EVENT_RESOLVE);
    assert_eq!(rows[0].outcome, "keepLocal");
    assert_eq!(rows[0].actor.word(), "manual");
    assert_eq!(h.log.read_record(&ride).unwrap(), record_before);

    // Repair is the one path that re-uploads and records a NEW remote id.
    let repaired =
        repair(h.ports(), &mut credential, ride.as_str(), NOW_MS + 3_000).expect("repair answers");
    assert_eq!(repaired.synced, 1);
    assert_eq!(h.upload.call_count(), 1);
    let reuploaded = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(reuploaded.state, SyncState::Synced);
    assert!(!reuploaded.remote_missing, "the repair clears the marker");
    let new_id = reuploaded.remote_id.expect("the new remote id is recorded");
    assert_ne!(new_id, "i55751786", "a new remote id is recorded");
    assert_eq!(h.log.read_record(&ride).unwrap(), record_before);
}

#[test]
fn unknown_choices_and_missing_conflicts_are_refused_non_retryably_and_write_nothing() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-unknown-choice");
    h.mark_synced(&ride, "i55751787");
    h.record_edited(&ride);
    let before = h.queue.conflict(&ride, DESTINATION).unwrap().unwrap();
    let state_before = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();

    let bad = h
        .resolve(ride.as_str(), "KeepLocal", NOW_MS)
        .expect_err("an unknown choice word is refused");
    assert!(
        matches!(bad, AppError::Port(PortError::Store(_))),
        "{bad:?}"
    );
    assert!(!bad.is_retryable());
    assert!(bad.to_string().contains("KeepLocal"), "{bad}");
    assert_eq!(h.audit_rows().len(), 0, "nothing is audited");
    assert_eq!(
        h.queue.conflict(&ride, DESTINATION).unwrap().unwrap(),
        before
    );
    assert_eq!(
        h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap(),
        state_before
    );

    // A ride with no conflict record at all: resolve and the read are both
    // refused non-retryably with no row and no audit.
    let never = seed_free(&mut h.log, "ride-never-conflicted");
    h.mark_synced(&never, "i55751788");
    let no_conflict = h
        .resolve(never.as_str(), "keepLocal", NOW_MS)
        .expect_err("no conflict row, nothing to resolve");
    assert!(!no_conflict.is_retryable(), "{no_conflict:?}");
    let read_missing = sync_conflict(&h.queue, never.as_str(), DESTINATION)
        .expect_err("no conflict record to read");
    assert!(!read_missing.is_retryable(), "{read_missing:?}");
    assert_eq!(h.audit_rows().len(), 0);

    // An unknown ride id is the domain's loud refusal.
    let bad_id = h
        .resolve("not a ride id!", "keepLocal", NOW_MS)
        .unwrap_err();
    assert!(!bad_id.is_retryable(), "{bad_id:?}");
}

#[test]
fn the_conflict_view_carries_the_reason_the_recorded_fields_and_the_detection_instant() {
    let mut h = Harness::new();
    let ride = seed_free(&mut h.log, "ride-view");
    h.mark_synced(&ride, "i55751789");
    let field = h.record_edited(&ride);

    let view = sync_conflict(&h.queue, ride.as_str(), DESTINATION).expect("the view reads");
    assert_eq!(
        view,
        ConflictView {
            ride_id: ride.as_str().to_owned(),
            destination: "intervals",
            reason: SyncConflictReason::RemoteEdited,
            fields: vec![field.clone()],
            detected_at_ms: NOW_MS - 60_000,
        }
    );

    // A remoteMissing conflict reads with the missing reason and no fields.
    let missing = seed_free(&mut h.log, "ride-view-missing");
    h.mark_synced(&missing, "i55751790");
    h.record_missing(&missing);
    let view = sync_conflict(&h.queue, missing.as_str(), DESTINATION).expect("the view reads");
    assert_eq!(view.reason, SyncConflictReason::RemoteMissing);
    assert!(view.fields.is_empty());
    assert_eq!(view.detected_at_ms, NOW_MS - 60_000);

    // The view of a closed conflict stays readable (the row keeps the
    // evidence); the audit row is the act, not the read.
    h.resolve(ride.as_str(), "keepLocal", NOW_MS).unwrap();
    let after = sync_conflict(&h.queue, ride.as_str(), DESTINATION).expect("still readable");
    assert_eq!(after.fields, vec![field]);
    assert_eq!(h.audit_rows().len(), 1);
    assert_eq!(h.upload.call_count(), 0);
}

#[test]
fn remote_missing_is_a_run_stop_free_path_and_no_choice_needs_a_credential() {
    // Resolving a conflict never reads the switch, the credential or the
    // remote copy: it works with the key gone and `ride upload` off, and the
    // ride keeps its stored state until the choice settles it.
    let mut h = Harness::new();
    h.switches
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, false)
        .unwrap();
    h.secrets
        .delete(CREDENTIAL_REFERENCE)
        .expect("the key is removed");
    let ride = seed_free(&mut h.log, "ride-no-credential");
    h.mark_synced(&ride, "i55751791");
    h.record_edited(&ride);

    let outcome = h
        .resolve(ride.as_str(), "keepLocal", NOW_MS)
        .expect("the decision needs no credential and no switch");
    assert_eq!(outcome.choice, ConflictResolution::KeepLocal);
    assert_eq!(
        h.queue
            .ride_state(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Synced
    );
    assert_eq!(h.upload.call_count(), 0);
    assert_eq!(h.remote.call_count(), 0);
    assert_eq!(h.audit_rows().len(), 1);
    // The lock-out is the run's rule, not the decision's: a due run with the
    // switch off still stops at the prelude.
    let mut credential = RunCredential::new(sb_domain::SyncCredentialState::None);
    let report = run_now(h.ports(), &mut credential, NOW_MS + 1_000).expect("run_now answers");
    assert_eq!(report.attempted, 0);
    assert_eq!(report.stop, Some(RunStop::SwitchOff));
    assert_eq!(h.upload.call_count(), 0);
}
