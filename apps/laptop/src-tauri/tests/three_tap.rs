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
//! BE-77 extends the harness with sync on (PLT-15, PLT-05, D-V4-15, D-V4-17):
//! a cold start with `ride upload` on, a ride queued from the previous ride
//! and the destination unreachable (the loopback fake server refusing) — the
//! three taps still reach the trainer-controlled ride, no tap is added, no
//! dialog appears and the pre-ride check shows no sync state; and a ride
//! started while the `sb-sync` runner waits on the 6 h backoff is green end to
//! end.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a). Without the
//! feature this target compiles to zero tests, so `cargo test --workspace` on
//! the default features still builds it.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::{WorkoutLibrary, pair};
use sb_domain::{DeviceState, RideId, Watt};
use sb_ipc::HistoryQueryDto;
use sb_ports::{ClockPort, RideLogPort, Secret, SecretPort};
use sb_shell_laptop::{Runtime, SessionSettings, SessionState, Shell, wire};
use sb_testkit::{FakeIntervalsServer, InMemorySecrets, ManualClock};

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

// --- BE-77: the three taps with sync on and the destination unreachable -----

/// The obvious dummy key (never a real credential, never in a log).
const DUMMY_KEY: &str = "test-key-not-real";
/// The keystore reference the shell's credential record points at; the test
/// injects the testkit's in-memory keystore and never names a real one.
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
/// The cold start is a day after the previous ride: a new `ManualClock` epoch
/// (the epoch is immutable), so the ride started now is a second, distinct
/// ride with its own id and its own start instant.
const COLD_EPOCH_MS: u64 = EPOCH_MS + 86_400_000;

/// The runtime of the sync rehearsals: the simulator, the temp-dir store, the
/// manual clock, the loopback fake server's base URL and the given keystore.
fn sync_runtime(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    base_url: String,
    secrets: Box<dyn SecretPort + Send>,
) -> Runtime {
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets,
    }
}

/// A first run over the temp dir with `ride upload` on, the obvious dummy key
/// saved and one planned ride ridden and finished: the ride's queue row sits
/// in the store for the next start. The destination is the loopback fake
/// server refusing every connection, so nothing leaves the machine. Answers
/// the queued ride's id.
fn a_previous_ride_is_queued(dir: &DataDir, clock: &Arc<ManualClock>, base_url: &str) -> String {
    let mut secrets = InMemorySecrets::new();
    secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .expect("the in-memory keystore takes the dummy key");
    let first = Shell::from_runtime(
        sync_runtime(
            dir,
            Arc::clone(clock),
            base_url.to_owned(),
            Box::new(secrets),
        ),
        SLOW_TICK,
    )
    .expect("the first shell opens over the store");
    let saved = first
        .set_credential("intervals", DUMMY_KEY)
        .expect("the dummy key saves in the in-memory keystore");
    assert_eq!(saved.credential.state, "saved");
    first
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");

    assert!(
        first
            .pair_trainer(50)
            .expect("the simulator is remembered and present")
            .control,
        "the simulator is a controllable trainer"
    );
    let listing = first.workout_library().expect("the library lists");
    let highlighted = listing
        .preselected_id
        .expect("WKT-20/24: something is always highlighted");
    first
        .choose_workout(&highlighted)
        .expect("the marked entry is in the library");
    let running = first.go(None).expect("GO reaches the trainer");
    let ride_id = running.ride_id.expect("GO opens the ride");
    assert_eq!(first.pump(1).expect("a sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(first.pump(1).expect("a sample appends"), 1);
    let summary = first.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(
        summary.sync[0].state, "pending",
        "SYNC-02, D-V4-9: a finished ride is queued while `ride upload` is on \
         and the summary carries the ride's own word"
    );
    let queued = first.sync_status().expect("sync_status answers");
    assert_eq!(queued.queue.len(), 1);
    assert_eq!(queued.queue[0].ride_id, ride_id);
    assert_eq!(queued.queue[0].state, "queued");
    assert_eq!(queued.queue[0].attempts, 0);
    first.shutdown();
    drop(first);
    ride_id
}

/// A cold start over the same data directory: a new shell, the key put back
/// into the fresh in-memory keystore (the store keeps only the reference and
/// the last four), the stored switches and queue rows read back from the one
/// SQLite database.
fn cold_start(dir: &DataDir, clock: &Arc<ManualClock>, base_url: &str) -> Shell {
    let mut secrets = InMemorySecrets::new();
    secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .expect("the in-memory keystore takes the dummy key again");
    Shell::from_runtime(
        sync_runtime(
            dir,
            Arc::clone(clock),
            base_url.to_owned(),
            Box::new(secrets),
        ),
        SLOW_TICK,
    )
    .expect("the cold-start shell opens over the store")
}

/// Every object key of `value`, at any depth.
fn keys_of(value: &serde_json::Value, out: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                out.insert(key.clone());
                keys_of(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                keys_of(item, out);
            }
        }
        _ => {}
    }
}

/// PLT-15, D-V4-15: the three-tap path carries no sync surface at any depth —
/// a sync state, a dialog, a banner or an extra control would have to arrive
/// as a field of the check or the session snapshot. (The ride's own notices —
/// NTC's interval and device rows — are part of the ride screen and not a sync
/// surface, so `notice` is not on the list.)
fn assert_no_sync_surface(value: &serde_json::Value, what: &str) {
    let mut keys = BTreeSet::new();
    keys_of(value, &mut keys);
    for key in &keys {
        let lower = key.to_ascii_lowercase();
        for forbidden in ["sync", "upload", "dialog", "prompt", "banner", "sheet"] {
            assert!(
                !lower.contains(forbidden),
                "{what} carries the field {key:?}: sync stays off the three-tap path (D-V4-15)"
            );
        }
    }
}

/// Poll the sync status until the runner's attempt of `ride_id` has finished:
/// the row carries `attempts >= 1` and has left `uploading` (the pass runs on
/// the sync engine off the session lane, issue 518, so the intermediate
/// `uploading` row is visible here; the bound only stops a hang).
fn wait_until_runner_attempted(shell: &Shell, ride_id: &str) -> sb_ipc::SyncStatusDto {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = shell.sync_status().expect("sync_status answers");
        if status
            .queue
            .iter()
            .any(|row| row.ride_id == ride_id && row.attempts >= 1 && row.state != "uploading")
        {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "the sb-sync runner did not attempt the finished ride in time: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// BE-77 (PLT-15, PLT-05, D-V4-15, D-V4-17): a cold start with `ride upload`
/// on, a ride queued from the previous ride and the destination unreachable —
/// the three taps still reach the trainer-controlled ride. Three commands for
/// three taps, the pre-ride check carries exactly the documented fields (no
/// sync state, no dialog, no extra control), and the ride goes green end to
/// end while both rides wait in the queue.
#[test]
fn three_taps_with_a_pending_upload_and_the_destination_unreachable_start_the_ride() {
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    // The destination is unreachable: every connection to the loopback port
    // is refused (the scripted connection refusal, D-V4-17).
    server.refuse_connections();
    let dir = DataDir::new("sync-unreachable");
    let previous_clock = Arc::new(ManualClock::new(EPOCH_MS));

    let previous_ride = a_previous_ride_is_queued(&dir, &previous_clock, &base_url);
    // A day later the app starts again: a new `ManualClock` epoch (the epoch is
    // immutable), so the ride started now is a second, distinct ride.
    let clock = Arc::new(ManualClock::new(COLD_EPOCH_MS));
    assert_eq!(
        server.connection_count(),
        0,
        "nothing reached the unreachable destination"
    );
    assert_eq!(server.request_count(), 0);

    // Cold start: the switch, the credential record and the queued ride
    // survived the restart.
    let shell = cold_start(&dir, &clock, &base_url);
    let cold = shell.sync_status().expect("sync_status answers");
    assert_eq!(cold.destination, "intervals");
    assert_eq!(cold.credential.state, "saved");
    assert_eq!(cold.state, "queued");
    assert_eq!(cold.queued_count, 1);
    assert_eq!(cold.queue.len(), 1);
    assert_eq!(cold.queue[0].ride_id, previous_ride);
    assert_eq!(
        cold.queue[0].state, "queued",
        "the pending upload from the previous ride is still pending"
    );
    assert_eq!(cold.queue[0].attempts, 0);
    let ride_upload = cold
        .switches
        .switches
        .iter()
        .find(|row| row.kind == "rideUpload")
        .expect("the rideUpload row exists");
    assert!(ride_upload.enabled, "ride upload is on across the restart");
    assert_eq!(server.request_count(), 0);
    assert_eq!(
        server.connection_count(),
        0,
        "the cold start opened no connection to the destination"
    );

    // Precondition of §8.6 (DEV-11): the remembered trainer is connected and
    // ready before the first tap.
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");

    // The three taps: each one is exactly one command on the primary path.
    let mut taps = 0u32;

    // Tap 1 `Start workout`: the chooser opens on the marked entry.
    let listing = shell.workout_library().expect("the library lists");
    taps += 1;
    assert_eq!(listing.slots.len(), 4, "WKT-27: the four slots render");
    let highlighted = listing
        .preselected_id
        .clone()
        .expect("WKT-20/24: something is always highlighted");
    assert_eq!(highlighted, "starter-vo2max-30-15");

    // Tap 2 `Choose workout`: confirm the marked entry — one tap, no scroll.
    let pre_ride = shell
        .choose_workout(&highlighted)
        .expect("the marked entry is in the library");
    taps += 1;
    assert_eq!(pre_ride.workout_id, highlighted);
    assert_eq!(pre_ride.plan.total_duration_s, 1_800, "the 30 min slot");
    assert_eq!(pre_ride.ftp_w, 200, "WKT-16: the 200 W default FTP");

    // The pre-ride check between Choose and GO: PLT-15's third tap is `GO` on
    // this check, and the check shows no sync state that could block it. The
    // pending upload and the unreachable destination change nothing about the
    // check: the same DTO, exactly the documented fields.
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(check, pre_ride);
    assert_eq!(check.control_mode, "erg");
    assert_eq!(check.devices.len(), 1);
    assert_eq!(check.devices[0].id, "sim-trainer");
    assert_eq!(check.devices[0].state, "ready");
    let check_json = serde_json::to_value(&check).expect("the check serialises");
    let top_level: BTreeSet<&str> = check_json
        .as_object()
        .expect("the pre-ride check is an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        top_level,
        BTreeSet::from([
            "workoutId",
            "name",
            "description",
            "plan",
            "profile",
            "repeat",
            "ftpW",
            "ftpMinW",
            "ftpMaxW",
            "startScalePercent",
            "effectiveFtpW",
            "scaleMinPercent",
            "scaleMaxPercent",
            "controlMode",
            "devices",
            "missingMetrics",
            "ftpIsDefault",
        ]),
        "PLT-15: the pre-ride check carries exactly the documented fields — no sync state and no extra control on the path"
    );
    assert_no_sync_surface(&check_json, "the pre-ride check");

    // Tap 3 `GO`: the first block's target (the warm-up ramp starts at 55 % of
    // 200 W = 110 W) is written and acknowledged, and the session is running
    // on the trainer.
    let running = shell
        .go(None)
        .expect("GO reaches the trainer and starts the ride");
    taps += 1;
    assert_eq!(
        taps, 3,
        "PLT-15, NFR-31: three taps — the pending upload adds none"
    );
    assert_eq!(running.state, "running");
    assert_eq!(running.target_w, Some(110));
    assert_eq!(running.written_target_w, Some(110));
    assert_eq!(running.block_index, Some(0));
    assert!(running.enforcing, "the first target was acknowledged");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");
    let running_json = serde_json::to_value(&running).expect("the snapshot serialises");
    assert_no_sync_surface(&running_json, "the running snapshot");

    // The ride goes green end to end on the manual clock: three samples, the
    // finish and the summary from the stored ride.
    assert_eq!(shell.pump(1).expect("first sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("third sample appends"), 1);
    let live = shell.session_state();
    assert_eq!(live.samples, 3);
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    assert_eq!(summary.duration_ms, 2_000);
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].destination, "Intervals.icu");
    assert_eq!(
        summary.sync[0].state, "pending",
        "the new ride waits in the queue beside the previous one"
    );
    assert!(summary.uploads.is_empty());

    // Both rides wait for the unreachable destination: the one from the
    // previous ride and the one just finished — its own word is `pending`.
    let after = shell.sync_status().expect("sync_status answers");
    assert_eq!(after.queue.len(), 2);
    for ride in [previous_ride.as_str(), ride_id.as_str()] {
        let row = after
            .queue
            .iter()
            .find(|row| row.ride_id == ride)
            .expect("the ride is in the queue");
        assert_eq!(row.state, "queued");
        assert_eq!(row.attempts, 0);
    }
    let history = shell
        .ride_history(&HistoryQueryDto {
            range: "all".to_string(),
            workout_id: None,
            sort: "newest".to_string(),
        })
        .expect("history reads");
    for ride in [previous_ride.as_str(), ride_id.as_str()] {
        let row = history
            .rides
            .iter()
            .find(|row| row.ride_id == ride)
            .expect("the ride is listed");
        assert_eq!(
            row.sync_state, "pending",
            "D-V4-9: a queued ride reads the ride's own word pending"
        );
    }
    assert_eq!(server.connection_count(), 0);
    assert_eq!(server.request_count(), 0);
    shell.shutdown();
}

/// BE-77 (PLT-15, D-V4-15, D-V4-10, SYNC-06): the ride still starts when the
/// `sb-sync` runner is waiting on the 6 h backoff — a ride started while that
/// sync wait is pending is green end to end, the waiting row is not retried
/// and the new ride gets its own first attempt on the runner's thread.
#[test]
fn the_three_taps_start_a_ride_while_the_runner_waits_on_the_six_hour_backoff() {
    let mut server = FakeIntervalsServer::start();
    let base_url = server.base_url();
    server.refuse_connections();
    let dir = DataDir::new("sync-backoff");
    let previous_clock = Arc::new(ManualClock::new(EPOCH_MS));

    let previous_ride = a_previous_ride_is_queued(&dir, &previous_clock, &base_url);
    let clock = Arc::new(ManualClock::new(COLD_EPOCH_MS));
    let shell = cold_start(&dir, &clock, &base_url);

    // Walk the retry ladder of SYNC-06 / D-V4-10 on the queued ride with the
    // explicit due passes: 1 m, 5 m, 30 m, 2 h, 6 h — each attempt is refused
    // at once (never accepted by the closed loopback listener).
    let epoch_ms = i64::try_from(COLD_EPOCH_MS).expect("the epoch fits");
    let mut now_ms = epoch_ms;
    let ladder = [60_000i64, 300_000, 1_800_000, 7_200_000, 21_600_000];
    for (index, step) in ladder.iter().enumerate() {
        let status = shell.sync_tick(now_ms).expect("the due pass answers");
        assert_eq!(status.queue.len(), 1);
        let row = &status.queue[0];
        assert_eq!(row.ride_id, previous_ride);
        assert_eq!(row.state, "failed");
        assert_eq!(row.attempts, u32::try_from(index).expect("in range") + 1);
        assert_eq!(row.next_attempt_at_epoch_ms, Some(now_ms + step));
        assert_eq!(
            row.http_status, None,
            "an unreachable destination answers no HTTP status"
        );
        now_ms += step;
    }
    // After the fifth refused attempt the row holds a six-hour wait: the last
    // step above already advanced the instant to it.
    let waiting_until = now_ms;
    let waiting = shell.sync_status().expect("sync_status answers");
    let waiting_row = waiting
        .queue
        .iter()
        .find(|row| row.ride_id == previous_ride)
        .expect("the waiting row is in the queue");
    assert_eq!(waiting_row.attempts, 5);
    assert_eq!(
        waiting_row.next_attempt_at_epoch_ms,
        Some(waiting_until),
        "SYNC-06: the fifth step is 6 h and holds there"
    );
    assert_eq!(server.connection_count(), 0);
    assert_eq!(server.request_count(), 0);

    // The runner thread starts exactly as `Shell::open` starts it at a cold
    // start: nothing is due before the six-hour instant, so it sleeps.
    shell.start_sync_runner();
    assert!(shell.sync_thread_running(), "the sb-sync runner is running");

    // Precondition of §8.6 (DEV-11) and the three taps while it waits.
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert!(paired.control, "the simulator is a controllable trainer");
    let mut taps = 0u32;
    let listing = shell.workout_library().expect("the library lists");
    taps += 1;
    let highlighted = listing
        .preselected_id
        .clone()
        .expect("WKT-20/24: something is always highlighted");
    let pre_ride = shell
        .choose_workout(&highlighted)
        .expect("the marked entry is in the library");
    taps += 1;
    let check = shell.pre_ride_check().expect("the pre-ride check reads");
    assert_eq!(
        check, pre_ride,
        "the pending sync wait changes nothing on the pre-ride check"
    );
    let running = shell
        .go(None)
        .expect("GO reaches the trainer and starts the ride");
    taps += 1;
    assert_eq!(
        taps, 3,
        "PLT-15, NFR-31: three taps while the runner waits on the 6 h backoff"
    );
    assert_eq!(running.state, "running");
    assert_eq!(running.target_w, Some(110));
    assert_eq!(running.written_target_w, Some(110));
    assert!(running.enforcing, "the first target was acknowledged");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");

    // The ride is green end to end while the runner is alive and waiting.
    assert_eq!(shell.pump(1).expect("first sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("third sample appends"), 1);
    assert_eq!(shell.session_state().samples, 3);
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    assert_eq!(summary.duration_ms, 2_000);
    assert_eq!(summary.sync.len(), 1);
    assert_eq!(summary.sync[0].destination, "Intervals.icu");
    assert_eq!(
        summary.sync[0].state, "pending",
        "the finished ride is queued while the destination is unreachable"
    );
    assert!(summary.uploads.is_empty());

    // `finish_ride` woke the runner: the new ride is due and gets its first
    // refused attempt on the runner's own thread, while the row waiting on the
    // 6 h backoff is not retried.
    let status = wait_until_runner_attempted(&shell, &ride_id);
    let old = status
        .queue
        .iter()
        .find(|row| row.ride_id == previous_ride)
        .expect("the waiting row is still in the queue");
    assert_eq!(old.state, "failed");
    assert_eq!(old.attempts, 5, "the row waiting on 6 h is not retried");
    assert_eq!(old.next_attempt_at_epoch_ms, Some(waiting_until));
    let new = status
        .queue
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the new ride is in the queue");
    assert_eq!(new.state, "failed");
    assert_eq!(new.attempts, 1);
    assert_eq!(
        new.next_attempt_at_epoch_ms,
        Some(epoch_ms + 60_000),
        "the runner's attempt runs at the runtime clock and waits the first 1 m step"
    );

    // The ride itself is untouched by the runner's refused attempt.
    let detail = shell
        .ride_detail(&ride_id)
        .expect("the ride detail of the finished ride opens");
    assert!(detail.finalised);
    assert_eq!(detail.duration_ms, summary.duration_ms);
    assert_eq!(detail.avg_power_w, summary.avg_power_w);
    assert_eq!(detail.sync.len(), 1);
    assert_eq!(detail.sync[0].state, "failed");
    assert_eq!(
        detail.sync[0].next_attempt_at_epoch_ms,
        Some(epoch_ms + 60_000)
    );
    assert_eq!(
        server.connection_count(),
        0,
        "a refused connection is never accepted by the fake server"
    );
    assert_eq!(server.request_count(), 0);

    shell.shutdown();
    assert!(
        !shell.sync_thread_running(),
        "shutdown joins the sb-sync runner thread"
    );
}
