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
use sb_ports::{Capabilities, ClockPort, PortError};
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

fn trainer_sample(power_w: u16) -> sb_ports::SampleTick {
    sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: Millis::ZERO,
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// Ride to 1 s with one healthy trainer sample recorded.
fn started_with_one_sample() -> (SessionHost, FakeTrainer, InMemoryLog, ManualClock) {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    trainer.samples.push_back(trainer_sample(200));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    (host, trainer, log, clock)
}

/// #467 (finding: "die App versucht es nicht"): the trainer link stays
/// `ready` while its readings stop arriving (a silent drop, no `lost` edge).
/// The control device must still arm its ladder, reconnect, re-acquire FTMS
/// control and re-apply the ERG target without a SIM → ERG switch.
#[test]
fn a_silent_control_drop_arms_the_ladder_and_reapplies_the_target() {
    let (mut host, mut trainer, mut log, clock) = started_with_one_sample();
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    // The trainer port stays Ready; only the samples stop.
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
            .devices
            .iter()
            .find(|device| device.role == sb_domain::DeviceRole::Control)
            .unwrap()
            .state,
        DeviceState::Reconnecting,
        "two silent seconds arm the control device's own ladder"
    );
    assert!(host.reconnecting());
    assert!(
        host.reconnect_attempts().is_empty(),
        "attempt 1 is due after 1 s"
    );

    clock.advance_ms(1_000);
    let snapshot = tick(&mut host, &mut trainer, &mut log, &clock);
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].attempt, 1);
    assert_eq!(attempts[0].delay_ms, 1_000);
    assert_eq!(attempts[0].outcome, ReconnectOutcome::Connected);
    assert!(attempts[0].control_reacquired);
    assert_eq!(attempts[0].target_reapplied, Some(watts(200)));
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(200)],
        "the reconnect re-requested control and re-applied the 200 W target"
    );
    assert_eq!(
        trainer.control_requests, 2,
        "pairing once and the reconnect"
    );
    assert_eq!(snapshot.control_mode, sb_domain::ControlMode::Erg);
    assert_eq!(snapshot.ride_id, Some(ride_id));
    assert!(!host.reconnecting());
    let control = snapshot
        .devices
        .iter()
        .find(|device| device.role == sb_domain::DeviceRole::Control)
        .unwrap();
    assert_eq!(control.state, DeviceState::Ready);
}

/// #467 / operator Nachtrag 1: the control link returns WITHOUT a successful
/// ladder attempt (the device sends again on its own) — the ladder must end
/// and reset, so the next disturbance starts at attempt 1 with 1 s again.
#[test]
fn a_returning_control_sample_ends_the_ladder_and_the_next_disturbance_starts_at_one_second() {
    let (mut host, mut trainer, mut log, clock) = started_with_one_sample();
    // Silence 2 s → the ladder arms at ride time 3 s, attempt 1 due at 4 s.
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());
    assert!(host.reconnect_attempts().is_empty());

    // The trainer sends again on its own before attempt 1 is due: a fresh
    // sample settles the ladder without an attempt row.
    trainer.samples.push_back(trainer_sample(205));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    assert!(
        !host.reconnecting(),
        "a fresh control sample ends the ladder"
    );
    assert!(host.reconnect_attempts().is_empty());
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        snapshot
            .devices
            .iter()
            .find(|device| device.role == sb_domain::DeviceRole::Control)
            .unwrap()
            .state,
        DeviceState::Ready
    );

    // Second disturbance: silence 2 s, then attempt 1 is due 1 s later with
    // the 1 s delay again — not attempt 2 with 2 s.
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());
    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 1);
    let second = attempts.last().unwrap();
    assert_eq!(second.attempt, 1, "the reset starts at attempt 1 again");
    assert_eq!(second.delay_ms, 1_000);
    assert_eq!(second.outcome, ReconnectOutcome::Connected);
}

/// #467 / operator Nachtrag 1: after a successful reconnect the backoff is
/// reset — the next disturbance starts at 1 s and not at the 15 s cap.
#[test]
fn a_second_disturbance_after_a_successful_reconnect_starts_at_one_second() {
    let (mut host, mut trainer, mut log, clock) = started_with_one_sample();
    // Drop the link: the control ladder arms at 2 s.
    clock.advance_ms(1_000);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    assert!(host.reconnecting());
    // Five failures bring the ladder to the 15 s cap, attempt 6 succeeds.
    for _ in 0..5 {
        trainer
            .connect_errors
            .push_back(PortError::Disconnected("still gone".into()));
    }
    for _ in 0..60 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
        if host.reconnect_attempts().len() == 6 {
            break;
        }
    }
    assert_eq!(host.reconnect_attempts().len(), 6);
    let last = host.reconnect_attempts().last().unwrap();
    assert_eq!(last.outcome, ReconnectOutcome::Connected);
    assert_eq!(
        last.delay_ms, 15_000,
        "the last attempt ran at the 15 s cap"
    );
    assert!(!host.reconnecting());

    // One fresh sample at the recovery time, then silence again.
    trainer.samples.push_back(trainer_sample(200));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());
    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 7);
    let next = attempts.last().unwrap();
    assert_eq!(next.attempt, 1, "a fresh ladder after the reconnect");
    assert_eq!(next.delay_ms, 1_000, "starts at 1 s, not the 15 s cap");
    assert_eq!(next.outcome, ReconnectOutcome::Connected);
}

/// #467 (connection log): one in-flight job per ladder, and a late completion
/// of an ended ladder must not bump the current ladder's attempt count.
#[test]
fn a_detached_reconnect_reserves_one_job_and_ignores_a_late_completion() {
    let (mut host, mut trainer, mut log, clock) = started_with_one_sample();
    // Silence 2 s: the control ladder arms (due 1 s later).
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());

    clock.advance_ms(1_000);
    let job_a = with_ports(&mut trainer, &mut log, &clock, |ports| {
        let work = host.tick_detached(ports).unwrap();
        assert_eq!(work.reconnect.len(), 1);
        work.reconnect[0].clone()
    });
    assert_eq!(job_a.attempt_no, 1);
    // Same tick seconds later: no second job while the first is in flight.
    let again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick_detached(ports).unwrap()
    });
    assert!(
        again.reconnect.is_empty(),
        "one in-flight reconnect job per ladder"
    );

    // The device sends again before the job completes: the ladder ends and
    // resets. The stale completion of job_a must then be ignored.
    trainer.samples.push_back(trainer_sample(210));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    assert!(!host.reconnecting());

    // A fresh disturbance arms a new ladder (attempt 1 due in 1 s).
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());

    // Late failure of the old ladder's job arrives now: ignored.
    let result = sb_app::ReconnectResult {
        connect: Err(PortError::Disconnected("late completion".into())),
        control: None,
        control_reacquired: false,
        reapply: None,
    };
    let job_a_generation = job_a.generation;
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.complete_reconnect(job_a, result, ports).unwrap()
    });
    assert!(
        host.reconnect_attempts().is_empty(),
        "the late completion records no attempt and does not bump the new ladder"
    );

    clock.advance_ms(1_000);
    let job_b = with_ports(&mut trainer, &mut log, &clock, |ports| {
        let work = host.tick_detached(ports).unwrap();
        assert_eq!(work.reconnect.len(), 1);
        work.reconnect[0].clone()
    });
    assert_eq!(job_b.attempt_no, 1, "the new ladder is still at attempt 1");
    assert_eq!(job_b.delay_ms, 1_000);
    assert_ne!(job_b.generation, job_a_generation);
}

/// #467 / operator Nachtrag 2: a new interval (block boundary) while the
/// control link is lost triggers the reconnect at once instead of waiting out
/// the 15 s backoff, and the new interval's ERG target is applied after the
/// reconnect.
#[test]
fn a_block_boundary_hurries_the_15s_backoff_and_applies_the_new_interval_target() {
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-boundary-reconnect").unwrap(),
        "Boundary reconnect",
        "Two steady blocks for the new-interval reconnect test.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Block 1".into(),
                duration_s: 40,
                target: TargetSpec::Power(Target::PercentFtp(50)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Block 2".into(),
                duration_s: 60,
                target: TargetSpec::Power(Target::PercentFtp(80)),
                cadence_rpm: None,
            }),
        ],
    )
    .unwrap();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template]).unwrap(),
        SessionSettings::default(),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_millis(50)).unwrap()
    });
    host.choose("test-boundary-reconnect").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(100)], "50 % FTP = 100 W");

    // Drop at 1 s; the control ladder arms (due 1 s later).
    clock.advance_ms(1_000);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    assert!(host.reconnecting());
    // Five failures walk the ladder 1, 2, 4, 8, 15 s: the last one lands at
    // ride time 31 s and schedules the next attempt 15 s later (46 s).
    for _ in 0..5 {
        trainer
            .connect_errors
            .push_back(PortError::Disconnected("still gone".into()));
    }
    while host.reconnect_attempts().len() < 5 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    let fifth = host.reconnect_attempts().last().unwrap().clone();
    assert_eq!(fifth.attempt, 5);
    assert_eq!(fifth.delay_ms, 15_000, "the ladder is at the 15 s cap");

    // Walk to the block boundary at 40 s without a reconnect attempt being due
    // (the next one is scheduled for 46 s).
    while clock.monotonic_millis() < 40_000 {
        clock.advance_ms(1_000);
        if clock.monotonic_millis() < 40_000 {
            tick(&mut host, &mut trainer, &mut log, &clock);
        }
    }
    assert_eq!(
        host.reconnect_attempts().len(),
        5,
        "nothing due before the boundary"
    );
    assert!(host.reconnecting());

    // The boundary fires at 40 s: the attempt runs at once (not at 46 s) and
    // the reconnect re-applies the new block's target (80 % FTP = 160 W).
    let snapshot = tick(&mut host, &mut trainer, &mut log, &clock);
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 6, "the boundary hurried the attempt");
    let last = attempts.last().unwrap();
    assert_eq!(last.at, Millis::from_millis(40_000));
    assert_eq!(last.outcome, ReconnectOutcome::Connected);
    assert!(last.control_reacquired);
    assert_eq!(last.target_reapplied, Some(watts(160)));
    assert_eq!(trainer.writes, vec![watts(100), watts(160)]);
    assert_eq!(snapshot.control_mode, sb_domain::ControlMode::Erg);
    assert!(!host.reconnecting());
}

/// #467: a detached reconnect failure (connect refused, control refused, or a
/// re-apply that hits a dropped link) records the failed attempt at its
/// completion time and keeps the ladder running with the next backoff.
#[test]
fn a_detached_reconnect_records_every_failure_and_keeps_the_ladder_running() {
    let (mut host, mut trainer, mut log, clock) = started_with_one_sample();
    // Silence 2 s → ladder armed at ride 3 s, attempt 1 due at 4 s.
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());
    clock.advance_ms(1_000);

    // Attempt 1: connect fails.
    let job1 = with_ports(&mut trainer, &mut log, &clock, |ports| {
        let work = host.tick_detached(ports).unwrap();
        assert_eq!(work.reconnect.len(), 1);
        work.reconnect[0].clone()
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.complete_reconnect(
            job1,
            sb_app::ReconnectResult {
                connect: Err(PortError::Disconnected("still gone".into())),
                control: None,
                control_reacquired: false,
                reapply: None,
            },
            ports,
        )
        .unwrap()
    });
    assert_eq!(host.reconnect_attempts().len(), 1);
    assert_eq!(
        host.reconnect_attempts()[0].outcome,
        ReconnectOutcome::Failed { permanent: false }
    );
    assert_eq!(host.reconnect_attempts()[0].at, Millis::from_millis(4_000));
    assert!(host.reconnecting());

    // Attempt 2 (2 s later): connect succeeds, control is refused.
    clock.advance_ms(2_000);
    let job2 = with_ports(&mut trainer, &mut log, &clock, |ports| {
        let work = host.tick_detached(ports).unwrap();
        assert_eq!(work.reconnect.len(), 1);
        assert_eq!(work.reconnect[0].attempt_no, 2);
        assert_eq!(work.reconnect[0].delay_ms, 2_000);
        work.reconnect[0].clone()
    });
    let caps = Capabilities {
        control: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    };
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.complete_reconnect(
            job2,
            sb_app::ReconnectResult {
                connect: Ok(caps),
                control: Some(Err(PortError::Rejected {
                    code: 4,
                    permanent: true,
                })),
                control_reacquired: false,
                reapply: None,
            },
            ports,
        )
        .unwrap()
    });
    assert_eq!(host.reconnect_attempts().len(), 2);
    assert_eq!(host.reconnect_attempts()[1].at, Millis::from_millis(6_000));
    assert!(host.reconnecting());

    // Attempt 3 (4 s later): connect and control succeed, the re-apply hits a
    // dropped link.
    clock.advance_ms(4_000);
    let job3 = with_ports(&mut trainer, &mut log, &clock, |ports| {
        let work = host.tick_detached(ports).unwrap();
        assert_eq!(work.reconnect.len(), 1);
        assert_eq!(work.reconnect[0].attempt_no, 3);
        assert_eq!(work.reconnect[0].delay_ms, 4_000);
        assert_eq!(work.reconnect[0].reapply_target, Some(watts(200)));
        work.reconnect[0].clone()
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.complete_reconnect(
            job3,
            sb_app::ReconnectResult {
                connect: Ok(caps),
                control: Some(Ok(())),
                control_reacquired: true,
                reapply: Some(Err(PortError::Disconnected(
                    "link dropped during re-apply".into(),
                ))),
            },
            ports,
        )
        .unwrap()
    });
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 3);
    assert_eq!(attempts[2].at, Millis::from_millis(10_000));
    assert!(attempts[2].control_reacquired);
    assert_eq!(attempts[2].target_reapplied, None);
    assert!(
        host.reconnecting(),
        "the ladder keeps running after the drop"
    );
}

/// #467: a manual Next while the control link is reconnecting keeps the new
/// block's target for the reconnect's re-apply instead of writing it into the
/// void, and shortens the ladder's wait like a natural boundary.
#[test]
fn a_manual_next_while_reconnecting_waits_for_the_reapply() {
    let template = WorkoutTemplate::new(
        WorkoutId::new("test-next-reconnect").unwrap(),
        "Next reconnect",
        "Two steady blocks for the manual-next reconnect test.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Block 1".into(),
                duration_s: 180,
                target: TargetSpec::Power(Target::PercentFtp(100)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Block 2".into(),
                duration_s: 60,
                target: TargetSpec::Power(Target::PercentFtp(50)),
                cadence_rpm: None,
            }),
        ],
    )
    .unwrap();
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template]).unwrap(),
        SessionSettings::default(),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_millis(50)).unwrap()
    });
    host.choose("test-next-reconnect").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200)]);
    // Silence 2 s arms the control ladder (due 1 s later).
    clock.advance_ms(1_000);
    tick(&mut host, &mut trainer, &mut log, &clock);
    trainer.samples.push_back(trainer_sample(200));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    for _ in 0..2 {
        clock.advance_ms(1_000);
        tick(&mut host, &mut trainer, &mut log, &clock);
    }
    assert!(host.reconnecting());
    // Next moves to block 2 (50 % FTP = 100 W) while reconnecting: the
    // snapshot shows the new block, no immediate write happens, and the
    // reconnect applies the new target on its next attempt.
    let (snapshot, ticket) = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block_intent(ports).unwrap()
    });
    assert_eq!(snapshot.block_index, Some(1));
    assert!(ticket.is_none(), "no doomed write while reconnecting");
    assert_eq!(trainer.writes, vec![watts(200)]);
    tick(&mut host, &mut trainer, &mut log, &clock);
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].target_reapplied, Some(watts(100)));
    assert_eq!(trainer.writes, vec![watts(200), watts(100)]);
}
