//! BE-10 — ERG fault detection and automatic resolution (ERG-01, ERG-02,
//! ERG-03; §9.3, §9.4, §9.8), driven through `sb-testkit` doubles and a
//! `ManualClock`: no wall clock, no trainer, no webview.
//!
//! The acceptance cases at the use-case layer:
//! * D1 fires at the end of the 6 s settling window and not before;
//! * D2 fires 10 s after an acknowledged target change that the power did not
//!   follow, and stays silent when the power did follow;
//! * a permanent refusal records a permanent fault decision;
//! * a repaired retry raises no fault decision (ERG-01);
//! * automatic resolution after a retry applied and held works, and never
//!   resumes a paused ride.

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::{
    DeviceId, Fault, FaultClass, FaultEvent, Metric, Millis, ResolutionBy, Segment, SegmentKind,
    SetpointState, SourceId, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn fake_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        cadence: true,
        ..Default::default()
    })
}

fn segment(label: &str, duration_s: u32, percent: u16) -> Segment {
    Segment {
        kind: SegmentKind::Work,
        label: label.to_owned(),
        duration_s,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

fn template(id: &str, segments: Vec<Segment>) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        "Fault test",
        "Blocks for the BE-10 fault tests.",
        false,
        None,
        segments.into_iter().map(TemplatePart::Segment).collect(),
    )
    .unwrap()
}

fn host_with(template: WorkoutTemplate) -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template]).unwrap(),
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

/// Queue one 1 Hz sample carrying `power` W at `cadence` rpm.
fn queue_sample(trainer: &mut FakeTrainer, power: u16, cadence: u8) {
    trainer.samples.push_back(SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::ZERO,
        power: Some(watts(power)),
        cadence_rpm: Some(cadence),
        heart_rate_bpm: None,
        speed_kmh: None,
    });
}

/// Advance the clock by one second, tick the executor, then pump one sample.
fn tick_sample(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    power: u16,
    cadence: u8,
) {
    clock.advance_ms(1_000);
    with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
    queue_sample(trainer, power, cadence);
    with_ports(trainer, log, clock, |ports| host.pump(ports, 1)).unwrap();
}

#[test]
fn d1_fires_at_the_end_of_settling_and_a_retry_applied_and_held_resolves_it() {
    let blocks = template(
        "test-fault-d1",
        vec![segment("Steady", 60, 100)], // 200 W at the 200 W default FTP
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-fault-d1").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200)]);

    // 1..=5 s: inside the 6 s settling window, deviating power raises nothing.
    for _ in 0..5 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 185, 90);
        assert!(host.fault_events().is_empty(), "no decision while settling");
    }
    let settling = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(settling.elapsed_ms, 5_000);
    assert!(host.open_fault().is_none());

    // At the 6 s boundary the 5 s window median (185 W, 15 W low) is outside
    // the 10 W band around 200 W: D1 fires.
    tick_sample(&mut host, &mut trainer, &mut log, &clock, 185, 90);
    let events = host.fault_events();
    assert_eq!(events.len(), 1);
    match events[0] {
        FaultEvent::Detected {
            at,
            fault,
            class,
            target,
            measured_w,
        } => {
            assert_eq!(at, Millis::from_millis(6_000));
            assert_eq!(fault, Fault::Deviation);
            assert_eq!(class, FaultClass::Transient);
            assert_eq!(target, watts(200));
            assert_eq!(measured_w, Some(watts(185)));
        }
        other => panic!("expected a detection, got {other:?}"),
    }
    assert_eq!(host.open_fault(), Some(Fault::Deviation));
    let detecting = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(detecting.setpoint, SetpointState::Retrying);
    assert_eq!(detecting.state, SessionState::Running);

    // The first retry is due 0.5 s later; 499 ms is not enough.
    clock.advance_ms(499);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(200)], "not due yet");
    clock.advance_ms(1);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(200)],
        "the retry re-writes the identical target 0.5 s later"
    );
    let attempts = host.setpoint_attempts();
    let last = attempts.last().cloned().unwrap();
    assert_eq!(last.at, Millis::from_millis(6_500));
    assert_eq!(last.write, 2);

    // The trainer now follows: inside the band from 6.5 s; 5 s later the
    // fault is resolved automatically as a held retry (ERG-01/ERG-03).
    queue_sample(&mut trainer, 200, 90);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
    for _ in 0..4 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 200, 90);
        assert!(host.open_fault().is_some(), "still confirming in band");
    }
    tick_sample(&mut host, &mut trainer, &mut log, &clock, 200, 90);
    assert_eq!(host.open_fault(), None);
    match host.fault_events().last().copied() {
        Some(FaultEvent::Resolved { at, fault, by }) => {
            assert_eq!(at, Millis::from_millis(11_500));
            assert_eq!(fault, Fault::Deviation);
            assert_eq!(by, ResolutionBy::Retry);
        }
        other => panic!("expected the resolved event, got {other:?}"),
    }
    // One more second (settle end) confirms the target is applied.
    tick_sample(&mut host, &mut trainer, &mut log, &clock, 200, 90);
    let applied = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(applied.setpoint, SetpointState::Applied);
}

#[test]
fn d2_fires_ten_seconds_after_an_acknowledged_write_that_power_did_not_follow() {
    let blocks = template(
        "test-fault-d2",
        vec![segment("Warm-up", 10, 50), segment("Work", 30, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-fault-d2").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(100)]);

    // Block 0 at 50 % (100 W) follows for 9 s.
    for _ in 0..9 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 100, 90);
    }
    let followed = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(followed.setpoint, SetpointState::Applied);
    assert!(host.fault_events().is_empty());

    // Boundary at 10 s: the trainer acknowledges 200 W but power stays 100 W.
    let at_boundary = |host: &mut SessionHost,
                       trainer: &mut FakeTrainer,
                       log: &mut InMemoryLog,
                       clock: &ManualClock| {
        clock.advance_ms(1_000);
        with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
        queue_sample(trainer, 100, 90);
        with_ports(trainer, log, clock, |ports| host.pump(ports, 1)).unwrap();
    };
    at_boundary(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);
    assert_eq!(
        host.fault_events().len(),
        0,
        "D2 decides at 10 s, not before"
    );

    // 11..=19 s: D1 is held behind the D2 probe; no decision yet.
    for _ in 0..9 {
        at_boundary(&mut host, &mut trainer, &mut log, &clock);
        assert!(
            host.fault_events().is_empty(),
            "D2 is evaluated before D1 for a target change"
        );
    }

    // 20 s = acknowledgement time + 10 s: median power over 16..=20 s (100 W)
    // equals the baseline median (100 W) → `no_response`.
    at_boundary(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(host.fault_events().len(), 1);
    match host.fault_events()[0] {
        FaultEvent::Detected {
            at,
            fault,
            class,
            target,
            ..
        } => {
            assert_eq!(at, Millis::from_millis(20_000));
            assert_eq!(fault, Fault::NoResponse);
            assert_eq!(class, FaultClass::Transient);
            assert_eq!(target, watts(200));
        }
        other => panic!("expected no_response, got {other:?}"),
    }
    assert_eq!(host.open_fault(), Some(Fault::NoResponse));
    let detecting = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(detecting.setpoint, SetpointState::Retrying);
}

#[test]
fn d2_stays_silent_when_power_follows_the_acknowledged_write() {
    let blocks = template(
        "test-fault-d2-follows",
        vec![segment("Warm-up", 10, 50), segment("Work", 30, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-fault-d2-follows").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    for _ in 0..9 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 100, 90);
    }
    // From the boundary on the power rises to 190 W: 90 W above the baseline
    // (not `no_response`) and inside the 10 W band around 200 W (not D1).
    for _ in 0..11 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 190, 90);
    }
    assert!(host.fault_events().is_empty());
    assert_eq!(host.open_fault(), None);
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.setpoint, SetpointState::Applied);
}

#[test]
fn a_permanent_refusal_records_a_permanent_fault_decision() {
    let blocks = template(
        "test-fault-permanent",
        vec![segment("Warm-up", 10, 50), segment("Work", 60, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-fault-permanent").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // The boundary target is refused with FTMS invalid parameter (code 2).
    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    match host.fault_events().first().copied() {
        Some(FaultEvent::Detected {
            fault,
            class,
            target,
            ..
        }) => {
            assert_eq!(fault, Fault::InvalidParameter);
            assert_eq!(class, FaultClass::Permanent);
            assert_eq!(target, watts(200));
        }
        other => panic!("expected a permanent decision, got {other:?}"),
    }
    assert_eq!(host.open_fault(), Some(Fault::InvalidParameter));
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.state, SessionState::Running, "the ride stays open");
    assert_eq!(snapshot.setpoint, SetpointState::Warned);
    assert_eq!(snapshot.written_target_w, Some(watts(100)));
    assert_eq!(host.setpoint_attempts().len(), 2, "no blind retry");
}

#[test]
fn a_repaired_retry_raises_no_fault_decision() {
    // A one-second hiccup: the boundary write times out once and the 0.5 s
    // retry is acknowledged. Silence is the requirement (ERG-01, §9.9).
    let blocks = template(
        "test-fault-repaired",
        vec![segment("Warm-up", 10, 50), segment("Work", 60, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-fault-repaired").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert!(
        host.fault_events().is_empty(),
        "a failed write is not a fault decision"
    );
    clock.advance_ms(500);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    assert!(
        host.fault_events().is_empty(),
        "the repaired retry raises no notice"
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.setpoint, SetpointState::Applied);
    assert_eq!(snapshot.written_target_w, Some(watts(200)));
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);
}

#[test]
fn automatic_resolution_keeps_a_paused_ride_paused() {
    let blocks = template("test-fault-paused", vec![segment("Steady", 60, 100)]);
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-fault-paused").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // D1 fires at 6 s on 185 W.
    for _ in 0..6 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 185, 90);
    }
    assert_eq!(host.open_fault(), Some(Fault::Deviation));

    // Athlete pauses: 20 % of 200 W = 40 W is written, the clock freezes.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(paused.paused);
    assert_eq!(paused.setpoint, SetpointState::Diverted);
    assert_eq!(paused.written_target_w, Some(watts(40)));
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);

    // The trainer holds the paused target: the frozen ride clock cannot
    // confirm 5 s of in-band power, and automatic resolution never resumes the
    // paused ride or writes the full target behind the athlete's back.
    for _ in 0..6 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 40, 90);
    }
    let still_paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(
        still_paused.paused,
        "automatic resolution never resumes a ride"
    );
    assert_eq!(still_paused.setpoint, SetpointState::Diverted);
    assert_eq!(still_paused.written_target_w, Some(watts(40)));
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(40)],
        "the full target was not re-applied behind the athlete's back"
    );

    // The athlete resumes: the full target is restored and the 5 s lead-in
    // runs outside workout time (LIVE-12).
    with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(40), watts(200)],
        "only resume restores the full target"
    );
}
