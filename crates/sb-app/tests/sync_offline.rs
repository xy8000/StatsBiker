//! BE-75 — the offline proof at the use-case layer (PLT-05, SYNC-07, D-V4-9,
//! D-V4-15, D-V4-17): a ride never waits for a connection and no upload port
//! is called on a path that must stay local.
//!
//! The sync-port double is the testkit's [`PanickingUpload`] — its `upload`
//! **panics if called** — and the call counter is read back so a pass asserts
//! zero upload calls (`PLT-05`). The other doubles are the testkit's in-memory
//! ports (`InMemoryLog`, `InMemorySyncSwitches`, `InMemorySyncQueue`,
//! `InMemorySecrets`, `FakeRideFile`): no network, no adapter, no wall clock.
//! The credential is the obvious dummy `test-key-not-real`, never a real key.

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, RunCredential, RunStop, SyncRunPorts, enqueue_if_enabled,
    run_due, upload_finalised_ride,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncState, Watt,
};
use sb_ports::{
    RideLogPort, Secret, SecretPort, SyncDestination, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRideFile, InMemoryLog, InMemorySecrets, InMemorySyncQueue,
    InMemorySyncSwitches, PanickingUpload,
};

const START_MS: u64 = 1_797_444_000_000;
const NOW_MS: i64 = 1_797_444_010_000;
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

/// A finalised free ride starting at `start_ms`; `power_w` makes each ride's
/// stored content distinct (the content hash covers the samples).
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

/// The doubles of one offline proof: every switch off at first run, an empty
/// queue, an available keystore and the panicking upload port.
struct Offline {
    log: InMemoryLog,
    switches: InMemorySyncSwitches,
    queue: InMemorySyncQueue,
    secrets: InMemorySecrets,
    file: FakeRideFile,
    upload: PanickingUpload,
}

impl Offline {
    fn new() -> Self {
        Self {
            log: InMemoryLog::default(),
            switches: InMemorySyncSwitches::new(),
            queue: InMemorySyncQueue::new(),
            secrets: InMemorySecrets::new(),
            file: FakeRideFile::new(),
            upload: PanickingUpload::new(),
        }
    }

    fn ride_upload(&mut self, on: bool) {
        self.switches
            .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, on)
            .unwrap();
    }

    fn save_key(&mut self) {
        self.secrets
            .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
            .unwrap();
    }

    fn enqueue(&mut self, ride_id: &str, now_ms: i64) -> bool {
        enqueue_if_enabled(
            DESTINATION,
            &self.log,
            &self.switches,
            &mut self.queue,
            ride_id,
            now_ms,
        )
        .expect("the enqueue answers")
    }

    fn run(&mut self, credential: &mut RunCredential, now_ms: i64) -> sb_app::SyncRunReport {
        run_due(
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
            },
            credential,
            now_ms,
        )
        .expect("the due run answers a report")
    }
}

#[test]
fn with_every_switch_off_the_finish_path_and_the_upload_seam_make_zero_upload_calls() {
    let mut off = Offline::new();
    let ride = seed_free_ride(&mut off.log, "ride-offline-0", START_MS, 200);

    // The fresh store: all four switches off (SYNC-16, PLT-11).
    let fresh = off.switches.sync_switches(DESTINATION).unwrap();
    assert!(
        !fresh.is_on(SyncSwitchKind::RideUpload)
            && !fresh.is_on(SyncSwitchKind::Metadata)
            && !fresh.is_on(SyncSwitchKind::PlannedWorkouts)
            && !fresh.is_on(SyncSwitchKind::TemplateLibrary)
    );

    // The finish path writes nothing while the switch is off: no queue row,
    // no state row, no audit row.
    assert!(!off.enqueue(ride.as_str(), NOW_MS));
    assert_eq!(off.queue.pending_count(DESTINATION).unwrap(), 0);
    assert_eq!(off.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(off.queue.ride_state(&ride, DESTINATION).unwrap(), None);
    assert!(off.queue.audit_read(None).unwrap().entries.is_empty());

    // The one-shot upload seam refuses non-retryably before any port call:
    // the panicking double is never reached.
    let error = upload_finalised_ride(
        DESTINATION,
        &off.log,
        &off.log,
        &off.switches,
        &DEFAULT_FIELD_MAPPINGS,
        &off.file,
        &off.upload,
        ride.as_str(),
        &Secret::new(DUMMY_KEY),
    )
    .expect_err("ride upload off refuses the one-shot upload");
    assert!(
        matches!(error, AppError::RideUploadOff),
        "the refusal is the switch, got {error:?}"
    );
    assert!(!error.is_retryable());
    assert_eq!(
        off.upload.call_count(),
        0,
        "zero upload-port calls while the switch is off"
    );
    assert_eq!(off.file.call_count(), 0, "nothing was rendered either");

    // The due run stops at the switch: zero attempts, zero upload calls.
    let report = off.run(&mut RunCredential::saved(), NOW_MS);
    assert_eq!(report.stop, Some(RunStop::SwitchOff));
    assert_eq!(report.attempted, 0);
    assert_eq!(report.failed, 0);
    assert_eq!(report.synced, 0);
    assert_eq!(off.upload.call_count(), 0);

    // Only `ride upload` counts: the other three on leave it just as local.
    for kind in [
        SyncSwitchKind::Metadata,
        SyncSwitchKind::PlannedWorkouts,
        SyncSwitchKind::TemplateLibrary,
    ] {
        off.switches
            .set_sync_switch(DESTINATION, kind, true)
            .unwrap();
    }
    assert!(!off.enqueue(ride.as_str(), NOW_MS));
    assert_eq!(off.queue.pending_count(DESTINATION).unwrap(), 0);
    assert_eq!(
        off.run(&mut RunCredential::saved(), NOW_MS).stop,
        Some(RunStop::SwitchOff)
    );
    assert_eq!(off.upload.call_count(), 0);
}

#[test]
fn with_ride_upload_on_no_credential_an_empty_keystore_or_an_empty_queue_makes_zero_upload_calls() {
    let mut off = Offline::new();
    let ride = seed_free_ride(&mut off.log, "ride-offline-1", START_MS, 210);
    off.ride_upload(true);
    assert!(off.enqueue(ride.as_str(), NOW_MS));

    // A queued ride with no credential saved: nothing is attempted and the
    // queue row keeps its queued state for a later run.
    let report = off.run(&mut RunCredential::none(), NOW_MS);
    assert_eq!(report.stop, Some(RunStop::NoCredential));
    assert_eq!(report.attempted, 0);
    assert_eq!(off.upload.call_count(), 0);
    let row = off
        .queue
        .queue_row(&ride, DESTINATION)
        .unwrap()
        .expect("the queue row is kept");
    assert_eq!(row.state, SyncState::Queued);
    assert_eq!(row.attempts, 0);
    assert_eq!(off.queue.pending_count(DESTINATION).unwrap(), 1);

    // A rejected credential: nothing is attempted until the key is replaced.
    let report = off.run(&mut RunCredential::rejected(), NOW_MS);
    assert_eq!(report.stop, Some(RunStop::CredentialRejected));
    assert_eq!(report.attempted, 0);
    assert_eq!(off.upload.call_count(), 0);

    // `saved` with no key in the keystore is no credential at all (D-V4-12).
    let report = off.run(&mut RunCredential::saved(), NOW_MS);
    assert_eq!(report.stop, Some(RunStop::NoCredential));
    assert_eq!(report.attempted, 0);
    assert_eq!(off.upload.call_count(), 0);

    // A usable credential with an empty queue: the prelude passes, the due
    // run finds no job and still makes zero upload calls.
    off.save_key();
    let mut empty = InMemorySyncQueue::new();
    let report = run_due(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &off.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut empty,
            secrets: &off.secrets,
            log: &off.log,
            history: &off.log,
            file: &off.file,
            upload: &off.upload,
        },
        &mut RunCredential::saved(),
        NOW_MS,
    )
    .expect("the due run answers");
    assert_eq!(report.stop, None);
    assert_eq!(report.attempted, 0);
    assert_eq!(off.upload.call_count(), 0);

    // No upload was attempted on any of the four paths: the panicking double
    // was never called and the queued ride is still waiting locally.
    assert_eq!(off.upload.call_count(), 0);
    assert_eq!(
        off.queue
            .queue_row(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Queued
    );
    assert_eq!(off.file.call_count(), 0);
}
