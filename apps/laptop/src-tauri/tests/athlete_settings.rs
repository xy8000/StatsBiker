//! BE-40 — the shell's athlete settings read, max-HR save/estimate commands
//! and the snapshot fields over a real temp store (ANA-12, ANA-10, RC-06,
//! Q35 = b): `athlete_settings` returns the stored values with the five
//! BE-30 heart-rate bands (empty when unset); `save_max_hr` round-trips a
//! measured value and `estimate_max_hr` stores `220 − age` as `estimated`;
//! an invalid age or bpm is a non-retryable refusal that changes nothing;
//! `save_settings` keeps the stored max HR; `ride_detail` fills `maxHrBpm`,
//! `maxHrSource` and the five `hrZoneTimes` rows from the stored
//! `ride_hr_zone_times`, a later settings change leaves a finished ride
//! untouched (ANA-10), a ride with no max HR carries an empty list, and the
//! live `summary`/`ride_summary` always carries an empty `hrZoneTimes`.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, MaxHr, Metric, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ipc::{EstimateMaxHrDto, SaveAthleteNameDto, SaveMaxHrDto, SaveSettingsDto};
use sb_ports::RideLogPort;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::ManualClock;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-athlete-settings-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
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

fn sample(seq: u64, t_ms: i64, power_w: u16, heart_rate_bpm: Option<u8>) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm,
        speed_kmh: None,
    }
}

/// Seed a finalised ride straight into the store: header max HR as given
/// (`None` = a ride with no max HR), one 1 Hz sample per `hr_bpms` value.
fn seed_finalised_ride(
    dir: &DataDir,
    raw_id: &str,
    max_hr: Option<MaxHr>,
    hr_bpms: &[u8],
) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let mut header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![trainer_device()])
    .with_free_ride();
    if let Some(max_hr) = max_hr {
        header = header.with_max_hr(Some(max_hr));
    }
    store.open_ride(&header).expect("the ride opens");
    let rows: Vec<Sample> = hr_bpms
        .iter()
        .enumerate()
        .map(|(index, &bpm)| sample(index as u64 + 1, index as i64 * 1_000, 200, Some(bpm)))
        .collect();
    store.append(&ride, &rows).expect("the samples commit");
    let end_ms = (hr_bpms.len() as i64 - 1) * 1_000;
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(end_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    ride
}

fn expected_bands_at_185() -> Vec<(u8, u8, u8, u16, u16)> {
    vec![
        (1, 50, 60, 93, 111),
        (2, 60, 70, 111, 130),
        (3, 70, 80, 130, 148),
        (4, 80, 90, 148, 167),
        (5, 90, 100, 167, 185),
    ]
}

#[test]
fn athlete_settings_round_trips_measured_and_estimate_over_a_temp_store() {
    let dir = DataDir::new("round-trip");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    {
        let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
            .expect("the shell opens");

        // Fresh store: FTP 200 W default, no max HR and therefore no bands.
        let fresh = shell.athlete_settings().expect("fresh settings read");
        assert_eq!(fresh.ftp_w, 200);
        assert!(fresh.ftp_is_default);
        assert_eq!(fresh.start_scale_percent, 100);
        assert_eq!(fresh.effective_ftp_w, 200);
        assert_eq!(fresh.control_mode, "erg");
        assert_eq!(fresh.max_hr_bpm, None, "ANA-12: no default max HR");
        assert_eq!(fresh.max_hr_source, None);
        assert!(fresh.hr_zones.is_empty(), "no max HR => empty hrZones");

        // Measured round trip: 185 bpm, source measured, five bands.
        let measured = shell
            .save_max_hr(&SaveMaxHrDto { bpm: 185 })
            .expect("measured max HR saves");
        assert_eq!(measured.ftp_w, 200, "the FTP is untouched");
        assert!(measured.ftp_is_default);
        assert_eq!(measured.max_hr_bpm, Some(185));
        assert_eq!(measured.max_hr_source, Some("measured"));
        assert_eq!(measured.hr_zones.len(), 5, "set max HR => five bands");
        for (band, (index, low_percent, high_percent, low_bpm, high_bpm)) in
            measured.hr_zones.iter().zip(expected_bands_at_185())
        {
            assert_eq!(
                (
                    band.index,
                    band.low_percent,
                    band.high_percent,
                    band.low_bpm,
                    band.high_bpm
                ),
                (index, low_percent, high_percent, low_bpm, high_bpm),
                "band {index} bounds at 185 bpm"
            );
        }
        assert_eq!(
            measured.hr_zones[4].high_bpm, 185,
            "top band ends at max HR"
        );
        shell.shutdown();
    }

    // Measured value survives a reopen of the same store.
    {
        let shell = Shell::from_runtime(
            runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS))),
            SLOW_TICK,
        )
        .expect("the shell reopens");
        let persisted = shell.athlete_settings().expect("settings after reopen");
        assert_eq!(persisted.max_hr_bpm, Some(185));
        assert_eq!(persisted.max_hr_source, Some("measured"));
        assert_eq!(persisted.hr_zones.len(), 5);

        // Estimate from age 34: 220 - 34 = 186 bpm stored as estimated.
        let estimated = shell
            .estimate_max_hr(&EstimateMaxHrDto { age: 34 })
            .expect("estimate from age 34");
        assert_eq!(estimated.max_hr_bpm, Some(186));
        assert_eq!(estimated.max_hr_source, Some("estimated"));
        assert_eq!(estimated.hr_zones.len(), 5);
        assert_eq!(estimated.hr_zones[0].low_percent, 50);
        assert_eq!(estimated.hr_zones[4].high_percent, 100);
        assert_eq!(
            estimated.hr_zones[4].high_bpm, 186,
            "the top band ends at the estimated max HR"
        );

        // Unknown ages (u8 edges) are refused non-retryably and change nothing.
        for age in [0u8, 19, 91, 255] {
            let err = shell
                .estimate_max_hr(&EstimateMaxHrDto { age })
                .expect_err("an age outside 20..=90 is refused");
            assert!(!err.retryable, "age {age}: refusal is not retryable");
            assert!(
                err.message.contains("20..=90"),
                "age {age}: message names the accepted range, got {}",
                err.message
            );
        }
        // 0 bpm is refused non-retryably as well.
        let err = shell
            .save_max_hr(&SaveMaxHrDto { bpm: 0 })
            .expect_err("0 bpm is refused");
        assert!(!err.retryable);
        assert!(err.message.contains("max HR"), "{}", err.message);
        let unchanged = shell.athlete_settings().expect("settings read");
        assert_eq!(
            (unchanged.max_hr_bpm, unchanged.max_hr_source),
            (Some(186), Some("estimated")),
            "every refused write left the stored max HR untouched"
        );

        // save_settings patches the FTP only and keeps max HR; the start
        // scale is not a setting (2026-12-20): the check stays at 100 %.
        shell
            .choose_workout("starter-sweet-spot-3x20")
            .expect("the Sweet Spot starter is in the library");
        let saved = shell
            .save_settings(&SaveSettingsDto { ftp_w: Some(225) })
            .expect("save_settings writes the FTP");
        assert_eq!(saved.settings.ftp_w, 225);
        assert_eq!(saved.settings.start_scale_percent, 100);
        assert_eq!(
            saved.settings.effective_ftp_w, 225,
            "225 W at the always-100 % start scale"
        );
        let after_patch = shell.athlete_settings().expect("settings read");
        assert_eq!(after_patch.ftp_w, 225);
        assert_eq!(after_patch.effective_ftp_w, 225);
        assert_eq!(
            (after_patch.max_hr_bpm, after_patch.max_hr_source),
            (Some(186), Some("estimated")),
            "save_settings keeps the stored max HR and its source (BE-40)"
        );
        shell.shutdown();
    }
}

#[test]
fn save_athlete_name_round_trips_clears_and_refuses_over_the_shell() {
    let dir = DataDir::new("athlete-name");
    {
        let shell = Shell::from_runtime(
            runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS))),
            SLOW_TICK,
        )
        .expect("the shell opens");

        let fresh = shell.athlete_settings().expect("fresh settings read");
        assert_eq!(fresh.athlete_name, "", "no default athlete name");

        // Typed whitespace is trimmed by the core, not the caller.
        let saved = shell
            .save_athlete_name(&SaveAthleteNameDto {
                name: "  Ada Lovelace  ".to_string(),
            })
            .expect("the athlete name saves");
        assert_eq!(saved.athlete_name, "Ada Lovelace");
        assert_eq!(saved.ftp_w, 200, "the other settings are untouched");

        // An over-long name and a control character are refused non-retryably
        // and change nothing.
        let err = shell
            .save_athlete_name(&SaveAthleteNameDto {
                name: "a".repeat(41),
            })
            .expect_err("a 41-character name is refused");
        assert!(!err.retryable);
        let err = shell
            .save_athlete_name(&SaveAthleteNameDto {
                name: "Ada\nLovelace".to_string(),
            })
            .expect_err("a newline in the name is refused");
        assert!(!err.retryable);
        let unchanged = shell.athlete_settings().expect("settings read");
        assert_eq!(unchanged.athlete_name, "Ada Lovelace");
        shell.shutdown();
    }

    // The name survives a reopen; the empty name clears it for good.
    {
        let shell = Shell::from_runtime(
            runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS))),
            SLOW_TICK,
        )
        .expect("the shell reopens");
        let persisted = shell.athlete_settings().expect("settings after reopen");
        assert_eq!(persisted.athlete_name, "Ada Lovelace");

        let cleared = shell
            .save_athlete_name(&SaveAthleteNameDto {
                name: String::new(),
            })
            .expect("the empty name clears the setting");
        assert_eq!(cleared.athlete_name, "", "no name — never a default");
        shell.shutdown();
    }

    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS))),
        SLOW_TICK,
    )
    .expect("the shell reopens once more");
    assert_eq!(
        shell
            .athlete_settings()
            .expect("settings read")
            .athlete_name,
        "",
        "the cleared name is stored, not a default re-applied"
    );
    shell.shutdown();
}

#[test]
fn ride_detail_fills_hr_zone_times_and_a_later_max_hr_change_leaves_it_untouched() {
    let dir = DataDir::new("detail");
    let ride = seed_finalised_ride(
        &dir,
        "ride-with-hr",
        Some(MaxHr::measured(185).unwrap()),
        &[100, 120, 140, 155, 170, 180],
    );
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS))),
        SLOW_TICK,
    )
    .expect("the shell opens");

    let detail = shell.ride_detail(ride.as_str()).expect("the ride detail");
    assert_eq!(detail.max_hr_bpm, Some(185), "the ride's own header max HR");
    assert_eq!(
        detail.max_hr_source,
        Some("measured"),
        "the ride's own header max HR source"
    );
    assert_eq!(detail.base_ftp_w, 200);
    assert_eq!(detail.effective_ftp_w, 200);
    assert_eq!(
        detail.hr_zone_times.len(),
        5,
        "five hrZoneTimes rows for a ride finalised with max HR 185"
    );
    for (row, (index, low_percent, high_percent, low_bpm, high_bpm)) in
        detail.hr_zone_times.iter().zip(expected_bands_at_185())
    {
        assert_eq!(
            (
                row.index,
                row.low_percent,
                row.high_percent,
                row.low_bpm,
                row.high_bpm
            ),
            (index, low_percent, high_percent, low_bpm, high_bpm),
            "band {index} carries its % and bpm bounds"
        );
        assert_eq!(row.duration_ms, 1_000, "band {index}: 1 s at 1 Hz");
    }
    let total: i64 = detail.hr_zone_times.iter().map(|row| row.duration_ms).sum();
    assert_eq!(
        total, 5_000,
        "the one-Hz series' elapsed time is attributed"
    );

    // ANA-10: changing the athlete's max HR and FTP afterwards leaves the
    // finished ride's detail — snapshot, source and HR-zone times — untouched.
    shell
        .save_max_hr(&SaveMaxHrDto { bpm: 190 })
        .expect("max HR changes");
    shell
        .estimate_max_hr(&EstimateMaxHrDto { age: 40 })
        .expect("another estimate changes the max HR");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose a workout");
    shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(250) })
        .expect("FTP changes");
    let after = shell
        .ride_detail(ride.as_str())
        .expect("the ride detail after settings changes");
    assert_eq!(
        after, detail,
        "ANA-10: a later max-HR/FTP change cannot rewrite a finished ride"
    );

    // A ride finalised with no max HR carries an empty hrZoneTimes list.
    shell.shutdown();
    let without_hr = seed_finalised_ride(&dir, "ride-no-hr", None, &[100, 120]);
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS))),
        SLOW_TICK,
    )
    .expect("the shell reopens");
    let detail = shell
        .ride_detail(without_hr.as_str())
        .expect("the ride without max HR has a detail");
    assert_eq!(detail.max_hr_bpm, None);
    assert_eq!(detail.max_hr_source, None);
    assert!(
        detail.hr_zone_times.is_empty(),
        "a ride with no max HR returns an empty hrZoneTimes list"
    );
    shell.shutdown();
}

#[test]
fn the_live_summary_and_ride_summary_carry_an_empty_hr_zone_time_list() {
    let dir = DataDir::new("live-summary");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    shell
        .save_max_hr(&SaveMaxHrDto { bpm: 185 })
        .expect("max HR 185 measured");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("the Sweet Spot starter is in the library");
    let running = shell.go(None).expect("GO starts the planned ride");
    let ride_id = running.ride_id.expect("GO opens a ride");
    for index in 0..3 {
        if index > 0 {
            clock.advance_ms(1_000);
        }
        shell.pump(1).expect("a sample commits");
    }
    let live = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(live.max_hr_bpm, Some(185));
    assert_eq!(live.max_hr_source, Some("measured"));
    assert!(
        live.hr_zone_times.is_empty(),
        "Q35 = b: the live summary shows no HR-zone time"
    );
    let last = shell.ride_summary().expect("ride_summary");
    assert_eq!(last.max_hr_bpm, Some(185));
    assert_eq!(last.max_hr_source, Some("measured"));
    assert!(
        last.hr_zone_times.is_empty(),
        "Q35 = b: ride_summary carries an empty hrZoneTimes"
    );
    // The stored detail of the same ride does carry the five bands.
    let detail = shell.ride_detail(&ride_id).expect("ride_detail");
    assert_eq!(detail.hr_zone_times.len(), 5);
    assert_eq!(
        detail
            .hr_zone_times
            .iter()
            .map(|row| row.index)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    assert!(detail.sample_count > 0);
    shell.shutdown();
}

/// Operator rule 2026-12-27: a max-HR change during a running ride is stored
/// and the running host follows it at once (the shell pushes the stored max HR
/// into the running host instead of only rebuilding it outside a ride).
#[test]
fn a_max_hr_change_during_a_running_ride_reaches_the_running_host_at_once() {
    let dir = DataDir::new("max-hr-running");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("the Sweet Spot starter is in the library");
    let before = shell.athlete_settings().expect("fresh settings read");
    assert_eq!(before.max_hr_bpm, None, "no default max HR");
    assert!(before.hr_zones.is_empty());
    let running = shell.go(None).expect("GO starts the planned ride");
    let target = running.target_w;
    clock.advance_ms(3_000);

    let measured = shell
        .save_max_hr(&SaveMaxHrDto { bpm: 180 })
        .expect("max HR 180 mid-ride");
    assert_eq!(measured.max_hr_bpm, Some(180));
    assert_eq!(measured.max_hr_source, Some("measured"));
    assert_eq!(measured.hr_zones.len(), 5, "the view re-derives at once");

    let estimated = shell
        .estimate_max_hr(&EstimateMaxHrDto { age: 34 })
        .expect("estimate 186 mid-ride");
    assert_eq!(estimated.max_hr_bpm, Some(186));
    assert_eq!(estimated.max_hr_source, Some("estimated"));
    assert_eq!(estimated.hr_zones.len(), 5);

    // The ride keeps running with the same target; the shell did not drop it.
    let state = shell.session_state();
    assert_eq!(state.state, "running");
    assert_eq!(state.target_w, target);
    shell.finish_ride().expect("the ride finishes");
    shell.shutdown();
}
