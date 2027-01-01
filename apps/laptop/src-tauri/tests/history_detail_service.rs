//! BE-35 — the shell's `ride_history` and `ride_detail` methods in the
//! default build (DATA-03, DATA-04, ANA-10, RC-04, RC-05).
//!
//! The feature-complete flow tests live in `history_detail.rs` behind the
//! `sim` feature; this target drives the same shell methods without a trainer
//! adapter, seeding a real temp store directly and pairing the shell with the
//! testkit's fake trainer. That is the build the workspace test and coverage
//! jobs run, so the service-layer branches and wire mappings are exercised
//! there too.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    build_plan, ride_export, starter_templates, summarize_ride,
};
use sb_ipc::{HistoryQueryDto, history_dto};
use sb_ports::{HistoryRange, HistorySort, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-history-detail-service-{tag}-{}",
            std::process::id()
        ));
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
const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 86_400_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn query(range: &str, workout_id: Option<&str>, sort: &str) -> HistoryQueryDto {
    HistoryQueryDto {
        range: range.to_owned(),
        workout_id: workout_id.map(str::to_owned),
        sort: sort.to_owned(),
    }
}

fn trainer_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Seed a finalised planned ride straight into the store: FTP 225, max HR
/// 185, the Sweet Spot template's stored plan and samples at 200 W.
fn seed_stored_planned_ride(dir: &DataDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(plan.checksum())
    .with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()))
    .with_devices(vec![trainer_device()]);
    store
        .open_planned_ride(&header, &snapshot)
        .expect("the planned ride opens");
    let rows: Vec<Sample> = (0..6)
        .map(|i| sample(i + 1, i as i64 * 1_000, 200))
        .collect();
    store.append(&ride, &rows).expect("the samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(5_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    ride
}

/// Seed a finalised free ride (no plan row, free_ride header) in the store.
fn seed_stored_free_ride(dir: &DataDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Sim,
        StartModeSource::Carried,
    )
    .with_free_ride()
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the free ride opens");
    store
        .append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 215)])
        .expect("the free samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the free end mark commits");
    store.finalise(&ride).expect("the free ride finalises");
    ride
}

/// Seed a plan-less legacy ride: a planned header whose plan row was never
/// stored.
fn seed_stored_legacy_ride(dir: &DataDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the legacy ride opens");
    store
        .append(&ride, &[sample(1, 0, 180), sample(2, 1_000, 182)])
        .expect("the legacy samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the legacy end mark commits");
    store.finalise(&ride).expect("the legacy ride finalises");
    ride
}

/// Seed an unfinished (unfinalised) planned ride: the store row exists, the
/// finalisation index row does not.
fn seed_unfinished_ride(dir: &DataDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the unfinished ride opens");
    store
        .append(&ride, &[sample(1, 0, 150)])
        .expect("the unfinished sample commits");
    ride
}

#[test]
fn shell_ride_history_maps_rows_filters_and_refuses_unknown_words() {
    let dir = DataDir::new("history");
    let legacy_id = seed_stored_legacy_ride(&dir, "ride-legacy-0b0e", EPOCH_MS - 41 * DAY_MS);
    let planned_id = seed_stored_planned_ride(&dir, "ride-planned", EPOCH_MS);
    let free_id = seed_stored_free_ride(&dir, "ride-free", EPOCH_MS + HOUR_MS);
    let unfinished_id = seed_unfinished_ride(&dir, "ride-unfinished", EPOCH_MS + 10 * HOUR_MS);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    // The wire words of the range preset and the sort round-trip through
    // `word()` and `parse()`; any other word is None.
    assert_eq!(HistoryRange::Days30.word(), "30d");
    assert_eq!(HistoryRange::All.word(), "all");
    assert_eq!(HistorySort::Newest.word(), "newest");
    assert_eq!(HistorySort::Oldest.word(), "oldest");
    for range in [HistoryRange::Days30, HistoryRange::All] {
        assert_eq!(HistoryRange::parse(range.word()), Some(range));
    }
    for sort in [HistorySort::Newest, HistorySort::Oldest] {
        assert_eq!(HistorySort::parse(sort.word()), Some(sort));
    }
    assert_eq!(HistoryRange::parse("week"), None);
    assert_eq!(HistorySort::parse("ascending"), None);

    // --- ride_history: all / newest ----------------------------------------
    let all_newest = shell
        .ride_history(&query("all", None, "newest"))
        .expect("all rides, newest first");
    assert_eq!(
        all_newest
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![free_id.as_str(), planned_id.as_str(), legacy_id.as_str()],
        "newest first, the unfinished ride absent"
    );
    assert_eq!(all_newest.matched_count, 3);
    assert_eq!(
        all_newest.workouts.len(),
        1,
        "one template has finalised rides"
    );
    assert_eq!(all_newest.workouts[0].workout_id, "starter-sweet-spot-3x20");
    assert_eq!(all_newest.workouts[0].workout_name, "Sweet Spot 3 × 20");

    // The plan-less legacy row: null workout fields, no plan, localOnly.
    let legacy_row = all_newest
        .rides
        .iter()
        .find(|ride| ride.ride_id == legacy_id.as_str())
        .expect("the legacy ride is listed under all");
    assert_eq!(legacy_row.workout_id, None);
    assert_eq!(legacy_row.workout_name, None);
    assert!(!legacy_row.has_plan);
    assert!(!legacy_row.free_ride);
    assert_eq!(legacy_row.sync_state, "localOnly");
    assert!(legacy_row.merged_from.is_empty());
    assert_eq!(legacy_row.avg_power_w, Some(181));

    // The free row: free_ride, no plan, no workout name.
    let free_row = all_newest
        .rides
        .iter()
        .find(|ride| ride.ride_id == free_id.as_str())
        .expect("the free ride is listed");
    assert!(free_row.free_ride);
    assert!(!free_row.has_plan);
    assert_eq!(free_row.workout_name, None);

    // The planned row carries the template and the plan word.
    let planned_row = all_newest
        .rides
        .iter()
        .find(|ride| ride.ride_id == planned_id.as_str())
        .expect("the planned ride is listed");
    assert!(planned_row.has_plan);
    assert_eq!(
        planned_row.workout_id.as_deref(),
        Some("starter-sweet-spot-3x20")
    );
    assert_eq!(
        planned_row.workout_name.as_deref(),
        Some("Sweet Spot 3 × 20")
    );
    assert_eq!(planned_row.started_at_epoch_ms, EPOCH_MS as i64);

    // --- ride_history: all / oldest ----------------------------------------
    let oldest = shell
        .ride_history(&query("all", None, "oldest"))
        .expect("all rides, oldest first");
    assert_eq!(
        oldest
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![legacy_id.as_str(), planned_id.as_str(), free_id.as_str()]
    );

    // --- ride_history: the 30-day preset computes its cutoff from the clock -
    let days30 = shell
        .ride_history(&query("30d", None, "newest"))
        .expect("the 30-day window");
    assert_eq!(
        days30
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![free_id.as_str(), planned_id.as_str()]
    );
    assert_eq!(days30.matched_count, 2);

    // --- ride_history: the template filter --------------------------------
    let filtered = shell
        .ride_history(&query("all", Some("starter-sweet-spot-3x20"), "newest"))
        .expect("the template filter");
    assert_eq!(filtered.matched_count, 1);
    assert_eq!(filtered.rides[0].ride_id, planned_id.as_str());

    // The shell command returns the same rows that the BE-34 use case returns
    // directly over the same store and clock.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens for the direct call");
    let direct = sb_app::ride_history(
        &store,
        clock.as_ref(),
        &sb_app::HistoryQuery {
            range: HistoryRange::All,
            workout_id: None,
            sort: HistorySort::Newest,
        },
    )
    .expect("the use case answers directly");
    assert_eq!(history_dto(&direct), all_newest);

    // --- unknown query words are refused non-retryable before any read ------
    let bad_range = shell
        .ride_history(&query("week", None, "newest"))
        .expect_err("an unknown range word is refused");
    assert!(!bad_range.retryable);
    assert!(
        bad_range.message.contains("history range must be"),
        "{}",
        bad_range.message
    );
    let bad_sort = shell
        .ride_history(&query("all", None, "ascending"))
        .expect_err("an unknown sort word is refused");
    assert!(!bad_sort.retryable);
    assert!(
        bad_sort.message.contains("history sort must be"),
        "{}",
        bad_sort.message
    );

    // A template filter that matches no ride answers an empty listing, not an
    // error.
    let none = shell
        .ride_history(&query("all", Some("starter-over-under-3x12"), "newest"))
        .expect("a template with no rides is an empty listing");
    assert_eq!(none.matched_count, 0);
    assert!(none.rides.is_empty());

    // The unfinished ride never appears in any listing.
    for listing in [&all_newest, &oldest, &days30, &filtered, &none] {
        assert!(
            !listing
                .rides
                .iter()
                .any(|ride| ride.ride_id == unfinished_id.as_str()),
            "the unfinished ride is not listed"
        );
    }

    shell.shutdown();
}

#[test]
fn shell_ride_detail_answers_finalised_rides_and_refuses_unknown_or_unfinished() {
    let dir = DataDir::new("detail");
    let legacy_id = seed_stored_legacy_ride(&dir, "ride-legacy-0b0e", EPOCH_MS - 41 * DAY_MS);
    let planned_id = seed_stored_planned_ride(&dir, "ride-planned", EPOCH_MS);
    let free_id = seed_stored_free_ride(&dir, "ride-free", EPOCH_MS + HOUR_MS);
    let unfinished_id = seed_unfinished_ride(&dir, "ride-unfinished", EPOCH_MS + 10 * HOUR_MS);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens for the reads");

    // --- planned ride ------------------------------------------------------
    let planned_detail = shell
        .ride_detail(planned_id.as_str())
        .expect("the planned ride has a detail");
    assert_eq!(planned_detail.ride_id, planned_id.as_str());
    assert!(planned_detail.finalised);
    assert!(!planned_detail.free_ride);
    assert!(
        !planned_detail.intervals.is_empty(),
        "the stored plan gives the interval table"
    );
    assert_eq!(
        planned_detail.workout_name.as_deref(),
        Some("Sweet Spot 3 × 20")
    );
    assert_eq!(planned_detail.zones.len(), 7);
    assert_eq!(planned_detail.devices.len(), 1);
    assert_eq!(planned_detail.base_ftp_w, 225);
    assert_eq!(planned_detail.effective_ftp_w, 225);
    assert_eq!(planned_detail.max_hr_bpm, Some(185));
    let planned_record = store
        .read_record(&planned_id)
        .unwrap()
        .expect("the planned record is stored");
    assert_eq!(
        planned_detail.sample_count,
        ride_export(&planned_record).sample_count,
        "the detail's sample count is the resolved export series length"
    );
    assert!(planned_detail.sample_count > 0);
    assert_eq!(
        planned_detail.intervals,
        sb_ipc::summary_dto(&summarize_ride(&planned_record, None, true), &[]).intervals
    );

    // --- free ride: not the last finished ride, still its own detail ------
    let free_detail = shell
        .ride_detail(free_id.as_str())
        .expect("the free ride has a detail");
    assert!(free_detail.free_ride);
    assert!(free_detail.intervals.is_empty());
    assert!(free_detail.zones.is_empty());
    assert_eq!(free_detail.sweet_spot, None);
    let free_record = store
        .read_record(&free_id)
        .unwrap()
        .expect("the free record is stored");
    assert_eq!(
        free_detail.sample_count,
        ride_export(&free_record).sample_count
    );
    assert!(free_detail.sample_count > 0);

    // --- plan-less legacy ride: stats and graph, no plan ------------------
    let legacy_detail = shell
        .ride_detail(legacy_id.as_str())
        .expect("the legacy ride has a detail");
    assert!(legacy_detail.finalised);
    assert!(legacy_detail.intervals.is_empty());
    assert_eq!(legacy_detail.workout_name, None);
    assert_eq!(legacy_detail.avg_power_w, Some(181));
    assert_eq!(legacy_detail.zones.len(), 7);
    assert_eq!(legacy_detail.sample_count, 2);

    // --- unknown, empty and unfinished ids are non-retryable errors --------
    let unknown = shell
        .ride_detail("ride-does-not-exist")
        .expect_err("an unknown ride is refused");
    assert!(!unknown.retryable);
    assert!(
        unknown.message.contains("no finalised ride"),
        "{}",
        unknown.message
    );
    let empty = shell
        .ride_detail("")
        .expect_err("an empty ride id is refused");
    assert!(!empty.retryable, "{}", empty.message);
    let unfinished = shell
        .ride_detail(unfinished_id.as_str())
        .expect_err("an unfinished ride is refused");
    assert!(
        !unfinished.retryable,
        "an unfinalised ride is not retryable"
    );
    assert!(
        unfinished.message.contains("no finalised ride"),
        "{}",
        unfinished.message
    );

    shell.shutdown();
}

#[test]
fn ana10_a_later_ftp_change_leaves_the_finished_rides_snapshot_untouched() {
    let dir = DataDir::new("ana10");
    let ride = seed_stored_planned_ride(&dir, "ride-225", EPOCH_MS);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let before = shell
        .ride_detail(ride.as_str())
        .expect("the stored ride has a detail before the settings change");
    assert_eq!(before.base_ftp_w, 225, "the ride's own base FTP");
    assert_eq!(before.effective_ftp_w, 225);
    assert_eq!(before.max_hr_bpm, Some(185), "the ride's own max HR");
    assert!(!before.zone_model.is_empty());
    assert!(
        before
            .sweet_spot
            .as_ref()
            .is_some_and(|sweet_spot| sweet_spot.seconds > 0)
    );

    shell.set_ftp(300).expect("FTP 300 is accepted");
    assert_eq!(shell.session_state().ftp_w, 300);

    let after = shell
        .ride_detail(ride.as_str())
        .expect("the stored ride still has a detail after the settings change");
    assert_eq!(
        after, before,
        "ANA-10: changing FTP does not rewrite a finished ride's detail"
    );
    assert_eq!(after.base_ftp_w, 225);
    assert_eq!(after.effective_ftp_w, 225);
    assert_eq!(after.max_hr_bpm, Some(185));

    let history = shell
        .ride_history(&query("all", None, "newest"))
        .expect("the history answers");
    let row = history
        .rides
        .iter()
        .find(|row| row.ride_id == ride.as_str())
        .expect("the finished ride is listed");
    assert_eq!(row.avg_power_w, after.avg_power_w);
    assert_eq!(row.work_kj, after.work_kj);
    assert_eq!(row.duration_ms, after.duration_ms);

    shell.shutdown();
}
