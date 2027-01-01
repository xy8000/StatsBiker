//! BE-33 — the plan written at Start and the stored record as the summary
//! source (DATA-02, DATA-03, DATA-06, WKT-23).
//!
//! A finished ride's summary — stats, zones, the interval table, the workout
//! name and the graph — is recomputed from the stored record alone: the shell
//! keeps no plan in memory, so dropping the service and reopening the same
//! store returns the same summary byte for byte. A free ride writes no plan
//! row and keeps its empty interval table.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a). Without the
//! feature this target compiles to zero tests, like `recovery.rs`.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{RideId, summarize_ride};
use sb_ipc::summary_dto;
use sb_ports::{ClockPort, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::ManualClock;

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-summary-restart-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>) -> Runtime {
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

#[test]
fn a_finished_planned_ride_summarizes_from_the_stored_record_after_the_shell_is_dropped() {
    let dir = DataDir::new("planned");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("the 60-minute starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).expect("valid ride id");

    for index in 0..4 {
        if index > 0 {
            clock.advance_ms(1_000);
        }
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
    }
    // One Next moves the ride to the second block so the interval table is not
    // just the opening block.
    let stepped = shell.next_block().expect("Next moves to block 1");
    assert_eq!(stepped.block_index, Some(1));

    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id.as_str());
    assert!(summary.finalised);
    assert!(!summary.free_ride);
    assert!(
        !summary.intervals.is_empty(),
        "a planned ride has an interval table"
    );
    assert!(
        summary.workout_name.is_some(),
        "the workout name comes from the stored plan"
    );
    assert_eq!(summary.zones.len(), 7);
    assert!(!summary.graph.points.is_empty());
    shell.shutdown();
    drop(shell);

    // The service is gone: only the SQLite store remains. Reading the record
    // back and summarizing it with NO in-memory plan — the legacy plan
    // argument is `None` — returns the same summary, interval rows included.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the record reads back")
        .expect("the ride is stored");
    let plan = record
        .plan
        .as_ref()
        .expect("the stored record carries its plan");
    assert_eq!(
        Some(plan.plan_checksum),
        record.header.plan_checksum,
        "the stored snapshot and the header's plan checksum agree"
    );
    assert_eq!(
        plan.blocks.len(),
        summary.intervals.len(),
        "the interval rows are the stored plan's blocks"
    );
    assert_eq!(plan.workout_name, summary.workout_name.clone().unwrap());
    let recomputed = summary_dto(
        &summarize_ride(&record, None, true),
        &sb_app::power_curve_max(&store).unwrap(),
    );
    assert_eq!(
        recomputed, summary,
        "stats, zones, interval rows and graph survive the restart unchanged"
    );
    assert_eq!(
        recomputed.intervals, summary.intervals,
        "the interval table is recomputed from the stored plan"
    );
    assert_eq!(recomputed.graph, summary.graph);
}

#[test]
fn a_free_ride_writes_no_plan_row_and_still_has_no_intervals() {
    let dir = DataDir::new("free");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    let running = shell.start_free_ride().expect("the free ride starts");
    let ride_id =
        RideId::new(running.ride_id.expect("the free ride opens a ride")).expect("valid ride id");
    assert_eq!(shell.pump(1).expect("a sample commits"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("a sample commits"), 1);
    let summary = shell.finish_ride().expect("finish finalises the free ride");
    assert!(summary.free_ride);
    assert!(summary.intervals.is_empty(), "a free ride has no intervals");
    assert_eq!(summary.workout_name, None);
    shell.shutdown();
    drop(shell);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the record reads back")
        .expect("the free ride is stored");
    assert!(
        record.plan.is_none(),
        "a free ride stores no plan row (plan: None)"
    );
    assert!(record.header.free_ride);
    let recomputed = summary_dto(
        &summarize_ride(&record, None, true),
        &sb_app::power_curve_max(&store).unwrap(),
    );
    assert_eq!(
        recomputed, summary,
        "the stored free ride summarizes the same"
    );
    assert!(recomputed.intervals.is_empty());
}
