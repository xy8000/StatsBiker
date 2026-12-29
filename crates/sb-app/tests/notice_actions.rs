//! BE-12 — the two fixed notice action slots wired to behaviour (ACT-02,
//! NTC-04, WKT-18, LIVE-12; §9.5, §9.7, §8.8), driven through `sb-testkit`
//! doubles and a `ManualClock`: no wall clock, no real trainer, no webview.
//!
//! The acceptance cases at the use-case layer:
//! * `sim` sends one release, switches the ride to SIM, keeps the target as a
//!   reference, writes no further setpoint (a block boundary included) and
//!   records one `ModeSwitch { to: sim }` intervention;
//! * a second `sim` tap is idempotent — no second release, no second row;
//! * `pause` freezes the clock and writes 20 % of the current target, and
//!   records one `Pause` intervention;
//! * no action can be activated on a recoverable notice (no slots), and an
//!   unknown id is refused;
//! * the notice never resumes a paused ride or switches a diverted ride back
//!   to ERG when its fault clears.

use sb_app::{AppError, SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    DeviceId, Fault, InterventionKind, Metric, Millis, NoticeAcknowledgedBy, NoticeAction,
    NoticeActionability, NoticeCause, NoticeState, Segment, SegmentKind, SetpointState, SourceId,
    Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn fake_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Default::default()
    })
}

fn segment(kind: SegmentKind, label: &str, duration_s: u32, percent: u16) -> Segment {
    Segment {
        kind,
        label: label.to_owned(),
        duration_s,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

fn template(id: &str, segments: Vec<Segment>) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        "Notice action test",
        "Blocks for the BE-12 notice action tests.",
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

/// A warm-up at 100 W and two 200 W work blocks; at the 10 s boundary the
/// 200 W write is refused permanently, which raises an actionable notice
/// (InvalidParameter, state raised, slots Pause then Sim) at ride time 10 s.
fn actionable_ride() -> (SessionHost, FakeTrainer, InMemoryLog, ManualClock, String) {
    let blocks = template(
        "test-notice-actionable",
        vec![
            segment(SegmentKind::Warmup, "Warm-up", 10, 50),
            segment(SegmentKind::Work, "Work 1", 20, 100),
            segment(SegmentKind::Work, "Work 2", 20, 100),
        ],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-actionable").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(100)], "GO writes the warm-up");

    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    let notice = host.notices()[0].clone();
    assert_eq!(notice.cause, NoticeCause::Fault(Fault::InvalidParameter));
    assert_eq!(notice.actionability, NoticeActionability::Actionable);
    assert_eq!(notice.action_slots(), Some(erg_slots()));
    assert_eq!(notice.state, NoticeState::Raised);
    assert_eq!(notice.raised_at, Millis::from_millis(10_000));
    (host, trainer, log, clock, notice.id)
}

#[test]
fn sim_action_releases_once_keeps_the_reference_and_writes_no_more_setpoints() {
    let (mut host, mut trainer, mut log, clock, id) = actionable_ride();
    let before = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(before.target_w, Some(watts(200)));
    assert_eq!(before.setpoint, SetpointState::Warned);

    let after = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    })
    .unwrap();

    assert_eq!(trainer.releases, 1, "exactly one release command");
    assert_eq!(
        trainer.resistance_writes,
        vec![sb_domain::GearLevel::new(2).unwrap()],
        "the notice-driven SIM switch on a planned ride writes the rule gear"
    );
    assert_eq!(
        after.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "the selected gear is the live SIM stat"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(100)],
        "no setpoint write by the action itself"
    );
    assert_eq!(
        after.target_w,
        Some(watts(200)),
        "target stays as reference"
    );
    assert_eq!(after.written_target_w, None, "nothing is enforced in SIM");
    assert_eq!(after.setpoint, SetpointState::Idle);
    assert!(!after.enforcing);

    let notice = host.notices()[0].clone();
    assert_eq!(notice.state, NoticeState::Acknowledged);
    assert_eq!(notice.acknowledged_by, Some(NoticeAcknowledgedBy::Athlete));
    assert_eq!(notice.acknowledged_at, Some(Millis::from_millis(10_000)));
    assert!(
        notice.is_standing(),
        "acknowledging never closes the notice"
    );

    assert_eq!(log.interventions.len(), 1);
    let (ride, intervention) = &log.interventions[0];
    assert_eq!(ride, after.ride_id.as_ref().unwrap());
    assert_eq!(intervention.at, Millis::from_millis(10_000));
    assert_eq!(intervention.block_index, 1);
    assert_eq!(
        intervention.kind,
        InterventionKind::ModeSwitch {
            to: sb_domain::ControlMode::Sim
        }
    );

    // No further setpoint writes: several ticks and the next block boundary
    // (30 s) pass with the mode in SIM.
    for _ in 0..25 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    let later = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(later.block_index, Some(2), "the plan block cursor advances");
    assert_eq!(later.target_w, Some(watts(200)));
    assert_eq!(
        trainer.writes,
        vec![watts(100)],
        "no boundary setpoint was written in SIM"
    );
    assert_eq!(trainer.releases, 1);

    // A second Sim tap is idempotent: the ride is in SIM, so Sim is no longer
    // one of the slots the notice offers (NTC-04) — the tap is refused and
    // releases nothing, records nothing and moves no acknowledgement.
    let again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    });
    assert_eq!(
        again.unwrap_err(),
        AppError::NoticeNotActionable(id.clone())
    );
    assert_eq!(trainer.releases, 1, "a second tap releases nothing");
    assert_eq!(log.interventions.len(), 1, "a second tap records nothing");
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after.target_w, Some(watts(200)));
    assert_eq!(
        host.notices()[0].acknowledged_at,
        Some(Millis::from_millis(10_000)),
        "a second tap does not move the acknowledgement"
    );
}

#[test]
fn a_sim_action_does_not_switch_the_ride_back_when_the_fault_clears() {
    let (mut host, mut trainer, mut log, clock, id) = actionable_ride();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    })
    .unwrap();
    assert_eq!(trainer.releases, 1);

    // The trainer follows inside the band for 5 s: the fault clears and the
    // notice resolves automatically, but the mode stays SIM.
    for _ in 0..6 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 100, 90);
    }
    let notice = host.notices()[0].clone();
    assert_eq!(notice.state, NoticeState::Resolved);
    assert_eq!(
        notice.acknowledged_by,
        Some(NoticeAcknowledgedBy::Athlete),
        "the athlete's acknowledgement stays recorded"
    );

    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(!snapshot.enforcing);
    assert_eq!(trainer.releases, 1, "resolution sends no second release");
    assert_eq!(
        trainer.writes,
        vec![watts(100)],
        "resolution switches nothing back to ERG"
    );
}

#[test]
fn pause_action_freezes_the_clock_writes_twenty_percent_and_records_the_intervention() {
    let (mut host, mut trainer, mut log, clock, id) = actionable_ride();
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Pause)
    })
    .unwrap();

    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(40)],
        "20 % of the 200 W target, hard"
    );
    assert_eq!(trainer.releases, 0);
    assert!(after.paused);
    assert_eq!(after.written_target_w, Some(watts(40)));
    assert_eq!(after.target_w, Some(watts(200)), "target stays on screen");
    assert_eq!(after.elapsed_ms, 10_000);

    let notice = host.notices()[0].clone();
    assert_eq!(notice.state, NoticeState::Acknowledged);
    assert_eq!(notice.acknowledged_by, Some(NoticeAcknowledgedBy::Athlete));
    assert!(notice.is_standing());

    assert_eq!(log.interventions.len(), 1);
    let (_, intervention) = &log.interventions[0];
    assert_eq!(intervention.at, Millis::from_millis(10_000));
    assert_eq!(intervention.block_index, 1);
    assert_eq!(intervention.kind, InterventionKind::Pause);

    // The clock is frozen and the target stays at the 20 % hold.
    clock.advance_ms(5_000);
    let frozen = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(frozen.elapsed_ms, 10_000, "pause freezes the ride clock");
    assert_eq!(trainer.writes, vec![watts(100), watts(40)]);

    // A second Pause tap while paused is a no-op: no write, no second row.
    let again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Pause)
    })
    .unwrap();
    assert!(again.paused);
    assert_eq!(trainer.writes, vec![watts(100), watts(40)]);
    assert_eq!(log.interventions.len(), 1);
}

#[test]
fn a_sim_action_on_a_paused_ride_keeps_it_paused_and_frozen() {
    let (mut host, mut trainer, mut log, clock, id) = actionable_ride();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Pause)
    })
    .unwrap();
    let writes_after_pause = trainer.writes.clone();

    let after_sim = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    })
    .unwrap();
    assert_eq!(trainer.releases, 1, "one release for the SIM action");
    assert_eq!(
        trainer.writes, writes_after_pause,
        "no setpoint written by the SIM action"
    );
    assert!(after_sim.paused, "the notice never resumes a paused ride");
    assert_eq!(after_sim.written_target_w, None, "SIM enforces nothing");
    clock.advance_ms(5_000);
    let frozen = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        frozen.elapsed_ms, 10_000,
        "the clock stays frozen after the SIM action"
    );
    assert_eq!(
        log.interventions
            .iter()
            .map(|(_, intervention)| intervention.kind.clone())
            .collect::<Vec<_>>(),
        vec![
            InterventionKind::Pause,
            InterventionKind::ModeSwitch {
                to: sb_domain::ControlMode::Sim
            }
        ]
    );
}

#[test]
fn an_action_on_a_recoverable_notice_is_impossible() {
    let blocks = template(
        "test-notice-recoverable",
        vec![segment(SegmentKind::Work, "Steady", 120, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-recoverable").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // D1 at the 6 s settle boundary, then the ladder fails all six writes:
    // the notice is raised recoverable (no action slots) at 21.5 s.
    for _ in 0..6 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 185, 90);
    }
    for delay_ms in [500, 1_000, 2_000, 4_000, 8_000] {
        clock.advance_ms(delay_ms);
        trainer.fail_next = Some(PortError::Timeout(2_000));
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    assert_eq!(host.notices().len(), 1);
    let notice = host.notices()[0].clone();
    assert_eq!(notice.actionability, NoticeActionability::Recoverable);
    assert_eq!(notice.action_slots(), None);
    let writes_before = trainer.writes.clone();

    for action in [NoticeAction::Pause, NoticeAction::Sim] {
        let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.notice_action(ports, &notice.id, action)
        });
        let error = refused.expect_err("a recoverable notice offers no action");
        assert!(
            matches!(error, AppError::NoticeNotActionable(_)),
            "{action:?}: expected NoticeNotActionable, got {error:?}"
        );
        assert!(!error.is_retryable());
    }
    assert_eq!(
        trainer.writes, writes_before,
        "no action reached the trainer"
    );
    assert_eq!(trainer.releases, 0);
    assert!(log.interventions.is_empty());
    let unchanged = host.notices()[0].clone();
    assert_eq!(unchanged.state, NoticeState::Raised);
    assert_eq!(unchanged.acknowledged_at, None);

    // An unknown notice id is refused the same way as for reopen.
    let missing = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, "erg-deviation-99", NoticeAction::Sim)
    });
    assert!(matches!(missing, Err(AppError::NoticeNotFound(_))));
}

/// NTC-04, NFR-30, §9.7 — a notice offers only the actions that do something
/// in the control mode. In ERG the actionable notice carries `["pause",
/// "sim"]` and says `Choose Pause or Sim.`; once the ride is in SIM (the Sim
/// slot switched it there) the same open notice carries `["pause"]` and says
/// `Choose Pause.`, a `Sim` tap is refused as `NoticeNotActionable` and `Pause`
/// still pauses the ride.
#[test]
fn ntc_04_in_sim_the_actionable_notice_offers_pause_only_and_refuses_sim() {
    let (mut host, mut trainer, mut log, clock, id) = actionable_ride();
    let erg = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let erg_view = &erg.live.as_ref().unwrap().notices[0];
    assert_eq!(
        erg_view
            .notice
            .action_slots()
            .map(|slots| slots.iter().map(|a| a.word()).collect::<Vec<_>>()),
        Some(vec!["pause", "sim"]),
        "ERG: the two fixed slots Pause then Sim"
    );
    assert!(
        erg_view.body.ends_with("Choose Pause or Sim."),
        "{}",
        erg_view.body
    );

    // The athlete takes the Sim slot: the ride switches to SIM and the notice
    // stays open (acknowledged) until the fault clears.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    })
    .unwrap();
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    let sim = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(sim.control_mode, sb_domain::ControlMode::Sim);
    let view = &sim.live.as_ref().unwrap().notices[0];
    assert_eq!(view.notice.id, id, "same notice, not re-raised");
    assert_eq!(view.notice.actionability, NoticeActionability::Actionable);
    assert_eq!(
        view.notice.action_slots(),
        Some(sb_domain::NoticeActionSlots {
            primary: NoticeAction::Pause,
            secondary: None
        }),
        "SIM: Pause only, never a Sim slot"
    );
    assert_eq!(
        view.notice
            .action_slots()
            .map(|slots| slots.iter().map(|a| a.word()).collect::<Vec<_>>()),
        Some(vec!["pause"]),
        "the snapshot carries only the slot SIM offers"
    );
    assert!(view.body.ends_with("Choose Pause."), "{}", view.body);
    assert!(
        !view.body.contains("Sim"),
        "the body names no Sim while in SIM: {}",
        view.body
    );

    // Sim is not offered, so a tap on it is refused and changes nothing.
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Sim)
    });
    assert_eq!(
        refused.unwrap_err(),
        AppError::NoticeNotActionable(id.clone())
    );
    assert_eq!(trainer.releases, 1, "no second release command");
    assert_eq!(log.interventions.len(), 1, "no second mode-switch row");

    // Pause is still on offer in SIM and pauses the ride.
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &id, NoticeAction::Pause)
    })
    .unwrap();
    assert!(paused.paused);
}

#[test]
fn a_wrong_session_state_refuses_a_notice_action() {
    let blocks = template(
        "test-notice-idle",
        vec![segment(SegmentKind::Work, "Steady", 60, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, "erg-deviation-1", NoticeAction::Pause)
    });
    assert!(matches!(
        refused,
        Err(AppError::WrongSessionState { state: "idle", .. })
    ));
}

fn erg_slots() -> sb_domain::NoticeActionSlots {
    sb_domain::NoticeActionSlots {
        primary: sb_domain::NoticeAction::Pause,
        secondary: Some(sb_domain::NoticeAction::Sim),
    }
}
