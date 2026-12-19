//! Proves the SQLite ride-history query (BE-34, DATA-03, Q31 = a, Q33 = a):
//! the shared port contract, the 200-ride synthetic listing with exact
//! expected ids for the 30-day filter, template filter and both sorts, the
//! plan-less and free ride rows, and the query time in the test harness.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rusqlite::{Connection, params};
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{RIDE_RECORD_SCHEMA_VERSION, ZONE_MODEL};
use sb_ports::{HistoryPort, HistoryRange, HistorySort, PortError, RideHistoryQuery};
use sb_testkit::history_port_contract;

const BASE_NOW_MS: u64 = 1_800_000_000_000;
const DAY_MS: u64 = 86_400_000;
const HOUR_MS: u64 = 3_600_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-history-{tag}-{}-{}",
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

#[test]
fn the_sqlite_store_passes_the_history_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    history_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("history-contract-{next}.db"));
        SqliteStore::open(&path).expect("open fresh database")
    });
}

#[derive(Debug, Clone)]
struct SeedRide {
    ride_id: String,
    started_at: u64,
    ended_at: u64,
    duration_ms: i64,
    work_kj: Option<i64>,
    avg_power_w: Option<i64>,
    free_ride: bool,
    workout: Option<(String, String)>,
}

fn query(
    range: HistoryRange,
    cutoff_epoch_ms: Option<u64>,
    workout_id: Option<&str>,
    sort: HistorySort,
) -> RideHistoryQuery {
    RideHistoryQuery {
        range,
        cutoff_epoch_ms,
        workout_id: workout_id.map(str::to_string),
        sort,
    }
}

#[test]
fn two_hundred_seeded_rides_filter_and_sort_to_exact_ids_under_50_ms() {
    let dir = TempDir::new("seeded200");
    let path = db_path(&dir);

    // Migrate a fresh database through the public adapter first.
    drop(SqliteStore::open(&path).expect("migrate a fresh database"));

    // Seed 200 synthetic finalised rides in one transaction: headers, plans
    // for the planned ones (none for the plan-less and free rides), and the
    // finalisation index rows the history query reads. The rows carry no
    // samples, so any summary recomputation would return duration 0 and no
    // work or power — the history must return the stored index values.
    let mut seeds: Vec<SeedRide> = Vec::new();
    let conn = Connection::open(&path).expect("open raw connection for seeding");
    conn.execute_batch("BEGIN").unwrap();
    {
        let mut insert_header = conn
            .prepare(
                "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
                 start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
                 start_mode_source, free_ride, plan_checksum) \
                 VALUES (?1, ?2, ?3, 200, 0, 0, 200, ?4, NULL, 'erg', 'carried', ?5, ?6)",
            )
            .unwrap();
        let mut insert_plan = conn
            .prepare(
                "INSERT INTO ride_plans (ride_id, workout_id, workout_name, repeat_count, \
                 total_duration_s, plan_checksum) VALUES (?1, ?2, ?3, NULL, 600, ?4)",
            )
            .unwrap();
        let mut insert_finalisation = conn
            .prepare(
                "INSERT INTO ride_finalisations (ride_id, ended_at_ms, duration_ms, work_kj, \
                 avg_power_w, finalised_seq, content_hash, finalised_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7)",
            )
            .unwrap();

        for i in 0..200u64 {
            let ride_id = format!("ride-{i:03}");
            let started_at = BASE_NOW_MS - i * 12 * HOUR_MS;
            let duration_ms = 600_000 + i as i64 * 7_000;
            let ended_at = started_at + duration_ms as u64;
            let is_free = i % 17 == 5;
            let is_planless = !is_free && i % 23 == 7;
            let workout = if is_free || is_planless {
                None
            } else {
                let index = i % 4;
                Some((format!("w{index}"), format!("Workout {index}")))
            };
            let plans_checksum = workout.as_ref().map(|_| format!("fnv1a64:{i:016x}"));
            let (work_kj, avg_power_w) = if i % 5 == 0 {
                (None, None)
            } else {
                (Some(10 + i as i64 * 3), Some(150 + (i % 100) as i64))
            };

            insert_header
                .execute(params![
                    ride_id,
                    i64::from(RIDE_RECORD_SCHEMA_VERSION),
                    started_at as i64,
                    ZONE_MODEL,
                    if is_free { 1 } else { 0 },
                    plans_checksum.as_deref(),
                ])
                .unwrap();
            if let Some((workout_id, workout_name)) = &workout {
                insert_plan
                    .execute(params![
                        ride_id,
                        workout_id,
                        workout_name,
                        plans_checksum.as_deref(),
                    ])
                    .unwrap();
            }
            insert_finalisation
                .execute(params![
                    ride_id,
                    ended_at as i64,
                    duration_ms,
                    work_kj,
                    avg_power_w,
                    format!("hash-{i}"),
                    ended_at as i64,
                ])
                .unwrap();
            seeds.push(SeedRide {
                ride_id,
                started_at,
                ended_at,
                duration_ms,
                work_kj,
                avg_power_w,
                free_ride: is_free,
                workout,
            });
        }

        // An interrupted ride: header and plan exist, no finalisation row.
        // It must be absent from every listing, and its template must not be
        // offered by list_workouts.
        let hidden_checksum = "fnv1a64:ffffffffffffffff";
        insert_header
            .execute(params![
                "ride-interrupted",
                i64::from(RIDE_RECORD_SCHEMA_VERSION),
                (BASE_NOW_MS + HOUR_MS) as i64,
                ZONE_MODEL,
                0,
                hidden_checksum,
            ])
            .unwrap();
        insert_plan
            .execute(params![
                "ride-interrupted",
                "w-hidden",
                "Hidden Workout",
                hidden_checksum,
            ])
            .unwrap();
    }
    conn.execute_batch("COMMIT").unwrap();
    drop(conn);

    let store = SqliteStore::open(&path).expect("reopen seeded database");
    let cutoff = BASE_NOW_MS - 30 * DAY_MS;
    let expected = |range_cutoff: Option<u64>, workout: Option<&str>, sort: HistorySort| {
        let mut rows: Vec<&SeedRide> = seeds
            .iter()
            .filter(|seed| {
                range_cutoff.is_none_or(|bound| seed.ended_at >= bound)
                    && workout.is_none_or(|filter| {
                        seed.workout
                            .as_ref()
                            .is_some_and(|(workout_id, _)| workout_id == filter)
                    })
            })
            .collect();
        rows.sort_by(|a, b| {
            let order = a
                .started_at
                .cmp(&b.started_at)
                .then_with(|| a.ride_id.cmp(&b.ride_id));
            match sort {
                HistorySort::Newest => order.reverse(),
                HistorySort::Oldest => order,
            }
        });
        rows.iter()
            .map(|seed| seed.ride_id.clone())
            .collect::<Vec<_>>()
    };
    let ids = |rides: &[sb_ports::HistoryRide]| {
        rides
            .iter()
            .map(|ride| ride.ride_id.as_str().to_string())
            .collect::<Vec<_>>()
    };

    let all_newest = store
        .list_rides(&query(HistoryRange::All, None, None, HistorySort::Newest))
        .unwrap();
    assert_eq!(ids(&all_newest), expected(None, None, HistorySort::Newest));
    assert_eq!(all_newest.len(), 200);
    assert!(!ids(&all_newest).contains(&"ride-interrupted".to_string()));
    assert_eq!(
        ids(&all_newest),
        [expected(None, None, HistorySort::Oldest)]
            .into_iter()
            .flatten()
            .rev()
            .collect::<Vec<_>>(),
        "newest is the exact reverse of oldest"
    );

    let all_oldest = store
        .list_rides(&query(HistoryRange::All, None, None, HistorySort::Oldest))
        .unwrap();
    assert_eq!(ids(&all_oldest), expected(None, None, HistorySort::Oldest));

    let days30_expected = expected(Some(cutoff), None, HistorySort::Newest);
    assert!(
        !days30_expected.is_empty() && days30_expected.len() < 200,
        "the 30-day window must actually narrow the 200 seeded rides"
    );
    let days30 = store
        .list_rides(&query(
            HistoryRange::Days30,
            Some(cutoff),
            None,
            HistorySort::Newest,
        ))
        .unwrap();
    assert_eq!(ids(&days30), days30_expected);

    let template_expected = expected(None, Some("w2"), HistorySort::Newest);
    assert!(!template_expected.is_empty());
    let template = store
        .list_rides(&query(
            HistoryRange::All,
            None,
            Some("w2"),
            HistorySort::Newest,
        ))
        .unwrap();
    assert_eq!(ids(&template), template_expected);
    assert!(template.iter().all(|ride| {
        ride.has_plan
            && !ride.free_ride
            && ride.workout_id.as_ref().map(|id| id.as_str()) == Some("w2")
    }));

    let template_days30 = store
        .list_rides(&query(
            HistoryRange::Days30,
            Some(cutoff),
            Some("w2"),
            HistorySort::Newest,
        ))
        .unwrap();
    assert_eq!(
        ids(&template_days30),
        expected(Some(cutoff), Some("w2"), HistorySort::Newest)
    );

    // The history row carries the stored index values, not a recomputed summary.
    let seed_001 = seeds
        .iter()
        .find(|seed| seed.ride_id == "ride-001")
        .unwrap();
    let row_001 = all_newest
        .iter()
        .find(|ride| ride.ride_id.as_str() == "ride-001")
        .unwrap();
    assert_eq!(row_001.duration_ms, seed_001.duration_ms as u64);
    assert_eq!(row_001.work_kj, seed_001.work_kj.map(|value| value as u32));
    assert_eq!(
        row_001.avg_power_w.map(|watts| i64::from(watts.value())),
        seed_001.avg_power_w
    );
    assert_eq!(
        row_001.workout_id.as_ref().map(|id| id.as_str()),
        Some("w1")
    );
    assert_eq!(row_001.workout_name.as_deref(), Some("Workout 1"));
    assert!(row_001.has_plan && !row_001.free_ride);
    assert!(row_001.merged_from.is_empty());

    // A plan-less (pre-v0.2 backfilled) ride: no plan row, no workout name,
    // listed under All only.
    let planless_seed = seeds
        .iter()
        .find(|seed| !seed.free_ride && seed.workout.is_none())
        .expect("a plan-less ride was seeded");
    let planless_row = all_newest
        .iter()
        .find(|ride| ride.ride_id.as_str() == planless_seed.ride_id)
        .unwrap();
    assert!(!planless_row.has_plan && !planless_row.free_ride);
    assert_eq!(planless_row.workout_id, None);
    assert_eq!(planless_row.workout_name, None);
    assert_eq!(planless_row.duration_ms, planless_seed.duration_ms as u64);

    // A free ride: no plan either, flagged free.
    let free_seed = seeds.iter().find(|seed| seed.free_ride).unwrap();
    let free_row = all_newest
        .iter()
        .find(|ride| ride.ride_id.as_str() == free_seed.ride_id)
        .unwrap();
    assert!(free_row.free_ride && !free_row.has_plan);
    assert_eq!(free_row.workout_id, None);
    assert_eq!(free_row.workout_name, None);

    // The template chip: distinct over finalised rides, never the unfinished
    // ride's template.
    let workouts = store.list_workouts().unwrap();
    assert_eq!(
        workouts
            .iter()
            .map(|workout| workout.workout_id.as_str().to_string())
            .collect::<Vec<_>>(),
        vec!["w0", "w1", "w2", "w3"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
    );
    assert!(
        workouts
            .iter()
            .all(|workout| workout.workout_id.as_str() != "w-hidden")
    );

    // A Days30 query without the use case's cutoff is a loud store error.
    let error = store
        .list_rides(&query(
            HistoryRange::Days30,
            None,
            None,
            HistorySort::Newest,
        ))
        .expect_err("missing cutoff is refused");
    assert!(matches!(error, PortError::Store(_)));

    // One query with no per-row recompute: warm the statement cache, then
    // time a single full listing.
    let _ = store
        .list_rides(&query(HistoryRange::All, None, None, HistorySort::Newest))
        .unwrap();
    let started = Instant::now();
    let timed = store
        .list_rides(&query(HistoryRange::All, None, None, HistorySort::Newest))
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(ids(&timed), expected(None, None, HistorySort::Newest));
    assert!(
        elapsed < Duration::from_millis(50),
        "history query over 200 rides took {elapsed:?} (limit 50 ms)"
    );
}
