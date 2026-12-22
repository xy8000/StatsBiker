//! The three-tap path end to end (PLT-15, NFR-31, NFR-64): `Start workout` →
//! `Choose workout` → `GO` → session running, driven through the laptop
//! shell's composition root (`wire()`), its use cases and the deterministic
//! `sb-adapter-sim` trainer — no webview and no radio.
//!
//! BE-08 extends the harness through the whole ride and its summary: list →
//! choose → set_repeats → go → pump N samples → pause → resume (lead-in
//! cleared) → next → step_scale → finish → summary, driven through the command
//! service (`Shell`) over the simulator and a hand-advanced `ManualClock` (no
//! wall clock, no webview). The summary's duration and statistics are checked
//! against the ride record read back from the SQLite store, and the ride is
//! finalised once (DATA-02).
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a). Without the
//! feature this target compiles to zero tests, so `cargo test --workspace` on
//! the default features still builds it.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::{WorkoutLibrary, pair};
use sb_domain::{DeviceState, RideId, Watt};
use sb_ports::{ClockPort, RideLogPort};
use sb_shell_laptop::{Runtime, SessionSettings, SessionState, Shell, wire};
use sb_testkit::ManualClock;

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-three-tap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

/// The manual clock's epoch and the start of every ride time in the extended
/// e2e: the ride clock is read from `ManualClock`, never from wall time.
const EPOCH_MS: u64 = 1_797_444_000_000;

/// A deterministic runtime for the extended e2e: the simulated trainer, the
/// SQLite store in the temp data dir and a clock the test advances by hand.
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

/// A tick period long enough that the background thread never fires during the
/// deterministic command calls: the test advances the manual clock itself.
const SLOW_TICK: Duration = Duration::from_secs(600);

#[test]
fn three_taps_reach_a_running_session_on_the_simulated_trainer() {
    let dir = DataDir::new("primary");
    let mut runtime = wire(&dir.0).expect("the shell wires at a cold start");

    // Precondition of §8.6 (DEV-11): the remembered trainer is connected and
    // ready before the first tap. The composition root's trainer is the
    // simulator because this target only builds with `--features sim`.
    let paired = pair(runtime.trainer.as_mut(), Duration::from_millis(50))
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device.as_str(), "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");
    assert_eq!(runtime.trainer.state(), DeviceState::Ready);

    let mut flow = runtime.flow(SessionSettings::default());

    // Before the first tap: the chooser opens with the highlighted entry already
    // pre-selected (PLT-15). A fresh install highlights the first starter.
    assert_eq!(flow.state(), SessionState::Idle);
    let listing = flow.list_library();
    assert_eq!(listing.slots.len(), 4, "WKT-27: the four slots render");
    assert!(
        listing
            .slots
            .iter()
            .map(|slot| slot.workouts.len())
            .eq([1, 2, 1, 1]),
        "WKT-24: five starters, the 60-minute slot carries two"
    );
    let highlighted = flow
        .preselect_id()
        .expect("WKT-20/24: something is always highlighted");
    assert_eq!(highlighted.as_str(), "starter-vo2max-30-15");

    // Tap 1 `Start workout`: the chooser is open on the highlighted entry (the
    // listing above) — no selection yet and no target written.

    // Tap 2 `Choose`: confirm the highlighted entry — one tap, no scroll.
    let pre_ride = flow
        .choose(highlighted.as_str())
        .expect("the highlighted entry is in the library");
    assert_eq!(flow.state(), SessionState::Selected);
    assert_eq!(pre_ride.workout_id, highlighted);
    assert_eq!(pre_ride.plan.total_duration_s, 1_800, "the 30 min slot");
    assert_eq!(pre_ride.ftp, watts(200), "WKT-16: the 200 W default FTP");
    assert_eq!(pre_ride.start_scale_percent, 100);
    assert_eq!(pre_ride.effective_ftp, watts(200));
    assert_eq!(pre_ride.plan.blocks[0].label, "Warm-up");
    let selected = flow.snapshot();
    assert_eq!(selected.state, SessionState::Selected);
    assert_eq!(selected.ride_id, None, "no ride before GO");
    assert_eq!(selected.written_target_w, None, "no target before GO");

    // Tap 3 `GO`: the first block's target (the warm-up ramp starts at 55 % of
    // 200 W = 110 W) is written and acknowledged, and the session is running.
    let running = flow
        .go()
        .expect("GO reaches the trainer and starts the ride");
    assert_eq!(running.state, SessionState::Running);
    assert_eq!(running.state.as_str(), "running");
    assert_eq!(running.target_w, Some(watts(110)));
    assert_eq!(running.written_target_w, Some(watts(110)));
    assert_eq!(running.block_index, Some(0));
    assert!(running.enforcing, "the first target was acknowledged");
    assert!(!running.paused);
    let ride_id = running.ride_id.expect("GO opens the ride");

    // The ride runs: three deterministic samples come back from the simulator
    // at the accepted target and land in the shell's ride log.
    assert_eq!(flow.pump(3).expect("samples append"), 3);
    assert_eq!(flow.snapshot().samples, 3);
    let finished = flow.finish().expect("the ride finalises");
    assert_eq!(finished.ride, ride_id);
    assert_eq!(finished.last_seq, 3);
    drop(flow);

    let stored = runtime
        .log
        .read(&ride_id)
        .expect("the ride log reads the stored ride back");
    assert_eq!(stored.len(), 3);
    for (index, sample) in stored.iter().enumerate() {
        assert_eq!(sample.seq, index as u64 + 1);
        assert_eq!(sample.power, Some(watts(110)), "power follows the target");
        assert_eq!(sample.cadence_rpm, Some(90));
        assert_eq!(sample.heart_rate_bpm, Some(140));
    }
    assert!(
        dir.0.join("statsbiker.db").is_file(),
        "the ride is on disk in the one SQLite database under the data directory"
    );
    let record = runtime
        .log
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride header was written when the ride opened");
    assert_eq!(record.header.ride_id, ride_id);
    assert_eq!(record.header.base_ftp_w, watts(200), "DATA-13: base FTP");
    assert_eq!(
        record.header.start_scale_n, 0,
        "DATA-13: stored start scale"
    );
    assert_eq!(record.header.step_count, 0);
    assert_eq!(record.header.effective_ftp_w, watts(200));
    assert_eq!(
        record.header.zone_model,
        sb_domain::ZONE_MODEL,
        "DATA-13: the zone model the ride used"
    );
    assert_eq!(record.header.max_hr_bpm, None, "Q19: no max HR in v0.1");
    assert_eq!(record.header.start_mode, sb_domain::ControlMode::Erg);
    assert_eq!(
        record.header.start_mode_source,
        sb_domain::StartModeSource::Carried
    );
    assert_eq!(record.samples.len(), 3);
}

#[test]
fn three_taps_extend_through_finish_to_a_summary_from_the_stored_ride() {
    let dir = DataDir::new("extended");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = runtime_in(&dir, Arc::clone(&clock));
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    // Precondition of §8.6 (DEV-11): the remembered trainer is connected and
    // ready before the first tap. The service's trainer is the simulator
    // because this target only builds with `--features sim`.
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");
    let home = shell.home_state().expect("home reads");
    assert_eq!(home.devices.len(), 1);
    assert_eq!(home.devices[0].id, "sim-trainer");
    assert_eq!(home.devices[0].state, "ready");

    // Tap 1 `Start workout`: the chooser opens with the highlighted entry
    // already pre-selected (PLT-15). A fresh install highlights the first
    // starter.
    let listing = shell.workout_library().expect("the library lists");
    assert_eq!(listing.slots.len(), 4, "WKT-27: the four slots render");
    assert!(
        listing
            .slots
            .iter()
            .map(|slot| slot.workouts.len())
            .eq([1, 2, 1, 1]),
        "WKT-24: five starters, the 60-minute slot carries two"
    );
    let highlighted = listing
        .preselected_id
        .clone()
        .expect("WKT-20/24: something is always highlighted");
    assert_eq!(highlighted, "starter-vo2max-30-15");

    // Tap 2 `Choose`: confirm the highlighted entry — one tap, no scroll.
    let pre_ride = shell
        .choose_workout(&highlighted)
        .expect("the highlighted entry is in the library");
    assert_eq!(pre_ride.workout_id, highlighted);
    assert_eq!(pre_ride.plan.total_duration_s, 1_800, "the 30 min slot");
    assert_eq!(pre_ride.ftp_w, 200, "WKT-16: the 200 W default FTP");
    assert_eq!(pre_ride.start_scale_percent, 100);
    assert_eq!(pre_ride.effective_ftp_w, 200);
    assert_eq!(pre_ride.plan.blocks[0].label, "Warm-up");
    let before_go = shell.session_state();
    assert_eq!(before_go.ride_id, None, "no ride before GO");
    assert_eq!(before_go.written_target_w, None, "no target before GO");

    // The pre-ride repeat stepper: two sets instead of three rebuilds the plan
    // and the pre-ride check carries the repeated plan (WKT-06, WKT-08).
    let repeated = shell.set_repeats(2).expect("the repeat stepper rebuilds");
    assert_eq!(repeated.plan.repeat_count, Some(2));
    assert_eq!(repeated.repeat.as_ref().map(|repeat| repeat.count), Some(2));
    assert!(repeated.plan.total_duration_s < pre_ride.plan.total_duration_s);
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check.workout_id, "starter-vo2max-30-15");
    assert_eq!(check.plan.repeat_count, Some(2));

    // Tap 3 `GO`: the first block's target (the warm-up ramp starts at 55 % of
    // 200 W = 110 W) is written and acknowledged, and the session is running.
    let running = shell
        .go(None)
        .expect("GO reaches the trainer and starts the ride");
    assert_eq!(running.state, "running");
    assert_eq!(running.target_w, Some(110));
    assert_eq!(running.written_target_w, Some(110));
    assert_eq!(running.block_index, Some(0));
    assert!(running.enforcing, "the first target was acknowledged");
    assert!(!running.paused);
    let block_count = running.block_count;
    let ride_id =
        RideId::new(running.ride_id.clone().expect("GO opens the ride")).expect("valid ride id");

    // Pump at 1 s steps on the manual clock: three samples at the accepted
    // target, one durable transaction each.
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

    // Pause: 20 % of 110 W = 22 W written, the clock frozen, recording goes on.
    let paused = shell.pause().expect("pause steps the target down");
    assert!(paused.paused);
    assert_eq!(paused.target_w, Some(110), "the full target is kept");
    // #280 C2: the response precedes the device ack; `pump(0)` waits for the
    // pending hold write to settle.
    assert_eq!(shell.pump(0).expect("the hold write settles"), 0);
    assert_eq!(
        shell.session_state().written_target_w,
        Some(22),
        "LIVE-12: 20 % of 110 W"
    );
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("paused samples still append"), 1);
    assert_eq!(shell.session_state().samples, 4);

    // Resume: the full target immediately and the 5 s lead-in; one tick past
    // the 5 s clears it (LIVE-12), recording the sample the tick pumps.
    let resumed = shell.resume().expect("resume restores the target");
    assert!(!resumed.paused);
    assert!(resumed.in_lead_in);
    assert_eq!(
        resumed.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(5_000)
    );
    assert_eq!(shell.pump(0).expect("the resume write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(110));
    clock.advance_ms(5_000);
    let cleared = shell.tick().expect("one tick");
    assert!(!cleared.in_lead_in, "LIVE-12: the tick cleared the lead-in");
    assert_eq!(
        cleared.live.as_ref().map(|live| live.lead_in_remaining_ms),
        Some(0)
    );
    assert_eq!(cleared.samples, 5, "the tick records one sample");

    // Next: forward only; block 1 is the 30 s work segment at 125 % of 200 W.
    let next = shell.next_block().expect("Next moves to block 1");
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(250));
    assert_eq!(shell.pump(0).expect("the block write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(250));

    // step_scale: +5 % re-prices the ride's targets against the effective FTP
    // (125 % of 210 W = 263 W) and writes the new target.
    let scaled = shell.step_scale(5).expect("the scale steps up");
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.effective_ftp_w, 210);
    assert_eq!(scaled.target_w, Some(263));
    assert!(scaled.can_scale_up);
    assert_eq!(shell.pump(0).expect("the scaled write settles"), 0);
    assert_eq!(shell.session_state().written_target_w, Some(263));

    // Finish → summary, computed from the stored ride (DATA-06, WKT-23).
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id.as_str());
    assert!(summary.finalised, "DATA-02: Done and Quit render only then");
    assert_eq!(
        summary.started_at_epoch_ms, EPOCH_MS as i64,
        "the ride start comes from the manual clock"
    );
    assert_eq!(
        summary.duration_ms, 2_000,
        "end falls back to the last sample"
    );
    assert_eq!(
        summary.ended_at_epoch_ms,
        EPOCH_MS as i64 + summary.duration_ms
    );
    assert_eq!(summary.avg_power_w, Some(92), "(110×4 + 22) / 5");
    assert_eq!(summary.max_power_w, Some(110));
    assert_eq!(summary.avg_cadence_rpm, Some(90));
    assert_eq!(summary.avg_heart_rate_bpm, Some(140));
    assert!(summary.work_kj.is_some());
    assert_eq!(summary.zones.len(), 7, "Z1 … Z7 in order");
    assert_eq!(summary.intervals.len(), block_count);
    assert_eq!(summary.graph.points.len(), 3, "three distinct sample times");
    assert!(summary.sweet_spot.is_some());
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].state, "notConfigured");

    // Zone seconds sum to the ride duration on the sim profile (WKT-23,
    // ANA-11): the whole ride is zoned.
    assert_eq!(summary.duration_ms % 1_000, 0);
    assert_eq!(
        summary.zones.iter().map(|zone| zone.seconds).sum::<u32>(),
        u32::try_from(summary.duration_ms / 1_000).expect("a short ride"),
        "the zone seconds cover the whole ride"
    );

    // The summary's duration and statistics come from the ride record in the
    // SQLite store, not from anything kept in memory.
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    assert!(
        dir.0.join("statsbiker.db").is_file(),
        "the ride is in the one SQLite database under the data directory"
    );
    let record = store
        .read_record(&ride_id)
        .expect("the ride record reads back")
        .expect("the ride header was written when the ride opened");
    assert_eq!(record.header.ride_id, ride_id);
    assert_eq!(record.header.base_ftp_w, watts(200), "DATA-13: base FTP");
    assert_eq!(
        record.header.start_scale_n, 0,
        "DATA-13: stored start scale"
    );
    assert_eq!(record.header.step_count, 0);
    assert_eq!(record.header.effective_ftp_w, watts(200));
    assert_eq!(
        record.header.zone_model,
        sb_domain::ZONE_MODEL,
        "DATA-13: the zone model the ride used"
    );
    assert_eq!(record.header.max_hr_bpm, None, "Q19: no max HR in v0.1");
    assert_eq!(record.header.start_mode, sb_domain::ControlMode::Erg);
    assert_eq!(
        record.header.start_mode_source,
        sb_domain::StartModeSource::Carried
    );
    let stored_powers: Vec<u16> = record
        .samples
        .iter()
        .map(|sample| {
            assert_eq!(sample.cadence_rpm, Some(90));
            assert_eq!(sample.heart_rate_bpm, Some(140));
            sample.power.expect("the simulator reports power").value()
        })
        .collect();
    assert_eq!(
        stored_powers,
        vec![110, 110, 110, 22, 110],
        "three samples at the warm-up target, one paused, one after the lead-in"
    );
    assert_eq!(
        record
            .samples
            .iter()
            .map(|sample| sample.at.as_millis())
            .collect::<Vec<_>>(),
        vec![0, 1_000, 2_000, 2_000, 2_000],
        "ride time comes from the manual clock and stands still while paused"
    );
    assert_eq!(
        record
            .samples
            .iter()
            .map(|sample| sample.seq)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    let last_sample_ms = record
        .samples
        .last()
        .map(|sample| sample.at.as_millis())
        .expect("a ridden sample");
    assert_eq!(
        summary.duration_ms, last_sample_ms,
        "the summary duration is the stored ride's last sample time"
    );
    let sum: u32 = stored_powers.iter().map(|watts| u32::from(*watts)).sum();
    let mean = (sum + stored_powers.len() as u32 / 2) / stored_powers.len() as u32;
    assert_eq!(
        summary.avg_power_w,
        Some(u16::try_from(mean).expect("in range")),
        "the average power is computed from the stored samples"
    );
    assert_eq!(
        summary.max_power_w,
        stored_powers.iter().copied().max(),
        "the maximum power is computed from the stored samples"
    );

    // The ride was finalised once (DATA-02): a second finish returns the same
    // finalisation and appends nothing to the stored ride.
    let first_finalised = store.finalise(&ride_id).expect("the stored ride finalises");
    assert_eq!(first_finalised.ride, ride_id);
    assert_eq!(
        first_finalised.last_seq,
        record.samples.len() as u64,
        "the finalised sequence is the stored last sample"
    );
    assert_eq!(
        shell.finish_ride().expect("a second finish is idempotent"),
        summary,
        "a second finish returns the same finalisation"
    );
    assert_eq!(
        shell
            .ride_summary()
            .expect("ride_summary recomputes the stored ride"),
        summary
    );
    let second_finalised = store
        .finalise(&ride_id)
        .expect("the stored ride finalises again");
    assert_eq!(
        second_finalised, first_finalised,
        "a second finalisation returns the same finalisation"
    );
    let reread = store
        .read_record(&ride_id)
        .expect("the ride record reads back again")
        .expect("the ride is still stored");
    assert_eq!(
        reread.samples.len(),
        5,
        "a second finish appends no sample to the stored ride"
    );

    // The session is over: the published snapshot is Idle again and shutting
    // the shell down joins the tick thread (no polling on wall time).
    assert_eq!(shell.session_state().state, "idle");
    shell.shutdown();
    assert!(
        !shell.tick_thread_running(),
        "shutdown joins the tick thread"
    );
}
