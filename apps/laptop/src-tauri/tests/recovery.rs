//! BE-27 — recovery of an unfinished ride on restart through the command
//! surface (DATA-01, DATA-02, NFR-02, PLT-15 §8.6).
//!
//! A ride that is left without a finish — a crash, a kill, a power cut — is
//! recovered at the next app start over the real SQLite store in a temporary
//! data dir: the ride reads back to its last committed batch, the silence to
//! the restart is on record as an `app_restart` gap, the home screen offers
//! the ride (`unfinishedRideId`), `Resume` continues the same ride id and
//! `Start fresh` finalises it before a new id is minted. Nothing here reads
//! wall time: the restarted process gets a manual clock whose epoch is the
//! restart moment.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a). Without the
//! feature this target compiles to zero tests, like `flow_commands.rs`.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{EndedBy, GapCause, InterventionKind, RideId, summarize_ride};
use sb_ipc::summary_dto;
use sb_ports::{ClockPort, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::ManualClock;

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-recovery-{tag}-{}", std::process::id()));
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
/// The wall clock of the restarted process: 10 s after the ride started.
const RESTART_EPOCH_MS: u64 = EPOCH_MS + 10_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

/// One process over `dir` with its own hand-advanced clock. The restarted
/// process is the same call with a later `epoch_ms`.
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

fn open_shell(dir: &DataDir, epoch_ms: u64) -> (Shell, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(epoch_ms));
    let shell = Shell::from_runtime(runtime_in(dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    shell.start_remembered_devices();
    assert!(
        shell.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );
    (shell, clock)
}

/// Drive one process up to the crash point: pair, choose, GO and `samples`
/// committed 1 Hz samples (at 0, 1 000, … ms), then the process disappears
/// without finishing the ride. Returns the ride id.
fn ride_until_crash(dir: &DataDir, samples: usize) -> String {
    let (shell, clock) = open_shell(dir, EPOCH_MS);
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("the 60-minute starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = running.ride_id.expect("GO opens the ride");
    assert_eq!(ride_id, format!("ride-{EPOCH_MS}"));
    for index in 0..samples {
        if index > 0 {
            clock.advance_ms(1_000);
        }
        assert_eq!(shell.pump(1).expect("a sample commits"), 1);
    }
    shell.shutdown();
    drop(shell);
    ride_id
}

#[test]
fn a_crashed_ride_is_offered_on_restart_and_resumed_on_the_same_ride_id() {
    let dir = DataDir::new("resume");
    let ride_id = ride_until_crash(&dir, 3);
    let ride = RideId::new(ride_id.clone()).unwrap();

    // A crash of the writer is the store's business (BE-03): what is left is
    // the ride's last committed batch.
    {
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        assert_eq!(
            store.unfinished_ride().unwrap(),
            Some(ride.clone()),
            "the ride is stored unfinished"
        );
    }

    // First restart: the home screen offers the recovered ride and the gap to
    // the restart is recorded with cause — no synthetic sample, no new ride.
    let (reopened, restart_clock) = open_shell(&dir, RESTART_EPOCH_MS);
    let home = reopened.home_state().expect("home reads");
    assert_eq!(home.unfinished_ride_id.as_deref(), Some(ride_id.as_str()));
    assert!(
        !home.can_free_ride,
        "the free-ride entry waits for the Resume / Start fresh decision"
    );
    assert_eq!(
        home.devices.len(),
        1,
        "the remembered trainer reconnects at start (DEV-11)"
    );
    let stored = {
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        store
            .read_record(&ride)
            .expect("the record reads back")
            .expect("the ride is stored")
    };
    assert_eq!(
        stored.samples.len(),
        3,
        "recovered to the last committed sample"
    );
    assert_eq!(
        stored.plan.as_ref().map(|plan| plan.plan_checksum),
        stored.header.plan_checksum,
        "the stored plan snapshot and the header's plan checksum agree"
    );
    assert_eq!(stored.gaps.len(), 1, "one restart gap");
    let gap = &stored.gaps[0];
    assert_eq!(gap.cause, GapCause::AppRestart);
    assert_eq!(
        gap.start.as_millis(),
        2_000,
        "from the last committed sample"
    );
    assert_eq!(gap.end.as_millis(), 10_000, "to the restart");
    assert_eq!(gap.missed_count(), 7);

    // A second start of the same unfinished ride offers the same ride and
    // writes no duplicate gap, no duplicate ride.
    {
        let (second, _) = open_shell(&dir, RESTART_EPOCH_MS + 5_000);
        let second_home = second.home_state().expect("home reads");
        assert_eq!(
            second_home.unfinished_ride_id.as_deref(),
            Some(ride_id.as_str()),
            "restarting twice offers the same ride id"
        );
        second.shutdown();
    }
    {
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        let record = store.read_record(&ride).unwrap().unwrap();
        assert_eq!(
            record.gaps.len(),
            1,
            "no duplicate gap on the second restart"
        );
        assert_eq!(
            store.unfinished_ride().unwrap(),
            Some(ride.clone()),
            "no second ride was opened by the second start"
        );
    }

    // GO is refused while the unfinished ride waits: no second ride is created.
    reopened
        .choose_workout("starter-over-under-3x12")
        .expect("the chooser still works");
    let refused = reopened.go(None).expect_err("GO is refused");
    assert!(
        refused.message.contains("unfinished ride") && !refused.retryable,
        "{:?}",
        refused
    );

    // Resume continues the same ride id on the same record.
    let running = reopened
        .resume_unfinished_ride(&ride_id)
        .expect("Resume continues the ride");
    assert_eq!(running.state, "running");
    assert_eq!(running.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(running.samples, 3, "the recovered samples are the ride's");
    assert_eq!(
        running.elapsed_ms, 10_000,
        "the ride clock continues at the restart"
    );
    assert_eq!(
        running.workout_id.as_deref(),
        Some("starter-over-under-3x12"),
        "Resume restores the stored plan's workout"
    );
    let plan = running
        .plan
        .as_ref()
        .expect("the interval queue is restored");
    assert_eq!(plan.workout_id, "starter-over-under-3x12");
    assert_eq!(plan.total_duration_s, 3_600);
    assert_eq!(
        stored.header.plan_checksum.unwrap().to_string(),
        plan.checksum,
        "the resumed plan is the stored plan the header's checksum names"
    );
    assert_eq!(running.block_index, Some(0), "still in the 10 min warm-up");
    assert_eq!(running.block_count, plan.blocks.len());
    assert_eq!(
        running.target_w,
        Some(111),
        "warm-up ramp 55→70 % at 10 s of 600 s: 110 + 30 × 10/600 = 110.5 → 111 W"
    );
    assert_eq!(
        running.written_target_w,
        Some(111),
        "the ERG setpoint is written at resume"
    );
    let live = running.live.as_ref().expect("a live readout");
    assert_eq!(live.block_remaining_ms, 590_000, "600 s block, 10 s done");
    assert_eq!(live.workout_remaining_ms, 3_590_000);
    assert!(
        !live.overview.is_empty(),
        "the workout screen has its queue"
    );
    assert!(reopened.tick_thread_running());
    assert_eq!(
        reopened.home_state().unwrap().unfinished_ride_id,
        None,
        "the offer is resolved while the ride runs"
    );

    // The next second records on the same ride, after the gap's end.
    restart_clock.advance_ms(1_000);
    assert_eq!(reopened.pump(1).expect("a sample commits"), 1);
    {
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        let record = store.read_record(&ride).unwrap().unwrap();
        assert_eq!(record.samples.len(), 4);
        assert_eq!(record.samples[3].seq, 4, "the sequence carries on");
        assert_eq!(
            record.samples[3].at.as_millis(),
            11_000,
            "after the restart gap, never inside it"
        );
        assert_eq!(
            record.gaps.len(),
            1,
            "the resumed sample closes no second gap"
        );
    }

    // Finish finalises the same ride; the summary is recomputed from the raw
    // log — the recovered samples included — and a third process is offered
    // nothing. The interval table and workout name come from the stored plan
    // snapshot (BE-33): the resumed ride carried it in memory and the record
    // carries it after the service is gone.
    let summary = reopened.finish_ride().expect("the resumed ride ends");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised);
    assert_eq!(
        summary.graph.points.len(),
        4,
        "the summary is recomputed from the raw log (3 recovered + 1 resumed)"
    );
    assert_eq!(summary.avg_power_w, Some(110), "55 % of 200 W, the warm-up");
    assert_eq!(
        summary.intervals.len(),
        plan.blocks.len(),
        "restart recovery of an interrupted planned ride returns its interval table"
    );
    assert!(!summary.intervals.is_empty());
    assert_eq!(
        summary.workout_name, running.name,
        "the workout name comes from the stored plan"
    );
    reopened.shutdown();
    drop(reopened);

    let (third, _) = open_shell(&dir, RESTART_EPOCH_MS + 60_000);
    let home = third.home_state().expect("home reads");
    assert_eq!(
        home.unfinished_ride_id, None,
        "a finished ride is not offered"
    );
    assert!(home.can_free_ride);
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    assert_eq!(store.unfinished_ride().unwrap(), None);
    let record = store.read_record(&ride).unwrap().unwrap();
    assert_eq!(
        summary_dto(
            &summarize_ride(&record, None, true),
            &sb_app::power_curve_max(&store).unwrap()
        ),
        summary,
        "the reopened store summarizes the resumed ride identically with no in-memory plan"
    );
    third.shutdown();
}

#[test]
fn start_fresh_finalises_the_recovered_ride_before_a_new_ride_is_minted() {
    let dir = DataDir::new("fresh");
    let ride_id = ride_until_crash(&dir, 2);
    let ride = RideId::new(ride_id.clone()).unwrap();

    let (reopened, _) = open_shell(&dir, RESTART_EPOCH_MS);
    assert_eq!(
        reopened.home_state().unwrap().unfinished_ride_id.as_deref(),
        Some(ride_id.as_str())
    );

    // Start fresh finalises the recovered ride and answers with the summary
    // recomputed from the raw stored record (DATA-06).
    let summary = reopened.start_fresh().expect("Start fresh finalises");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised);
    assert_eq!(
        summary.duration_ms, 10_000,
        "the ride ends where the app came back (the ended-by mark)"
    );
    assert_eq!(summary.graph.points.len(), 2);
    assert_eq!(summary.avg_power_w, Some(110));
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        let record = store.read_record(&ride).unwrap().unwrap();
        let plan = record
            .plan
            .as_ref()
            .expect("the interrupted planned ride stored its plan snapshot at Start");
        assert!(
            !summary.intervals.is_empty(),
            "Start fresh returns the interval table of the stored plan"
        );
        assert_eq!(
            summary.intervals.len(),
            plan.blocks.len(),
            "one interval row per stored plan block"
        );
        assert_eq!(
            summary.workout_name.as_deref(),
            Some(plan.workout_name.as_str()),
            "the workout name comes from the stored plan"
        );
        assert_eq!(
            record
                .interventions
                .iter()
                .filter(|row| matches!(row.kind, InterventionKind::EndedBy(EndedBy::Athlete)))
                .count(),
            1,
            "one ended-by mark at the restart moment"
        );
        assert_eq!(
            store.unfinished_ride().unwrap(),
            None,
            "the recovered ride is finalised"
        );
        let first = store.finalise(&ride).unwrap();
        let second = store.finalise(&ride).unwrap();
        assert_eq!(first, second, "the recovered ride's finalise is idempotent");
    }
    let home = reopened.home_state().expect("home reads");
    assert_eq!(home.unfinished_ride_id, None);
    assert!(home.can_free_ride, "the free ride is offered again");
    let again = reopened
        .start_fresh()
        .expect_err("nothing left to finalise");
    assert!(
        again.message.contains("no unfinished ride") && !again.retryable,
        "{:?}",
        again
    );

    // Only now does a new ride start — and it gets a new id, never the
    // recovered one.
    reopened
        .choose_workout("starter-over-under-3x12")
        .expect("choose the next workout");
    let next = reopened.go(None).expect("a new ride starts");
    let next_id = next.ride_id.expect("the new ride has its own id");
    assert_eq!(next_id, format!("ride-{RESTART_EPOCH_MS}"));
    assert_ne!(next_id, ride_id);
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    assert_eq!(
        store.unfinished_ride().unwrap(),
        Some(RideId::new(next_id.clone()).unwrap()),
        "the old ride stays finalised; the new ride is the only unfinished one"
    );
    assert_eq!(
        store.read_record(&ride).unwrap().unwrap().samples.len(),
        2,
        "the recovered ride's record was never appended to after Start fresh"
    );
    reopened.shutdown();
}

#[test]
fn a_finished_ride_is_not_offered_on_restart_and_no_gap_is_invented() {
    let dir = DataDir::new("finished");
    let (shell, clock) = open_shell(&dir, EPOCH_MS);
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("choose");
    let running = shell.go(None).expect("GO opens the ride");
    let ride_id = RideId::new(running.ride_id.expect("ride id")).unwrap();
    assert_eq!(shell.pump(1).unwrap(), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).unwrap(), 1);
    let summary = shell.finish_ride().expect("the ride finishes");
    assert_eq!(summary.ride_id, ride_id.as_str());
    shell.shutdown();
    drop(shell);

    let (reopened, _) = open_shell(&dir, RESTART_EPOCH_MS);
    let home = reopened.home_state().expect("home reads");
    assert_eq!(
        home.unfinished_ride_id, None,
        "a finished ride is no unfinished ride"
    );
    assert!(home.can_free_ride);
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store.read_record(&ride_id).unwrap().unwrap();
    assert!(
        record.gaps.is_empty(),
        "no restart gap is invented for a finalised ride"
    );
    assert_eq!(record.samples.len(), 2);
    assert_eq!(store.unfinished_ride().unwrap(), None);
    reopened.shutdown();
}
