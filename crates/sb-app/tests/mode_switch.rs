//! WKT-18 / DEV-08 / §8.8 — the mid-workout ERG↔SIM switch (and ACT-02's
//! notice `Sim` slot, which makes the same switch), driven through the owned
//! `SessionHost` with the `sb-testkit` doubles only.
//!
//! What the tests pin:
//! * ERG → SIM sends **one** release, writes no further setpoint and keeps the
//!   target on the snapshot as the reference;
//! * the clock and the record do not notice the switch (no sample dropped, no
//!   clock jump), the plan-scale steps and the block advance still work in SIM
//!   without a write;
//! * SIM → ERG writes the target the plan calls for at that moment against the
//!   effective FTP in force (WKT-19) and holds it;
//! * both directions append one `ModeSwitch` intervention with ride time and
//!   block index; the stored start mode is never rewritten;
//! * the switch is available while paused (NFR-58): in SIM the pause freezes
//!   the clock without a write, and SIM → ERG while paused writes the 20 %
//!   hold and the full target returns on resume.

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, SessionState,
    WorkoutLibrary,
};
use sb_domain::{
    ControlMode, InterventionKind, PauseEvent, RideHeader, RideId, Segment, SegmentKind,
    StartModeSource, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
}

fn segment(label: &str, percent: u16) -> Segment {
    Segment {
        kind: SegmentKind::Work,
        label: label.to_owned(),
        duration_s: 600,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

/// Work 10 min at 100 % FTP, then work 10 min at 80 %: at the default 200 W
/// that is 200 W and 160 W, 210 W and 168 W once the scale steps to 105 %.
fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-switch").unwrap(),
        "Switch Test",
        "Two ten-minute blocks at 100 % and 80 % FTP.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment("Ten", 100)),
            TemplatePart::Segment(segment("Eight", 80)),
        ],
    )
    .unwrap()
}

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    )
}

fn sample() -> SampleTick {
    SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: sb_domain::Millis::ZERO,
        power: Some(watts(200)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn with_ports<R>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    call: impl FnOnce(&mut SessionPorts<'_>) -> R,
) -> R {
    let mut ports = SessionPorts::new(trainer, log, clock);
    call(&mut ports)
}

fn go_erg(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    host.choose("test-switch").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).unwrap()
}

fn switch(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    mode: ControlMode,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| {
        host.set_control_mode(ports, mode)
    })
    .unwrap()
}

fn interventions(log: &InMemoryLog, ride: &RideId) -> Vec<(i64, u32, InterventionKind)> {
    log.interventions
        .iter()
        .filter(|(id, _)| id == ride)
        .map(|(_, row)| (row.at.as_millis(), row.block_index, row.kind.clone()))
        .collect()
}

#[test]
fn erg_to_sim_releases_once_writes_nothing_further_and_records_the_switch() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    trainer.samples.extend([sample(), sample(), sample()]);

    let running = go_erg(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(running.control_mode, ControlMode::Erg);
    assert!(running.enforcing);
    assert_eq!(running.target_w, Some(watts(200)));
    assert_eq!(running.written_target_w, Some(watts(200)));
    assert_eq!(trainer.writes, vec![watts(200)]);
    let ride = running.ride_id.clone().expect("GO opens the ride");

    // Two 1 Hz samples before the switch: recording is in flight.
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .pump(ports, 1)
            .unwrap()),
        1
    );
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .pump(ports, 1)
            .unwrap()),
        1
    );

    // Asking for the mode already in force is a no-op: no write, no
    // intervention.
    let same = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(same.control_mode, ControlMode::Erg);
    assert_eq!(trainer.writes, vec![watts(200)], "a no-op writes nothing");
    assert!(interventions(&log, &ride).is_empty());

    clock.advance_ms(1_000);
    let before = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(before.samples, 2);

    // ERG → SIM: one release, the target stays as the displayed reference,
    // nothing is enforced and no setpoint is written.
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, sb_domain::SetpointState::Idle);
    assert_eq!(
        sim.target_w,
        Some(watts(200)),
        "the target stays a reference"
    );
    assert_eq!(sim.written_target_w, None, "the setpoint was released");
    assert_eq!(trainer.releases, 1, "one explicit release");
    assert_eq!(trainer.writes, vec![watts(200)], "no write on the switch");
    assert_eq!(sim.samples, 2, "no sample is dropped by the switch");
    assert_eq!(sim.elapsed_ms, 2_000, "the clock neither pauses nor jumps");
    assert_eq!(
        interventions(&log, &ride),
        vec![(
            2_000,
            0,
            InterventionKind::ModeSwitch {
                to: ControlMode::Sim
            }
        )]
    );

    // Recording continues in SIM and the trainer holds no target.
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .pump(ports, 1)
            .unwrap()),
        1
    );
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "pumping writes no setpoint"
    );

    // Pause and resume in SIM: the clock freezes and the lead-in runs, with
    // no setpoint write in either direction.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert!(!paused.enforcing);
    assert_eq!(paused.written_target_w, None);
    assert_eq!(trainer.writes, vec![watts(200)]);
    clock.advance_ms(1_000);
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(resumed.in_lead_in);
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "resume in SIM writes nothing"
    );
    assert_eq!(resumed.written_target_w, None);
    clock.advance_ms(5_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );

    // A scale step in SIM re-prices the displayed target without a write
    // (§8.9 SIM row).
    let scaled = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 5)
    })
    .unwrap();
    assert_eq!(scaled.scale_percent, 105);
    assert_eq!(scaled.effective_ftp, watts(210));
    assert_eq!(scaled.target_w, Some(watts(210)));
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "a scale step in SIM writes nothing"
    );

    // Next in SIM advances the block without a write.
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(next.block_index, Some(1));
    assert_eq!(
        next.target_w,
        Some(watts(168)),
        "80 % of the 210 W effective FTP"
    );
    assert_eq!(next.written_target_w, None);
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "Next in SIM writes nothing"
    );

    // SIM → ERG: the target the plan calls for at this moment, against the
    // effective FTP in force (80 % of 210 W = 168 W), is written and held.
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(erg.enforcing);
    assert_eq!(erg.setpoint, sb_domain::SetpointState::Requested);
    assert_eq!(erg.target_w, Some(watts(168)));
    assert_eq!(erg.written_target_w, Some(watts(168)));
    assert_eq!(trainer.writes, vec![watts(200), watts(168)]);
    assert_eq!(trainer.releases, 1, "only the ERG → SIM switch releases");
    let rows = interventions(&log, &ride);
    assert_eq!(
        rows,
        vec![
            (
                2_000,
                0,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim
                }
            ),
            // The SIM pause, resume, scale step and Next between the two
            // switches record their own interventions (WKT-12, WKT-19): the
            // ride time stays frozen through the pause and the 5 s lead-in
            // (so it is 3_000 for all four) and Next carries the destination
            // block index.
            (3_000, 0, InterventionKind::Pause),
            (3_000, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
            (
                3_000,
                0,
                InterventionKind::ScaleStep {
                    step_count: 5,
                    effective_ftp_w: watts(210),
                }
            ),
            (3_000, 1, InterventionKind::NextBlock),
            (
                3_000,
                1,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Erg
                }
            ),
        ],
        "both switches are recorded with ride time and block index"
    );

    // The stored start mode is untouched (WKT-17, §8.8 rule 4): the ride
    // began in ERG and the switches changed the ride only.
    let record = with_ports(&mut trainer, &mut log, &clock, |ports| {
        ports
            .log
            .read_record(&ride)
            .unwrap()
            .expect("the ride is stored")
    });
    assert_eq!(record.header.start_mode, ControlMode::Erg);
    assert_eq!(record.header.start_mode_source, StartModeSource::Carried);
}

#[test]
fn the_switch_is_available_while_paused() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    let running = go_erg(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(trainer.writes, vec![watts(200)]);

    // Pause in ERG: the 20 % hold is written.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    assert_eq!(paused.written_target_w, Some(watts(40)));
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);
    clock.advance_ms(1_000);
    let frozen = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(frozen.elapsed_ms, 0, "the pause froze the clock");

    // ERG → SIM while paused: one release, no write, still paused, the
    // target stays the reference.
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert!(sim.paused, "the switch neither ends nor lifts the pause");
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert_eq!(sim.setpoint, sb_domain::SetpointState::Idle);
    assert_eq!(sim.target_w, Some(watts(200)));
    assert_eq!(sim.written_target_w, None);
    assert_eq!(sim.elapsed_ms, 0);
    assert_eq!(trainer.releases, 1);
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);

    // Resume in SIM: no write; the clock stays frozen through the lead-in.
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, None);
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports)).elapsed_ms,
        0
    );

    // Pause again in SIM: still no write.
    let paused_sim = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused_sim.paused);
    assert_eq!(trainer.writes, vec![watts(200), watts(40)]);

    // SIM → ERG while paused: the ERG hold is the 20 % step-down and the
    // machine is diverted until resume (LIVE-12, §8.8).
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert!(erg.paused);
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(
        !erg.enforcing,
        "paused ERG is a diverted hold, not enforcement"
    );
    assert_eq!(erg.setpoint, sb_domain::SetpointState::Diverted);
    assert_eq!(erg.written_target_w, Some(watts(40)));
    assert_eq!(trainer.writes, vec![watts(200), watts(40), watts(40)]);
    assert_eq!(
        interventions(&log, &ride),
        vec![
            // The first pause, then both switches; each pause and the resume
            // records its own row too (WKT-12). All five carry the frozen
            // ride time 0.
            (0, 0, InterventionKind::Pause),
            (
                0,
                0,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Sim
                }
            ),
            (0, 0, InterventionKind::Resume { lead_in_ms: 5_000 }),
            (0, 0, InterventionKind::Pause),
            (
                0,
                0,
                InterventionKind::ModeSwitch {
                    to: ControlMode::Erg
                }
            ),
        ],
        "the paused clock is frozen, so both switches carry its frozen ride time"
    );

    // Resume restores the full target immediately.
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(!resumed.paused);
    assert!(resumed.enforcing);
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    assert_eq!(trainer.writes.last(), Some(&watts(200)));
}

#[test]
fn a_ride_started_in_sim_releases_instead_of_writing_a_target() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    host.choose("test-switch").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.go_with_mode(ports, Some(ControlMode::Sim))
    })
    .unwrap();
    assert_eq!(running.control_mode, ControlMode::Sim);
    assert!(!running.enforcing);
    assert_eq!(running.setpoint, sb_domain::SetpointState::Idle);
    assert_eq!(
        running.target_w,
        Some(watts(200)),
        "the target is a reference"
    );
    assert_eq!(running.written_target_w, None);
    assert_eq!(
        trainer.writes,
        Vec::<Watt>::new(),
        "a SIM start writes no setpoint"
    );
    assert_eq!(trainer.releases, 1, "a SIM start releases once");
    let ride = running.ride_id.clone().expect("GO opens the ride");
    let header: RideHeader = log
        .headers
        .iter()
        .find(|header| header.ride_id == ride)
        .expect("the ride header is written")
        .clone();
    assert_eq!(header.start_mode, ControlMode::Sim);
    assert_eq!(header.start_mode_source, StartModeSource::Override);

    // Switching to ERG writes the target and records the intervention.
    let erg = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(erg.enforcing);
    assert_eq!(erg.written_target_w, Some(watts(200)));
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(
        interventions(&log, &ride),
        vec![(
            0,
            0,
            InterventionKind::ModeSwitch {
                to: ControlMode::Erg
            }
        )]
    );
    assert_eq!(
        log.headers
            .iter()
            .find(|header| header.ride_id == ride)
            .unwrap()
            .start_mode,
        ControlMode::Sim,
        "the stored start mode stays what the ride began in"
    );
}

#[test]
fn the_switch_is_refused_before_a_ride_is_running() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);

    // Idle: no ride to switch.
    let idle = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap_err();
    assert!(matches!(
        idle,
        AppError::WrongSessionState {
            state: "idle",
            action: "switch the control mode",
        }
    ));

    // Selected but not started: still no running ride.
    host.choose("test-switch").unwrap();
    let selected = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap_err();
    assert!(matches!(
        selected,
        AppError::WrongSessionState {
            state: "selected",
            ..
        }
    ));
    assert_eq!(trainer.releases, 0);
    assert!(trainer.writes.is_empty());
    assert!(log.interventions.is_empty());

    // The flow stays Selected for the retry.
    assert_eq!(host.state(), SessionState::Selected);
}

/// Operator answer 2026-12-27: a switch while the trainer is disconnected and
/// reconnecting is accepted at once — not refused and not written into the
/// void; the port write follows the reconnect (the ERG target is re-applied by
/// the reconnect, a SIM release is not replayed). A switch is no block
/// boundary, so the reconnect ladder is not hurried by it.
#[test]
fn a_switch_while_reconnecting_is_remembered_and_applied_after_the_reconnect() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    trainer.samples.extend([sample(), sample(), sample()]);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, std::time::Duration::from_millis(50))
            .expect("the fake trainer pairs")
    });

    let running = go_erg(&mut host, &mut trainer, &mut log, &clock);
    let ride = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    clock.advance_ms(1_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    clock.advance_ms(1_000);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    assert!(host.reconnecting());

    // The athlete asks for SIM while the trainer is disconnected: accepted at
    // once (operator answer 2026-12-27) — the ride moves to SIM and the one
    // row is recorded, but no release goes into the void and no gear is
    // written behind the trainer's back.
    let sim = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, sb_domain::SetpointState::Idle);
    assert_eq!(
        sim.target_w,
        Some(watts(200)),
        "the target stays the reference"
    );
    assert_eq!(sim.samples, 2, "the switch drops no sample");
    assert_eq!(trainer.releases, 0, "no release write while disconnected");
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(
        interventions(&log, &ride),
        vec![(
            2_000,
            0,
            InterventionKind::ModeSwitch {
                to: ControlMode::Sim
            }
        )],
        "accepted at the switch time, with the block index"
    );

    // A mode switch is not a block boundary: one millisecond before the first
    // reconnect attempt is due, the ladder has not been hurried.
    clock.advance_ms(999);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert!(
        host.reconnect_attempts().is_empty(),
        "the switch neither hurried nor reset the reconnect ladder"
    );

    // At 1 s the reconnect lands: the SIM ride stays SIM, the release is not
    // replayed (a freshly reconnected trainer holds no target) and no gear is
    // written behind its back.
    clock.advance_ms(1);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(host.reconnect_attempts().len(), 1);
    let sim = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(sim.setpoint, sb_domain::SetpointState::Idle);
    assert_eq!(trainer.releases, 0);
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(sim.elapsed_ms, 3_000, "the clock neither paused nor jumped");
    assert_eq!(interventions(&log, &ride).len(), 1);

    // And back: a SIM ride that drops again accepts the switch to ERG as the
    // ride's intent — the mode moves and the target stands on the setpoint
    // machine — and the reconnect's re-apply writes it once control is back.
    clock.advance_ms(1_000);
    trainer.samples.push_back(sample());
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    clock.advance_ms(1_000);
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped again".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    assert!(host.reconnecting());
    let intent = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(intent.control_mode, ControlMode::Erg, "accepted at once");
    assert_eq!(
        intent.target_w,
        Some(watts(200)),
        "the plan's target against the effective FTP"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "nothing is written while disconnected"
    );
    assert_eq!(
        interventions(&log, &ride).last().cloned(),
        Some((
            5_000,
            0,
            InterventionKind::ModeSwitch {
                to: ControlMode::Erg
            }
        ))
    );
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let erg = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert!(erg.enforcing);
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(200)],
        "the reconnect re-applied the target of the remembered switch"
    );
    assert_eq!(host.reconnect_attempts().len(), 2);
    assert_eq!(erg.elapsed_ms, 6_000);
    assert_eq!(interventions(&log, &ride).len(), 2);
}

/// Operator answer 2026-12-27: a switch resets the setpoint fault and the
/// retry ladder's backoff — the next target starts at write 1 and its first
/// retry is due after 0.5 s again, not at the spent ladder's 15 s cap.
#[test]
fn a_mode_switch_resets_the_setpoint_fault_and_retry_backoff() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    trainer.samples.extend([sample(), sample(), sample()]);

    go_erg(&mut host, &mut trainer, &mut log, &clock);

    // A switch whose write is refused transiently opens a fresh ladder:
    // write 1 refused, the first retry due after 0.5 s.
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(refused.setpoint, sb_domain::SetpointState::Retrying);

    // Spend the six-write budget (0.5, 1, 2, 4 and 8 s): the ladder stands at
    // `advisory` with the 15 s cap.
    for delay in [500u64, 1_000, 2_000, 4_000, 8_000] {
        trainer.fail_next = Some(PortError::Timeout(2_000));
        clock.advance_ms(delay);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    let exhausted = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        exhausted.setpoint,
        sb_domain::SetpointState::Advisory,
        "the old target's ladder is spent"
    );
    assert!(host.setpoint_attempts().len() >= 6);

    // The switch resets the fault and the backoff: the fresh target starts at
    // write 1 and its retry is due 0.5 s later, not at the 15 s cap.
    switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let fresh = switch(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(fresh.setpoint, sb_domain::SetpointState::Retrying);
    let last = host
        .setpoint_attempts()
        .last()
        .cloned()
        .expect("an attempt");
    assert_eq!(last.write, 1, "the new target starts at write 1");
    assert_eq!(last.target, watts(200));
    let writes_after_switch = trainer.writes.len();

    // Nothing is due 400 ms later …
    clock.advance_ms(400);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(
        trainer.writes.len(),
        writes_after_switch,
        "the backoff is 0.5 s again, not the spent ladder's 15 s cap"
    );
    // … and at 500 ms the ordinary §9.4 ladder re-writes the fresh target.
    clock.advance_ms(100);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    assert_eq!(trainer.writes.len(), writes_after_switch + 1);
    assert_eq!(
        host.setpoint_attempts().last().map(|attempt| attempt.write),
        Some(2)
    );
}
