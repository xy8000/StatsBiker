//! BE-18 — DEV-07: automatic reconnect with backoff and target re-apply, over
//! the deterministic `sb-adapter-sim` on a hand-advanced clock.
//!
//! The first test drives `SessionHost` directly (like `fault_sequence.rs`):
//! a scripted drop followed by five failed connects and a successful sixth
//! lands the reconnect attempts at 1, 2, 4, 8, 15 and 15 s on the synthetic
//! clock, re-requests FTMS control, re-applies the last target, keeps one ride
//! and one sample sequence with no gap introduced by the reconnect, and logs
//! every attempt.
//!
//! The second test drives the laptop shell's `tick()` path: the published
//! snapshot shows the control device `reconnecting`, then `ready` with the
//! target re-applied after the reconnect.
//!
//! Only the `sim` build has a trainer to ride against (Q9 = a); without the
//! feature this target compiles to zero tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_sim::{Fault, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::{SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    DeviceState, Millis, ReconnectOutcome, Segment, SegmentKind, Target, TargetSpec, TemplatePart,
    Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::ClockPort;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-reconnect-sim").unwrap(),
        "Reconnect sim",
        "One steady block for the DEV-07 scripted-drop test.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Steady".into(),
            duration_s: 180,
            target: TargetSpec::Power(Target::PercentFtp(100)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn with_ports<T>(
    trainer: &mut SimTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> T,
) -> T {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

/// DEV-07 acceptance on `sb-adapter-sim`: scripted drops drive the 1/2/4/8/
/// 15/15 s ladder; the target is re-applied after control is re-acquired; one
/// ride id and no sample gap introduced by the reconnect; every attempt logged.
#[test]
fn scripted_drops_reconnect_on_the_ladder_and_reapply_the_target() {
    let mut trainer = SimTrainer::new();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_millis(50))
            .expect("the simulator pairs")
    });
    host.choose("test-reconnect-sim").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).expect("GO starts the ride");
    assert_eq!(trainer.writes(), &[watts(200)], "GO wrote the first target");
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    // Three healthy 1 Hz samples: seq 1..=3, target 200 W flowing.
    for _ in 0..3 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        assert_eq!(
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
            1
        );
    }
    let healthy = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(healthy.samples, 3);
    assert_eq!(healthy.elapsed_ms, 3_000);

    // The link drops at 4 s and five connects fail; the sixth succeeds.
    trainer.script_fault(Fault::Drop);
    for _ in 0..5 {
        trainer.script_fault(Fault::Connect);
    }
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err(),
        "the scripted drop surfaces as the dropped poll"
    );
    let dropped = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(dropped.state, sb_app::SessionState::Running);
    assert_eq!(dropped.ride_id.as_ref(), Some(&ride_id));
    let control = dropped
        .devices
        .iter()
        .find(|device| device.role == sb_domain::DeviceRole::Control)
        .expect("the control device stays listed");
    assert_eq!(control.state, DeviceState::Reconnecting);
    assert!(host.reconnecting());
    assert!(host.reconnect_attempts().is_empty());

    // Walk the clock second by second: attempts are due at 5, 7, 11, 19, 34
    // and 49 s ride time (1, 2, 4, 8, 15 and 15 s backoff).
    let expected_times = [5_000_i64, 7_000, 11_000, 19_000, 34_000, 49_000];
    let expected_delays = [1_000_i64, 2_000, 4_000, 8_000, 15_000, 15_000];
    let mut attempts_seen = 0usize;
    let mut last_snapshot = dropped;
    for second_step in 5_i64..=49_i64 {
        let second = second_step * 1_000;
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        let pumped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1));
        last_snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
        let attempts = host.reconnect_attempts();
        if expected_times.contains(&second) {
            attempts_seen += 1;
            assert_eq!(
                attempts.len(),
                attempts_seen,
                "one logged attempt at {second} ms"
            );
            let attempt = attempts.last().unwrap();
            assert_eq!(attempt.attempt, attempts_seen as u32);
            assert_eq!(attempt.at, Millis::from_millis(second));
            // The delays are 1, 2, 4, 8, 15, 15 s — the acceptance ladder.
            assert_eq!(attempt.delay_ms, expected_delays[attempts_seen - 1]);
            if attempts_seen < 6 {
                assert_eq!(
                    attempt.outcome,
                    ReconnectOutcome::Failed { permanent: false }
                );
                assert!(pumped.is_err(), "still lost at {second} ms");
                assert_eq!(last_snapshot.devices[0].state, DeviceState::Reconnecting);
            } else {
                assert_eq!(attempt.outcome, ReconnectOutcome::Connected);
                assert!(attempt.control_reacquired);
                assert_eq!(attempt.target_reapplied, Some(watts(200)));
                assert_eq!(last_snapshot.devices[0].state, DeviceState::Ready);
                assert_eq!(
                    pumped.unwrap(),
                    1,
                    "the reconnect tick delivers the next sample with no extra gap"
                );
            }
        } else {
            assert_eq!(
                attempts.len(),
                attempts_seen,
                "no attempt between due times ({second} ms)"
            );
        }
    }
    assert_eq!(attempts_seen, 6);
    assert_eq!(host.reconnect_attempts().len(), 6);
    assert!(!host.reconnecting());

    // FTMS control was re-requested and the last target re-applied after it:
    // the simulator holds 200 W again and has the second write.
    assert_eq!(trainer.writes(), &[watts(200), watts(200)]);
    assert_eq!(trainer.target(), Some(watts(200)));

    // One ride id, one header, and the sample sequence 1..=4 with no gap or
    // duplicate introduced by the reconnect.
    assert_eq!(log.rides, vec![ride_id.clone()]);
    assert_eq!(log.headers.len(), 1);
    let stored = log
        .samples
        .iter()
        .find(|(id, _)| *id == ride_id)
        .map(|(_, samples)| samples)
        .expect("the ride has samples");
    assert_eq!(
        stored.iter().map(|sample| sample.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert_eq!(
        stored[3].power,
        Some(watts(200)),
        "the post-reconnect sample reads the re-applied target"
    );
    assert_eq!(last_snapshot.ride_id.as_ref(), Some(&ride_id));
    assert_eq!(last_snapshot.state, sb_app::SessionState::Running);
}

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-reconnect-{tag}-{}", std::process::id()));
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
const SLOW_TICK: Duration = Duration::from_secs(600);

/// The shell's published snapshot shows the control device `reconnecting`
/// after a drop and `ready` again once the reconnect re-applied the target;
/// the 1 Hz `tick()` path drives the attempts and the ride id stays the same.
#[test]
fn the_shell_snapshot_shows_reconnecting_then_ready_after_the_target_is_reapplied() {
    let dir = DataDir::new("shell");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let clock_port: Arc<dyn ClockPort + Send + Sync> = Arc::clone(&clock) as _;
    // Fault::Drop is consumed by the first poll after GO; Fault::Connect fails
    // the first reconnect attempt; the second attempt succeeds.
    let trainer = SimTrainer::new().with_faults([Fault::Drop, Fault::Connect]);
    let runtime = Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell starts");
    shell.pair_trainer(50).expect("the trainer pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose the starter");
    let started = shell.go(None).expect("GO starts the ride");
    let ride_id = started.ride_id.clone().expect("a ride id");
    let target = started.written_target_w.expect("GO wrote the first target");

    // 1 s: the scripted drop surfaces; the published snapshot names the
    // control device `reconnecting` and the ride stays running.
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the tick publishes");
    assert_eq!(dropped.state, "running");
    assert_eq!(dropped.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(dropped.devices[0].state, "reconnecting");
    assert!(!dropped.devices[0].ready);
    assert!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .is_empty()
    );

    // 2 s: attempt 1 (1 s backoff) hits the scripted connect fault and fails.
    clock.advance_ms(1_000);
    let first = shell.tick().expect("the tick publishes");
    assert_eq!(first.devices[0].state, "reconnecting");
    let attempts = shell
        .reconnect_attempts()
        .expect("the reconnect attempts answer");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].attempt, 1);
    assert_eq!(attempts[0].delay_ms, 1_000);
    assert_eq!(
        attempts[0].outcome,
        ReconnectOutcome::Failed { permanent: false }
    );

    // 4 s: attempt 2 (2 s backoff) succeeds, control is re-acquired and the
    // target re-applied; the snapshot returns to `ready` with the same ride.
    clock.advance_ms(2_000);
    let ready = shell.tick().expect("the tick publishes");
    assert_eq!(ready.devices[0].state, "ready");
    assert!(ready.devices[0].ready);
    assert_eq!(ready.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(ready.written_target_w, Some(target));
    // #280 E2: the reconnect runs on the device lane and completes after the
    // tick's pump, so the next pump delivers the sample without a second gap.
    assert_eq!(shell.pump(1).expect("the post-reconnect sample appends"), 1);
    assert_eq!(shell.session_state().samples, 1);
    let attempts = shell
        .reconnect_attempts()
        .expect("the reconnect attempts answer");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[1].attempt, 2);
    assert_eq!(attempts[1].delay_ms, 2_000);
    assert_eq!(attempts[1].outcome, ReconnectOutcome::Connected);
    assert!(attempts[1].control_reacquired);
    assert_eq!(attempts[1].target_reapplied, Some(watts(target)));

    let _ = shell.finish_ride();
    shell.shutdown();
}
