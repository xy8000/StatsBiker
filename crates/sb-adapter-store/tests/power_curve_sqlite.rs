//! DATA-15 (issue 788): the SQLite store's narrowed `finalised_power_series`
//! read behind the all-workouts Max curve — one query over the counted rides'
//! power rows (finalised, no tombstone, not a merged duplicate), plus the
//! loud corruption guards.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    ControlMode, DeviceId, EndedBy, InterventionKind, Metric, Millis, RideHeader, RideId,
    RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{DeletionReason, DuplicatesPort, PortError, RetentionPort, RideLogPort};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-power-curve-{tag}-{}-{}",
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
    Watt::new(value).expect("in range")
}

fn header(ride: &RideId, started_at_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_free_ride()
}

fn power_sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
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

fn heart_rate_sample(seq: u64, t_ms: i64) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("strap"), Metric::HeartRate),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(140),
        speed_kmh: None,
    }
}

/// Open a free ride at `started_at_ms`, append `samples`, end it at
/// `duration_ms` and — when `finalise` is true — finalise it.
fn seed_ride(
    store: &mut SqliteStore,
    id: &str,
    started_at_ms: u64,
    samples: &[Sample],
    duration_ms: i64,
    finalise: bool,
) -> RideId {
    let ride = RideId::new(id).expect("a valid ride id");
    store.open_ride(&header(&ride, started_at_ms)).unwrap();
    store.append(&ride, samples).unwrap();
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(duration_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    if finalise {
        store.finalise(&ride).unwrap();
    }
    ride
}

/// DATA-15: `finalised_power_series` returns the power rows of every counted
/// ride in `seq` order with the finalisation's duration — the finalised
/// ride only: an unfinished ride, a tombstoned ride, a merged duplicate and
/// a ride without power are all absent, and the primary of a merge stays.
#[test]
fn finalised_power_series_returns_only_the_counted_rides_power_rows() {
    let dir = TempDir::new("counted");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).expect("open fresh database");

    // The counted ride: power rows interleaved with a heart-rate row (only
    // the power rows come back, in stored seq order), duration 3 s.
    let counted = seed_ride(
        &mut store,
        "ride-counted",
        1_796_000_000_000,
        &[
            power_sample(1, 0, 200),
            heart_rate_sample(2, 500),
            power_sample(3, 1_000, 210),
            power_sample(4, 2_000, 220),
        ],
        3_000,
        true,
    );
    // An unfinished ride with power: never finalised, absent.
    seed_ride(
        &mut store,
        "ride-unfinished",
        1_796_000_100_000,
        &[power_sample(1, 0, 500)],
        1_000,
        false,
    );
    // A finalised ride without power: absent.
    seed_ride(
        &mut store,
        "ride-no-power",
        1_796_000_200_000,
        &[heart_rate_sample(1, 0), heart_rate_sample(2, 1_000)],
        2_000,
        true,
    );
    // A finalised ride deleted through the confirmed path: tombstoned, absent.
    let deleted = seed_ride(
        &mut store,
        "ride-deleted",
        1_796_000_300_000,
        &[power_sample(1, 0, 600)],
        1_000,
        true,
    );
    store
        .delete_ride(&deleted, true, DeletionReason::Athlete, 1_796_000_400_000)
        .unwrap();
    // A finalised ride merged as a duplicate: absent; its primary stays.
    let primary = seed_ride(
        &mut store,
        "ride-primary",
        1_796_000_500_000,
        &[power_sample(1, 0, 300)],
        1_000,
        true,
    );
    let duplicate = seed_ride(
        &mut store,
        "ride-duplicate",
        1_796_000_600_000,
        &[power_sample(1, 0, 350)],
        1_000,
        true,
    );
    store
        .merge_rides(&primary, &duplicate, 1_796_000_700_000)
        .unwrap();

    let series = store.finalised_power_series().expect("the read answers");
    let ids: Vec<&str> = series.iter().map(|ride| ride.ride.as_str()).collect();
    assert_eq!(
        ids,
        vec!["ride-counted", "ride-primary"],
        "only the counted rides: finalised, no tombstone, not a merged \
         duplicate; the primary of the merge stays and no-power is absent"
    );

    let first = &series[0];
    assert_eq!(first.ride, counted);
    assert_eq!(first.duration_ms, 3_000, "the finalisation's duration");
    assert_eq!(
        first
            .samples
            .iter()
            .map(|sample| (sample.seq, sample.power.map(|w| w.value())))
            .collect::<Vec<_>>(),
        vec![(1, Some(200)), (3, Some(210)), (4, Some(220))],
        "the stored power rows in seq order; the heart-rate row is not returned"
    );
    let second = &series[1];
    assert_eq!(second.ride, primary);
    assert_eq!(second.duration_ms, 1_000);
    assert_eq!(second.samples.len(), 1);
    assert_eq!(second.samples[0].power, Some(watts(300)));
}

/// Plant one raw header + power sample + finalisation row on a fresh store
/// (check constraints off) and return the opened store plus its path.
fn plant_raw_ride(tag: &str, ride_id: &str, duration_ms: i64) -> (TempDir, SqliteStore) {
    let dir = TempDir::new(tag);
    let path = db_path(&dir);
    let store = SqliteStore::open(&path).expect("open fresh database");
    let raw = Connection::open(&path).expect("a raw connection for the planted rows");
    raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    raw.execute(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
         start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
         start_mode_source) VALUES (?1, 1, 0, 225, 0, 0, 225, 'zones v1', NULL, 'sim', 'override')",
        [ride_id],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
         cadence_rpm, heart_rate_bpm, speed_kmh) VALUES (?1, 1, 0, 'kickr', 'power', 200, \
         NULL, NULL, NULL)",
        [ride_id],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO ride_finalisations (ride_id, ended_at_ms, duration_ms, work_kj, \
         avg_power_w, finalised_seq, content_hash, finalised_at_ms) VALUES (?1, 0, ?2, NULL, \
         NULL, 1, 'fnv1a64:test', 0)",
        rusqlite::params![ride_id, duration_ms],
    )
    .unwrap();
    (dir, store)
}

/// DATA-15: a negative stored duration is a loud `PortError::Store` error
/// naming the column, never a silent series.
#[test]
fn finalised_power_series_refuses_a_corrupt_duration() {
    let (_dir, store) = plant_raw_ride("negative-duration", "ride-negative-duration", -1);
    let error = store
        .finalised_power_series()
        .expect_err("a negative duration is corrupt");
    assert!(
        matches!(&error, PortError::Store(message) if message.contains("ride_finalisations.duration_ms")),
        "the error names the corrupt column: {error:?}"
    );
}

/// DATA-15: a blank stored ride id is a loud `PortError::Store` error naming
/// the column, never a silent series.
#[test]
fn finalised_power_series_refuses_a_blank_ride_id() {
    let (_dir, store) = plant_raw_ride("blank-id", "   ", 1_000);
    let error = store
        .finalised_power_series()
        .expect_err("a blank ride id is corrupt");
    assert!(
        matches!(&error, PortError::Store(message) if message.contains("ride_samples.ride_id")),
        "the error names the corrupt ride id column: {error:?}"
    );
}
