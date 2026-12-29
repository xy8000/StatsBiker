//! SYNC-18 — the store's discard of a never-finalised ride: every row the
//! ride wrote goes in one transaction and **no** `ride_deletions` tombstone is
//! written; the ride is gone from history, record reads and the unfinished
//! offer; a finalised ride and an unknown ride are refused; migration 37
//! keeps the tombstone requirement for a finalised ride's rows.

use std::path::PathBuf;

use rusqlite::{Connection, params};
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, DeviceState, GapCause, Metric, Millis,
    RideDevice, RideGap, RideHeader, RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId,
    StartModeSource, Watt, build_plan, starter_templates,
};
use sb_ports::{
    HistoryPort, HistoryRange, HistorySort, PortError, RetentionPort, RideHistoryQuery,
    RideLogPort, SyncDestination, SyncQueuePort,
};

const DESTINATION: SyncDestination = SyncDestination::Intervals;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-discard-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.0.join(DATABASE_FILE_NAME)
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn power_sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn planned_header(ride: &str, started_at_epoch_ms: u64) -> RideHeader {
    let template = &starter_templates()[0];
    let plan = build_plan(template, None).expect("a valid plan");
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Kickr",
        [DeviceRole::Control, DeviceRole::Power],
    )])
    .with_plan_checksum(plan.checksum())
}

/// Open a never-finalised planned ride and write every kind of row the ride
/// writes while it records: header, device rows and roles, the plan copy and
/// its blocks, samples, a pause intervention, a gap mark and a connection-log
/// entry.
fn seed_unfinalised(store: &mut SqliteStore, ride: &str, started_at_epoch_ms: u64) -> RideId {
    let template = &starter_templates()[0];
    let plan = build_plan(template, None).expect("a valid plan");
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let header = planned_header(ride, started_at_epoch_ms);
    let id = header.ride_id.clone();
    store
        .open_planned_ride(&header, &snapshot)
        .expect("open the planned ride");
    store
        .append(&id, &[power_sample(1, 0, 200), power_sample(2, 1_000, 210)])
        .expect("append samples");
    store
        .append_intervention(
            &id,
            &RideIntervention::new(
                Millis::from_millis(2_000),
                0,
                sb_domain::InterventionKind::Pause,
            ),
        )
        .expect("append a pause");
    store
        .append_gap(
            &id,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(0),
                Millis::from_millis(3_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .expect("append a gap");
    store
        .append_connection_entry(
            &id,
            &ConnectionLogEntry::device(
                Millis::from_millis(0),
                DeviceId::new("kickr"),
                DeviceState::Idle,
                DeviceState::Ready,
            ),
        )
        .expect("append a connection-log entry");
    id
}

fn rows(path: &PathBuf, sql: &str, ride: &str) -> i64 {
    let raw = Connection::open(path).unwrap();
    raw.query_row(sql, params![ride], |row| row.get(0)).unwrap()
}

const RIDE_TABLES: &[&str] = &[
    "ride_headers",
    "ride_devices",
    "ride_device_roles",
    "ride_interventions",
    "ride_samples",
    "ride_gaps",
    "ride_connection_log",
    "ride_finalisations",
    "ride_plans",
    "ride_plan_blocks",
    "ride_hr_zone_times",
    "ride_merges",
];

fn count_rows(path: &PathBuf, table: &str, ride: &str) -> i64 {
    let sql = if table == "ride_merges" {
        "SELECT COUNT(*) FROM ride_merges WHERE ride_id = ?1 OR merged_into = ?1".to_string()
    } else {
        format!("SELECT COUNT(*) FROM {table} WHERE ride_id = ?1")
    };
    rows(path, &sql, ride)
}

#[test]
fn sync18_discarding_a_ride_removes_every_row_it_wrote_and_leaves_no_trace() {
    let dir = TempDir::new("trace");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let started = 1_797_444_000_000u64;
    let ride = seed_unfinalised(&mut store, "ride-short", started);
    // Working sync rows and a replication meta row the ride could have left:
    // the discard sweeps them too, with no tombstone anywhere. No `audit_append`
    // here: the sync audit log is append-only and a ride that was never
    // finalised is never queued for the runner, so it earns no audit row at all.
    store
        .enqueue(
            &ride,
            DESTINATION,
            started as i64,
            "fnv1a64:0000000000000001",
        )
        .expect("queue the ride");
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute(
            "INSERT INTO cluster_replication_meta (entity_kind, entity_id, hlc_phys_ms, \
             hlc_logical, origin_device_id, local_seq) VALUES ('ride', ?1, ?2, 0, 'self', 1)",
            params![ride.as_str(), started as i64],
        )
        .expect("stamp a replication meta row");
    }
    // Before the discard the ride's rows are all there.
    for table in RIDE_TABLES {
        if *table == "ride_finalisations"
            || *table == "ride_hr_zone_times"
            || *table == "ride_merges"
        {
            continue;
        }
        assert!(
            count_rows(&path, table, ride.as_str()) > 0,
            "the seeded ride wrote {table} rows"
        );
    }
    assert_eq!(count_rows(&path, "sync_queue", ride.as_str()), 1);
    assert_eq!(
        rows(
            &path,
            "SELECT COUNT(*) FROM cluster_replication_meta WHERE entity_kind = 'ride' AND entity_id = ?1",
            ride.as_str()
        ),
        1
    );

    store.discard_ride(&ride).expect("the ride is discarded");

    // No row of the ride is left behind, in the ride tables or in the tables
    // around them, and there is no tombstone.
    for table in RIDE_TABLES {
        assert_eq!(
            count_rows(&path, table, ride.as_str()),
            0,
            "no {table} row survives the discard"
        );
    }
    for table in ["sync_queue", "ride_sync_state", "ride_sync_conflicts"] {
        assert_eq!(
            count_rows(&path, table, ride.as_str()),
            0,
            "no {table} row survives the discard"
        );
    }
    assert_eq!(
        count_rows(&path, "ride_sync_conflict_fields", ride.as_str()),
        0
    );
    assert_eq!(
        rows(
            &path,
            "SELECT COUNT(*) FROM sync_audit_log WHERE ride_id = ?1",
            ride.as_str()
        ),
        0,
        "no sync audit row survives the discard"
    );
    assert_eq!(
        rows(
            &path,
            "SELECT COUNT(*) FROM cluster_replication_meta WHERE entity_kind = 'ride' AND entity_id = ?1",
            ride.as_str()
        ),
        0,
        "the ride's replication meta row goes too"
    );
    assert_eq!(
        rows(
            &path,
            "SELECT COUNT(*) FROM ride_deletions WHERE ride_id = ?1",
            ride.as_str()
        ),
        0,
        "no tombstone is written: the ride never existed"
    );
    assert!(
        rows(
            &path,
            "SELECT COUNT(*) FROM cluster_replication_tombstones WHERE entity_kind = 'ride' AND entity_id = ?1",
            ride.as_str()
        ) == 0,
        "no cluster tombstone either"
    );

    // The ride is gone from every read: no record, no finalisation, no
    // history entry, no detail, no unfinished-ride offer, no deletion row.
    assert!(store.read_record(&ride).unwrap().is_none());
    assert!(store.finalisation(&ride).unwrap().is_none());
    assert!(store.unfinished_ride().unwrap().is_none());
    let history = store
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert!(history.is_empty(), "no history entry for a discarded ride");
    assert!(store.ride_deletion(&ride).unwrap().is_none());

    // The next ride starts fresh: a new id opens and stores normally.
    let next = seed_unfinalised(&mut store, "ride-next", started + 60_000);
    assert_eq!(count_rows(&path, "ride_headers", next.as_str()), 1);
    assert_eq!(
        store.unfinished_ride().unwrap().as_ref(),
        Some(&next),
        "only the new ride is offered as unfinished"
    );
}

#[test]
fn sync18_a_finalised_ride_is_refused_and_its_rows_stay() {
    let dir = TempDir::new("finalised");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let ride = seed_unfinalised(&mut store, "ride-long", 1_797_444_000_000);
    store.finalise(&ride).expect("finalise the ride");

    let error = store
        .discard_ride(&ride)
        .expect_err("a finalised ride cannot be discarded");
    assert!(
        matches!(&error, PortError::Store(message) if message.contains("finalised")),
        "{error:?}"
    );
    assert_eq!(count_rows(&path, "ride_headers", ride.as_str()), 1);
    assert_eq!(count_rows(&path, "ride_finalisations", ride.as_str()), 1);
    assert_eq!(count_rows(&path, "ride_samples", ride.as_str()), 2);
    assert_eq!(
        rows(
            &path,
            "SELECT COUNT(*) FROM ride_deletions WHERE ride_id = ?1",
            ride.as_str()
        ),
        0,
        "the refusal writes no tombstone"
    );
}

#[test]
fn sync18_an_unknown_ride_is_refused() {
    let dir = TempDir::new("unknown");
    let mut store = SqliteStore::open(db_path(&dir)).unwrap();
    let error = store
        .discard_ride(&ride_id("ride-nowhere"))
        .expect_err("an unknown ride cannot be discarded");
    assert!(
        matches!(&error, PortError::Store(message) if message.contains("not stored")),
        "{error:?}"
    );
}

/// Migration 37: a **finalised** ride's rows still refuse every DELETE without
/// the confirmed path's `ride_deletions` tombstone, while a never-finalised
/// ride's rows may go through the discard path (proved above) and an UPDATE
/// never works on either.
#[test]
fn sync18_a_finalised_rides_rows_still_refuse_a_delete_without_a_tombstone() {
    let dir = TempDir::new("triggers");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let finalised = seed_unfinalised(&mut store, "ride-finalised", 1_797_444_000_000);
    store.finalise(&finalised).expect("finalise the ride");
    let discarding = seed_unfinalised(&mut store, "ride-discarding", 1_797_444_100_000);
    drop(store);

    let raw = Connection::open(&path).unwrap();
    raw.pragma_update(None, "foreign_keys", "ON").unwrap();
    for statement in [
        "DELETE FROM ride_samples WHERE ride_id = 'ride-finalised'",
        "DELETE FROM ride_headers WHERE ride_id = 'ride-finalised'",
        "DELETE FROM ride_finalisations WHERE ride_id = 'ride-finalised'",
    ] {
        let error = raw
            .execute(statement, [])
            .expect_err(&format!("{statement} must abort for a finalised ride"));
        assert!(
            error.to_string().contains("confirmed delete_ride path"),
            "{statement}: {error}"
        );
    }
    // UPDATE still aborts on a never-finalised ride's rows as well.
    let update = raw
        .execute(
            "UPDATE ride_headers SET started_at_ms = 1 WHERE ride_id = 'ride-discarding'",
            [],
        )
        .expect_err("a ride header is never updated");
    assert!(update.to_string().contains("ADR-0004"), "{update}");

    // The discard itself is the tombstone-free way for the never-finalised
    // ride: it removes the rows and leaves the finalised ride untouched.
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .discard_ride(&discarding)
        .expect("discard the short ride");
    drop(store);
    let raw = Connection::open(&path).unwrap();
    let left: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_headers WHERE ride_id = 'ride-discarding'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    let kept: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_headers WHERE ride_id = 'ride-finalised'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
}
