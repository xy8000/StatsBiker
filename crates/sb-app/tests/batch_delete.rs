//! DATA-09, SYNC-13 (issue 419 BE) — the batch delete `delete_rides` and the
//! `remote_targets` read over the testkit doubles.
//!
//! The fachliche rules this file secures:
//!
//! * the batch deletes every selected ride through the unchanged #417 path:
//!   `remote = []` makes zero remote calls; a requested `intervals` remote
//!   delete removes the remote copy first, writes one audit row per ride
//!   (`rideUpload` / `delete` / `remoteDeleted`, actor `manual`) and then the
//!   local tombstone;
//! * one failing ride never aborts the batch: a failed remote delete, a ride
//!   not synced at the requested destination and an already tombstoned ride
//!   are each one `failed` entry with the error text, the other rides delete;
//! * `confirmed: false` and a destination word that offers no remote delete
//!   refuse the whole batch before any call or write;
//! * duplicate ids delete a ride once;
//! * `remote_targets` names only the outbound destinations whose state is
//!   `synced` with a non-blank remote id, in the contract order.

use sb_app::{AppError, RemoteDeletePorts, delete_ride_with_remote, delete_rides, remote_targets};
use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_DELETE, AUDIT_OUTCOME_REMOTE_DELETE_FAILED,
    AUDIT_OUTCOME_REMOTE_DELETED, ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind,
    Metric, Millis, RemoteDeleteOutcome, RideDevice, RideHeader, RideId, RideIntervention, Sample,
    SourceId, StartModeSource, SyncConflictReason, Watt,
};
use sb_ports::{
    DeletionReason, RetentionPort, RideDeletion, RideLogPort, Secret, SecretPort, SyncActor,
    SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{
    FakeRemoteDelete, InMemoryLog, InMemorySecrets, InMemorySyncCredentials, InMemorySyncSwitches,
    ManualClock,
};

const NOW_MS: u64 = 1_800_000_000_000;
const START_MS: u64 = 1_797_444_000_000;
const REMOTE_ID: &str = "i55751783";
const DUMMY_KEY: &str = "test-key-not-real";
const INTERVALS: SyncDestination = SyncDestination::Intervals;
const STRAVA: SyncDestination = SyncDestination::Strava;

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

fn seed_ride(log: &mut InMemoryLog, raw: &str, start_ms: u64) {
    let ride = RideId::new(raw).unwrap();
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

/// Everything one batch-delete scenario needs: the one store double (the
/// retention port and the sync queue at once), the switches, the credential
/// record, the keystore, the fake remote delete port and a manual clock.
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

    /// A finalised ride, `synced` at `destination` with a remote id, the
    /// `ride upload` switch on and a saved, readable credential.
    fn synced(ride: &str, start_ms: u64, destination: SyncDestination) -> Self {
        let mut fixture = Self::new();
        seed_ride(&mut fixture.log, ride, start_ms);
        let id = RideId::new(ride).unwrap();
        fixture
            .log
            .record_uploaded(&id, destination, REMOTE_ID, 1)
            .unwrap();
        fixture
            .switches
            .set_sync_switch(destination, SyncSwitchKind::RideUpload, true)
            .unwrap();
        let reference = sb_app::credential_reference(destination);
        fixture
            .records
            .save_credential_record(destination, &reference, "7f2a", 1)
            .unwrap();
        fixture
            .secrets
            .store(&reference, &Secret::new(DUMMY_KEY))
            .unwrap();
        fixture
    }

    fn seed(&mut self, ride: &str, start_ms: u64) {
        seed_ride(&mut self.log, ride, start_ms);
    }

    fn delete(
        &mut self,
        rides: &[&str],
        confirmed: bool,
        remote: &[&str],
    ) -> Result<sb_app::BatchDeleteOutcome, AppError> {
        let ids: Vec<String> = rides.iter().map(|id| (*id).to_string()).collect();
        let words: Vec<String> = remote.iter().map(|word| (*word).to_string()).collect();
        let ports = RemoteDeletePorts {
            store: &mut self.log,
            switches: &self.switches,
            records: &self.records,
            secrets: &self.secrets,
            remote_delete: &self.remote,
        };
        delete_rides(ports, &self.clock, &ids, confirmed, &words)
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
}

/// DATA-09: the batch delete with no remote word deletes every selected ride
/// locally — tombstone, rows and sync rows per ride — and makes zero remote
/// calls; one audit row per ride is written only when a remote delete was
/// asked for.
#[test]
fn data09_a_batch_delete_deletes_every_selected_ride_locally_with_zero_remote_calls() {
    let mut fixture = Fixture::synced("ride-1", START_MS, INTERVALS);
    fixture.seed("ride-2", START_MS + 60_000);
    let r2 = RideId::new("ride-2").unwrap();
    fixture
        .log
        .record_uploaded(&r2, INTERVALS, "i55751784", 1)
        .unwrap();

    let outcome = fixture
        .delete(&["ride-1", "ride-2"], true, &[])
        .expect("the confirmed batch deletes both rides");

    assert_eq!(
        outcome
            .deleted
            .iter()
            .map(|deleted| deleted.deletion.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-1", "ride-2"],
        "deleted rides keep the request order"
    );
    assert!(outcome.failed.is_empty());
    assert_eq!(
        fixture.remote.call_count(),
        0,
        "the default batch delete makes zero remote calls"
    );
    assert!(fixture.log.audit_read(None).unwrap().entries.is_empty());
    for ride in ["ride-1", "ride-2"] {
        assert!(fixture.deletion(ride).is_some(), "{ride} is tombstoned");
        assert!(!fixture.stored(ride), "{ride} rows are gone");
        assert_eq!(
            fixture
                .log
                .ride_state(&RideId::new(ride).unwrap(), INTERVALS)
                .unwrap(),
            None,
            "{ride} sync rows go with the ride"
        );
    }
    assert_eq!(
        fixture.deletion("ride-1").unwrap().reason,
        DeletionReason::Athlete
    );
    assert_eq!(fixture.deletion("ride-1").unwrap().deleted_at_ms, NOW_MS);
    assert_eq!(fixture.deletion("ride-2").unwrap().deleted_at_ms, NOW_MS);
}

/// DATA-09, SYNC-13: with `remote = ["intervals"]` the batch deletes each
/// ride's remote copy first — one `DELETE` per synced ride with its stored
/// remote id — writes one audit row per ride (`remoteDeleted`, actor
/// `manual`) and only then the local tombstone.
#[test]
fn data09_a_remote_batch_delete_removes_each_remote_copy_then_its_ride_with_one_audit_row_each() {
    let mut fixture = Fixture::synced("ride-1", START_MS, INTERVALS);
    fixture.seed("ride-2", START_MS + 60_000);
    let r2 = RideId::new("ride-2").unwrap();
    fixture
        .log
        .record_uploaded(&r2, INTERVALS, "i55751784", 1)
        .unwrap();

    let outcome = fixture
        .delete(&["ride-1", "ride-2"], true, &["intervals"])
        .expect("both rides are deleted remotely and locally");

    assert_eq!(outcome.deleted.len(), 2);
    assert!(outcome.failed.is_empty());
    assert_eq!(fixture.remote.call_count(), 2);
    assert_eq!(
        fixture
            .remote
            .requests()
            .iter()
            .map(|call| call.remote_id.as_str())
            .collect::<Vec<_>>(),
        vec![REMOTE_ID, "i55751784"]
    );
    for deleted in &outcome.deleted {
        assert_eq!(deleted.remote.len(), 1);
        assert_eq!(deleted.remote[0].destination, INTERVALS);
        assert_eq!(deleted.remote[0].outcome, RemoteDeleteOutcome::Deleted);
        assert_eq!(deleted.remote[0].http_status, Some(200));
    }
    for ride in [RideId::new("ride-1").unwrap(), r2] {
        let audit = fixture.log.audit_read(Some(&ride)).unwrap();
        assert_eq!(
            audit.entries.len(),
            1,
            "one audit row per ride and destination"
        );
        let entry = &audit.entries[0];
        assert_eq!(entry.category, AUDIT_CATEGORY_RIDE_UPLOAD);
        assert_eq!(entry.event, AUDIT_EVENT_DELETE);
        assert_eq!(entry.outcome, AUDIT_OUTCOME_REMOTE_DELETED);
        assert_eq!(entry.actor, SyncActor::Manual);
        assert_eq!(entry.http_status, Some(200));
        assert_eq!(fixture.log.ride_state(&ride, INTERVALS).unwrap(), None);
    }
    assert!(fixture.deletion("ride-1").is_some());
    assert!(fixture.deletion("ride-2").is_some());
    assert!(!fixture.stored("ride-1"));
    assert!(!fixture.stored("ride-2"));
}

/// DATA-09, SYNC-13: a failed remote delete on one ride is that ride's
/// `failed` entry — the ride keeps its rows, its `synced` state and its remote
/// id with one `remoteDeleteFailed` row — and the batch still deletes the
/// next ride in full (remote copy first, then the local tombstone).
#[test]
fn data09_a_failed_remote_delete_fails_only_that_ride_and_the_batch_deletes_the_rest() {
    let mut fixture = Fixture::synced("ride-1", START_MS, INTERVALS);
    fixture.seed("ride-2", START_MS + 60_000);
    let r2 = RideId::new("ride-2").unwrap();
    fixture
        .log
        .record_uploaded(&r2, INTERVALS, "i55751784", 1)
        .unwrap();
    fixture
        .remote
        .script_outcome(RemoteDeleteOutcome::Failed, Some(500), Some("server error"));

    let outcome = fixture
        .delete(&["ride-1", "ride-2"], true, &["intervals"])
        .expect("one failing ride does not abort the batch");

    assert_eq!(outcome.deleted.len(), 1);
    assert_eq!(outcome.deleted[0].deletion.ride_id.as_str(), "ride-2");
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].ride_id, "ride-1");
    assert!(
        outcome.failed[0]
            .message
            .contains("remote delete failed for intervals"),
        "the failure names the destination and the reason: {}",
        outcome.failed[0].message
    );
    assert_eq!(
        fixture.remote.call_count(),
        2,
        "both remote deletes were tried"
    );
    let r1 = RideId::new("ride-1").unwrap();
    assert!(fixture.stored("ride-1"), "the failed ride stays");
    assert!(fixture.deletion("ride-1").is_none());
    let state = fixture
        .log
        .ride_state(&r1, INTERVALS)
        .unwrap()
        .expect("its synced state stays");
    assert_eq!(state.remote_id.as_deref(), Some(REMOTE_ID));
    let audit = fixture.log.audit_read(Some(&r1)).unwrap();
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].outcome, AUDIT_OUTCOME_REMOTE_DELETE_FAILED);
    assert_eq!(audit.entries[0].actor, SyncActor::Manual);
    assert!(fixture.deletion("ride-2").is_some());
    assert!(!fixture.stored("ride-2"));
}

/// DATA-09, SYNC-13: a ride that is not synced at the requested destination is
/// one `failed` entry (`remote delete unavailable …`) with no request for it;
/// the rest of the batch is still deleted.
#[test]
fn data09_a_ride_not_synced_at_the_destination_fails_and_the_rest_still_delete() {
    let mut fixture = Fixture::synced("ride-1", START_MS, INTERVALS);
    fixture.seed("ride-2", START_MS + 60_000);

    let outcome = fixture
        .delete(&["ride-2", "ride-1"], true, &["intervals"])
        .expect("the unsynced ride fails without stopping the batch");

    assert_eq!(outcome.deleted.len(), 1);
    assert_eq!(outcome.deleted[0].deletion.ride_id.as_str(), "ride-1");
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].ride_id, "ride-2");
    assert!(
        outcome.failed[0]
            .message
            .contains("remote delete unavailable for intervals"),
        "{}",
        outcome.failed[0].message
    );
    assert_eq!(
        fixture.remote.call_count(),
        1,
        "only the synced ride is called"
    );
    assert!(fixture.stored("ride-2"), "the unsynced ride is kept");
    assert!(fixture.deletion("ride-2").is_none());
    assert!(fixture.deletion("ride-1").is_some());
}

/// DATA-09: an already tombstoned ride in the batch is one `failed` entry
/// (`the ride was already deleted`) and the batch deletes the rest.
#[test]
fn data09_a_tombstoned_ride_is_a_failed_entry_and_the_batch_goes_on() {
    let mut fixture = Fixture::new();
    fixture.seed("ride-1", START_MS);
    fixture.seed("ride-2", START_MS + 60_000);
    fixture
        .log
        .delete_ride(
            &RideId::new("ride-1").unwrap(),
            true,
            DeletionReason::Athlete,
            START_MS + 5_000,
        )
        .unwrap();

    let outcome = fixture
        .delete(&["ride-1", "ride-2"], true, &[])
        .expect("the tombstoned ride fails, the other is deleted");

    assert_eq!(outcome.deleted.len(), 1);
    assert_eq!(outcome.deleted[0].deletion.ride_id.as_str(), "ride-2");
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].ride_id, "ride-1");
    assert!(
        outcome.failed[0].message.contains("already deleted"),
        "{}",
        outcome.failed[0].message
    );
    assert!(fixture.deletion("ride-2").is_some());
    assert!(!fixture.stored("ride-2"));
}

/// DATA-09, Q29 = a: without the explicit confirmation the whole batch is
/// refused and nothing is read, called or written.
#[test]
fn data09_an_unconfirmed_batch_delete_changes_nothing() {
    let mut fixture = Fixture::synced("ride-1", START_MS, INTERVALS);

    let error = fixture
        .delete(&["ride-1"], false, &["intervals"])
        .expect_err("an unconfirmed batch delete is refused");

    assert!(matches!(error, AppError::DeleteRefused { .. }));
    assert_eq!(fixture.remote.call_count(), 0);
    assert!(fixture.stored("ride-1"));
    assert!(fixture.deletion("ride-1").is_none());
    assert!(fixture.log.audit_read(None).unwrap().entries.is_empty());
}

/// DATA-09, SYNC-13: a destination word that offers no remote delete (Strava)
/// refuses the whole batch before any ride is touched.
#[test]
fn data09_a_strava_remote_word_refuses_the_batch_before_any_call() {
    let mut fixture = Fixture::synced("ride-1", START_MS, STRAVA);

    let error = fixture
        .delete(&["ride-1"], true, &["strava"])
        .expect_err("Strava offers no remote delete");

    assert!(matches!(error, AppError::RemoteDeleteUnavailable { .. }));
    assert_eq!(fixture.remote.call_count(), 0);
    assert!(fixture.stored("ride-1"));
    assert!(fixture.deletion("ride-1").is_none());
    assert!(fixture.log.audit_read(None).unwrap().entries.is_empty());
}

/// DATA-09: duplicate ids collapse — a ride is deleted and audited once.
#[test]
fn data09_duplicate_ids_delete_a_ride_once() {
    let mut fixture = Fixture::synced("ride-1", START_MS, INTERVALS);

    let outcome = fixture
        .delete(&["ride-1", "ride-1"], true, &["intervals"])
        .expect("the duplicated id deletes the ride once");

    assert_eq!(outcome.deleted.len(), 1);
    assert!(outcome.failed.is_empty());
    assert_eq!(fixture.remote.call_count(), 1);
    assert_eq!(
        fixture
            .log
            .audit_read(Some(&RideId::new("ride-1").unwrap()))
            .unwrap()
            .entries
            .len(),
        1
    );
}

/// DATA-09, SYNC-13: `remote_targets` names only the outbound destinations
/// whose stored state is `synced` with a non-blank remote id, in the contract
/// order (Intervals.icu, then Strava) — the words the delete dialog offers.
#[test]
fn data09_remote_targets_names_only_synced_destinations_with_a_remote_id() {
    let mut fixture = Fixture::new();
    fixture.seed("ride-intervals", START_MS);
    fixture.seed("ride-both", START_MS + 60_000);
    fixture.seed("ride-strava", START_MS + 120_000);
    fixture.seed("ride-conflict", START_MS + 180_000);
    fixture.seed("ride-local", START_MS + 240_000);
    fixture.seed("ride-blank", START_MS + 300_000);
    let id = |raw: &str| RideId::new(raw).unwrap();
    fixture
        .log
        .record_uploaded(&id("ride-intervals"), INTERVALS, REMOTE_ID, 1)
        .unwrap();
    fixture
        .log
        .record_uploaded(&id("ride-both"), INTERVALS, REMOTE_ID, 1)
        .unwrap();
    fixture
        .log
        .record_uploaded(&id("ride-both"), STRAVA, "s-4711", 1)
        .unwrap();
    fixture
        .log
        .record_uploaded(&id("ride-strava"), STRAVA, "s-4712", 1)
        .unwrap();
    fixture
        .log
        .record_conflict(
            &id("ride-conflict"),
            INTERVALS,
            SyncConflictReason::RemoteMissing,
            &[],
            1,
        )
        .unwrap();
    fixture
        .log
        .record_uploaded(&id("ride-blank"), INTERVALS, "   ", 1)
        .unwrap();

    let targets = |raw: &str| remote_targets(&fixture.log, &id(raw)).unwrap();

    assert_eq!(targets("ride-intervals"), vec![INTERVALS]);
    assert_eq!(
        targets("ride-both"),
        vec![INTERVALS, STRAVA],
        "contract order: Intervals.icu first, then Strava"
    );
    assert_eq!(targets("ride-strava"), vec![STRAVA]);
    assert!(
        targets("ride-conflict").is_empty(),
        "a conflict is not a target"
    );
    assert!(targets("ride-local").is_empty());
    assert!(
        targets("ride-blank").is_empty(),
        "a blank remote id is no id"
    );

    // The single-ride path of #417 agrees: the same rule decides whether a
    // remote delete is offered and accepted.
    let mut synced = Fixture::synced("ride-1", START_MS, INTERVALS);
    let ports = RemoteDeletePorts {
        store: &mut synced.log,
        switches: &synced.switches,
        records: &synced.records,
        secrets: &synced.secrets,
        remote_delete: &synced.remote,
    };
    let ok = delete_ride_with_remote(
        ports,
        &synced.clock,
        "ride-1",
        true,
        &["intervals".to_string()],
    )
    .expect("the single remote delete succeeds");
    assert_eq!(ok.remote.len(), 1);
}
