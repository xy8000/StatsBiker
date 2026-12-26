//! Proves the SQLite retention preview and explicit-delete adapter (BE-42,
//! DATA-09, NFR-15, Q29 = a, Q30 = a): the shared `RetentionPort` contract,
//! migration 18's `ride_deletions` tombstone and `settings.retention_policy`,
//! the tombstone-conditioned `no_delete` triggers of ADR-0004 as amended, a
//! confirmed delete that removes a fully populated ride's rows across every
//! ride table in one transaction, the rollback of a failure halfway and the
//! store's health afterwards.

use std::path::PathBuf;

use rusqlite::{Connection, params};
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, DeviceState, EndedBy, GapCause,
    InterventionKind, Metric, Millis, RideDevice, RideGap, RideHeader, RideId, RideIntervention,
    RidePlanSnapshot, Sample, SourceId, StartModeSource, SyncConflictReason, SyncState, Watt,
    WorkoutTemplate, build_plan, months_before_epoch_ms, starter_templates,
};
use sb_ports::{
    DeletionReason, DuplicatesPort, HistoryPort, HistoryRange, HistorySort, PortError,
    RetentionPolicy, RetentionPort, RetentionPreviewQuery, RideDeletion, RideHistoryQuery,
    RideLogPort, SettingsPatch, SettingsPort, SyncActor, SyncAuditEntry, SyncConflictField,
    SyncDestination, SyncQueuePort,
};
use sb_testkit::retention_port_contract;

const DAY_MS: u64 = 86_400_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-retention-{tag}-{}-{}",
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

fn devices(ids: &[&str]) -> Vec<RideDevice> {
    ids.iter()
        .map(|raw| {
            RideDevice::new(
                DeviceId::new(*raw),
                format!("Device {raw}"),
                [DeviceRole::Control, DeviceRole::Power],
            )
        })
        .collect()
}

fn header(ride: &str, started_at_epoch_ms: u64, device_ids: &[&str]) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(devices(device_ids))
    .with_free_ride()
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

fn hr_sample(seq: u64, at_ms: i64, bpm: u8) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("strap"), Metric::HeartRate),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(bpm),
        speed_kmh: None,
    }
}

fn seed_free(store: &mut SqliteStore, header: &RideHeader, ended_at_ms: i64) {
    let ride = header.ride_id.clone();
    store.open_ride(header).unwrap();
    store
        .append(&ride, &[power_sample(1, 0, 200)])
        .expect("append samples");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(ended_at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    store.finalise(&ride).unwrap();
}

/// Seed one ride that populates every ride table: a planned ride with devices
/// and roles, samples (power and heart rate), a pause intervention, an
/// `ended_by` intervention, a gap mark, a connection-log entry, an executed
/// plan with its blocks, the finalisation index row and — with max HR 185 —
/// the five HR-zone time rows. Returns the ride's stored finalisation.
fn seed_rich(
    store: &mut SqliteStore,
    ride: &str,
    started_at_epoch_ms: u64,
    template: &WorkoutTemplate,
    ended_at_ms: i64,
) -> sb_ports::Finalised {
    let mut header = header(ride, started_at_epoch_ms, &["kickr", "strap"]);
    header.devices = vec![
        RideDevice::new(
            DeviceId::new("kickr"),
            "Kickr".to_string(),
            [DeviceRole::Control, DeviceRole::Power],
        ),
        RideDevice::new(
            DeviceId::new("strap"),
            "HR strap".to_string(),
            [DeviceRole::HeartRate],
        ),
    ];
    header.free_ride = false;
    header.max_hr_bpm = Some(185);
    header.max_hr_source = Some(sb_domain::MaxHrSource::Measured);
    let plan = build_plan(template, None).expect("a valid plan");
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    header.plan_checksum = Some(plan.checksum());
    let ride_id = ride_id(ride);
    store
        .open_planned_ride(&header, &snapshot)
        .expect("open planned ride");
    store
        .append(
            &ride_id,
            &[
                power_sample(1, 0, 200),
                hr_sample(2, 0, 100),
                power_sample(3, 1_000, 210),
                hr_sample(4, 1_000, 105),
            ],
        )
        .unwrap();
    store
        .append_intervention(
            &ride_id,
            &RideIntervention::new(Millis::from_millis(500), 0, InterventionKind::Pause),
        )
        .unwrap();
    store
        .append_intervention(
            &ride_id,
            &RideIntervention::new(
                Millis::from_millis(ended_at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    store
        .append_gap(
            &ride_id,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(0),
                Millis::from_millis(3_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .unwrap();
    store
        .append_connection_entry(
            &ride_id,
            &ConnectionLogEntry::device(
                Millis::from_millis(0),
                DeviceId::new("kickr"),
                DeviceState::Idle,
                DeviceState::Ready,
            ),
        )
        .unwrap();
    store.finalise(&ride_id).expect("finalise")
}

/// How many rows of `table` belong to `ride` (for the merge table: on either
/// side).
fn ride_rows(path: &PathBuf, table: &str, ride: &str) -> i64 {
    let raw = Connection::open(path).unwrap();
    let sql = if table == "ride_merges" {
        "SELECT COUNT(*) FROM ride_merges WHERE ride_id = ?1 OR merged_into = ?1".to_string()
    } else {
        format!("SELECT COUNT(*) FROM {table} WHERE ride_id = ?1")
    };
    let count: i64 = raw
        .query_row(&sql, params![ride], |row| row.get(0))
        .unwrap();
    count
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

#[test]
fn the_sqlite_store_passes_the_retention_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    retention_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("retention-contract-{next}.db"));
        SqliteStore::open(&path).expect("open fresh database")
    });
}

/// BE-42, DATA-09: a fresh store reads `keepForever`, a policy change is
/// durable across a reopen and keeps every other setting, and a corrupt stored
/// policy word is a loud store error.
#[test]
fn the_fresh_store_keeps_forever_and_the_policy_survives_a_reopen() {
    let dir = TempDir::new("policy");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        let fresh = store.load().unwrap();
        assert_eq!(
            fresh.retention_policy,
            RetentionPolicy::KeepForever,
            "NFR-15: the default is keep raw forever"
        );
        assert_eq!(fresh.retention_policy.word(), "keepForever");

        let saved = store
            .save(&SettingsPatch {
                retention_policy: Some(RetentionPolicy::Months6),
                ..SettingsPatch::default()
            })
            .expect("save the policy");
        assert_eq!(saved.retention_policy, RetentionPolicy::Months6);
        assert_eq!(saved.ftp_w.value(), 200, "other settings are untouched");
        assert_eq!(saved.retention_policy.word(), "months6");
    }
    let reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(
        reopened.load().unwrap().retention_policy,
        RetentionPolicy::Months6,
        "NFR-33: the policy is durable across a restart"
    );

    // A corrupt stored word is loud, never a silent default (PLT-09).
    let raw = Connection::open(&path).unwrap();
    let refused = raw.execute(
        "UPDATE settings SET retention_policy = 'months24' WHERE id = 1",
        [],
    );
    assert!(
        refused.is_err(),
        "the settings table's CHECK refuses a policy word outside the three"
    );
    raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    raw.execute(
        "UPDATE settings SET retention_policy = 'months24' WHERE id = 1",
        [],
    )
    .unwrap();
    raw.execute_batch("PRAGMA ignore_check_constraints = OFF;")
        .unwrap();
    drop(raw);
    let error = reopened
        .load()
        .expect_err("a corrupt retention policy is refused");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent());
    assert!(error.to_string().contains("retention_policy"), "{error}");
}

/// BE-42, DATA-09: the preview counts finalised rides older than the window
/// from the stored finalisation index — oldest first, 13-month-old counted for
/// `months12` and both old rides for `months6`, none for `keepForever` — and
/// never deletes anything (NFR-15).
#[test]
fn the_preview_counts_the_stored_rides_and_deletes_nothing() {
    let dir = TempDir::new("preview");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;
    seed_free(
        &mut store,
        &header("ride-13m", now - 396 * DAY_MS, &["kickr"]),
        60_000,
    );
    seed_free(
        &mut store,
        &header("ride-8m", now - 260 * DAY_MS, &["kickr"]),
        60_000,
    );
    seed_free(
        &mut store,
        &header("ride-5m", now - 152 * DAY_MS, &["kickr"]),
        60_000,
    );
    seed_free(
        &mut store,
        &header("ride-fresh", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );

    let cutoff12 = months_before_epoch_ms(now, 12);
    let preview12 = store
        .retention_preview(&RetentionPreviewQuery {
            policy: RetentionPolicy::Months12,
            cutoff_epoch_ms: Some(cutoff12),
        })
        .unwrap();
    assert_eq!(preview12.policy, RetentionPolicy::Months12);
    assert_eq!(
        preview12
            .eligible
            .iter()
            .map(RideId::as_str)
            .collect::<Vec<_>>(),
        vec!["ride-13m"],
        "only the ride older than 12 months is eligible"
    );
    assert_eq!(preview12.ride_count(), 1);

    let cutoff6 = months_before_epoch_ms(now, 6);
    let preview6 = store
        .retention_preview(&RetentionPreviewQuery {
            policy: RetentionPolicy::Months6,
            cutoff_epoch_ms: Some(cutoff6),
        })
        .unwrap();
    assert_eq!(
        preview6
            .eligible
            .iter()
            .map(RideId::as_str)
            .collect::<Vec<_>>(),
        vec!["ride-13m", "ride-8m"],
        "the 13- and 8.5-month-old rides are eligible for 6 months, oldest first"
    );

    let keep = store
        .retention_preview(&RetentionPreviewQuery {
            policy: RetentionPolicy::KeepForever,
            cutoff_epoch_ms: None,
        })
        .unwrap();
    assert_eq!(keep.ride_count(), 0);

    // NFR-15: previewing and changing the policy delete nothing.
    let rides = store
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert_eq!(rides.len(), 4, "the preview deleted nothing");
    assert_eq!(
        ride_rows(&path, "ride_headers", "ride-13m"),
        1,
        "the oldest ride's rows are still all there"
    );
    assert!(
        ride_rows(&path, "ride_samples", "ride-13m") > 0,
        "the preview deleted no sample"
    );
    assert_eq!(ride_rows(&path, "ride_finalisations", "ride-13m"), 1);
    let raw = Connection::open(&path).unwrap();
    let tombstones: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_deletions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(tombstones, 0);
}

/// BE-42, Q30 = a: a confirmed delete removes the ride's rows across every
/// ride table — plan and blocks, devices and roles, interventions, samples,
/// gaps, connection log, finalisation index, HR-zone times and the merge rows
/// naming it — in one transaction with the tombstone; every other ride is
/// intact and the store's health is unchanged.
#[test]
fn a_confirmed_delete_removes_every_row_of_the_ride_and_keeps_the_store_healthy() {
    let dir = TempDir::new("delete-all");
    let path = db_path(&dir);
    let templates = starter_templates();
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;

    let fin = seed_rich(
        &mut store,
        "ride-rich",
        now - 20 * DAY_MS,
        &templates[0],
        60_000,
    );
    // An untouched second ride of the same template.
    let other_fin = seed_rich(
        &mut store,
        "ride-other",
        now - 2 * DAY_MS,
        &templates[0],
        30_000,
    );
    // Merge a third ride into the one to delete: the merge row names it as the
    // primary and must go with it.
    seed_free(
        &mut store,
        &header("ride-merged", now - 20 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .merge_rides(&ride_id("ride-rich"), &ride_id("ride-merged"), now - 1_000)
        .expect("merge the duplicate into the rich ride");

    // Every ride table really holds rows for the ride before the delete.
    for table in RIDE_TABLES {
        assert!(
            ride_rows(&path, table, "ride-rich") > 0,
            "seed: {table} carries a row of the ride to delete"
        );
    }
    let other_before: Vec<i64> = RIDE_TABLES
        .iter()
        .map(|table| ride_rows(&path, table, "ride-other"))
        .collect();
    let other_record_before = store.read_record(&ride_id("ride-other")).unwrap();

    let deletion = store
        .delete_ride(&ride_id("ride-rich"), true, DeletionReason::Athlete, now)
        .expect("the confirmed delete succeeds");
    assert_eq!(deletion.ride_id, ride_id("ride-rich"));
    assert_eq!(deletion.deleted_at_ms, now);
    assert_eq!(deletion.reason, DeletionReason::Athlete);
    assert_eq!(
        deletion.content_hash, fin.content_hash,
        "the tombstone keeps the ride's content hash"
    );
    assert_eq!(
        store.ride_deletion(&ride_id("ride-rich")).unwrap(),
        Some(deletion)
    );

    // No row of the ride remains in any ride table; the tombstone does.
    for table in RIDE_TABLES {
        assert_eq!(
            ride_rows(&path, table, "ride-rich"),
            0,
            "{table} still carries a row of the deleted ride"
        );
    }
    let raw = Connection::open(&path).unwrap();
    let tombstone: (i64, String, String) = raw
        .query_row(
            "SELECT deleted_at_ms, reason, content_hash FROM ride_deletions WHERE ride_id = 'ride-rich'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(tombstone.0 as u64, now);
    assert_eq!(tombstone.1, "athlete");
    assert_eq!(tombstone.2, fin.content_hash);

    // History, templates, detail/export reads, duplicates and the preview all
    // exclude the deleted ride.
    let rides = store
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    let listed: Vec<&str> = rides.iter().map(|ride| ride.ride_id.as_str()).collect();
    assert_eq!(
        listed,
        vec!["ride-other", "ride-merged"],
        "the deleted ride and its restated duplicate are the only rows gone"
    );
    assert_eq!(store.finalisation(&ride_id("ride-rich")).unwrap(), None);
    assert_eq!(store.read_record(&ride_id("ride-rich")).unwrap(), None);
    assert!(store.read(&ride_id("ride-rich")).unwrap().is_empty());
    assert!(
        store
            .hr_zone_times(&ride_id("ride-rich"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store.merged_sources(&ride_id("ride-rich")).unwrap(),
        sb_ports::MergedSources::default()
    );
    assert_eq!(
        store.merged_sources(&ride_id("ride-merged")).unwrap(),
        sb_ports::MergedSources::default(),
        "the merge row naming the deleted ride is gone from both sides"
    );
    let cutoff12 = months_before_epoch_ms(now, 12);
    let preview = store
        .retention_preview(&RetentionPreviewQuery {
            policy: RetentionPolicy::Months12,
            cutoff_epoch_ms: Some(cutoff12),
        })
        .unwrap();
    assert_eq!(preview.ride_count(), 0);

    // Every other ride is untouched.
    assert_eq!(
        store.read_record(&ride_id("ride-other")).unwrap(),
        other_record_before
    );
    assert_eq!(
        store.finalisation(&ride_id("ride-other")).unwrap(),
        Some(other_fin)
    );
    let other_after: Vec<i64> = RIDE_TABLES
        .iter()
        .map(|table| ride_rows(&path, table, "ride-other"))
        .collect();
    assert_eq!(
        other_after, other_before,
        "the other ride's rows are intact"
    );
    assert!(
        store
            .read_record(&ride_id("ride-merged"))
            .unwrap()
            .is_some(),
        "the merged duplicate is a ride of its own again"
    );

    // The store's health is unchanged: integrity ok, no foreign-key violation.
    let integrity: String = raw
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let mut fk = raw.prepare("PRAGMA foreign_key_check").unwrap();
    let violations: Vec<(String, i64)> = fk
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert!(
        violations.is_empty(),
        "foreign key violations: {violations:?}"
    );

    // A second delete of the same ride is refused and writes nothing.
    let error = store
        .delete_ride(
            &ride_id("ride-rich"),
            true,
            DeletionReason::Athlete,
            now + 1,
        )
        .expect_err("a second delete is refused");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent());
    assert!(error.to_string().contains("already deleted"), "{error}");
    assert_eq!(
        store.ride_deletion(&ride_id("ride-rich")).unwrap(),
        Some(RideDeletion {
            ride_id: ride_id("ride-rich"),
            deleted_at_ms: now,
            reason: DeletionReason::Athlete,
            content_hash: fin.content_hash,
        })
    );
}

/// BE-42, Q29 = a: without the confirmation the delete is refused before any
/// statement runs and nothing changes; an unknown ride is refused too.
#[test]
fn an_unconfirmed_delete_changes_nothing() {
    let dir = TempDir::new("unconfirmed");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;
    let fin = seed_rich(
        &mut store,
        "ride-a",
        now - 10 * DAY_MS,
        &starter_templates()[0],
        60_000,
    );
    let record_before = store.read_record(&ride_id("ride-a")).unwrap();
    let counts_before: Vec<i64> = RIDE_TABLES
        .iter()
        .map(|table| ride_rows(&path, table, "ride-a"))
        .collect();

    let error = store
        .delete_ride(&ride_id("ride-a"), false, DeletionReason::Athlete, now)
        .expect_err("an unconfirmed delete is refused");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent());
    assert!(error.to_string().contains("confirmation"), "{error}");

    assert_eq!(
        store.read_record(&ride_id("ride-a")).unwrap(),
        record_before
    );
    assert_eq!(store.finalisation(&ride_id("ride-a")).unwrap(), Some(fin));
    assert_eq!(store.ride_deletion(&ride_id("ride-a")).unwrap(), None);
    let counts_after: Vec<i64> = RIDE_TABLES
        .iter()
        .map(|table| ride_rows(&path, table, "ride-a"))
        .collect();
    assert_eq!(counts_after, counts_before, "nothing was deleted");

    let error = store
        .delete_ride(&ride_id("ride-missing"), true, DeletionReason::Athlete, now)
        .expect_err("an unknown ride is refused");
    assert!(error.to_string().contains("not stored"), "{error}");
    assert_eq!(store.ride_deletion(&ride_id("ride-missing")).unwrap(), None);
}

/// BE-42, Q30 = a: a failure halfway through the deletes rolls the tombstone
/// back too — the ride is either wholly there or wholly gone. An injected
/// aborting trigger on `ride_samples` simulates the halfway failure; the
/// ride's working sync rows (BE-67) roll back with the tombstone.
#[test]
fn a_failure_halfway_rolls_the_tombstone_back_too() {
    const DESTINATION: SyncDestination = SyncDestination::Intervals;
    let dir = TempDir::new("rollback");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;
    let now_ms = i64::try_from(now).unwrap();
    seed_free(
        &mut store,
        &header("ride-a", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    // A second power sample so the injected trigger names a row of the ride.
    store
        .append(&ride_id("ride-a"), &[power_sample(2, 1_000, 210)])
        .unwrap();
    // A queued sync row and its audit row: both belong to the ride's
    // tombstone transaction and must roll back together with it.
    store
        .enqueue(
            &ride_id("ride-a"),
            DESTINATION,
            now_ms - 1_000,
            "fnv1a64:rollback",
        )
        .unwrap();
    store
        .audit_append(&SyncAuditEntry {
            ride_id: Some(ride_id("ride-a")),
            at_ms: now_ms,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "queue".to_string(),
            outcome: "queued".to_string(),
            http_status: None,
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();
    let record_before = store.read_record(&ride_id("ride-a")).unwrap();
    assert!(record_before.is_some());
    let counts_before: Vec<i64> = RIDE_TABLES
        .iter()
        .map(|table| ride_rows(&path, table, "ride-a"))
        .collect();

    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(
            "CREATE TRIGGER test_block_samples BEFORE DELETE ON ride_samples \
             WHEN OLD.seq = 2 BEGIN SELECT RAISE(ABORT, 'injected halfway failure'); END;",
        )
        .unwrap();
    }
    let error = store
        .delete_ride(&ride_id("ride-a"), true, DeletionReason::Athlete, now)
        .expect_err("the injected failure aborts the transaction");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(
        error.to_string().contains("injected halfway failure"),
        "{error}"
    );

    // The tombstone was rolled back with the rows: nothing about the ride
    // changed, and the ride is still stored and listed.
    assert_eq!(store.ride_deletion(&ride_id("ride-a")).unwrap(), None);
    assert_eq!(
        store.read_record(&ride_id("ride-a")).unwrap(),
        record_before
    );
    assert_eq!(store.read(&ride_id("ride-a")).unwrap().len(), 2);
    assert!(store.finalisation(&ride_id("ride-a")).unwrap().is_some());
    let rides = store
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert_eq!(rides.len(), 1);
    let counts_after: Vec<i64> = RIDE_TABLES
        .iter()
        .map(|table| ride_rows(&path, table, "ride-a"))
        .collect();
    assert_eq!(
        counts_after, counts_before,
        "no ride table lost a row although the transaction rolled back"
    );
    assert!(
        counts_before
            .iter()
            .zip(RIDE_TABLES)
            .any(|(count, table)| *count > 0 && *table == "ride_device_roles"),
        "the seed exercised the role rows"
    );

    // The sync rows rolled back too: the queue row and the state row are
    // still there, the audit row stayed (it is append-only) and the tombstone
    // is absent.
    assert!(
        store
            .queue_row(&ride_id("ride-a"), DESTINATION)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        store
            .ride_state(&ride_id("ride-a"), DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Queued
    );
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 1);
    assert_eq!(ride_rows(&path, "sync_queue", "ride-a"), 1);
    assert_eq!(ride_rows(&path, "ride_sync_state", "ride-a"), 1);

    // With the injection gone the same delete succeeds and clears them.
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("DROP TRIGGER test_block_samples;")
            .unwrap();
    }
    let deletion = store
        .delete_ride(&ride_id("ride-a"), true, DeletionReason::Retention, now)
        .expect("the delete succeeds once the failure is gone");
    assert_eq!(deletion.reason, DeletionReason::Retention);
    assert_eq!(store.read_record(&ride_id("ride-a")).unwrap(), None);
    assert_eq!(
        store.queue_row(&ride_id("ride-a"), DESTINATION).unwrap(),
        None
    );
    assert_eq!(
        store.ride_state(&ride_id("ride-a"), DESTINATION).unwrap(),
        None
    );
    assert_eq!(ride_rows(&path, "sync_queue", "ride-a"), 0);
    assert_eq!(ride_rows(&path, "ride_sync_state", "ride-a"), 0);
    assert_eq!(
        store
            .audit_read(Some(&ride_id("ride-a")))
            .unwrap()
            .entries
            .len(),
        1,
        "the audit row is append-only and stays after the delete"
    );
}

/// BE-67, SYNC-13, ADR-0023: the confirmed delete clears the ride's working
/// sync rows in the same transaction as the tombstone — queue row, per-ride
/// state, conflict row and its insert-only field evidence — while the
/// tombstone and the append-only audit rows remain and another ride's sync
/// rows are untouched.
#[test]
fn a_confirmed_delete_clears_the_rides_sync_rows_and_keeps_the_audit_and_tombstone() {
    const DESTINATION: SyncDestination = SyncDestination::Intervals;
    let dir = TempDir::new("delete-sync");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;
    let now_ms = i64::try_from(now).unwrap();

    let queued = ride_id("ride-queued-sync");
    seed_free(
        &mut store,
        &header("ride-queued-sync", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .enqueue(&queued, DESTINATION, now_ms - 1_000, "fnv1a64:queued")
        .unwrap();
    store
        .audit_append(&SyncAuditEntry {
            ride_id: Some(queued.clone()),
            at_ms: now_ms,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "queue".to_string(),
            outcome: "queued".to_string(),
            http_status: None,
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();

    let synced = ride_id("ride-synced-sync");
    seed_free(
        &mut store,
        &header("ride-synced-sync", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .enqueue(&synced, DESTINATION, now_ms - 1_000, "fnv1a64:synced")
        .unwrap();
    store
        .record_uploaded(&synced, DESTINATION, "i-synced", now_ms)
        .unwrap();
    store
        .audit_append(&SyncAuditEntry {
            ride_id: Some(synced.clone()),
            at_ms: now_ms,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "upload".to_string(),
            outcome: "uploaded".to_string(),
            http_status: Some(201),
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();

    let conflicted = ride_id("ride-conflict-sync");
    seed_free(
        &mut store,
        &header("ride-conflict-sync", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .record_conflict(
            &conflicted,
            DESTINATION,
            SyncConflictReason::RemoteEdited,
            &[SyncConflictField {
                field: "name".to_string(),
                local_value: "Sweet Spot".to_string(),
                remote_value: "Sweet Spot (edited)".to_string(),
            }],
            now_ms,
        )
        .unwrap();
    store
        .audit_append(&SyncAuditEntry {
            ride_id: Some(conflicted.clone()),
            at_ms: now_ms,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "conflict".to_string(),
            outcome: "remoteEdited".to_string(),
            http_status: Some(200),
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();

    let kept = ride_id("ride-sync-kept");
    seed_free(
        &mut store,
        &header("ride-sync-kept", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .enqueue(&kept, DESTINATION, now_ms - 500, "fnv1a64:kept")
        .unwrap();

    // Every working sync table really holds the ride before the delete.
    assert_eq!(ride_rows(&path, "sync_queue", "ride-queued-sync"), 1);
    assert_eq!(ride_rows(&path, "ride_sync_state", "ride-queued-sync"), 1);
    assert_eq!(ride_rows(&path, "ride_sync_state", "ride-synced-sync"), 1);
    assert_eq!(ride_rows(&path, "ride_sync_state", "ride-conflict-sync"), 1);
    assert_eq!(
        ride_rows(&path, "ride_sync_conflicts", "ride-conflict-sync"),
        1
    );
    assert_eq!(
        ride_rows(&path, "ride_sync_conflict_fields", "ride-conflict-sync"),
        1
    );

    for (ride, id) in [
        (&queued, "ride-queued-sync"),
        (&synced, "ride-synced-sync"),
        (&conflicted, "ride-conflict-sync"),
    ] {
        let deletion = store
            .delete_ride(ride, true, DeletionReason::Athlete, now)
            .expect("the confirmed delete succeeds");
        assert_eq!(deletion.ride_id, *ride);
        assert_eq!(store.ride_deletion(ride).unwrap(), Some(deletion));
        assert_eq!(store.queue_row(ride, DESTINATION).unwrap(), None);
        assert_eq!(store.ride_state(ride, DESTINATION).unwrap(), None);
        assert_eq!(store.conflict(ride, DESTINATION).unwrap(), None);
        for table in [
            "sync_queue",
            "ride_sync_state",
            "ride_sync_conflicts",
            "ride_sync_conflict_fields",
        ] {
            assert_eq!(
                ride_rows(&path, table, id),
                0,
                "{table} still carries a row of deleted ride {id}"
            );
        }
        assert_eq!(
            store.audit_read(Some(ride)).unwrap().entries.len(),
            1,
            "the audit rows of {id} remain"
        );
    }
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 0);
    assert!(store.synced_rides(DESTINATION).unwrap().is_empty());
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 1);
    let due = store.due(DESTINATION, now_ms + 3_600_000).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].ride_id, kept, "only the kept ride is due");

    // The other ride's sync rows are untouched.
    assert!(store.queue_row(&kept, DESTINATION).unwrap().is_some());
    assert!(store.ride_state(&kept, DESTINATION).unwrap().is_some());

    // A stale queue row for a tombstoned ride is dropped by `forget_ride`
    // without touching the audit log; the trigger of migration 24 permits the
    // conflict-field delete because the tombstone names the ride.
    store
        .enqueue(&conflicted, DESTINATION, now_ms, "fnv1a64:stale")
        .unwrap();
    store
        .record_conflict(
            &conflicted,
            DESTINATION,
            SyncConflictReason::RemoteMissing,
            &[SyncConflictField {
                field: "name".to_string(),
                local_value: "Sweet Spot".to_string(),
                remote_value: "Sweet Spot (edited)".to_string(),
            }],
            now_ms,
        )
        .unwrap();
    assert_eq!(ride_rows(&path, "sync_queue", "ride-conflict-sync"), 0);
    assert_eq!(ride_rows(&path, "ride_sync_state", "ride-conflict-sync"), 1);
    assert_eq!(
        ride_rows(&path, "ride_sync_conflict_fields", "ride-conflict-sync"),
        1
    );
    store.forget_ride(&conflicted, DESTINATION).unwrap();
    assert_eq!(store.queue_row(&conflicted, DESTINATION).unwrap(), None);
    assert_eq!(store.ride_state(&conflicted, DESTINATION).unwrap(), None);
    assert_eq!(store.conflict(&conflicted, DESTINATION).unwrap(), None);
    assert_eq!(
        ride_rows(&path, "ride_sync_conflict_fields", "ride-conflict-sync"),
        0
    );
    assert_eq!(
        store.audit_read(Some(&conflicted)).unwrap().entries.len(),
        1
    );
}

/// BE-42, ADR-0004 as amended: a tombstoned ride is excluded from history,
/// duplicate candidates, the retention preview and the record reader (detail
/// and export) even if its rows were still present — the tombstone is the
/// authority, not only the missing rows.
#[test]
fn a_tombstone_hides_the_ride_from_every_read() {
    let dir = TempDir::new("tombstone-reads");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;
    seed_free(
        &mut store,
        &header("ride-a", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    seed_free(
        &mut store,
        &header("ride-b", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    assert_eq!(store.duplicate_candidates().unwrap().len(), 1);

    // Write the tombstone alone (simulating a tombstone whose rows were left
    // behind, e.g. by a future restore path).
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute(
            "INSERT INTO ride_deletions (ride_id, deleted_at_ms, reason, content_hash) \
             VALUES ('ride-a', ?1, 'athlete', 'fnv1a64:0123456789abcdef')",
            params![now as i64],
        )
        .unwrap();
    }

    let rides = store
        .list_rides(&RideHistoryQuery {
            range: HistoryRange::All,
            cutoff_epoch_ms: None,
            workout_id: None,
            sort: HistorySort::Newest,
        })
        .unwrap();
    assert_eq!(
        rides.iter().map(|r| r.ride_id.as_str()).collect::<Vec<_>>(),
        vec!["ride-b"],
        "history excludes the tombstoned ride"
    );
    assert_eq!(store.finalisation(&ride_id("ride-a")).unwrap(), None);
    assert_eq!(
        store.read_record(&ride_id("ride-a")).unwrap(),
        None,
        "detail and export read no record of a tombstoned ride"
    );
    assert!(
        store.duplicate_candidates().unwrap().is_empty(),
        "a tombstoned ride is never a duplicate candidate"
    );
    let cutoff = now - DAY_MS;
    let preview = store
        .retention_preview(&RetentionPreviewQuery {
            policy: RetentionPolicy::Months12,
            cutoff_epoch_ms: Some(cutoff),
        })
        .unwrap();
    assert_eq!(
        preview
            .eligible
            .iter()
            .map(RideId::as_str)
            .collect::<Vec<_>>(),
        vec!["ride-b"],
        "the retention preview excludes the tombstoned ride"
    );
    // A ride whose id carries a tombstone is never finalised again.
    let error = store
        .finalise(&ride_id("ride-a"))
        .expect_err("a tombstoned ride is not stored");
    assert!(error.to_string().contains("not stored"), "{error}");
}

/// BE-42, migration 18: the ride tables stay insert-only while no tombstone
/// names the ride, the tombstone is what makes a DELETE legal, the tombstone
/// itself is insert-only, and a deleted ride id is never reused.
#[test]
fn the_tombstone_and_triggers_enforce_the_one_deletion_path() {
    let dir = TempDir::new("schema");
    let path = db_path(&dir);
    let now = 1_800_000_000_000u64;
    {
        let mut store = SqliteStore::open(&path).unwrap();
        seed_rich(
            &mut store,
            "ride-a",
            now - 10 * DAY_MS,
            &starter_templates()[0],
            60_000,
        );
        store
            .delete_ride(&ride_id("ride-a"), true, DeletionReason::Athlete, now)
            .expect("delete the ride");
    }

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 32, "migration 32 is recorded in user_version");

    // `ride_deletions` is a STRICT, typed table with no JSON or BLOB column.
    let mut stmt = raw.prepare("PRAGMA table_info(ride_deletions)").unwrap();
    let columns: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        columns,
        vec![
            ("ride_id".to_string(), "TEXT".to_string()),
            ("deleted_at_ms".to_string(), "INTEGER".to_string()),
            ("reason".to_string(), "TEXT".to_string()),
            ("content_hash".to_string(), "TEXT".to_string()),
        ]
    );
    let table_sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'ride_deletions'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(table_sql.contains("STRICT"), "{table_sql}");

    // `settings.retention_policy` is typed, NOT NULL and defaulted.
    let mut stmt = raw.prepare("PRAGMA table_info(settings)").unwrap();
    let settings: Vec<(String, String, i64, Option<String>)> = stmt
        .query_map([], |row| {
            Ok((row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    let policy = settings
        .iter()
        .find(|(name, _, _, _)| name == "retention_policy")
        .expect("settings.retention_policy exists");
    assert_eq!(policy.1, "TEXT");
    assert_eq!(policy.2, 1, "NOT NULL");
    assert_eq!(policy.3.as_deref(), Some("'keepForever'"));

    // The triggers on a ride table: the UPDATE abort, the tombstone-guarded
    // DELETE abort, the no-reuse insert guard and the max-HR pair guard.
    let mut stmt = raw
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'ride_headers' ORDER BY name",
        )
        .unwrap();
    let triggers: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_headers_import_provenance_insert".to_string(),
            "ride_headers_max_hr_pair_insert".to_string(),
            "ride_headers_no_delete".to_string(),
            "ride_headers_no_update".to_string(),
            "ride_headers_not_deleted_insert".to_string(),
        ]
    );

    // A deleted ride id is never reused.
    let reuse = raw.execute(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
         start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
         start_mode_source, free_ride, plan_checksum) \
         VALUES ('ride-a', 1, 1, 200, 0, 0, 200, 'coggan-friel-5-zone', NULL, 'erg', 'carried', 1, NULL)",
        [],
    );
    assert!(
        reuse.is_err(),
        "a ride id carrying a tombstone cannot be opened again"
    );

    // The tombstone itself is insert-only and refuses a bad reason word.
    let update = raw.execute(
        "UPDATE ride_deletions SET reason = 'retention' WHERE ride_id = 'ride-a'",
        [],
    );
    assert!(update.is_err(), "ride_deletions is insert-only");
    let delete = raw.execute("DELETE FROM ride_deletions WHERE ride_id = 'ride-a'", []);
    assert!(delete.is_err(), "a tombstone is never removed");
    let bad_reason = raw.execute(
        "INSERT INTO ride_deletions (ride_id, deleted_at_ms, reason, content_hash) \
         VALUES ('ride-x', 1, 'bogus', 'fnv1a64:0123456789abcdef')",
        [],
    );
    assert!(
        bad_reason.is_err(),
        "the reason CHECK admits only two words"
    );
    let half_set = raw.execute(
        "INSERT INTO ride_deletions (ride_id, deleted_at_ms, reason, content_hash) \
         VALUES ('ride-y', 1, 'athlete', '   ')",
        [],
    );
    assert!(half_set.is_err(), "an empty content hash is refused");
}

/// BE-42, ADR-0004 as amended: without a tombstone the ride tables still
/// refuse UPDATE and DELETE, and a tombstone row is what makes the DELETE of a
/// ride's rows legal.
#[test]
fn a_ride_delete_without_a_tombstone_still_aborts() {
    let dir = TempDir::new("triggers");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let now = 1_800_000_000_000u64;
    seed_free(
        &mut store,
        &header("ride-a", now - 10 * DAY_MS, &["kickr"]),
        60_000,
    );
    drop(store);

    let raw = Connection::open(&path).unwrap();
    raw.pragma_update(None, "foreign_keys", "ON").unwrap();
    // Without a tombstone every DELETE still aborts, and UPDATE never works.
    for statement in [
        "DELETE FROM ride_samples WHERE ride_id = 'ride-a'",
        "DELETE FROM ride_headers WHERE ride_id = 'ride-a'",
        "DELETE FROM ride_interventions WHERE ride_id = 'ride-a'",
        "UPDATE ride_headers SET started_at_ms = 1 WHERE ride_id = 'ride-a'",
        "UPDATE ride_samples SET power_w = 1 WHERE ride_id = 'ride-a'",
    ] {
        let result = raw.execute(statement, []);
        let error = result.expect_err(&format!("{statement} must abort"));
        assert!(
            error.to_string().contains("ADR-0004"),
            "{statement}: {error}"
        );
    }

    // A tombstone row makes the DELETE legal (the one deletion path's step).
    raw.execute(
        "INSERT INTO ride_deletions (ride_id, deleted_at_ms, reason, content_hash) \
         VALUES ('ride-a', ?1, 'athlete', 'fnv1a64:0123456789abcdef')",
        params![now as i64],
    )
    .unwrap();
    raw.execute("DELETE FROM ride_device_roles WHERE ride_id = 'ride-a'", [])
        .unwrap();
    raw.execute("DELETE FROM ride_devices WHERE ride_id = 'ride-a'", [])
        .unwrap();
    raw.execute("DELETE FROM ride_samples WHERE ride_id = 'ride-a'", [])
        .unwrap();
    raw.execute(
        "DELETE FROM ride_interventions WHERE ride_id = 'ride-a'",
        [],
    )
    .unwrap();
    raw.execute(
        "DELETE FROM ride_finalisations WHERE ride_id = 'ride-a'",
        [],
    )
    .unwrap();
    raw.execute("DELETE FROM ride_headers WHERE ride_id = 'ride-a'", [])
        .unwrap();
    assert_eq!(ride_rows(&path, "ride_headers", "ride-a"), 0);
}
