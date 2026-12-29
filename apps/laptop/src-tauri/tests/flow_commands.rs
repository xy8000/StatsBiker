//! BE-06 — the flow command surface without a webview (PLT-15, NFR-31,
//! NFR-09, LIVE-12, WKT-19, WKT-22, WKT-23, WKT-29).
//!
//! These tests drive the service layer behind the Tauri commands through the
//! whole vertical slice over `sb-adapter-sim` and a temporary data dir:
//! list → choose → repeats → go → pump → pause → resume → next → step_scale →
//! finish → summary. A manual clock advances ride time, so nothing here reads
//! wall time (BE-08 reuses the same seam).
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a). Without the
//! feature this target compiles to zero tests, like `three_tap.rs`.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_sim::{Fault, SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, GearLevel, InterventionKind, RideId, Segment, SegmentKind,
    StartModeSource, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ipc::SaveSettingsDto;
use sb_ports::{
    Capabilities, ClockPort, PortError, RideLogPort, SampleTick, SettingsPort,
    TrainerGearWattsPort, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell, SystemClock, TICK_PERIOD};
use sb_testkit::{FakeTrainer, ManualClock};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-flow-{tag}-{}", std::process::id()));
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

/// A deterministic runtime: the simulated trainer, the SQLite store in the
/// temp data dir and a clock the test advances by hand.
fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>) -> Runtime {
    runtime_with_trainer(dir, clock, SimTrainer::new())
}

/// The same deterministic runtime with a chosen simulator variant (e.g.
/// `SimTrainer::read_only()` for DEV-01, BE-14).
fn runtime_with_trainer(dir: &DataDir, clock: Arc<ManualClock>, trainer: SimTrainer) -> Runtime {
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn world(tag: &str, tick_period: Duration) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime_in(&dir, Arc::clone(&clock));
    let shell = Shell::from_runtime(runtime, tick_period).expect("the shell opens");
    (dir, shell, clock)
}

/// A tick period long enough that the background thread does not fire during
/// the deterministic command calls; the thread itself is tested separately.
const SLOW_TICK: Duration = Duration::from_secs(600);

#[test]
fn the_whole_flow_runs_through_the_command_surface_over_the_simulator() {
    let (_dir, shell, clock) = world("primary", SLOW_TICK);

    // Home before pairing: the first starter is pre-selected, no device line
    // yet, the FTP is still the 200 W default and the free ride is offered
    // (WKT-26: it records with no device at all).
    let home = shell.home_state().expect("home reads");
    assert_eq!(
        home.preselected_id.as_deref(),
        Some("starter-vo2max-30-15"),
        "PLT-15 fallback: the first template is highlighted"
    );
    assert!(home.planned_today.is_empty());
    assert!(home.devices.is_empty());
    assert_eq!(home.unfinished_ride_id, None);
    assert!(home.can_free_ride, "WKT-26: the free ride is offered");
    assert!(home.ftp_is_default);

    // Pairing is the precondition of the three-tap path over the simulator.
    let paired = shell.pair_trainer(50).expect("the simulator pairs");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(paired.control);
    assert!(paired.power);
    assert!(paired.cadence);

    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1);
    let device = &home.devices[0];
    assert_eq!(device.id, "sim-trainer");
    assert_eq!(device.role, "control");
    assert_eq!(device.state, "ready");
    assert!(device.control && device.power && device.cadence);
    assert!(!device.heart_rate);
    assert!(device.ready);

    // List → choose → repeats → pre-ride check.
    let library = shell.workout_library().expect("the library lists");
    assert_eq!(library.slots.len(), 4);
    assert_eq!(
        library.preselected_id.as_deref(),
        Some("starter-vo2max-30-15")
    );
    assert_eq!(library.slots[0].workouts[0].duration_s, 1_800);

    let chosen = shell
        .choose_workout("starter-over-under-3x12")
        .expect("the 60-minute starter is in the library");
    assert_eq!(chosen.workout_id, "starter-over-under-3x12");
    assert_eq!(chosen.plan.total_duration_s, 3_600);
    assert_eq!(chosen.repeat.as_ref().map(|r| r.count), Some(3));
    assert_eq!(chosen.ftp_w, 200);
    assert_eq!(chosen.start_scale_percent, 100);
    assert_eq!(chosen.effective_ftp_w, 200);
    assert_eq!(chosen.control_mode, "erg");
    assert_eq!(chosen.devices.len(), 1);
    assert_eq!(chosen.missing_metrics, vec!["heartRate"]);

    let repeated = shell.set_repeats(2).expect("the repeat stepper rebuilds");
    assert_eq!(repeated.plan.repeat_count, Some(2));
    assert_eq!(repeated.repeat.as_ref().map(|r| r.count), Some(2));
    assert!(repeated.plan.total_duration_s < chosen.plan.total_duration_s);
    // BE-25, WKT-10: the repeat adjustment changes the plan checksum.
    assert_ne!(chosen.plan.checksum, repeated.plan.checksum);
    assert!(
        repeated.plan.checksum.starts_with("fnv1a64:"),
        "the checksum is the canonical text form"
    );

    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check.workout_id, "starter-over-under-3x12");
    assert_eq!(check.plan.repeat_count, Some(2));
    assert_eq!(check.plan.checksum, repeated.plan.checksum);
    assert_eq!(check.missing_metrics, vec!["heartRate"]);
    assert!(check.ftp_is_default);

    // GO writes the warm-up ramp's start (55 % of 200 W = 110 W) and starts
    // the tick thread.
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.state, "running");
    // BE-25: the started ride executes the previewed plan and carries the
    // previewed checksum.
    let executed = running.plan.as_ref().expect("a planned ride has a plan");
    assert_eq!(executed, &repeated.plan);
    assert_eq!(executed.checksum, check.plan.checksum);
    let ride_id = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(running.target_w, Some(110));
    assert_eq!(running.written_target_w, Some(110));
    assert_eq!(running.block_index, Some(0));
    assert!(running.enforcing);
    assert!(!running.paused);
    let block_count = running.block_count;
    assert!(shell.tick_thread_running(), "the 1 Hz thread is alive");

    // Pump at 1 s steps on the manual clock: three samples at the target.
    assert_eq!(shell.pump(1).expect("first sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("third sample appends"), 1);
    let live = shell.session_state();
    assert_eq!(live.samples, 3);
    let readout = live.live.as_ref().expect("a running ride has a readout");
    assert_eq!(readout.power_w, Some(110));
    assert_eq!(readout.cadence_rpm, Some(90));
    assert_eq!(readout.heart_rate_bpm, Some(140));

    // Pause: 20 % of 110 W = 22 W written, the clock frozen, recording
    // continues.
    let paused = shell.pause().expect("pause steps the target down");
    assert!(paused.paused);
    assert_eq!(paused.target_w, Some(110), "the full target is kept");
    // #280 C2: pause answers with the stepped target before the device
    // acknowledged the 20 % hold; the write settles on the setpoint lane.
    assert_eq!(
        shell.pump(0).expect("the hold write settles"),
        0,
        "pump(0) only waits for pending writes"
    );
    assert_eq!(
        shell.session_state().written_target_w,
        Some(22),
        "LIVE-12: 20 % of 110 W"
    );
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("paused samples still append"), 1);
    assert_eq!(shell.session_state().samples, 4);

    // Resume: the full target immediately and the 5 s lead-in.
    let resumed = shell.resume().expect("resume restores the target");
    assert!(!resumed.paused);
    assert!(resumed.in_lead_in);
    assert_eq!(
        resumed.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(5_000)
    );
    assert_eq!(shell.pump(0).expect("the resume write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(110));

    // Next: forward only; block 1 is 1 min at 105 % of 200 W = 210 W.
    let next = shell.next_block().expect("Next moves to block 1");
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(210));
    assert_eq!(shell.pump(0).expect("the block write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(210));

    // step_scale: +5 % re-prices the ride's targets against the effective FTP
    // (105 % of 200 W = 210 W), never writes the stored start scale back.
    let scaled = shell.step_scale(5).expect("the scale steps up");
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.effective_ftp_w, 210);
    assert!(scaled.can_scale_up);

    // Finish → summary, computed from the stored ride.
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised, "DATA-02: Done and Quit render only then");
    assert_eq!(
        summary.duration_ms, 2_000,
        "end falls back to the last sample"
    );
    assert_eq!(summary.avg_power_w, Some(88), "(110×3 + 22) / 4");
    assert_eq!(summary.max_power_w, Some(110));
    assert_eq!(summary.avg_cadence_rpm, Some(90));
    assert_eq!(summary.avg_heart_rate_bpm, Some(140));
    assert!(summary.work_kj.is_some());
    assert_eq!(summary.zones.len(), 7, "Z1 … Z7 in order");
    assert_eq!(
        summary.zones.iter().map(|zone| zone.seconds).sum::<u32>(),
        2,
        "the whole ride is zoned"
    );
    assert_eq!(summary.intervals.len(), block_count);
    assert_eq!(summary.graph.points.len(), 3);
    assert!(summary.sweet_spot.is_some());
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].state, "notConfigured");

    // The summary command recomputes from the raw record and matches; a
    // second finish returns the same finalisation (DATA-02).
    assert_eq!(
        shell
            .ride_summary()
            .expect("ride_summary reads the stored ride"),
        summary
    );
    assert_eq!(
        shell.finish_ride().expect("a second finish is idempotent"),
        summary
    );

    // The session is over: the published snapshot is Idle again and the tick
    // thread has stopped.
    assert_eq!(shell.session_state().state, "idle");
    wait_until(
        || !shell.tick_thread_running(),
        "the tick thread stops on finish",
    );

    // A finished ride does not lock the flow: the next workout can be chosen
    // right away from a fresh Idle host, and the in-ride scale step never
    // wrote the stored start scale back (WKT-19).
    let next_workout = shell
        .choose_workout("starter-vo2max-30-15")
        .expect("a new workout can be chosen after finishing");
    assert_eq!(next_workout.workout_id, "starter-vo2max-30-15");
    assert_eq!(next_workout.start_scale_percent, 100);
    assert_eq!(next_workout.ftp_w, 200);
}

#[test]
fn a_read_only_trainer_is_labelled_read_only_and_records_without_a_setpoint() {
    let dir = DataDir::new("read-only");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime_with_trainer(&dir, Arc::clone(&clock), SimTrainer::read_only());
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    // DEV-01: pairing succeeds and the trainer is labelled read-only.
    let paired = shell
        .pair_trainer(50)
        .expect("the read-only simulator still pairs");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(!paired.control, "DEV-01: control = false");
    assert!(paired.power && paired.cadence, "recording stays allowed");

    // The home line carries the capability result: control off, the missing
    // characteristic named and the labelled reason.
    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1);
    let device = &home.devices[0];
    assert_eq!(device.id, "sim-trainer");
    assert!(!device.control);
    assert!(device.power && device.cadence);
    assert_eq!(
        device.missing_characteristics,
        vec!["controlPoint".to_string()]
    );
    assert_eq!(
        device.read_only_reason.as_deref(),
        Some("FTMS Control Point missing")
    );
    assert!(device.ready);

    // The pre-ride check names the missing characteristic and the missing
    // control metric; GO is still allowed.
    let chosen = shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the 30 min starter is in the library");
    assert_eq!(
        chosen.devices[0].missing_characteristics,
        vec!["controlPoint".to_string()]
    );
    assert_eq!(
        chosen.devices[0].read_only_reason.as_deref(),
        Some("FTMS Control Point missing")
    );
    assert_eq!(chosen.missing_metrics, vec!["control", "heartRate"]);
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(
        check.devices[0].missing_characteristics,
        vec!["controlPoint".to_string()]
    );

    // GO starts a record-only ride: no setpoint is written, the samples still
    // record.
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.state, "running");
    assert_eq!(running.written_target_w, None, "no setpoint was written");
    assert!(!running.enforcing);
    assert_eq!(running.setpoint, "idle");
    assert_eq!(shell.pump(1).expect("first sample records"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample records"), 1);
    let live = shell.session_state();
    assert_eq!(live.samples, 2);
    assert_eq!(live.written_target_w, None);

    // Pause and resume freeze the clock without a setpoint write.
    let paused = shell.pause().expect("pause the record-only ride");
    assert!(paused.paused);
    assert_eq!(paused.written_target_w, None);
    let resumed = shell.resume().expect("resume the record-only ride");
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, None);
    shell.shutdown();
}

#[test]
fn go_with_a_sim_override_records_sim_as_the_ride_start_mode() {
    let (dir, shell, _clock) = world("mode-override", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");

    // A fresh store carries ERG on the pre-ride check (WKT-17 mode memory).
    let chosen = shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    assert_eq!(chosen.control_mode, "erg");

    // An unknown mode word is refused before anything is written and the
    // selection stays in place for the retry.
    let refused = shell.go(Some("spin")).unwrap_err();
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("erg") && refused.message.contains("sim"),
        "the refusal names the two modes: {}",
        refused.message
    );
    let still_selected = shell
        .pre_ride_check()
        .expect("a refused GO leaves the selection in place for the retry");
    assert_eq!(still_selected.workout_id, "starter-sweet-spot-3x20");
    assert_eq!(
        shell.session_state().ride_id,
        None,
        "no ride was opened by the refused GO"
    );

    // The athlete overrides the carried ERG to SIM on the pre-ride check:
    // GO starts the ride and records SIM as the ride's start mode with
    // source `override` (WKT-17).
    let running = shell
        .go(Some("sim"))
        .expect("GO with a SIM override starts the ride");
    assert_eq!(running.state, "running");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).expect("valid ride id");

    // Read the record back from disk, the way a finished ride is stored.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride header was written when the ride opened");
    assert_eq!(
        record.header.start_mode,
        ControlMode::Sim,
        "WKT-17: the mode the workout started in is SIM"
    );
    assert_eq!(
        record.header.start_mode_source,
        StartModeSource::Override,
        "WKT-17: the start mode came from the pre-start override"
    );
}

#[test]
fn go_requesting_the_carried_mode_is_recorded_as_carried() {
    let (dir, shell, _clock) = world("mode-carried", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");

    // UI-22 sends the mode in force on every GO, so a request equal to the
    // carried mode is recorded as `carried`, not as an override.
    let running = shell
        .go(Some("erg"))
        .expect("GO with the carried mode starts the ride");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).expect("valid ride id");
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride header was written when the ride opened");
    assert_eq!(record.header.start_mode, ControlMode::Erg);
    assert_eq!(
        record.header.start_mode_source,
        StartModeSource::Carried,
        "asking for the carried mode is not an override"
    );
}

#[test]
fn the_start_mode_memory_round_trips_through_settings_across_restarts() {
    let (dir, shell, _clock) = world("mode-memory", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");

    // A fresh store carries ERG on the pre-start view (WKT-17 mode memory).
    let chosen = shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    assert_eq!(chosen.control_mode, "erg");

    // A ride that STARTS in ERG, is switched to SIM mid-workout and finishes
    // in SIM: the memory is what the workout started in (WKT-17, §8.8 rule 4).
    let running = shell.go(None).expect("GO starts in the carried ERG");
    assert_eq!(running.control_mode, "erg");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();
    let sim = shell.set_control_mode("sim").expect("the switch to SIM");
    assert_eq!(sim.control_mode, "sim");
    let _ = shell.finish_ride().expect("the ride finishes");
    let after = shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("the next pre-start view");
    assert_eq!(
        after.control_mode, "erg",
        "a mid-workout switch never rewrites the mode memory"
    );
    // The stored ride kept what it started in as well.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert_eq!(record.header.start_mode, ControlMode::Erg);
    assert_eq!(record.header.start_mode_source, StartModeSource::Carried);
    drop(shell);

    // The memory survives the restart: the reopened shell carries ERG and its
    // remembered trainer reconnects without a pairing call (BE-17).
    let reopened = Shell::from_runtime(
        runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS + 60_001))),
        SLOW_TICK,
    )
    .expect("reopen");
    reopened.start_remembered_devices();
    assert!(
        reopened.wait_io_idle(Duration::from_secs(5)),
        "the start reconnect completed"
    );
    let home = reopened.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1, "the remembered trainer reconnects");
    assert!(home.devices[0].ready);
    let chosen = reopened
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose after reopen");
    assert_eq!(chosen.control_mode, "erg");

    // A one-tap override at Start writes SIM at Start, not at ride end.
    let running = reopened.go(Some("sim")).expect("GO with the SIM override");
    assert_eq!(running.control_mode, "sim");
    assert!(running.ride_id.is_some(), "GO opens the ride");
    // The memory is already durable while the ride is still running: read it
    // back through a fresh store handle in the middle of the ride.
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        let stored = sb_app::Settings::new(&mut store)
            .load()
            .expect("settings load");
        assert_eq!(
            stored.control_mode,
            ControlMode::Sim,
            "WKT-17: written at Start, durable before the ride ends"
        );
    }
    // Switching back to ERG mid-workout does not rewrite the memory either.
    let erg = reopened.set_control_mode("erg").expect("the switch to ERG");
    assert_eq!(erg.control_mode, "erg");
    let _ = reopened.finish_ride().expect("the ride finishes");
    drop(reopened);

    // Second restart: the memory is SIM (what the ride started in), and the
    // next ride started in the carried mode records SIM with source carried.
    let again = Shell::from_runtime(
        runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS + 120_002))),
        SLOW_TICK,
    )
    .expect("reopen again");
    let chosen = again
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose after the second restart");
    assert_eq!(
        chosen.control_mode, "sim",
        "the memory is what the ride started in"
    );
    let running = again.go(None).expect("GO starts in the carried SIM");
    assert_eq!(running.control_mode, "sim");
    assert!(!running.enforcing, "SIM enforces no target");
    assert_eq!(
        running.written_target_w, None,
        "GO in SIM writes no first target"
    );
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert_eq!(record.header.start_mode, ControlMode::Sim);
    assert_eq!(record.header.start_mode_source, StartModeSource::Carried);
    let _ = again.finish_ride();
    again.shutdown();
}

#[test]
fn the_mid_workout_switch_releases_on_sim_and_reapplies_the_target_on_erg() {
    let (dir, shell, clock) = world("mode-switch", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.control_mode, "erg");
    assert!(running.enforcing);
    assert_eq!(running.written_target_w, Some(110), "55 % of 200 W");
    assert!(running.block_count > 1, "the starter has several blocks");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();

    // Two 1 Hz samples before the switch: recording is in flight.
    assert_eq!(shell.pump(1).expect("first sample"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample"), 1);

    // An unknown mode word is refused before anything is written and the
    // ride stays in ERG.
    let refused = shell.set_control_mode("spin").unwrap_err();
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("erg") && refused.message.contains("sim"),
        "the refusal names the two modes: {}",
        refused.message
    );
    assert_eq!(shell.session_state().control_mode, "erg");

    // ERG → SIM: one release; the target stays on screen as the reference,
    // nothing is enforced and the ride keeps running.
    let sim = shell.set_control_mode("sim").expect("the switch to SIM");
    assert_eq!(sim.state, "running");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.target_w, Some(110), "the target stays as a reference");
    assert_eq!(sim.written_target_w, None, "the setpoint was released");
    assert_eq!(sim.samples, 2, "no sample is dropped by the switch");

    // The released simulator holds no target: the next work sample carries no
    // power (the trainer follows simulated resistance), yet recording goes on.
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("a SIM sample appends"), 1);
    assert_eq!(shell.session_state().samples, 3);
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let samples = store.read(&ride_id).expect("the samples read back");
    assert_eq!(samples.len(), 3, "the SIM sample was recorded");
    assert!(
        samples[..2].iter().all(|sample| sample.power.is_some()),
        "harness check: the ERG samples carried power"
    );
    assert_eq!(
        samples[2].power, None,
        "the released simulator drives no target"
    );

    // Pause, resume, Next and a scale step in SIM all leave the setpoint
    // released: the answer's writtenTargetW stays null.
    let paused = shell.pause().expect("pause in SIM");
    assert!(paused.paused);
    assert_eq!(paused.written_target_w, None);
    clock.advance_ms(1_000);
    let resumed = shell.resume().expect("resume in SIM");
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, None);
    clock.advance_ms(5_000);
    let cleared = shell.tick().expect("the lead-in clears");
    assert!(!cleared.in_lead_in);

    let next = shell.next_block().expect("Next in SIM advances the block");
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.written_target_w, None, "Next in SIM writes nothing");
    let scaled = shell.step_scale(5).expect("the scale steps in SIM");
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(
        scaled.written_target_w, None,
        "a SIM scale step writes nothing"
    );
    let target = scaled
        .target_w
        .expect("block 1 has a target at the new scale");

    // SIM → ERG: the target the plan calls for now, against the effective
    // FTP in force (WKT-19), is written and held.
    let erg = shell.set_control_mode("erg").expect("the switch to ERG");
    assert_eq!(erg.control_mode, "erg");
    assert!(erg.enforcing);
    assert_eq!(erg.target_w, Some(target));
    assert_eq!(erg.written_target_w, Some(target));

    // The stored record carries both ModeSwitch interventions with a ride
    // time and block index, and its start mode is still what the ride began
    // in (WKT-17, WKT-18).
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert_eq!(record.header.start_mode, ControlMode::Erg);
    let switches: Vec<(i64, u32, ControlMode)> = record
        .interventions
        .iter()
        .filter_map(|row| match row.kind {
            InterventionKind::ModeSwitch { to } => Some((row.at.as_millis(), row.block_index, to)),
            _ => None,
        })
        .collect();
    assert_eq!(switches.len(), 2, "one intervention per switch");
    assert_eq!(switches[0].2, ControlMode::Sim);
    assert_eq!(switches[0].1, 0, "ERG → SIM in block 0");
    assert_eq!(switches[1].2, ControlMode::Erg);
    assert_eq!(switches[1].1, 1, "SIM → ERG in block 1");
    assert!(
        switches[0].0 < switches[1].0,
        "the ride time moves between the two switches"
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn sim_is_refused_when_the_trainer_has_no_simulation_control() {
    let dir = DataDir::new("mode-capability");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    let runtime = Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens"),
        trainer: Box::new(SimTrainer::new().with_capabilities(Capabilities {
            control: true,
            simulation: false,
            power: true,
            cadence: true,
            ..Capabilities::default()
        })),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();

    // §8.8 rule 5: capability is checked, not assumed — the trainer without
    // simulation control refuses SIM with the reason and the ride stays ERG.
    let refused = shell.set_control_mode("sim").unwrap_err();
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("simulation"),
        "the refusal names the missing capability: {}",
        refused.message
    );
    let still = shell.session_state();
    assert_eq!(still.control_mode, "erg");
    assert!(still.enforcing);
    assert_eq!(still.setpoint, "requested");
    assert!(still.written_target_w.is_some());

    // The refused switch is not recorded as an intervention.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert!(
        !record
            .interventions
            .iter()
            .any(|row| matches!(row.kind, InterventionKind::ModeSwitch { .. })),
        "a refused switch leaves no ModeSwitch intervention"
    );
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn the_mid_workout_switch_to_sim_works_without_a_trainer_or_control_channel() {
    // Operator report 2026-12-20: an active ERG workout could not be switched
    // to SIM without a trainer — "disconnected no trainer connected". With no
    // device paired the ride records only, so there is nothing to release.
    let (_dir, shell, _clock) = world("mode-no-trainer", SLOW_TICK);
    assert!(
        shell.home_state().expect("home reads").devices.is_empty(),
        "harness check: no trainer is paired"
    );
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.state, "running");
    assert_eq!(running.control_mode, "erg", "the carried start mode");
    assert!(!running.enforcing, "no device: nothing is enforced");

    // ERG → SIM succeeds and the snapshot is SIM with nothing enforced.
    let sim = shell
        .set_control_mode("sim")
        .expect("the switch to SIM works with no trainer");
    assert_eq!(sim.state, "running");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None);
    assert_eq!(
        sim.target_w, running.target_w,
        "the target stays as reference"
    );
    assert_eq!(shell.session_state().control_mode, "sim");
    assert_eq!(shell.session_state().state, "running");

    // SIM → ERG without a control channel is the symmetric record-only mode
    // change (WKT-18, §8.8): the plan target stays visible and no write is
    // made.
    let erg = shell
        .set_control_mode("erg")
        .expect("the switch to ERG works record-only with no trainer");
    assert_eq!(erg.state, "running");
    assert_eq!(erg.control_mode, "erg");
    assert!(!erg.enforcing);
    assert_eq!(erg.setpoint, "idle");
    assert_eq!(erg.written_target_w, None);
    assert_eq!(erg.target_w, sim.target_w);
    assert_eq!(shell.session_state().control_mode, "erg");
    assert_eq!(shell.session_state().state, "running");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_read_only_trainer_switches_to_sim_without_a_release_write() {
    // DEV-01: a trainer without Control Point has no control channel, so the
    // carried ERG ride enforces nothing and ERG → SIM needs no release.
    let dir = DataDir::new("mode-read-only");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime_with_trainer(&dir, Arc::clone(&clock), SimTrainer::read_only());
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    let paired = shell
        .pair_trainer(50)
        .expect("the read-only simulator still pairs");
    assert!(!paired.control);
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the record-only ride");
    assert_eq!(running.control_mode, "erg");
    assert!(!running.enforcing);

    let sim = shell
        .set_control_mode("sim")
        .expect("the switch to SIM works on a read-only trainer");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None);

    // Back to ERG is the symmetric record-only mode change (WKT-18, §8.8):
    // no write reaches the read-only trainer and the plan target stays.
    let erg = shell
        .set_control_mode("erg")
        .expect("the switch to ERG works record-only on a read-only trainer");
    assert_eq!(erg.control_mode, "erg");
    assert!(!erg.enforcing);
    assert_eq!(erg.setpoint, "idle");
    assert_eq!(erg.written_target_w, None);
    assert_eq!(erg.target_w, sim.target_w);
    assert_eq!(shell.session_state().control_mode, "erg");
    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn a_tick_clears_the_resume_lead_in() {
    let (_dir, shell, clock) = world("lead-in", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    shell.go(None).expect("GO starts the ride");

    // Ride 10 s, then pause: the clock freezes at 10 000 ms.
    clock.advance_ms(10_000);
    shell.pause().expect("pause");
    clock.advance_ms(1_000);
    assert_eq!(shell.session_state().elapsed_ms, 10_000);

    let resumed = shell.resume().expect("resume");
    assert!(resumed.in_lead_in, "the 5 s lead-in runs");
    assert_eq!(
        resumed.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(5_000)
    );
    assert_eq!(
        resumed.elapsed_ms, 10_000,
        "the lead-in is not workout time: the clock is still frozen at Continue"
    );

    // The old trap: one millisecond before the end the ride is still in the
    // lead-in and the clock has not moved; the next tick is the clear tick.
    clock.advance_ms(4_999);
    let early = shell.tick().expect("tick at 4 999 ms");
    assert!(early.in_lead_in, "4 999 ms is still inside the 5 s lead-in");
    assert_eq!(
        early.elapsed_ms, 10_000,
        "still frozen one millisecond before the end"
    );
    assert_eq!(
        early.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(1)
    );

    // At exactly 5 000 ms one tick clears it, and the clock runs again from
    // the value the pause froze: the lead-in is never workout time.
    clock.advance_ms(1);
    let cleared = shell.tick().expect("tick at 5 000 ms");
    assert!(
        !cleared.in_lead_in,
        "LIVE-12: the tick at exactly 5 000 ms cleared the lead-in"
    );
    assert_eq!(
        cleared.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(0)
    );
    assert_eq!(cleared.elapsed_ms, 10_000, "the clear tick is still frozen");

    clock.advance_ms(1_000);
    let running = shell.tick().expect("tick 1 s after the clear");
    assert_eq!(
        running.elapsed_ms, 11_000,
        "the clock runs on after the lead-in end"
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn the_tick_thread_ends_the_resume_lead_in_five_seconds_after_resume() {
    // Real clock and the production 1 Hz period: the tick thread clears the
    // lead-in on its own and `resume` re-plans its wake, so the ride clock
    // restarts 5 000 ms after Continue instead of up to a second later on the
    // phase of a former 1 Hz tick (LIVE-12, 2026-12-20).
    let dir = DataDir::new("lead-in-tick");
    let runtime = Runtime {
        clock: Arc::new(SystemClock::new()),
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, TICK_PERIOD).expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    shell.go(None).expect("GO starts the ride");
    assert!(shell.tick_thread_running(), "the 1 Hz thread is alive");

    // Pause and resume right after a periodic tick: wait for the thread's
    // first sample (the tick at ~1 s), land 40 ms later, so resume is almost
    // a full period away from the next wakeup and the old code — which waited
    // for the next periodic tick — would have added nearly a second.
    wait_until(
        || shell.session_state().samples >= 1,
        "the tick thread writes its first sample",
    );
    std::thread::sleep(Duration::from_millis(40));
    shell.pause().expect("pause");
    let paused_elapsed = shell.session_state().elapsed_ms;
    let resumed_at = Instant::now();
    let resumed = shell.resume().expect("resume");
    assert!(resumed.in_lead_in, "the 5 s lead-in runs");
    let frozen_elapsed = resumed.elapsed_ms;
    assert!(frozen_elapsed >= paused_elapsed);

    // Wait for the thread's clear tick and measure it against the resume.
    let deadline = resumed_at + Duration::from_secs(8);
    while shell.session_state().in_lead_in {
        assert!(
            Instant::now() < deadline,
            "the tick thread never cleared the lead-in"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let lead_in = resumed_at.elapsed();
    assert!(
        lead_in >= Duration::from_millis(4_950),
        "the lead-in ended too early: {lead_in:?}"
    );
    // The upper bound keeps room for the shared runner's scheduling and I/O
    // delay on the clear tick (it commits its sample before publishing); the
    // phase-based wait of the old loop added close to a full second on top.
    assert!(
        lead_in <= Duration::from_millis(5_600),
        "the lead-in ran {lead_in:?}, not 5 s: a tick phase added up to a second"
    );

    // The clock restarts at the frozen time and runs on after the clear. The
    // clear tick itself does its pump before it snapshots, so the published
    // `elapsed_ms` carries the milliseconds of that work — a scheduling
    // effect, never a whole second of tick phase.
    let cleared = shell.session_state();
    assert!(
        cleared.elapsed_ms >= frozen_elapsed && cleared.elapsed_ms <= frozen_elapsed + 500,
        "the clock restarted at {frozen_elapsed} ms, the clear tick published {} ms",
        cleared.elapsed_ms
    );
    wait_until(
        || shell.session_state().elapsed_ms > frozen_elapsed,
        "the ride clock runs on after the lead-in",
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

#[test]
fn the_tick_thread_ticks_while_riding_and_stops_on_exit() {
    let (_dir, shell, _clock) = world("tick", Duration::from_millis(20));
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    shell.go(None).expect("GO starts the ride");
    assert!(shell.tick_thread_running());

    // The thread wakes on its own and pumps samples into the store.
    wait_until(
        || shell.session_state().samples >= 1,
        "the tick thread pumps a sample",
    );
    assert!(shell.tick_thread_running());

    // On app exit (shutdown) the thread is joined and gone.
    shell.shutdown();
    assert!(
        !shell.tick_thread_running(),
        "shutdown joins the tick thread"
    );
}

#[test]
fn pause_resume_next_and_scale_step_persist_as_interventions_and_move_the_summary() {
    let (dir, shell, clock) = world("interventions", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();
    assert_eq!(running.written_target_w, Some(110), "55 % of 200 W");

    // Two 1 Hz samples, then pause at ride time 2 000 ms.
    assert_eq!(shell.pump(1).expect("first sample"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample"), 1);
    clock.advance_ms(1_000);
    let paused = shell.pause().expect("pause steps the target down");
    assert!(paused.paused);
    assert_eq!(paused.target_w, Some(110), "the full target is kept");
    // #280 C2: the response precedes the device ack; `pump(0)` waits for the
    // pending hold write to settle before the confirmed target is read.
    assert_eq!(shell.pump(0).expect("the hold write settles"), 0);
    assert_eq!(
        shell.session_state().written_target_w,
        Some(22),
        "20 % of 110 W"
    );

    // Pausing twice and Next while paused are no-ops or refused: no rows.
    let again = shell.pause().expect("a second pause is a no-op");
    assert!(again.paused);
    assert!(shell.next_block().is_err(), "Next is refused while paused");
    assert_eq!(shell.session_state().block_index, Some(0));

    // Resume at Continue 1.5 s later; the clock is still frozen at 2 000 ms.
    clock.advance_ms(1_500);
    let resumed = shell.resume().expect("resume restores the target");
    assert!(resumed.in_lead_in);
    assert_eq!(shell.pump(0).expect("the resume write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(110));
    assert!(
        shell.resume().is_err(),
        "resume with nothing paused is refused"
    );

    // The 5 s lead-in clears on the tick; the clock restarts at 2 000 ms and
    // one more second brings the ride to 3 000 ms.
    clock.advance_ms(5_000);
    let cleared = shell.tick().expect("the lead-in clears");
    assert!(!cleared.in_lead_in);
    clock.advance_ms(1_000);

    // delta == 0 is a no-op; Next moves to block 1; +5 % steps the effective
    // FTP to 210 W — each changing command persists one intervention.
    let noop = shell.step_scale(0).expect("a zero step is a no-op");
    assert_eq!(noop.effective_ftp_w, 200);
    let next = shell.next_block().expect("Next moves to block 1");
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(210), "105 % of 200 W");
    let scaled = shell.step_scale(5).expect("the scale steps up");
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.effective_ftp_w, 210);
    assert_eq!(scaled.target_w, Some(221), "105 % of 210 W");

    // The finish summary is computed from the stored record: block 1's
    // target resolves against the effective FTP the stored ScaleStep leaves
    // in force (105 % of 210 W = 221 W, not the unstepped 210 W).
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(
        summary.intervals[1].target_w, 221,
        "the stored scale step moved the interval target"
    );
    assert_ne!(
        summary.intervals[1].target_w, 210,
        "without the ScaleStep row this interval would read 210 W"
    );

    // Read the rides back from SQLite: every changing command left its row
    // with ride time, block index and payload; the refused/no-op calls left
    // none (WKT-12, WKT-19, §8.9).
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    let rows: Vec<(i64, u32, InterventionKind)> = record
        .interventions
        .iter()
        .map(|row| (row.at.as_millis(), row.block_index, row.kind.clone()))
        .collect();
    assert_eq!(
        rows,
        vec![
            (2_000, 0, InterventionKind::Pause),
            (2_000, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
            (3_000, 1, InterventionKind::NextBlock),
            (
                3_000,
                1,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: sb_domain::Watt::new(210).unwrap(),
                }
            ),
        ]
    );
    shell.shutdown();
}

#[test]
fn the_scale_steps_to_the_50_and_200_percent_bounds_and_persists_each_step() {
    // Every new ride starts at 100 % (n0 = 0, operator rule 2026-12-20):
    // stepping reaches the 50 % floor with d = -50 and the 200 % ceiling with
    // d = +100, and both extremes persist through SQLite in the intervention
    // log while the header keeps the 100 % start.
    let cases = [
        // tag, delta, final %, d, effective FTP W, target W
        ("step-bound-down", -50i16, 50u16, -50i16, 100u16, 55u16),
        ("step-bound-up", 100, 200, 100, 400, 220),
    ];
    for (tag, delta, percent, step_d, effective_w, target_w) in cases {
        let (dir, shell, _clock) = world(tag, SLOW_TICK);
        shell.pair_trainer(50).expect("the simulator pairs");
        shell
            .choose_workout("starter-over-under-3x12")
            .expect("choose");
        assert_eq!(
            shell
                .pre_ride_check()
                .expect("pre-ride check")
                .start_scale_percent,
            100,
            "every new ride starts at 100 %"
        );

        let running = shell.go(None).expect("GO starts the ride at 100 %");
        let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();
        let stepped = shell.step_scale(delta).expect("the step reaches its bound");
        assert_eq!(stepped.scale_percent, percent);
        assert_eq!(stepped.effective_ftp_w, effective_w);
        assert_eq!(stepped.target_w, Some(target_w));
        shell.finish_ride().expect("finish finalises the ride");

        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
        let record = store
            .read_record(&ride_id)
            .expect("the ride record reads back")
            .expect("the ride is stored");
        assert_eq!(
            record.header.start_scale_n, 0,
            "the ride header keeps the 100 % start scale"
        );
        assert_eq!(
            record.header.step_count, 0,
            "the header is at the start offset"
        );
        assert_eq!(record.interventions.len(), 1, "one ScaleStep row");
        assert_eq!(record.interventions[0].block_index, 0);
        assert_eq!(
            record.interventions[0].kind,
            InterventionKind::ScaleStep {
                step_count: step_d,
                effective_ftp_w: Watt::new(effective_w).unwrap(),
            },
            "the step count d = {step_d} survives SQLite"
        );
        shell.shutdown();
    }
}

#[test]
fn commands_in_the_wrong_state_return_non_retryable_english_errors() {
    let (_dir, shell, _clock) = world("wrong-state", SLOW_TICK);

    let errors = [
        ("go", shell.go(None).unwrap_err()),
        ("pause", shell.pause().unwrap_err()),
        ("resume", shell.resume().unwrap_err()),
        ("next_block", shell.next_block().unwrap_err()),
        ("step_scale", shell.step_scale(1).unwrap_err()),
        (
            "set_control_mode",
            shell.set_control_mode("sim").unwrap_err(),
        ),
        ("finish_ride", shell.finish_ride().unwrap_err()),
        ("ride_summary", shell.ride_summary().unwrap_err()),
        ("pre_ride_check", shell.pre_ride_check().unwrap_err()),
        ("set_repeats", shell.set_repeats(2).unwrap_err()),
        ("pump", shell.pump(1).unwrap_err()),
        ("tick", shell.tick().unwrap_err()),
        (
            "choose_workout",
            shell.choose_workout("does-not-exist").unwrap_err(),
        ),
    ];
    for (command, error) in errors {
        assert!(
            !error.retryable,
            "{command}: a wrong-state refusal is not retryable"
        );
        assert!(
            !error.message.is_empty() && error.message.is_ascii(),
            "{command}: the message is English: {}",
            error.message
        );
    }
    assert!(
        shell
            .pause()
            .unwrap_err()
            .message
            .contains("cannot pause while the session is idle"),
        "the refusal names the state from the use case"
    );
    assert!(
        shell
            .choose_workout("does-not-exist")
            .unwrap_err()
            .message
            .contains("no workout with id does-not-exist")
    );
}

#[test]
fn save_settings_writes_without_a_selected_workout_and_reprices_a_selected_plan() {
    let dir = DataDir::new("settings");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell =
        Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK).expect("shell opens");

    // The fresh-store defaults show on the home read: the FTP is the 200 W
    // default (WKT-16) and no free ride is offered in v0.1.
    let home = shell.home_state().expect("home reads");
    assert!(home.ftp_is_default);

    // Issue #461: on a fresh shell no workout is selected — the state the
    // Setup screen and the Settings FTP dialog save in — and the FTP write
    // still lands. The answer is the rebuilt athlete settings read and no
    // pre-ride check.
    let plain = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(250) })
        .expect("the FTP write needs no selected workout");
    assert!(plain.pre_ride.is_none(), "no workout is selected");
    assert_eq!(plain.settings.ftp_w, 250);
    assert_eq!(plain.settings.start_scale_percent, 100);
    assert_eq!(plain.settings.effective_ftp_w, 250);
    assert!(
        !plain.settings.ftp_is_default,
        "WKT-16: the default flag clears on the first confirmed value"
    );
    assert_eq!(
        plain.settings,
        shell.athlete_settings().expect("settings read"),
        "the answer is `athlete_settings`' own read model — the power zones' \
         watt ranges follow the stored FTP"
    );
    assert!(!shell.home_state().expect("home reads").ftp_is_default);

    // Choose so the next write has a selection to re-price (rebuild_host).
    let chosen = shell
        .choose_workout("starter-over-under-3x12")
        .expect("choose");
    assert_eq!(chosen.ftp_w, 250);
    assert_eq!(chosen.start_scale_percent, 100);
    assert_eq!(chosen.effective_ftp_w, 250);
    assert!(!chosen.ftp_is_default);
    assert_eq!(chosen.control_mode, "erg");

    // With a selected plan the write answers both reads: the athlete settings
    // and the rebuilt pre-ride check of the re-priced plan. The start scale is
    // not a setting (operator rule 2026-12-20) and stays at 100 %.
    let saved = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(300) })
        .expect("the FTP write is valid");
    assert_eq!(saved.settings.ftp_w, 300);
    assert_eq!(saved.settings.start_scale_percent, 100);
    assert_eq!(saved.settings.effective_ftp_w, 300);
    let re_priced = saved.pre_ride.expect("a selected plan is answered");
    assert_eq!(re_priced.workout_id, "starter-over-under-3x12");
    assert_eq!(re_priced.plan.repeat_count, Some(3));
    assert_eq!(re_priced.ftp_w, 300);
    assert_eq!(re_priced.start_scale_percent, 100);
    assert_eq!(re_priced.effective_ftp_w, 300);
    assert!(!re_priced.ftp_is_default);
    assert!(
        re_priced.plan.total_work_kj > chosen.plan.total_work_kj,
        "rebuild_host re-priced the selected plan: {:?} -> {:?}",
        chosen.plan.total_work_kj,
        re_priced.plan.total_work_kj
    );

    // An empty patch is refused before anything is written and changes
    // nothing — the store keeps the last valid value.
    let empty = shell
        .save_settings(&SaveSettingsDto { ftp_w: None })
        .unwrap_err();
    assert!(!empty.retryable);
    assert!(empty.message.contains("ftpW"));
    let unchanged = shell.pre_ride_check().expect("pre-ride check reads");
    assert_eq!(unchanged.start_scale_percent, 100);
    assert_eq!(unchanged.ftp_w, 300);
    assert_eq!(shell.athlete_settings().expect("settings read").ftp_w, 300);

    // The values survive a restart of the shell over the same data dir.
    drop(shell);
    let reopened = Shell::from_runtime(runtime_in(&dir, clock), SLOW_TICK).expect("reopen");
    assert!(!reopened.home_state().unwrap().ftp_is_default);
    let again = reopened
        .choose_workout("starter-over-under-3x12")
        .expect("choose after reopen");
    assert_eq!(again.ftp_w, 300);
    assert_eq!(again.start_scale_percent, 100);
    assert_eq!(again.effective_ftp_w, 300);
    assert!(!again.ftp_is_default);
}

#[test]
fn save_settings_while_a_ride_runs_leaves_the_running_base_to_set_ftp() {
    let (dir, shell, clock) = world("settings-running", SLOW_TICK);
    shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(250) })
        .expect("the FTP write needs no selected workout");
    shell
        .choose_workout("starter-over-under-3x12")
        .expect("choose");
    shell.pair_trainer(50).expect("the sim trainer pairs");
    let running = shell.go(None).expect("GO starts the planned ride");
    assert_eq!(running.state, "running");
    let in_ride_ftp = running.ftp_w;

    // Issue #461: the write lands regardless of the session state, but a
    // running ride is not re-priced behind its back — its base changes only
    // through `set_ftp` (ADR-0020). The answer carries the new stored value
    // and no pre-ride check (a ride runs, nothing is selected).
    let saved = shell
        .save_settings(&SaveSettingsDto { ftp_w: Some(280) })
        .expect("the FTP write lands while a ride runs");
    assert!(saved.pre_ride.is_none(), "no pre-ride check while running");
    assert_eq!(saved.settings.ftp_w, 280);
    assert_eq!(saved.settings.effective_ftp_w, 280);
    let still = shell.session_state();
    assert_eq!(
        (still.state, still.ftp_w),
        ("running", in_ride_ftp),
        "the running ride keeps the base it started with"
    );

    // The running-ride confirmation path is `set_ftp`: it reaches the running
    // host at once and answers the session snapshot.
    let confirmed = shell.set_ftp(260).expect("set_ftp confirms in the ride");
    assert_eq!(confirmed.ftp_w, 260);
    assert_eq!(shell.session_state().ftp_w, 260);
    assert_eq!(shell.athlete_settings().expect("settings read").ftp_w, 260);
    shell.shutdown();
    drop((dir, clock));
}

#[test]
fn the_compiled_wire_composition_pairs_the_sim_trainer() {
    // `Shell::open` is the production constructor: it runs `wire()` and reads
    // the settings from the data dir in one step.
    let dir = DataDir::new("wire");
    let shell = Shell::open(&dir.0).expect("the shell opens on the wired runtime");
    let library = shell.workout_library().expect("the library lists");
    assert_eq!(library.slots.len(), 4);

    let paired = shell.pair_trainer(50).expect("the wired sim trainer pairs");
    assert_eq!(paired.device_id, "sim-trainer");
    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1);
    assert!(home.devices[0].ready);
}

/// BE-11 follow-up (NTC-01): the shell command surface of `reopen_notice` —
/// the standing-row tap reopens the cleared announcement as a fresh occurrence
/// with its own 8 s, a visible announcement's deadline never moves, and an
/// unknown notice id is a non-retryable `ErrorDto`.
#[test]
fn reopen_notice_restarts_the_announcement_and_refuses_an_unknown_id() {
    let dir = DataDir::new("reopen-notice");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    // A scripted link drop on the first poll: the device stops answering
    // (C2 false), the setpoint machine moves to `warned` at once and the next
    // tick raises the actionable notice.
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new().with_faults([Fault::Drop])),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    shell.go(None).expect("GO starts the ride");

    clock.advance_ms(1_000);
    assert!(
        shell.pump(1).is_err(),
        "the scripted link drop fails the poll"
    );
    let raised_at = 1_000;
    let first = shell
        .tick()
        .expect("the tick raises and publishes the notice");
    let notice = first
        .live
        .as_ref()
        .expect("a running ride carries the live readout")
        .notices
        .first()
        .expect("the link lost fault raised one notice")
        .clone();
    assert_eq!(notice.raised_at_ms, raised_at);
    assert_eq!(notice.clears_at_ms, raised_at + 8_000);
    assert!(notice.standing, "the condition still holds");
    let notice_id = notice.id.clone();

    // NTC-01/NTC-02: while the announcement is still visible the deadline is
    // fixed — a tap neither moves it nor fails.
    let visible = shell
        .reopen_notice(&notice_id)
        .expect("a tap while the announcement is visible is a no-op");
    let still = &visible.live.as_ref().expect("live readout").notices[0];
    assert_eq!(still.raised_at_ms, raised_at);
    assert_eq!(still.clears_at_ms, raised_at + 8_000);

    // An unknown notice id is refused non-retryable.
    let refused = shell.reopen_notice("no-such-notice").unwrap_err();
    assert!(!refused.retryable);
    assert!(
        refused
            .message
            .contains("no open notice with id no-such-notice"),
        "the refusal names the id: {}",
        refused.message
    );

    // Let the 8 s announcement clear automatically (raised 1 s, cleared 9 s):
    // the record stays open as the standing state with its old occurrence.
    clock.advance_ms(10_000);
    let cleared_at = 11_000;
    let cleared = shell.tick().expect("the tick clears the announcement");
    let standing = &cleared.live.as_ref().expect("live readout").notices[0];
    assert_eq!(standing.raised_at_ms, raised_at);
    assert_eq!(standing.clears_at_ms, raised_at + 8_000);
    assert!(standing.standing, "the standing row stays after the clear");

    // The standing-row tap reopens the announcement as a new occurrence with
    // its own 8 s: `raisedAtMs` moves to the ride's elapsed time.
    let reopened = shell
        .reopen_notice(&notice_id)
        .expect("the standing notice reopens");
    let fresh = &reopened.live.as_ref().expect("live readout").notices[0];
    assert_eq!(fresh.id, notice_id, "same record, new occurrence");
    assert_eq!(fresh.raised_at_ms, cleared_at);
    assert_eq!(fresh.clears_at_ms, cleared_at + 8_000);
    assert!(fresh.standing);

    // The reopened snapshot is the published one the 100 ms poll reads back.
    let published = shell.session_state();
    assert_eq!(
        published.live.as_ref().expect("live readout").notices[0].raised_at_ms,
        cleared_at
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

/// BE-12 follow-up (ACT-02, NTC-04, §9.7): the shell command surface of
/// `notice_action` over `sb-adapter-sim`. The link drop makes the notice
/// actionable; the Pause slot freezes the clock, writes the 20 % hold and
/// persists one `Pause` intervention, the Sim slot releases once, switches the
/// ride to SIM and persists one `ModeSwitch` row; both acknowledge the notice
/// as the athlete's without closing it. An unknown notice id and a word that
/// is not one of the two slots are non-retryable `ErrorDto`s.
#[test]
fn notice_action_acts_on_the_notice_over_the_simulator_and_refuses_unknown_ids() {
    let dir = DataDir::new("notice-action");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new().with_faults([Fault::Drop])),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.clone().expect("GO opens the ride")).unwrap();
    let target = running.target_w.expect("GO wrote the first target");
    assert_eq!(running.control_mode, "erg");

    // The scripted link drop: the poll fails (C2 false), the next tick raises
    // the actionable notice with its two fixed slots.
    clock.advance_ms(1_000);
    assert!(
        shell.pump(1).is_err(),
        "the scripted link drop fails the poll"
    );
    let raised = shell.tick().expect("the tick raises the notice");
    let notice = raised
        .live
        .as_ref()
        .expect("a running ride carries the live readout")
        .notices
        .first()
        .expect("the link lost fault raised one notice")
        .clone();
    assert_eq!(notice.actionability, "actionable");
    assert_eq!(notice.state, "raised");
    let notice_id = notice.id.clone();

    // Unknown notice id: refused non-retryable, nothing written or recorded.
    let unknown = shell.notice_action("no-such-notice", "pause").unwrap_err();
    assert!(!unknown.retryable);
    assert!(
        unknown
            .message
            .contains("no open notice with id no-such-notice"),
        "the refusal names the id: {}",
        unknown.message
    );

    // A word that is neither slot is refused before anything is written.
    let bad_word = shell.notice_action(&notice_id, "spin").unwrap_err();
    assert!(!bad_word.retryable);
    assert!(
        bad_word.message.contains("pause") && bad_word.message.contains("sim"),
        "the refusal names the two slots: {}",
        bad_word.message
    );
    assert_eq!(shell.session_state().paused, false);

    // The link is restored so the trainer takes the pause's 20 % step-down.
    shell.pair_trainer(50).expect("the simulator re-pairs");

    // Pause slot: clock frozen, 20 % hold written, one Pause intervention, the
    // notice acknowledged as the athlete's and still open (not resolved).
    let paused = shell
        .notice_action(&notice_id, "pause")
        .expect("the pause action");
    assert_eq!(paused.state, "running");
    assert!(paused.paused, "the pause slot freezes the ride");
    assert_eq!(paused.control_mode, "erg");
    let written = paused.written_target_w.expect("the 20 % hold is written");
    assert!(written < target, "the hold is below the block target");
    let still_open = paused
        .live
        .as_ref()
        .expect("live readout")
        .notices
        .iter()
        .find(|notice| notice.id == notice_id)
        .expect("the notice stays open as the standing state");
    assert_eq!(still_open.state, "acknowledged");
    assert!(still_open.standing);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    let pauses: Vec<(i64, u32)> = record
        .interventions
        .iter()
        .filter(|row| matches!(row.kind, InterventionKind::Pause))
        .map(|row| (row.at.as_millis(), row.block_index))
        .collect();
    assert_eq!(pauses, vec![(1_000, 0)], "one Pause intervention persisted");

    let _ = shell.finish_ride();
    shell.shutdown();
}

/// BE-12 follow-up (ACT-02, NTC-04, §9.7): the Sim slot of an actionable
/// notice over `sb-adapter-sim` — one release, mode SIM, the target kept as a
/// reference, one persisted `ModeSwitch { to: sim }` intervention and the
/// notice acknowledged as the athlete's without closing it. A second Sim tap is
/// refused (NTC-04, #413: in SIM the notice offers Pause alone): no second
/// release, no second row.
#[test]
fn notice_action_sim_releases_once_acknowledges_and_persists_one_switch() {
    let dir = DataDir::new("notice-action-sim");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new().with_faults([Fault::Drop])),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.clone().expect("GO opens the ride")).unwrap();
    let target = running.target_w.expect("GO wrote the first target");

    // The scripted link drop leaves the notice actionable (C2 false).
    clock.advance_ms(1_000);
    assert!(
        shell.pump(1).is_err(),
        "the scripted link drop fails the poll"
    );
    let raised = shell.tick().expect("the tick raises the notice");
    let notice = raised
        .live
        .as_ref()
        .expect("live readout")
        .notices
        .first()
        .expect("the link lost fault raised one notice")
        .clone();
    assert_eq!(notice.actionability, "actionable");
    let notice_id = notice.id.clone();

    // The link is restored so the trainer takes the release.
    shell.pair_trainer(50).expect("the simulator re-pairs");

    // Sim slot: one release, mode SIM, the target stays as a reference and one
    // ModeSwitch { to: sim } row is persisted; the notice stays acknowledged.
    let sim = shell
        .notice_action(&notice_id, "sim")
        .expect("the sim action");
    assert_eq!(sim.state, "running");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None, "the setpoint was released");
    assert_eq!(sim.target_w, Some(target), "the target stays a reference");
    let sim_notice = sim
        .live
        .as_ref()
        .expect("live readout")
        .notices
        .iter()
        .find(|notice| notice.id == notice_id)
        .expect("the notice stays open");
    assert_eq!(sim_notice.state, "acknowledged");
    assert!(sim_notice.standing);

    // A second Sim tap is refused: the ride is in SIM, so Sim is no longer one
    // of the slots the notice offers (NTC-04) — no second release, no second
    // row and the ride stays in SIM.
    let again = shell.notice_action(&notice_id, "sim").unwrap_err();
    assert!(!again.retryable);
    assert!(
        again.message.contains("offers no action"),
        "the refusal names the notice: {}",
        again.message
    );
    let after = shell.session_state();
    assert_eq!(after.control_mode, "sim");
    assert_eq!(after.written_target_w, None);

    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    let switches: Vec<ControlMode> = record
        .interventions
        .iter()
        .filter_map(|row| match row.kind {
            InterventionKind::ModeSwitch { to } => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(
        switches,
        vec![ControlMode::Sim],
        "one ModeSwitch row persisted"
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

/// BE-12 follow-up (ACT-02, NTC-04): a recoverable notice offers no action
/// slots, so `notice_action` refuses both slots as a non-retryable `ErrorDto`
/// (`NoticeNotActionable`) and records nothing. Driven through the shell over
/// the testkit trainer, which can hold the power off the target long enough
/// for the deviation fault to exhaust the ladder and raise the recoverable
/// notice.
#[test]
fn notice_action_on_a_recoverable_notice_is_refused_non_retryable() {
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-recoverable-notice").unwrap(),
        "Recoverable Notice",
        "One steady ten-minute block at 100 % FTP.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Steady".to_owned(),
            duration_s: 600,
            target: TargetSpec::Power(Target::PercentFtp(100)),
            cadence_rpm: None,
        })],
    )
    .unwrap();
    let dir = DataDir::new("notice-action-recoverable");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = Arc::new(Mutex::new(FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SharedTrainer(Arc::clone(&trainer))),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::new([template]).unwrap(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    shell
        .choose_workout("test-recoverable-notice")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.expect("GO opens the ride")).unwrap();

    // Six 1 Hz samples at 185 W against the 200 W target end the settling
    // window off the band: the deviation is detected (transient, recoverable).
    for _ in 0..6 {
        clock.advance_ms(1_000);
        shell.tick().expect("one tick");
        {
            let mut trainer = trainer.lock().unwrap();
            trainer.samples.push_back(deviation_sample());
        }
        assert_eq!(shell.pump(1).expect("one sample appends"), 1);
    }
    // The retry ladder fails its five retries; the setpoint reaches advisory
    // and the tick raises the recoverable notice (no action slots). Keep the
    // trainer streaming: this test is about the recoverable notice, not a
    // silent control link.
    for delay_ms in [500, 1_000, 2_000, 4_000, 8_000] {
        clock.advance_ms(delay_ms);
        trainer.lock().unwrap().fail_next = Some(PortError::Timeout(2_000));
        trainer
            .lock()
            .unwrap()
            .samples
            .push_back(deviation_sample());
        shell.tick().expect("the retry tick");
    }
    let state = shell.session_state();
    let notice = state
        .live
        .as_ref()
        .expect("live readout")
        .notices
        .first()
        .expect("the deviation raised one notice")
        .clone();
    assert_eq!(notice.actionability, "recoverable");
    assert_eq!(notice.actions, None);
    assert_eq!(notice.state, "raised");

    for action in ["pause", "sim"] {
        let refused = shell
            .notice_action(&notice.id, action)
            .expect_err("a recoverable notice offers no action");
        assert!(!refused.retryable, "{action}: non-retryable");
        assert!(
            refused.message.contains("offers no action"),
            "{action}: names the refusal: {}",
            refused.message
        );
    }
    let after = shell.session_state();
    assert!(!after.paused, "a refused action changes nothing");
    assert_eq!(after.control_mode, "erg");
    assert_eq!(
        after
            .live
            .as_ref()
            .expect("live readout")
            .notices
            .first()
            .expect("the notice stays open")
            .state,
        "raised",
        "a refused action does not acknowledge the notice"
    );
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert!(
        record.interventions.is_empty(),
        "a refused notice action records no intervention"
    );

    let _ = shell.finish_ride();
    shell.shutdown();
}

/// One 185 W sample against the 200 W target: outside the ERG-02 band.
fn deviation_sample() -> SampleTick {
    SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: sb_domain::Millis::ZERO,
        power: Some(Watt::new(185).unwrap()),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// The `sb-testkit` trainer behind an `Arc` so the test can keep scripting
/// samples and failures while the shell owns the runtime.
struct SharedTrainer(Arc<Mutex<FakeTrainer>>);

impl TrainerPort for SharedTrainer {
    fn scan(
        &mut self,
        timeout: std::time::Duration,
    ) -> Result<Vec<sb_ports::DiscoveredTrainer>, PortError> {
        self.0.lock().unwrap().scan(timeout)
    }

    fn connect(&mut self, id: &sb_domain::DeviceId) -> Result<Capabilities, PortError> {
        self.0.lock().unwrap().connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<sb_ports::Ack, PortError> {
        self.0.lock().unwrap().set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().release()
    }

    fn set_gear(&mut self, percent: sb_domain::GearLevel) -> Result<sb_ports::Ack, PortError> {
        self.0.lock().unwrap().set_gear(percent)
    }

    fn state(&self) -> sb_domain::DeviceState {
        self.0.lock().unwrap().state()
    }

    fn poll_sample(&mut self, wait: std::time::Duration) -> Result<Option<SampleTick>, PortError> {
        self.0.lock().unwrap().poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.0.lock().unwrap().disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.0.lock().unwrap().disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.0.lock().unwrap().linked_devices()
    }
}

/// Spin with a short sleep until `condition` holds, bounded to two seconds so
/// a dead thread fails the test instead of hanging it.
fn wait_until(condition: impl Fn() -> bool, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out waiting until {what}");
}

// --- BE-15: the device registry in the shell (DEV-05) ------------------------

/// DEV-05: a ride starts with no device at all and still records; the home,
/// pre-ride and snapshot DTOs carry an empty device list.
#[test]
fn a_ride_starts_and_records_with_no_device_at_all() {
    let (_dir, shell, clock) = world("no-device", SLOW_TICK);

    let home = shell.home_state().expect("home reads");
    assert!(home.devices.is_empty(), "no device is connected yet");

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert!(check.devices.is_empty());
    assert_eq!(
        check.missing_metrics,
        vec!["control", "power", "cadence", "heartRate"]
    );

    let running = shell
        .go(None)
        .expect("GO starts a record-only ride with no device");
    assert_eq!(running.state, "running");
    assert_eq!(running.written_target_w, None, "no setpoint was written");
    assert!(!running.enforcing);
    assert!(running.devices.is_empty());

    clock.advance_ms(1_000);
    let ticked = shell.tick().expect("the tick publishes the snapshot");
    assert_eq!(ticked.state, "running");
    assert_eq!(ticked.elapsed_ms, 1_000, "the ride clock runs");
    assert!(ticked.devices.is_empty());

    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);
    assert!(summary.devices.is_empty(), "a ride used no device");
    shell.shutdown();
}

/// DEV-02, DEV-05: a sensor added through the shell mid-ride joins the
/// registry, its samples reach the stored record, and the ride keeps its id.
#[test]
fn a_sensor_added_mid_ride_keeps_the_ride_and_its_samples_flowing() {
    let dir = DataDir::new("mid-ride-sensor");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 142 });
    let runtime = runtime_with_trainer(&dir, Arc::clone(&clock), trainer);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    shell.pair_trainer(50).expect("the simulator pairs");
    let home = shell.home_state().expect("home reads");
    assert_eq!(
        home.devices.len(),
        1,
        "only the trainer is registered after pairing"
    );
    assert_eq!(home.devices[0].role, "control");
    assert_eq!(home.devices[0].state, "ready");

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = running.ride_id.clone().expect("a ride id");
    assert_eq!(running.devices.len(), 1);
    assert_eq!(running.devices[0].state, "ready");

    assert_eq!(shell.pump(1).expect("the trainer records"), 1);
    clock.advance_ms(1_000);

    // The sensor connects mid-ride: one more registry entry, the ride open.
    let lines = shell
        .connect_device("sim-hr")
        .expect("the sensor connects mid-ride");
    assert_eq!(lines.len(), 2);
    let sensor = lines
        .iter()
        .find(|line| line.id == "sim-hr")
        .expect("the sensor line");
    assert_eq!(sensor.name, "Sim Heart Rate");
    assert_eq!(sensor.role, "heartRate");
    assert_eq!(sensor.state, "ready");
    assert!(sensor.heart_rate && sensor.ready);
    assert!(!sensor.control, "a sensor is never a control source");

    let after = shell.session_state();
    assert_eq!(after.state, "running", "the ride stayed open");
    assert_eq!(after.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(
        after.devices.len(),
        2,
        "the snapshot DTO lists both devices"
    );

    // Pump enough ticks for the round-robin to reach the sensor: every
    // reading lands in the stored record under its own source.
    let mut recorded = 0;
    for _ in 0..4 {
        recorded += shell.pump(1).expect("samples record");
        clock.advance_ms(1_000);
    }
    assert!(recorded >= 2, "the trainer and the sensor both streamed");
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&RideId::new(ride_id.clone()).expect("ride id"))
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert!(
        record.samples.iter().any(|sample| {
            sample.source.device.as_str() == "sim-hr" && sample.heart_rate_bpm == Some(142)
        }),
        "the sensor's samples flow into the ride record"
    );
    assert!(
        record
            .samples
            .iter()
            .any(|sample| sample.source.device.as_str() == "sim-trainer"),
        "the trainer's samples keep flowing"
    );

    shell.finish_ride().expect("the ride finalises");
    shell.shutdown();
}

/// DEV-05/DEV-07: the snapshot DTO carries each device's state from the
/// registry's single state machine — a dropped link shows `reconnecting` while
/// the reconnect ladder runs (BE-18), not `ready`, and the ride keeps running.
#[test]
fn the_session_snapshot_dto_reflects_the_device_state_per_device() {
    let dir = DataDir::new("device-state");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = SimTrainer::new().with_faults([Fault::Drop]);
    let runtime = runtime_with_trainer(&dir, Arc::clone(&clock), trainer);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    shell.pair_trainer(50).expect("the simulator pairs");
    let paired = shell.session_state();
    assert_eq!(
        paired.devices.len(),
        1,
        "pairing publishes the registry's device line"
    );
    assert_eq!(paired.devices[0].id, "sim-trainer");
    assert_eq!(paired.devices[0].state, "ready");
    assert!(paired.devices[0].ready);

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    assert_eq!(running.devices[0].state, "ready");

    // The first poll hits the scripted drop: the port goes lost, the registry
    // follows and the reconnect ladder of DEV-07 (BE-18) exposes `reconnecting`
    // while it retries.
    clock.advance_ms(1_000);
    let ticked = shell.tick().expect("the tick publishes the snapshot");
    assert_eq!(ticked.state, "running", "a lost link does not end the ride");
    assert_eq!(ticked.devices.len(), 1);
    assert_eq!(ticked.devices[0].state, "reconnecting");
    assert!(!ticked.devices[0].ready);

    shell.shutdown();
}

/// WKT-18, DEV-07: the trainer link drops mid ERG ride and the adapter has
/// lost the link — the switch to SIM still succeeds (nothing on a trainer
/// holds a setpoint) and stays SIM while the reconnect ladder runs.
#[test]
fn the_switch_to_sim_works_while_the_trainer_link_is_lost() {
    let dir = DataDir::new("mode-link-lost");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = SimTrainer::new().with_faults([Fault::Drop]);
    let runtime = runtime_with_trainer(&dir, Arc::clone(&clock), trainer);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose");
    let running = shell.go(None).expect("GO starts the ERG ride");
    assert_eq!(running.control_mode, "erg");
    assert!(running.enforcing);

    // The first poll hits the scripted drop: the link is lost and the device
    // is reconnecting, the ride keeps its ERG mode and its clock.
    clock.advance_ms(1_000);
    let ticked = shell.tick().expect("the tick publishes the snapshot");
    assert_eq!(ticked.state, "running");
    assert_eq!(ticked.devices[0].state, "reconnecting");
    assert_eq!(ticked.control_mode, "erg");

    // ERG → SIM with the link gone: no trainer link to release (nor to write a
    // gear to), so the switch succeeds, the gear is selected and shown, and
    // nothing is enforced.
    let sim = shell
        .set_control_mode("sim")
        .expect("the switch to SIM works while the link is lost");
    assert_eq!(sim.control_mode, "sim");
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, "idle");
    assert_eq!(sim.written_target_w, None);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "the selected gear is shown even though the lost link takes no write"
    );
    assert_eq!(shell.session_state().control_mode, "sim");
    shell.shutdown();
}

/// BE-16 — DEV-04: the per-metric priority is stored in settings (migration
/// 5) and applied to the running ride. A mid-ride switch changes the
/// displayed power source to the higher-priority ready source, keeps the
/// control role and the ERG loop on the control trainer, records the
/// failover marker in the ride, and the stored order survives reopening.
#[test]
fn source_priority_persists_and_switches_the_live_power_mid_ride() {
    let dir = DataDir::new("source-priority");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = SimTrainer::new().with_sensor("sim-power", SimSensorKind::Power { watts: 206 });
    let runtime = runtime_with_trainer(&dir, Arc::clone(&clock), trainer);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    shell.pair_trainer(50).expect("the simulator pairs");
    let lines = shell
        .connect_device("sim-power")
        .expect("the power meter connects beside the trainer");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].role, "control");
    assert_eq!(lines[1].role, "power");

    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = running.ride_id.clone().expect("a ride id");
    let written = running.written_target_w;
    assert!(
        written.is_some(),
        "the control trainer took the first target"
    );

    // Two 1 Hz pumps: the trainer's tick and the meter's tick.
    assert_eq!(shell.pump(1).expect("trainer ticks"), 1);
    assert_eq!(shell.pump(1).expect("meter ticks"), 1);
    let before = shell.session_state();
    let live = before.live.expect("a live readout");
    assert_eq!(
        live.power_source.as_deref(),
        Some("sim-trainer:power"),
        "with no configured priority the first registered source resolves power"
    );
    assert_eq!(live.erg_regulates_on.as_deref(), Some("sim-trainer:power"));
    assert_eq!(live.power_w, written.map(|w| w));

    // The operator puts the meter ahead of the trainer for power.
    let switched = shell
        .set_source_priority("power", &["sim-power".into(), "sim-trainer".into()])
        .expect("the priority switch is stored and applied");
    let live = switched.live.expect("a live readout");
    assert_eq!(live.power_w, Some(206));
    assert_eq!(live.power_source.as_deref(), Some("sim-power:power"));
    assert_eq!(
        live.erg_regulates_on.as_deref(),
        Some("sim-trainer:power"),
        "the ERG loop still regulates on the control trainer (no Power Match)"
    );
    assert_eq!(switched.devices.len(), 2);
    assert_eq!(switched.devices[0].role, "control");
    assert_eq!(switched.devices[1].role, "power");
    assert_eq!(
        live.power_source.as_deref().map(str::to_owned),
        Some("sim-power:power".to_string())
    );
    assert_eq!(
        switched.written_target_w, written,
        "the switch wrote no setpoint"
    );

    // A duplicate device id is refused before anything is stored.
    assert!(
        shell
            .set_source_priority("power", &["sim-power".into(), "sim-power".into()])
            .is_err()
    );
    assert_eq!(
        shell
            .source_priority()
            .expect("the source priority answers")
            .order(sb_domain::Metric::Power),
        &[
            sb_domain::DeviceId::new("sim-power"),
            sb_domain::DeviceId::new("sim-trainer")
        ]
    );

    shell.finish_ride().expect("the ride finalises");
    shell.shutdown();
    drop(shell);

    // The ride record carries the failover marker with old and new source.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&RideId::new(ride_id).expect("ride id"))
        .expect("the record reads")
        .expect("the ride is stored");
    let marker = record
        .interventions
        .iter()
        .find(|row| matches!(row.kind, InterventionKind::SourceSwitch { .. }))
        .expect("the priority switch was written to the ride");
    assert_eq!(
        marker.kind,
        InterventionKind::SourceSwitch {
            metric: sb_domain::Metric::Power,
            from: Some(sb_domain::DeviceId::new("sim-trainer")),
            to: Some(sb_domain::DeviceId::new("sim-power")),
        }
    );

    // Reopening the app reads the stored priority back.
    let reopened = Shell::open(&dir.0).expect("the shell reopens");
    assert_eq!(
        reopened
            .source_priority()
            .expect("the source priority answers")
            .order(sb_domain::Metric::Power),
        &[
            sb_domain::DeviceId::new("sim-power"),
            sb_domain::DeviceId::new("sim-trainer")
        ]
    );
    reopened.shutdown();
}

// --- BE-22: the free ride (WKT-26) -------------------------------------------

/// WKT-26 / BE-22 over the simulator: the free ride opens a ride in SIM with
/// manual resistance and no target, records samples, sets the resistance
/// through the port, finalises once and summarises with no zones and no
/// intervals; a workout started afterwards is a new ride with a new id and the
/// mode memory is untouched.
#[test]
fn a_free_ride_records_and_finalises_once_and_a_workout_after_it_is_a_new_ride() {
    let (dir, shell, clock) = world("free-ride", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");

    let running = shell.start_free_ride().expect("the free ride starts");
    assert_eq!(running.state, "running");
    let free_ride_id = running.ride_id.clone().expect("the free ride opens a ride");
    assert_eq!(running.workout_id, None, "no plan, no workout id");
    assert_eq!(running.name, None);
    assert_eq!(running.plan, None);
    assert_eq!(running.block_index, None);
    assert_eq!(running.block_count, 0);
    assert_eq!(running.target_w, None, "WKT-26: target_w stays None");
    assert_eq!(running.written_target_w, None, "no setpoint write");
    assert_eq!(running.control_mode, "sim");
    assert!(!running.enforcing);
    assert!(!running.can_scale_up && !running.can_scale_down);
    assert!(shell.tick_thread_running(), "the 1 Hz thread runs");

    let live = running
        .live
        .as_ref()
        .expect("a running free ride has a readout");
    assert!(live.free_ride);
    assert_eq!(live.gear_level, Some(0), "the neutral baseline");
    assert_eq!(live.target_zone, None);
    assert_eq!(live.tolerance_w, None);
    assert!(live.overview.is_empty());
    assert!(
        live.graph.samples.is_empty(),
        "WKT-26: no graph during the ride"
    );
    assert_eq!(live.progress_permille, 0);
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(live.workout_remaining_ms, 0);

    // Recording over the simulator: the free ride has no setpoint, so the
    // samples carry cadence and heart rate.
    assert_eq!(shell.pump(1).expect("first sample"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample"), 1);
    let live = shell.session_state();
    assert_eq!(live.samples, 2);
    let readout = live.live.as_ref().expect("readout");
    assert_eq!(readout.cadence_rpm, Some(90));
    assert_eq!(readout.heart_rate_bpm, Some(140));
    assert_eq!(readout.interval_avg.cadence_rpm, Some(90));
    assert_eq!(live.target_w, None);

    // The SIM gear goes through the port and back as the live stat.
    let set = shell.set_gear(4).expect("the gear is accepted");
    assert_eq!(set.live.as_ref().and_then(|live| live.gear_level), Some(4));
    let refused = shell
        .set_gear(10)
        .expect_err("10 is outside the 0..=9 bounds");
    assert!(
        refused.message.contains("outside 0..=9"),
        "{}",
        refused.message
    );
    assert_eq!(
        shell
            .session_state()
            .live
            .as_ref()
            .and_then(|live| live.gear_level),
        Some(4),
        "a refused setter changes nothing"
    );

    // Pause/resume like a workout, with no target write either way.
    let paused = shell.pause().expect("pause freezes the clock");
    assert!(paused.paused);
    assert_eq!(paused.written_target_w, None);
    let resumed = shell.resume().expect("resume runs the lead-in");
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, None);

    // Finish → summary of a free ride: no zones, no intervals, no Sweet Spot.
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, free_ride_id);
    assert!(summary.finalised);
    assert!(summary.free_ride, "the summary says free ride");
    assert!(summary.zones.is_empty(), "no zone distribution");
    assert_eq!(summary.sweet_spot, None, "no Sweet Spot line");
    assert!(summary.intervals.is_empty(), "no interval table");
    assert_eq!(summary.avg_cadence_rpm, Some(90));
    assert_eq!(summary.avg_heart_rate_bpm, Some(140));
    assert_eq!(
        summary.avg_power_w, None,
        "no power target, no power source"
    );
    assert!(
        !summary.graph.points.is_empty(),
        "the graph comes from the record"
    );
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(
        shell
            .ride_summary()
            .expect("ride_summary reads the stored ride"),
        summary
    );
    assert_eq!(
        shell.finish_ride().expect("a second finish is idempotent"),
        summary
    );
    assert_eq!(shell.session_state().state, "idle");
    wait_until(
        || !shell.tick_thread_running(),
        "the tick thread stops on finish",
    );

    // The stored record carries the free-ride flag, SIM and the samples.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&RideId::new(free_ride_id.clone()).unwrap())
        .expect("the record reads")
        .expect("the free ride is stored");
    assert!(record.header.free_ride);
    assert_eq!(record.header.start_mode, ControlMode::Sim);
    assert_eq!(record.header.start_mode_source, StartModeSource::Override);
    assert_eq!(record.samples.len(), 2);
    assert_eq!(record.plan, None, "a free ride stores no plan row");
    drop(shell);

    // A restart: the mode memory is untouched (still ERG — a free ride is not
    // a workout start), and the workout started now is a NEW ride.
    let reopened = Shell::from_runtime(
        runtime_in(&dir, Arc::new(ManualClock::new(EPOCH_MS + 61_000))),
        SLOW_TICK,
    )
    .expect("reopen");
    let home = reopened.home_state().expect("home reads");
    assert!(home.can_free_ride);
    let chosen = reopened
        .choose_workout("starter-sweet-spot-3x20")
        .expect("choose");
    assert_eq!(
        chosen.control_mode, "erg",
        "the free ride wrote no mode memory"
    );
    let workout = reopened.go(None).expect("GO starts a workout");
    let workout_id = workout.ride_id.clone().expect("the workout opens a ride");
    assert_ne!(
        workout_id, free_ride_id,
        "WKT-26: a workout after a free ride starts a new ride, never appends"
    );
    assert_eq!(workout.control_mode, "erg");
    let workout_summary = reopened.finish_ride().expect("finish the workout");
    assert_eq!(workout_summary.ride_id, workout_id);
    assert!(!workout_summary.free_ride);
    assert_eq!(workout_summary.zones.len(), 7, "a planned ride is zoned");
    assert!(
        !workout_summary.intervals.is_empty(),
        "a planned ride has intervals"
    );
}

/// WKT-26 / BE-22 with no device connected at all: the free ride still opens
/// and records nothing, its resistance stat reads the neutral baseline and the
/// gear setter is accepted and shown with no port write (#346, like the
/// free-ride ERG target on a record-only ride).
#[test]
fn a_free_ride_with_no_device_records_with_no_resistance_stat() {
    let (_dir, shell, _clock) = world("free-ride-no-device", SLOW_TICK);
    let running = shell.start_free_ride().expect("the free ride starts");
    assert_eq!(running.control_mode, "sim");
    assert_eq!(running.target_w, None);
    let live = running.live.as_ref().expect("readout");
    assert!(live.free_ride);
    assert_eq!(
        live.gear_level,
        Some(0),
        "no device, no write, but the neutral baseline gear still reads"
    );
    let stepped = shell
        .set_gear(3)
        .expect("a record-only ride accepts and shows the gear");
    assert_eq!(
        stepped.live.as_ref().and_then(|live| live.gear_level),
        Some(3),
        "the accepted gear is shown with no device to write to"
    );
    assert_eq!(stepped.state, "running");
    let summary = shell.finish_ride().expect("the record-only ride finalises");
    assert!(summary.free_ride);
    assert!(summary.zones.is_empty());
    assert!(summary.intervals.is_empty());
}

/// WKT-26 (operator decision 2026-12-20) / BE-22 over the simulator: a free
/// ride switches SIM → ERG, sets its manual watt target through the shell
/// command, keeps the target and resistance across the round trip, holds the
/// 20 % pause step and finishes with the unchanged free-ride summary.
#[test]
fn a_free_ride_switches_to_erg_and_sets_a_manual_target_over_the_shell() {
    let (dir, shell, clock) = world("free-ride-erg", SLOW_TICK);
    shell.pair_trainer(50).expect("the simulator pairs");
    let running = shell.start_free_ride().expect("the free ride starts");
    assert_eq!(running.control_mode, "sim");
    assert_eq!(running.target_w, None);
    assert_eq!(running.free_target_min_w, 25);
    assert_eq!(running.free_target_max_w, 1500);
    assert_eq!(running.free_target_step_w, 5);
    let free_ride_id = running.ride_id.clone().expect("ride id");

    let sim = shell.set_gear(4).expect("the gear is accepted");
    assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(4));
    assert_eq!(shell.pump(1).expect("first sample"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample"), 1);
    let live = shell.session_state();
    let readout = live.live.as_ref().expect("readout");
    assert_eq!(
        readout.graph.samples.len(),
        2,
        "the free ride draws its samples"
    );
    assert_eq!(live.target_w, None);

    // SIM → ERG opens at the effective FTP default (200 W), written through
    // the setpoint path; the resistance stat is only for SIM.
    let erg = shell
        .set_control_mode("erg")
        .expect("the free ride enters ERG");
    assert_eq!(erg.control_mode, "erg");
    assert_eq!(erg.target_w, Some(200));
    assert_eq!(erg.written_target_w, Some(200));
    assert!(erg.enforcing);
    assert_eq!(erg.live.as_ref().and_then(|live| live.gear_level), None);

    // The manual target command validates in the core and updates the DTO.
    let target = shell.set_free_target(250).expect("the target is accepted");
    assert_eq!(target.target_w, Some(250));
    assert_eq!(shell.pump(0).expect("the target write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(250));
    let refused = shell
        .set_free_target(24)
        .expect_err("24 W is below the domain floor");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("free-ride target 24 W") && refused.message.contains("25..=1500"),
        "{}",
        refused.message
    );

    // Back to SIM: the target stays as the reference and the resistance
    // returns; a target command is refused in SIM.
    let sim = shell
        .set_control_mode("sim")
        .expect("the free ride returns to SIM");
    assert_eq!(sim.target_w, Some(250));
    assert_eq!(sim.written_target_w, None);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(4),
        "the remembered SIM gear returns"
    );
    let refused = shell
        .set_free_target(300)
        .expect_err("SIM has no watt target");
    assert!(!refused.retryable);
    assert!(
        refused.message.contains("free ride in ERG"),
        "{}",
        refused.message
    );

    // SIM → ERG again keeps the manual target; pause holds 20 % (50 W).
    let erg = shell
        .set_control_mode("erg")
        .expect("the free ride enters ERG again");
    assert_eq!(erg.target_w, Some(250));
    assert_eq!(erg.written_target_w, Some(250));
    let paused = shell.pause().expect("pause");
    assert!(paused.paused);
    assert_eq!(paused.target_w, Some(250));
    assert_eq!(shell.pump(0).expect("the hold write settles"), 0);
    assert_eq!(
        shell.session_state().written_target_w,
        Some(50),
        "20 % of 250 W"
    );
    let refused = shell
        .set_free_target(300)
        .expect_err("the paused hold owns the setpoint");
    assert!(!refused.retryable);
    assert!(refused.message.contains("paused"), "{}", refused.message);
    let resumed = shell.resume().expect("resume");
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.target_w, Some(250));
    assert_eq!(shell.pump(0).expect("the resume write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(250));

    // Recording and the free-ride summary are unchanged; the header keeps
    // SIM as the start mode (WKT-17: a switch rewrites no start mode).
    let summary = shell.finish_ride().expect("finish");
    assert_eq!(summary.ride_id, free_ride_id);
    assert!(summary.free_ride);
    assert!(summary.zones.is_empty());
    assert!(summary.intervals.is_empty());
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&RideId::new(free_ride_id).unwrap())
        .expect("the record reads")
        .expect("the free ride is stored");
    assert!(record.header.free_ride);
    assert_eq!(record.header.start_mode, ControlMode::Sim);
    shell.shutdown();
}

// --- BE-26: a confirmed FTP edit persists at once and applies from the next
// --- segment boundary (WKT-16, NFR-33) ---------------------------------------

/// Two 10 s steady blocks at 50 % and 100 % FTP, so a boundary lands inside a
/// test's reach: at the 200 W default FTP they are 100 W and 200 W, at 250 W
/// they are 125 W and 250 W.
fn short_block_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-ftp-boundary").unwrap(),
        "FTP Boundary",
        "Two ten-second blocks for the BE-26 shell tests.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Warm-up".to_owned(),
                duration_s: 10,
                target: TargetSpec::Power(Target::PercentFtp(50)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Work".to_owned(),
                duration_s: 10,
                target: TargetSpec::Power(Target::PercentFtp(100)),
                cadence_rpm: None,
            }),
        ],
    )
    .unwrap()
}

/// The deterministic runtime of this section: the simulator and the SQLite
/// store in `dir`, with the two-block template as the library.
fn short_block_runtime(dir: &DataDir, clock: Arc<ManualClock>) -> Runtime {
    Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::new([short_block_template()]).unwrap(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn short_block_shell(tag: &str) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(short_block_runtime(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    (dir, shell, clock)
}

/// WKT-16 / NFR-33 + operator rule 2026-12-27: an FTP edit confirmed
/// mid-interval is durable the moment the command returns and re-prices the
/// running block's target at once through the setpoint ladder.
#[test]
fn an_ftp_edit_confirmed_mid_interval_is_persisted_at_once_and_reprices_the_running_target() {
    let (dir, shell, clock) = short_block_shell("ftp-boundary");
    shell.pair_trainer(50).expect("the simulator pairs");
    let chosen = shell
        .choose_workout("test-ftp-boundary")
        .expect("choose the two-block workout");
    assert_eq!(chosen.ftp_w, 200);
    assert!(
        chosen.ftp_is_default,
        "WKT-16: the 200 W default is still flagged"
    );
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = RideId::new(running.ride_id.clone().expect("GO opens a ride")).unwrap();
    assert_eq!(running.block_index, Some(0));
    assert_eq!(running.target_w, Some(100), "50 % of the 200 W default");
    assert_eq!(running.written_target_w, Some(100));
    assert_eq!(running.effective_ftp_w, 200);

    // Five seconds into the 10 s block the athlete confirms 250 W.
    clock.advance_ms(5_000);
    shell.tick().expect("one tick inside the block");
    let edited = shell
        .set_ftp(250)
        .expect("a confirmed FTP edit is accepted mid-interval");
    assert_eq!(edited.state, "running");
    assert_eq!(edited.block_index, Some(0), "still the running block");
    assert_eq!(
        edited.target_w,
        Some(125),
        "operator rule 2026-12-27: 50 % of 250 W — the running target is re-priced at once"
    );
    assert_eq!(edited.ftp_w, 250, "the new base is in force at once");
    assert_eq!(edited.effective_ftp_w, 250);
    // The target intent goes out on the I/O lane (ADR-0022); its
    // acknowledgement lands on the published snapshot shortly after.
    let deadline = Instant::now() + Duration::from_secs(2);
    while shell.session_state().written_target_w != Some(125) {
        assert!(
            Instant::now() < deadline,
            "the repriced target went through the setpoint ladder"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // NFR-33: the confirmed value is durable the moment the command returns —
    // a second connection to the same database reads it back at once, with
    // the default flag cleared from this first confirmed value.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let stored = store.load().expect("the settings read back");
    assert_eq!(stored.ftp_w.value(), 250);
    assert!(
        !stored.ftp_is_default,
        "WKT-16: ftpIsDefault false from the first confirmed value"
    );

    // Ticks inside the block write nothing more and keep the repriced target.
    clock.advance_ms(2_000);
    shell.tick().expect("a tick inside the block");
    let inside = shell.session_state();
    assert_eq!(inside.block_index, Some(0));
    assert_eq!(inside.target_w, Some(125));
    assert_eq!(inside.effective_ftp_w, 250);

    // The boundary at exactly 10 s resolves the next block against the new
    // base FTP: 100 % of 250 W = 250 W, written at the boundary tick.
    clock.advance_ms(3_000);
    shell.tick().expect("the boundary tick");
    let boundary = shell.session_state();
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(
        boundary.target_w,
        Some(250),
        "the next boundary resolves against the new FTP"
    );
    assert_eq!(boundary.written_target_w, Some(250));
    assert_eq!(boundary.ftp_w, 250, "the new base is in force");
    assert_eq!(boundary.effective_ftp_w, 250);

    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id.as_str());

    // The ride that was running keeps the FTP it started with in its own
    // immutable header (DATA-13); the mid-ride edit rewrites nothing.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert_eq!(record.header.base_ftp_w.value(), 200);
    assert_eq!(record.header.effective_ftp_w.value(), 200);
    shell.shutdown();
}

/// NFR-33's kill-after-confirm case: the client dies right after the
/// confirmation (no finish, no shutdown), the relaunched client reads the new
/// value back, the killed ride keeps its own start FTP and the next ride
/// records the new base in its header.
#[test]
fn a_kill_after_the_confirmation_keeps_the_new_ftp_and_the_next_ride_records_it() {
    let (dir, shell, clock) = short_block_shell("ftp-kill");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("test-ftp-boundary")
        .expect("choose the two-block workout");
    let running = shell.go(None).expect("GO starts the ride");
    let killed_ride = RideId::new(running.ride_id.clone().expect("GO opens a ride")).unwrap();
    clock.advance_ms(3_000);
    shell.tick().expect("one tick");
    shell.set_ftp(260).expect("confirm 260 W mid-interval");

    // Kill: drop the shell with nothing else written — the ride is never
    // finalised and no later command runs.
    drop(shell);

    // Relaunch: a fresh runtime over the same data dir.
    let reopened = Shell::from_runtime(
        short_block_runtime(&dir, Arc::new(ManualClock::new(EPOCH_MS + 60_000))),
        SLOW_TICK,
    )
    .expect("the shell relaunches on the same data dir");
    let home = reopened.home_state().expect("home reads");
    assert!(
        !home.ftp_is_default,
        "the confirmed value survived the kill — it is no longer the default"
    );
    // DATA-01/BE-27: the killed ride is offered as the unfinished ride and
    // must be resolved before anything new can start. Start fresh finalises
    // it on the same ride id; the stored FTP is not touched by that.
    assert_eq!(
        home.unfinished_ride_id.as_deref(),
        Some(killed_ride.as_str()),
        "the killed ride is recovered unfinished"
    );
    let recovered_summary = reopened
        .start_fresh()
        .expect("Start fresh finalises the killed ride");
    assert_eq!(recovered_summary.ride_id, killed_ride.as_str());
    assert_eq!(
        reopened
            .home_state()
            .expect("home reads")
            .unfinished_ride_id,
        None
    );
    let chosen = reopened
        .choose_workout("test-ftp-boundary")
        .expect("choose after the restart");
    assert_eq!(
        chosen.ftp_w, 260,
        "NFR-33: the stored value survives the restart"
    );
    assert_eq!(chosen.effective_ftp_w, 260);
    assert!(!chosen.ftp_is_default);

    // The ride that was running when the client died keeps the FTP it started
    // with in its own record; the edit did not rewrite it.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&killed_ride)
        .expect("the killed ride reads back")
        .expect("the killed ride is stored");
    assert_eq!(record.header.base_ftp_w.value(), 200);

    // A ride started after the edit stores the new base FTP in its header.
    reopened.pair_trainer(50).expect("the simulator pairs");
    let next = reopened.go(None).expect("GO starts the next ride");
    let next_ride = RideId::new(next.ride_id.clone().expect("a new ride id")).unwrap();
    assert_ne!(next_ride, killed_ride, "a new ride, never an append");
    assert_eq!(next.ftp_w, 260, "the new ride runs on the new base");
    assert_eq!(next.target_w, Some(130), "50 % of 260 W");
    let _ = reopened.finish_ride().expect("finish the next ride");
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&next_ride)
        .expect("the next ride reads back")
        .expect("the next ride is stored");
    assert_eq!(
        record.header.base_ftp_w.value(),
        260,
        "a ride started after the edit stores the new base FTP in its header"
    );
    assert_eq!(record.header.effective_ftp_w.value(), 260);
    reopened.shutdown();
}

/// WKT-16: an edit is discarded by an explicit cancel before confirmation, and
/// a refused confirmation changes nothing either — the store and the running
/// target stay untouched until a value is actually confirmed.
#[test]
fn an_unconfirmed_or_refused_ftp_edit_leaves_the_store_and_the_running_target_untouched() {
    let (dir, shell, clock) = short_block_shell("ftp-cancel");
    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("test-ftp-boundary")
        .expect("choose the two-block workout");
    shell.go(None).expect("GO starts the ride");
    clock.advance_ms(4_000);
    shell.tick().expect("one tick");

    // No confirmation was sent — the pending edit was cancelled before it
    // reached the core — so nothing in the store or on the trainer moved.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let stored = store.load().expect("the settings read back");
    assert_eq!(stored.ftp_w.value(), 200);
    assert!(stored.ftp_is_default, "nothing was confirmed yet");
    let before = shell.session_state();
    assert_eq!(before.target_w, Some(100));
    assert_eq!(before.written_target_w, Some(100));

    // A refused confirmation (3000 W is outside the domain's range) is refused
    // before any write and leaves the store and the running target as they
    // were.
    let refused = shell.set_ftp(3000).expect_err("3000 W is refused");
    assert!(!refused.retryable, "a refused FTP is not retryable");
    assert!(
        !refused.message.is_empty() && refused.message.is_ascii(),
        "the refusal is an English message: {}",
        refused.message
    );
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let stored = store.load().expect("the settings read back");
    assert_eq!(stored.ftp_w.value(), 200);
    assert!(stored.ftp_is_default);
    let after = shell.session_state();
    assert_eq!(after.target_w, Some(100), "the running target is untouched");
    assert_eq!(after.written_target_w, Some(100));
    assert_eq!(after.ftp_w, 200);
    assert_eq!(after.effective_ftp_w, 200);

    // The next boundary keeps resolving on the base in force: 100 % of 200 W.
    clock.advance_ms(6_000);
    shell.tick().expect("the boundary tick");
    let boundary = shell.session_state();
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.target_w, Some(200));
    let _ = shell.finish_ride();
    shell.shutdown();
}

/// WKT-16: the confirmed FTP can arrive before `GO` too — the pre-ride check
/// re-prices at once and the header of the ride that starts afterwards records
/// the new base.
#[test]
fn set_ftp_before_go_reprices_the_check_and_the_ride_records_the_new_base() {
    let (dir, shell, _clock) = short_block_shell("ftp-selected");
    shell.pair_trainer(50).expect("the simulator pairs");

    // Idle: the confirmed value is stored and the next choice prices on it.
    let idle = shell
        .set_ftp(240)
        .expect("a confirmed FTP before any choice");
    assert_eq!(idle.state, "idle");
    assert_eq!(idle.ftp_w, 240);
    let chosen = shell
        .choose_workout("test-ftp-boundary")
        .expect("choose on the stored 240 W");
    assert_eq!(chosen.ftp_w, 240);
    assert_eq!(chosen.effective_ftp_w, 240);
    assert!(!chosen.ftp_is_default);
    assert_eq!(
        chosen.plan.blocks[0].target,
        sb_ipc::TargetDto::Power {
            value: sb_ipc::TargetValueDto::PercentFtp { percent: 50 }
        },
        "the plan keeps its percentages; only the wattage they resolve to moves"
    );

    // Selected: the edit re-prices the selection at once (the answer is the
    // session snapshot of the selected state; the check reads the same value).
    let selected = shell.set_ftp(250).expect("a confirmed FTP on the check");
    assert_eq!(selected.state, "selected");
    assert_eq!(selected.ftp_w, 250);
    assert_eq!(selected.effective_ftp_w, 250);
    assert_eq!(selected.target_w, Some(125), "50 % of 250 W");
    let check = shell.pre_ride_check().expect("the check reads back");
    assert_eq!(check.ftp_w, 250);
    assert_eq!(check.effective_ftp_w, 250);

    let running = shell.go(None).expect("GO");
    let ride_id = RideId::new(running.ride_id.clone().expect("GO opens a ride")).unwrap();
    assert_eq!(running.target_w, Some(125));
    let _ = shell.finish_ride().expect("finish");
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride is stored");
    assert_eq!(record.header.base_ftp_w.value(), 250);
    shell.shutdown();
}

/// WKT-26 (operator decision 2026-12-23) over the shell: the SIM learns the
/// watts of a settled gear from the resolved power source and writes them to
/// the settings store (migration 26); the next free ride loads that map and
/// its ERG → SIM switch picks the learned gear at or below the ERG target.
#[test]
fn a_settled_sim_gear_is_learned_stored_and_reused_on_the_next_ride() {
    let dir = DataDir::new("gear-watts");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let clock_port: Arc<dyn ClockPort + Send + Sync> = Arc::clone(&clock) as _;
    let trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
    .with_samples(2);
    let runtime = Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    let paired = shell.pair_trainer(50).expect("the fake trainer pairs");
    assert_eq!(paired.device_id, "fake-kickr");

    // A free ride in SIM: gear 3 is chosen, then two settled 200 W samples
    // arrive after the 15 s settling window.
    let started = shell.start_free_ride().expect("the free ride starts");
    assert_eq!(started.control_mode, "sim");
    let chosen = shell.set_gear(3).expect("gear 3 is chosen");
    assert_eq!(
        chosen.live.as_ref().and_then(|live| live.gear_level),
        Some(3)
    );
    clock.advance_ms(16_000);
    assert_eq!(shell.pump(1).expect("first settled sample"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second settled sample"), 1);
    shell.finish_ride().expect("the free ride finishes");

    // The learned mean (200 W) is in the settings store for this trainer.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let learned = store
        .load_trainer_gear_watts(&DeviceId::new("fake-kickr"))
        .expect("the learned model loads");
    assert_eq!(
        learned.watts(GearLevel::new(3).unwrap()),
        Some(Watt::new(200).unwrap()),
        "the ride mean of gear 3 was stored"
    );
    drop(shell);

    // A second shell loads the map: the next free ride's ERG → SIM switch at
    // the effective FTP (200 W) picks the learned gear 3.
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 120_000));
    let clock_port: Arc<dyn ClockPort + Send + Sync> = Arc::clone(&clock) as _;
    let trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    });
    let runtime = Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the fake trainer pairs");
    shell.start_free_ride().expect("the free ride starts");
    let erg = shell
        .set_control_mode("erg")
        .expect("the free ride enters ERG");
    assert_eq!(erg.target_w, Some(200));
    let sim = shell
        .set_control_mode("sim")
        .expect("the free ride returns to SIM");
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(3),
        "the learned gear 3 (200 W) is chosen for the 200 W target"
    );
    shell.finish_ride().expect("the ride finishes");
    shell.shutdown();
}
