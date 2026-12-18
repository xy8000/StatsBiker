//! BE-18 — DEV-07: automatic reconnect with backoff and target re-apply.
//!
//! What these tests pin on the use-case layer (no radio, no wall clock):
//! * a dropped link starts the ladder at 1, 2, 4, 8 s and the 15 s cap while
//!   the ride keeps running and the device shows `reconnecting`;
//! * every attempt is recorded (timestamps, attempt number, backoff, outcome);
//! * after a successful reconnect FTMS control is re-requested and the last
//!   target is re-applied — the 20 % hold while paused, never resuming;
//! * no second ride or segment is created and the sample sequence stays
//!   contiguous across the reconnect.

use std::time::Duration;

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::{
    DeviceState, Millis, ReconnectOutcome, Segment, SegmentKind, SetpointState, Target, TargetSpec,
    TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn fake_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Default::default()
    })
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-reconnect").unwrap(),
        "Reconnect test",
        "One steady block for the DEV-07 reconnect tests.",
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

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    )
}

fn with_ports<T>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> T,
) -> T {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

fn start(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_millis(50))
            .expect("the fake trainer pairs")
    });
    host.choose("test-reconnect").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).expect("GO starts the ride");
}

fn tick(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> sb_app::SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

/// DEV-07: the reconnect attempts fall on 1, 2, 4, 8, 15 and 15 s intervals;
/// every attempt is logged; the target is re-applied after control is
/// re-acquired; the ride keeps its id and the sample sequence does not gap.
#[test]
fn a_dropped_link_reconnects_on_the_backoff_ladder_and_reapplies_the_target() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "GO wrote the first target"
    );

    // One healthy sample at 1 s.
    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    trainer.samples.push_back(sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: Millis::ZERO,
        power: Some(watts(200)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    });
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    let before_drop = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let ride_id = before_drop.ride_id.clone().expect("a ride id exists");
    assert_eq!(before_drop.samples, 1);

    // The link drops at 2 s: the poll errors, the ride stays running and the
    // control device is shown `reconnecting`.
    clock.advance_ms(1_000);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    let dropped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1));
    assert!(dropped.is_err(), "the dropped poll is an error of the tick");
    let reconnecting = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(reconnecting.state, SessionState::Running);
    assert_eq!(reconnecting.ride_id.as_ref(), Some(&ride_id));
    let control = reconnecting
        .devices
        .iter()
        .find(|device| device.role == sb_domain::DeviceRole::Control)
        .expect("the control device stays listed");
    assert_eq!(control.state, DeviceState::Reconnecting);
    assert!(host.reconnecting());
    assert!(
        host.reconnect_attempts().is_empty(),
        "no attempt before 1 s"
    );

    // Script five failed connects: attempts 1..=5 fail, attempt 6 succeeds.
    for _ in 0..5 {
        trainer
            .connect_errors
            .push_back(PortError::Disconnected("still gone".into()));
    }

    // 1 ms before the first due time nothing happens.
    clock.advance_ms(999);
    tick(&mut host, &mut trainer, &mut log, &clock);
    assert!(host.reconnect_attempts().is_empty(), "not due at 999 ms");

    // Attempts land at 1, 2, 4, 8, 15 and 15 s after the previous one on the
    // synthetic clock: 3, 5, 9, 17, 32 and 47 s ride time.
    let expected_times = [3_000_i64, 5_000, 9_000, 17_000, 32_000, 47_000];
    let expected_delays = [1_000_i64, 2_000, 4_000, 8_000, 15_000, 15_000];
    let mut now_ms = 2_999_i64;
    for (index, (target, delay)) in expected_times
        .iter()
        .zip(expected_delays.iter())
        .enumerate()
    {
        clock.advance_ms((target - now_ms) as u64);
        now_ms = *target;
        let snapshot = tick(&mut host, &mut trainer, &mut log, &clock);
        let attempts = host.reconnect_attempts();
        assert_eq!(attempts.len(), index + 1, "attempt {}", index + 1);
        let attempt = attempts.last().unwrap();
        assert_eq!(attempt.attempt, index as u32 + 1);
        assert_eq!(attempt.at, Millis::from_millis(*target));
        assert_eq!(attempt.delay_ms, *delay);
        if index < 5 {
            assert_eq!(
                attempt.outcome,
                ReconnectOutcome::Failed { permanent: false }
            );
            assert_eq!(snapshot.state, SessionState::Running);
            let control = snapshot
                .devices
                .iter()
                .find(|device| device.role == sb_domain::DeviceRole::Control)
                .unwrap();
            assert_eq!(control.state, DeviceState::Reconnecting);
            assert!(host.reconnecting());
        } else {
            assert_eq!(attempt.outcome, ReconnectOutcome::Connected);
            assert!(attempt.control_reacquired);
            assert_eq!(attempt.target_reapplied, Some(watts(200)));
            let control = snapshot
                .devices
                .iter()
                .find(|device| device.role == sb_domain::DeviceRole::Control)
                .unwrap();
            assert_eq!(control.state, DeviceState::Ready);
            assert!(!host.reconnecting());
        }
        assert_eq!(snapshot.ride_id.as_ref(), Some(&ride_id));
    }

    // Control was re-requested on the successful reconnect and the last
    // target was re-applied: the trainer holds 200 W with the second write.
    assert_eq!(
        trainer.control_requests, 2,
        "pairing once and the reconnect once"
    );
    assert_eq!(trainer.writes, vec![watts(200), watts(200)]);
    assert_eq!(trainer.last_write(), Some(watts(200)));

    // The ride is still the same one: one header, one ride id, no second
    // segment, and the sample sequence continues without a gap or duplicate.
    assert_eq!(log.rides, vec![ride_id.clone()]);
    assert_eq!(log.headers.len(), 1);
    let finished = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(finished.state, SessionState::Running);
    assert_eq!(finished.ride_id.as_ref(), Some(&ride_id));
    trainer.samples.push_back(sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: Millis::ZERO,
        power: Some(watts(200)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    });
    let pumped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
    assert_eq!(pumped, 1);
    let stored = log
        .samples
        .iter()
        .find(|(id, _)| *id == ride_id)
        .map(|(_, samples)| samples)
        .expect("the ride has samples");
    assert_eq!(stored.len(), 2);
    assert_eq!(
        stored.iter().map(|sample| sample.seq).collect::<Vec<_>>(),
        vec![1, 2],
        "the reconnect introduced no sequence gap or duplicate"
    );
    assert_eq!(
        stored[1].at,
        Millis::from_millis(47_000),
        "the next sample is stamped at the reconnect tick, not shifted"
    );
}

/// DEV-07: connecting without FTMS control re-acquired is not a reconnect —
/// the attempt is logged as failed, the device stays `reconnecting`, and the
/// next attempt re-requests control and only then re-applies the target.
#[test]
fn a_failed_control_request_keeps_the_ladder_running() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);

    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    assert!(host.reconnecting());

    // Attempt 1 connects but the control request is refused: not connected.
    trainer
        .request_control_errors
        .push_back(PortError::Rejected {
            code: 4,
            permanent: true,
        });

    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(host.reconnect_attempts().len(), 1);
    let first = &host.reconnect_attempts()[0];
    assert_eq!(first.at, Millis::from_millis(2_000));
    assert_eq!(first.delay_ms, 1_000);
    assert_eq!(first.outcome, ReconnectOutcome::Failed { permanent: true });
    assert!(!first.control_reacquired);
    assert_eq!(first.target_reapplied, None);
    assert!(
        host.reconnecting(),
        "still reconnecting after a missed control"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "no target was written without control"
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let control = snapshot
        .devices
        .iter()
        .find(|device| device.role == sb_domain::DeviceRole::Control)
        .unwrap();
    assert_eq!(control.state, DeviceState::Reconnecting);

    // Attempt 2, 2 s later, gets control and re-applies the target.
    clock.advance_ms(2_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(host.reconnect_attempts().len(), 2);
    let second = &host.reconnect_attempts()[1];
    assert_eq!(second.at, Millis::from_millis(4_000));
    assert_eq!(second.delay_ms, 2_000);
    assert_eq!(second.outcome, ReconnectOutcome::Connected);
    assert!(second.control_reacquired);
    assert_eq!(second.target_reapplied, Some(watts(200)));
    assert_eq!(trainer.control_requests, 3, "pair + two reconnect attempts");
    assert_eq!(trainer.writes, vec![watts(200), watts(200)]);
    assert!(!host.reconnecting());
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let control = snapshot
        .devices
        .iter()
        .find(|device| device.role == sb_domain::DeviceRole::Control)
        .unwrap();
    assert_eq!(control.state, DeviceState::Ready);
    assert_eq!(snapshot.setpoint, SetpointState::Requested);
}

/// DEV-07: a reconnect during a pause re-applies the 20 % hold, not the full
/// target, and the ride stays paused — reconnect never resumes the athlete's
/// paused ride. The ladder runs on the monotonic clock while the ride clock is
/// frozen.
#[test]
fn a_reconnect_while_paused_reapplies_the_hold_and_keeps_the_ride_paused() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);

    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(paused.elapsed_ms, 1_000);
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);

    // The link drops while the ride clock is frozen: the ladder still runs on
    // the monotonic clock.
    clock.advance_ms(1_000);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(host.reconnect_attempts().len(), 1);
    let attempt = &host.reconnect_attempts()[0];
    assert_eq!(attempt.outcome, ReconnectOutcome::Connected);
    assert!(attempt.control_reacquired);
    assert_eq!(
        attempt.target_reapplied,
        Some(watts(40)),
        "the 20 % pause hold is the target in force while paused"
    );
    assert_eq!(trainer.writes, vec![watts(200), watts(40), watts(40)]);

    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(snapshot.paused, "reconnect never resumes a paused ride");
    assert_eq!(snapshot.elapsed_ms, 1_000, "the ride clock stays frozen");
    assert_eq!(snapshot.devices[0].state, DeviceState::Ready);
}
