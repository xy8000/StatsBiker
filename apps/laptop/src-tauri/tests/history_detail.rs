//! BE-35 — the shell's history and ride-detail queries over a real temp
//! store (DATA-03, DATA-04, ANA-10, RC-04, RC-05).
//!
//! `ride_history` returns the same rows the BE-34 use case returns directly,
//! mapped to the RC-04 contract over a planned ride, a free ride and a
//! plan-less legacy ride. `ride_detail` answers the summary of **any**
//! finalised ride — the stored plan's interval table, the ride's own snapshot
//! and the resolved export sample count — and refuses an unknown or unfinished
//! ride with a non-retryable `ErrorDto`. The ANA-10 regression records a ride
//! at FTP 225 with max HR 185, changes the athlete's FTP to 300 and proves the
//! finished ride's zones, Sweet Spot, interval targets, snapshot line and
//! export model still carry the ride's own values.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a).

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::{HistoryQuery, WorkoutLibrary, ride_history as app_ride_history};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    build_plan, ride_export, starter_templates, summarize_ride,
};
use sb_ipc::{HistoryQueryDto, history_dto};
use sb_ports::{HistoryRange, HistorySort, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::ManualClock;

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-history-detail-{tag}-{}", std::process::id()));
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
        trainer: Box::new(SimTrainer::new()),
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
/// 185, the Sweet Spot template's stored plan and samples at 200 W (the
/// Sweet Spot band of a 225 W ride).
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

/// Record one planned ride (at `EPOCH_MS`) and one free ride (an hour later,
/// so the ride ids and the sort order differ) through the shell, dropping the
/// shell between the two.
fn record_two_rides(dir: &DataDir) -> (RideId, RideId) {
    let planned_id;
    {
        let clock = Arc::new(ManualClock::new(EPOCH_MS));
        let shell = Shell::from_runtime(runtime_in(dir, Arc::clone(&clock)), SLOW_TICK)
            .expect("the shell opens");
        shell.pair_trainer(50).expect("the simulator pairs");
        shell
            .choose_workout("starter-sweet-spot-3x20")
            .expect("the Sweet Spot starter is in the library");
        let planned = shell.go(None).expect("GO starts the planned ride");
        planned_id = RideId::new(planned.ride_id.expect("GO opens a ride")).unwrap();
        for index in 0..3 {
            if index > 0 {
                clock.advance_ms(1_000);
            }
            shell.pump(1).expect("a planned sample commits");
        }
        let planned_summary = shell
            .finish_ride()
            .expect("finish finalises the planned ride");
        assert!(planned_summary.finalised);
        assert_eq!(
            planned_summary.sample_count, 0,
            "the live summary carries no export sample count (BE-35 fills it on ride_detail only)"
        );
        shell.shutdown();
    }

    let clock = Arc::new(ManualClock::new(EPOCH_MS + HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell reopens over the same store");
    shell.pair_trainer(50).expect("the simulator pairs");
    let free = shell.start_free_ride().expect("the free ride starts");
    let free_id = RideId::new(free.ride_id.expect("the free ride opens a ride")).unwrap();
    for index in 0..2 {
        if index > 0 {
            clock.advance_ms(1_000);
        }
        shell.pump(1).expect("a free-ride sample commits");
    }
    let free_summary = shell.finish_ride().expect("finish finalises the free ride");
    assert!(free_summary.free_ride);
    assert_eq!(
        shell
            .ride_summary()
            .expect("the last finished ride")
            .ride_id,
        free_id.as_str(),
        "ride_summary still answers the last finished ride"
    );
    shell.shutdown();
    (planned_id, free_id)
}

#[test]
fn ride_history_returns_the_be34_rows_and_ride_detail_answers_every_finalised_ride() {
    let dir = DataDir::new("rows");
    let (planned_id, free_id) = record_two_rides(&dir);

    // A plan-less legacy ride (Q31 = a): a planned header whose plan row was
    // never stored, ended 40 days before the query so the 30-day preset
    // excludes it.
    let legacy_id = RideId::new("ride-legacy-0b0e").unwrap();
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
        let legacy_header = RideHeader::at_start(
            legacy_id.clone(),
            EPOCH_MS - 41 * DAY_MS,
            watts(200),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_plan_checksum(placeholder)
        .with_devices(vec![trainer_device()]);
        store
            .open_ride(&legacy_header)
            .expect("the legacy ride opens");
        store
            .append(&legacy_id, &[sample(1, 0, 180), sample(2, 1_000, 182)])
            .expect("the legacy samples commit");
        store
            .append_intervention(
                &legacy_id,
                &RideIntervention::new(
                    Millis::from_millis(1_000),
                    0,
                    InterventionKind::EndedBy(EndedBy::Athlete),
                ),
            )
            .expect("the legacy end mark commits");
        store
            .finalise(&legacy_id)
            .expect("the legacy ride finalises");
    }
    // An unfinished ride is never listed and never has a detail.
    let unfinished_id = RideId::new("ride-unfinished").unwrap();
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        let header = RideHeader::at_start(
            unfinished_id.clone(),
            EPOCH_MS + 10 * HOUR_MS,
            watts(200),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
        .with_devices(vec![trainer_device()]);
        store.open_ride(&header).expect("the unfinished ride opens");
        store
            .append(&unfinished_id, &[sample(1, 0, 150)])
            .expect("the unfinished sample commits");
    }

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell reopens over the same store");

    // --- ride_history -----------------------------------------------------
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

    // The 30-day preset computes its cutoff from the shell clock: the legacy
    // ride ended 40 days before drops out, the two fresh rides stay.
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

    // The template filter excludes the free ride and the plan-less legacy ride.
    let filtered = shell
        .ride_history(&query("all", Some("starter-sweet-spot-3x20"), "newest"))
        .expect("the template filter");
    assert_eq!(filtered.matched_count, 1);
    assert_eq!(filtered.rides[0].ride_id, planned_id.as_str());
    assert!(filtered.rides[0].has_plan);
    assert!(filtered.rides[0].workout_name.is_some());

    // Every row carries the RC-04 fields; the plan-less and free rides carry
    // `null` workout fields and the ride's own `localOnly` sync word.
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
    let free_row = all_newest
        .rides
        .iter()
        .find(|ride| ride.ride_id == free_id.as_str())
        .expect("the free ride is listed");
    assert!(free_row.free_ride);
    assert!(!free_row.has_plan);
    assert_eq!(free_row.workout_name, None);

    // The shell command returns the same rows that the BE-34 use case returns
    // directly over the same store and clock.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens for the direct call");
    let direct = app_ride_history(
        &store,
        clock.as_ref(),
        &HistoryQuery {
            range: HistoryRange::All,
            workout_id: None,
            sort: HistorySort::Newest,
        },
    )
    .expect("the use case answers directly");
    assert_eq!(history_dto(&direct), all_newest);

    // --- ride_detail ------------------------------------------------------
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

    // The free ride is not the last finished ride and still answers its own
    // detail: no zones, no Sweet Spot and no intervals.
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

    // The plan-less legacy ride: stats and graph, no interval table and no
    // workout name (Q31 = a).
    let legacy_detail = shell
        .ride_detail(legacy_id.as_str())
        .expect("the legacy ride has a detail");
    assert!(legacy_detail.finalised);
    assert!(legacy_detail.intervals.is_empty());
    assert_eq!(legacy_detail.workout_name, None);
    assert_eq!(legacy_detail.avg_power_w, Some(181));
    assert_eq!(legacy_detail.zones.len(), 7);
    assert_eq!(legacy_detail.sample_count, 2);

    // Unknown and unfinished ids are non-retryable errors.
    let unknown = shell
        .ride_detail("ride-does-not-exist")
        .expect_err("an unknown ride is refused");
    assert!(!unknown.retryable);
    assert!(
        unknown.message.contains("no finalised ride"),
        "{}",
        unknown.message
    );
    let unfinished = shell
        .ride_detail(unfinished_id.as_str())
        .expect_err("an unfinished ride is refused");
    assert!(
        !unfinished.retryable,
        "an unfinalised ride is not retryable"
    );
    assert!(
        !all_newest
            .rides
            .iter()
            .any(|ride| ride.ride_id == unfinished_id.as_str()),
        "the unfinished ride is not in the history"
    );

    // Unknown query words are refused non-retryable before anything is read.
    let bad_range = shell
        .ride_history(&query("week", None, "newest"))
        .expect_err("an unknown range word is refused");
    assert!(!bad_range.retryable);
    let bad_sort = shell
        .ride_history(&query("all", None, "ascending"))
        .expect_err("an unknown sort word is refused");
    assert!(!bad_sort.retryable);

    shell.shutdown();
}

#[test]
fn ana10_a_later_ftp_change_leaves_the_finished_rides_snapshot_zones_and_hr_max_untouched() {
    let dir = DataDir::new("ana10");
    // Recorded at FTP 225 with max HR 185; never re-summarised from settings.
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
    let sweet_spot_before = before
        .sweet_spot
        .as_ref()
        .expect("200 W is the Sweet Spot band of a 225 W ride");
    assert!(sweet_spot_before.seconds > 0);
    assert!(!before.intervals.is_empty());
    let targets_before: Vec<u16> = before.intervals.iter().map(|row| row.target_w).collect();

    // The athlete changes FTP to 300 (WKT-16, BE-26): the store and the live
    // settings now say 300.
    shell.set_ftp(300).expect("FTP 300 is accepted");
    assert_eq!(
        shell.session_state().ftp_w,
        300,
        "the live settings moved to 300"
    );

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
    assert_eq!(
        after.zones, before.zones,
        "zones keep the 225 W classification"
    );
    assert_eq!(
        after
            .sweet_spot
            .as_ref()
            .map(|sweet_spot| sweet_spot.seconds),
        Some(sweet_spot_before.seconds),
        "Sweet Spot keeps the 225 W band"
    );
    assert_eq!(
        after
            .intervals
            .iter()
            .map(|row| row.target_w)
            .collect::<Vec<_>>(),
        targets_before,
        "the interval targets keep the 225 W snapshot"
    );

    // The export model over the stored record carries the same own snapshot.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let record = store
        .read_record(&ride)
        .unwrap()
        .expect("the record is stored");
    let model = ride_export(&record);
    assert_eq!(model.snapshot.base_ftp_w, watts(225));
    assert_eq!(model.snapshot.effective_ftp_w, watts(225));
    assert_eq!(model.snapshot.max_hr_bpm, Some(185));
    assert_eq!(model.sample_count, after.sample_count);
    assert_eq!(
        model
            .laps
            .iter()
            .map(|lap| lap.target_w.value())
            .collect::<Vec<_>>(),
        after
            .intervals
            .iter()
            .map(|row| row.target_w)
            .collect::<Vec<_>>(),
        "the export's lap targets are the detail's interval targets"
    );

    // The history row carries the stored statistics, not a re-summary.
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

    // A ride opened after the change carries the new FTP — proving the
    // setting really moved — while the finished ride keeps its own 225 W.
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("the Over-Under starter is in the library");
    let running = shell.go(None).expect("the new ride starts at 300 W");
    let new_ride = running.ride_id.expect("GO opens a ride");
    assert_ne!(new_ride, ride.as_str(), "the new ride has its own id");
    shell.pump(1).expect("a sample commits");
    let new_summary = shell.finish_ride().expect("the new ride finalises");
    assert_eq!(
        new_summary.base_ftp_w, 300,
        "a ride opened after the change carries the new FTP 300"
    );
    assert_eq!(new_summary.max_hr_bpm, None, "no max HR setting exists yet");
    let unchanged = shell
        .ride_detail(ride.as_str())
        .expect("the older ride still answers its detail");
    assert_eq!(
        unchanged, before,
        "the older ride keeps its 225 W snapshot and HR max 185 beside the new ride"
    );

    shell.shutdown();
}
