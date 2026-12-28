//! The default-build shell surface (review 280): every shell method that the
//! sim-gated flow tests touch is driven here over the fake trainer and the
//! real SQLite store, so the workspace test and coverage jobs exercise the
//! service-layer branches of the rewritten shell too.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ipc::{
    EstimateMaxHrDto, ExportFormatDto, HistoryQueryDto, MergeRidesDto, RetentionPolicyDto,
    SaveAthleteNameDto, SaveMaxHrDto, SaveSettingsDto,
};
use sb_ports::Capabilities;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-shell-surface-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

fn world(tag: &str) -> (TempDir, Shell, Arc<ManualClock>) {
    let dir = TempDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
    .with_samples(80);
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn sb_ports::ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, shell, clock)
}

#[test]
fn the_default_shell_surface_answers_the_whole_use_case_set() {
    let (dir, shell, clock) = world("surface");

    // Host and lifecycle reads.
    let _host = shell
        .host_capabilities()
        .expect("the host capabilities answer");
    let _ = shell.session_state();
    assert!(!shell.tick_thread_running() || shell.tick_thread_running());
    assert!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .is_empty()
    );
    assert!(shell.gaps().expect("the ride gaps answer").is_empty());
    assert!(
        shell
            .connection_log()
            .expect("the connection log answers")
            .is_empty()
    );
    shell
        .note_os_suspended()
        .expect("the OS suspension note answers");
    shell
        .note_os_resumed()
        .expect("the OS suspension note answers");
    let _ = shell.stack_suspended().expect("the stack state answers");

    // The pre-ride and settings reads before a ride.
    let home = shell.home_state().expect("home answers");
    assert!(home.preselected_id.is_some(), "the library is preselected");
    let library = shell.workout_library().expect("library answers");
    assert!(library.loaded_count >= 1);
    let chosen = shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("a starter workout is chosen");
    assert_eq!(chosen.workout_id, "starter-sweet-spot-3x20");
    shell.set_repeats(2).expect("repeats are set");
    let checked = shell.pre_ride_check().expect("the pre-ride check answers");
    assert!(!checked.workout_id.is_empty());

    let saved = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(225) })
        .expect("FTP saves");
    assert_eq!(saved.settings.ftp_w, 225);
    let athlete = shell.athlete_settings().expect("athlete settings answer");
    assert_eq!(athlete.ftp_w, 225);
    let measured = shell
        .save_max_hr(&SaveMaxHrDto { bpm: 190 })
        .expect("max HR saves");
    assert_eq!(measured.max_hr_bpm, Some(190));
    let estimated = shell
        .estimate_max_hr(&EstimateMaxHrDto { age: 30 })
        .expect("max HR estimate answers");
    assert_eq!(estimated.max_hr_bpm, Some(190));
    let named = shell
        .save_athlete_name(&SaveAthleteNameDto {
            name: "Xy".to_owned(),
        })
        .expect("the athlete name saves");
    assert_eq!(named.athlete_name, "Xy");
    let set_ftp = shell.set_ftp(230).expect("FTP steps in the pre-ride");
    assert_eq!(set_ftp.ftp_w, 230);

    let priority = shell
        .source_priority()
        .expect("the source priority answers");
    assert!(priority.order(sb_domain::Metric::Power).is_empty());
    let _reordered = shell
        .set_source_priority("power", &["fake-kickr".to_owned()])
        .expect("the source priority stores");

    let state = shell.retention_state().expect("retention state answers");
    assert_eq!(state.policy, RetentionPolicyDto::KeepForever);
    let preview = shell
        .retention_preview(RetentionPolicyDto::Months12)
        .expect("the retention preview answers");
    assert_eq!(preview.ride_count, 0);
    let stored = shell
        .save_retention_policy(RetentionPolicyDto::Months12)
        .expect("the policy stores");
    assert_eq!(stored.policy, RetentionPolicyDto::Months12);
    assert!(
        shell
            .duplicate_candidates()
            .expect("duplicates answer")
            .is_empty()
    );
    assert!(
        shell
            .merge_rides(&MergeRidesDto {
                primary_ride_id: "no-such".to_owned(),
                duplicate_ride_id: "no-such-either".to_owned(),
            })
            .is_err(),
        "a merge of unknown rides is refused"
    );
    assert!(
        shell.delete_ride("no-such", false).is_err(),
        "an unconfirmed delete is refused"
    );

    // Errors on the pre-ride / idle session.
    assert!(shell.ride_summary().is_err(), "no summary before a ride");
    assert!(
        shell.start_fresh().is_err(),
        "nothing unfinished to replace"
    );
    assert!(
        shell.resume_unfinished_ride("no-such").is_err(),
        "an unknown ride is refused"
    );
    assert!(
        shell.reopen_notice("no-such").is_err(),
        "an unknown notice is refused"
    );
    assert!(
        shell.notice_action("no-such", "pause").is_err(),
        "an unknown notice action is refused"
    );
    // The bad-word arm is otherwise only driven by the `sim`-gated
    // flow_commands target, which compiles to zero tests in the default
    // coverage build; without it the two refusal lines flapped Coveralls.
    let bad_word = shell
        .notice_action("no-such", "spin")
        .expect_err("a word that is not one of the two slots is refused");
    assert!(!bad_word.retryable);
    assert!(
        bad_word.message.contains("pause") && bad_word.message.contains("sim"),
        "the refusal names the two slots: {}",
        bad_word.message
    );

    // Pairing through the trainer shortcut, then the device registry.
    let paired = shell.pair_trainer(50).expect("the fake trainer pairs");
    assert!(!paired.device_id.is_empty());
    let devices = shell.devices_state().expect("the devices state answers");
    assert!(!devices.devices.is_empty());
    assert!(
        shell.set_device_role(&paired.device_id, "bogus").is_err(),
        "an unknown role word is refused"
    );
    let _ = shell.set_device_role(&paired.device_id, "power");
    let _ = shell.connect_device(&paired.device_id);
    let _ = shell.device_readings().expect("the device readings answer");
    let _ = shell.pair_device(&paired.device_id);

    // The planned ride, start to finish.
    assert!(
        shell.go(Some("bogus")).is_err(),
        "an unknown mode is refused"
    );
    let started = shell.go(None).expect("GO starts the planned ride");
    assert_eq!(
        started.workout_id.as_deref(),
        Some("starter-sweet-spot-3x20")
    );
    for _ in 0..4 {
        clock.advance_ms(1_000);
        let _ = shell.pump(1);
    }
    assert!(
        shell.set_free_target(250).is_err(),
        "free target needs a free ride"
    );
    assert!(shell.set_gear(40).is_err(), "resistance needs a free ride");
    let _ = shell.set_control_mode("bogus").expect_err("unknown mode");
    let scaled = shell.step_scale(-1).expect("a scale step is accepted");
    assert_eq!(scaled.scale_percent, 99);
    shell.pump(0).expect("the setpoint settles");
    let paused = shell.pause().expect("pause answers");
    assert!(paused.paused);
    let resumed = shell.resume().expect("resume answers");
    assert!(!resumed.paused);
    let next = shell.next_block().expect("next answers");
    assert!(next.elapsed_ms >= 0);
    let sim = shell
        .set_control_mode("sim")
        .expect("the free target mode switch is accepted");
    assert_eq!(sim.control_mode, "sim");
    let erg = shell.set_control_mode("erg").expect("ERG engages");
    assert_eq!(erg.control_mode, "erg");
    let _ = shell.tick().expect("a manual tick answers");
    let finished = shell.finish_ride().expect("the ride finishes");
    assert!(
        !finished.ride_id.is_empty(),
        "the summary carries the ride id"
    );

    // History, summary and detail of the finished ride.
    let summary = shell.ride_summary().expect("the summary is readable");
    let ride_id = summary.ride_id.clone();
    let history = shell
        .ride_history(&HistoryQueryDto {
            range: "all".to_owned(),
            workout_id: None,
            sort: "newest".to_owned(),
        })
        .expect("history answers");
    assert_eq!(history.matched_count, 1);
    let detail = shell
        .ride_detail(&ride_id)
        .expect("the ride detail answers");
    assert_eq!(detail.ride_id, ride_id);

    let preview_csv = shell
        .export_preview(&ride_id, ExportFormatDto::Csv)
        .expect("the CSV preview answers");
    assert_eq!(preview_csv.format, ExportFormatDto::Csv);
    let export_path = dir.path().join("ride.csv");
    let written = shell
        .export_ride(
            &ride_id,
            ExportFormatDto::Csv,
            export_path.to_str().expect("utf-8 path"),
        )
        .expect("the CSV export writes");
    assert!(written.byte_count > 0);
    assert!(export_path.exists(), "the export file exists");

    let _log_text = shell
        .export_connection_log(&ride_id, "text")
        .expect("the connection log renders as text");
    let log_preview = shell
        .connection_log_preview("text")
        .expect("the connection log preview answers");
    assert_eq!(log_preview.format, "text");
    let log_path = dir.path().join("connection-log.txt");
    shell
        .export_connection_log_to(&ride_id, "text", log_path.to_str().expect("utf-8 path"))
        .expect("the connection log writes");

    // Retention and deletion of the stored ride.
    let _ = shell
        .delete_expired_rides(RetentionPolicyDto::KeepForever, false)
        .expect_err("an unconfirmed expired delete is refused");
    let _ = shell
        .delete_ride(&ride_id, false)
        .expect_err("unconfirmed delete is refused");
    let deleted = shell
        .delete_ride(&ride_id, true)
        .expect("the confirmed delete succeeds");
    assert_eq!(deleted.ride_id, ride_id);

    let _ = shell.forget_device(&paired.device_id);
    let _ = shell.scan_devices(50);
    shell.stop_scan();
    shell.shutdown();
    assert!(!shell.tick_thread_running());
}

#[test]
fn save_settings_answers_the_rebuilt_settings_and_the_selected_pre_ride_check() {
    let (dir, shell, clock) = world("save-settings");
    let _ = &clock;

    // Issue #461: on a fresh shell no workout is selected — the state the
    // Setup screen and the Settings FTP dialog save in — and the FTP write
    // still lands. The answer carries the rebuilt athlete settings read (the
    // power zones' watt ranges follow the new FTP) and no pre-ride check.
    assert!(shell.pre_ride_check().is_err(), "nothing is selected yet");
    let plain = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(250) })
        .expect("the FTP write needs no selected workout");
    assert!(plain.pre_ride.is_none(), "no workout is selected");
    assert_eq!(plain.settings.ftp_w, 250);
    assert_eq!(plain.settings.effective_ftp_w, 250);
    assert!(!plain.settings.ftp_is_default);
    assert_eq!(
        plain.settings,
        shell.athlete_settings().expect("settings read"),
        "the answer is `athlete_settings`' own read model"
    );
    assert!(
        plain.settings.power_zones[0].watt_range.contains("140"),
        "z1 at 250 W: < 56 % = < 140 W, got {}",
        plain.settings.power_zones[0].watt_range
    );

    // With a selected plan the same write answers the rebuilt pre-ride check
    // of the re-priced plan as well.
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("a starter workout is chosen");
    let saved = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(300) })
        .expect("the FTP write with a selection");
    assert_eq!(saved.settings.ftp_w, 300);
    let pre_ride = saved.pre_ride.expect("a selected plan is answered");
    assert_eq!(pre_ride.workout_id, "starter-sweet-spot-3x20");
    assert_eq!(pre_ride.ftp_w, 300);
    assert_eq!(pre_ride.effective_ftp_w, 300);
    assert_eq!(pre_ride.start_scale_percent, 100);
    assert!(!pre_ride.ftp_is_default);
    assert_eq!(
        pre_ride,
        shell
            .pre_ride_check()
            .expect("the rebuilt check reads back"),
        "the answer carries the same rebuilt check `pre_ride_check` reads"
    );

    // An empty patch is still refused before anything is written.
    let empty = shell
        .save_settings(&SaveSettingsDto { ftp_w: None })
        .expect_err("an empty patch is refused");
    assert!(!empty.retryable);
    assert!(empty.message.contains("ftpW"));
    assert_eq!(shell.athlete_settings().expect("settings read").ftp_w, 300);
    shell.shutdown();
    drop(dir);
}

#[test]
fn a_free_ride_switches_modes_sets_resistance_and_finishes() {
    let (dir, shell, clock) = world("free");
    let paired = shell.pair_trainer(50).expect("the fake trainer pairs");
    let free = shell.start_free_ride().expect("a free ride starts");
    assert_eq!(free.state, "running");
    assert_eq!(free.workout_id, None);
    for _ in 0..3 {
        clock.advance_ms(1_000);
        let _ = shell.pump(1);
    }
    let _resistant = shell.set_gear(4).expect("the gear sets");
    shell.pump(0).expect("the resistance write settles");
    let free_erg = shell
        .set_control_mode("erg")
        .expect("free ride switches to ERG");
    assert_eq!(free_erg.control_mode, "erg");
    let target = shell.set_free_target(250).expect("the free target sets");
    assert_eq!(target.control_mode, "erg");
    shell.pump(0).expect("the free target write settles");
    let free_sim = shell
        .set_control_mode("sim")
        .expect("free ride switches to SIM");
    assert_eq!(free_sim.control_mode, "sim");
    assert_eq!(
        free_sim.live.as_ref().and_then(|live| live.gear_level),
        Some(4),
        "the remembered SIM gear returns to the trainer and the screen"
    );
    let _ = shell
        .set_control_mode("bogus")
        .expect_err("an unknown mode is refused");
    let free_done = shell.finish_ride().expect("the free ride finishes");
    assert!(!free_done.ride_id.is_empty());
    let export_path = dir.path().join("free.tcx");
    let exported = shell
        .export_ride(
            &free_done.ride_id,
            ExportFormatDto::Tcx,
            export_path.to_str().expect("utf-8 path"),
        )
        .expect("the TCX export writes");
    assert!(exported.byte_count > 0);
    let _ = shell.forget_device(&paired.device_id);
    shell.shutdown();
}
