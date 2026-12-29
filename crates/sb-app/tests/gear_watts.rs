//! WKT-26 (operator decision 2026-12-23) — the SIM gears `0..=9`, the
//! ERG → SIM gear selection from the trainer's learned wattages, the
//! remembered gear across SIM → ERG → SIM and the per-ride SIM learning of
//! watts per gear.
//!
//! Pins:
//! * a free ride opens on gear 0; the gym gear setter validates `0..=9` and a
//!   refused write changes nothing;
//! * ERG → SIM without a remembered gear and without a learned map picks the
//!   fallback gear 2 and writes it through the port;
//! * with a learned map the gear with the greatest learned wattage `≤` the
//!   current ERG target wins — a nearest gear above is skipped, a tie picks
//!   the lower gear, all learned values above pick gear 0 — and the switch
//!   never raises the target;
//! * SIM → ERG → SIM restores the last chosen (or rule-selected) gear and
//!   writes it to the trainer again, never the lowest;
//! * learning happens only in SIM on a free ride, only after the 15 s
//!   settling window, only from fresh power with cadence > 0, and merges the
//!   ride mean into the trainer's model at leave/finish.

use std::time::Duration;

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, WorkoutLibrary,
};
use sb_domain::{
    ControlMode, DeviceId, DomainError, GearLevel, GearWattModel, InterventionKind, Metric, Millis,
    NoticeAction, Segment, SegmentKind, SourceId, StartModeSource, Target, TargetSpec,
    TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn gear(value: u8) -> GearLevel {
    GearLevel::new(value).unwrap()
}

fn free_ride_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
}

fn fresh_host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
}

fn with_ports<R>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    action: impl FnOnce(&mut SessionPorts<'_>) -> R,
) -> R {
    let mut ports = SessionPorts::new(trainer, log, clock);
    action(&mut ports)
}

/// Pair the fake Kickr and start a free ride; answers the paired id and the
/// running snapshot.
fn start_paired(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> (DeviceId, SessionSnapshot) {
    let paired = with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
    })
    .unwrap();
    let started = with_ports(trainer, log, clock, |ports| host.start_free_ride(ports)).unwrap();
    (paired.device, started)
}

fn tick(power: Option<u16>, cadence: Option<u8>) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::from_millis(0),
        power: power.map(watts),
        cadence_rpm: cadence,
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn push_sample(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    power: Option<u16>,
    cadence: Option<u8>,
) {
    trainer.samples.push_back(tick(power, cadence));
    let count = with_ports(trainer, log, clock, |ports| host.pump(ports, 1)).unwrap();
    assert_eq!(count, 1, "the tick is pumped");
}

fn switch_mode(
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

#[test]
fn the_free_ride_opens_on_gear_zero_and_refuses_ten_and_below_zero() {
    let mut host = fresh_host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let (_, started) = start_paired(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(started.control_mode, ControlMode::Sim);
    assert_eq!(
        started.live.as_ref().and_then(|live| live.gear_level),
        Some(0)
    );
    assert_eq!(trainer.resistance_writes, vec![gear(0)]);

    for value in 0..=9u8 {
        let snap = with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.set_gear(ports, value)
        })
        .unwrap();
        assert_eq!(
            snap.live.as_ref().and_then(|live| live.gear_level),
            Some(value),
            "gear {value} is accepted"
        );
    }
    for bad in [10u8, 255] {
        let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.set_gear(ports, bad)
        })
        .unwrap_err();
        assert!(
            matches!(err, AppError::Domain(DomainError::GearOutOfRange(v)) if u16::from(bad) == v),
            "got {err:?}"
        );
    }
    assert_eq!(
        trainer.resistance_writes.len(),
        11,
        "the baseline and ten accepted writes (0..=9) — no refused write reached the port"
    );
}

#[test]
fn erg_to_sim_without_a_learned_map_picks_gear_two_and_writes_it() {
    let mut host = fresh_host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let (_, started) = start_paired(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(started.control_mode, ControlMode::Sim);

    // SIM → ERG opens the manual ERG target at the effective FTP (200 W).
    let erg = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.target_w, Some(watts(200)));
    // The baseline gear 0 is not a choice: the return must select, not keep 0.
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "unknown watt/gear relation answers gear 2"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(0), gear(2)],
        "the ERG → SIM switch writes the selected gear"
    );
    assert_eq!(
        sim.target_w,
        Some(watts(200)),
        "the target stays as reference"
    );
    assert_eq!(trainer.releases, 2, "one release per SIM entry");
}

#[test]
fn erg_to_sim_picks_the_learned_gear_at_or_below_the_erg_target() {
    let device = DeviceId::new("fake-kickr");
    let model = GearWattModel::from_pairs([
        (gear(1), watts(150)),
        (gear(3), watts(210)),
        (gear(4), watts(260)),
    ]);
    let mut host = fresh_host().with_trainer_gear_watts(device, model);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);

    let erg = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.target_w, Some(watts(200)));
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(1),
        "200 W: gear 3 learns 210 W (> 200) so gear 1 (150 W) wins"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(0), gear(1)],
        "the selected gear is written to the trainer"
    );
    assert_eq!(
        sim.target_w,
        Some(watts(200)),
        "the switch never raises the target"
    );
}

#[test]
fn erg_to_sim_uses_the_manual_erg_target_as_its_reference() {
    let device = DeviceId::new("fake-kickr");
    let model = GearWattModel::from_pairs([
        (gear(2), watts(150)),
        (gear(4), watts(280)),
        (gear(5), watts(330)),
    ]);
    let mut host = fresh_host().with_trainer_gear_watts(device, model);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);

    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    let target = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 300)
    })
    .unwrap();
    assert_eq!(target.target_w, Some(watts(300)));
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(4),
        "300 W: gear 4 learns 280 W, gear 5 learns 330 W (> 300)"
    );
    assert_eq!(trainer.resistance_writes, vec![gear(0), gear(4)]);
    assert_eq!(sim.target_w, Some(watts(300)));
}

#[test]
fn a_tie_picks_the_lower_gear_and_all_values_above_pick_gear_zero() {
    // Tie: gears 2 and 5 both learn 200 W against the 200 W FTP → gear 2.
    let device = DeviceId::new("fake-kickr");
    let tie = GearWattModel::from_pairs([(gear(2), watts(200)), (gear(5), watts(200))]);
    let mut host = fresh_host().with_trainer_gear_watts(device.clone(), tie);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(2));

    // All learned values above the 200 W target → gear 0 (the smaller gear).
    let above = GearWattModel::from_pairs([(gear(2), watts(250)), (gear(6), watts(400))]);
    let mut host = fresh_host().with_trainer_gear_watts(device, above);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(0),
        "every learned watt is above the target → gear 0, never a higher watt"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(0), gear(0)],
        "the rule-selected gear 0 is written as the switch target"
    );
}

#[test]
fn the_remembered_gear_survives_the_round_trip_and_is_written_back() {
    let device = DeviceId::new("fake-kickr");
    // A learned map that would pick a different gear at 200 W: gear 1.
    let model = GearWattModel::from_pairs([(gear(1), watts(180))]);
    let mut host = fresh_host().with_trainer_gear_watts(device, model);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let (_, started) = start_paired(&mut host, &mut trainer, &mut log, &clock);
    let ride = started.ride_id.clone().expect("ride id");

    // The athlete chooses gear 7.
    let chosen = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 7)
    })
    .unwrap();
    assert_eq!(
        chosen.live.as_ref().and_then(|live| live.gear_level),
        Some(7)
    );

    let erg = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.live.as_ref().and_then(|live| live.gear_level), None);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(7),
        "SIM → ERG → SIM restores the chosen gear, not the learned one and not gear 0"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(0), gear(7), gear(7)],
        "the remembered gear is written back to the trainer"
    );

    // A gear chosen explicitly as 0 is a choice and stays 0 on the return.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 0)
    })
    .unwrap();
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(0),
        "an explicit choice of gear 0 is kept"
    );
    let switches: Vec<ControlMode> = log
        .interventions
        .iter()
        .filter(|(id, _)| id == &ride)
        .filter_map(|(_, row)| match row.kind {
            sb_domain::InterventionKind::ModeSwitch { to } => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(
        switches,
        vec![
            ControlMode::Erg,
            ControlMode::Sim,
            ControlMode::Erg,
            ControlMode::Sim
        ]
    );
}

#[test]
fn a_refused_gear_write_on_the_return_to_sim_leaves_the_ride_in_erg() {
    let mut host = fresh_host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);

    trainer.fail_next_resistance = Some(PortError::Rejected {
        code: 4,
        permanent: true,
    });
    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, ControlMode::Sim)
    })
    .unwrap_err();
    assert!(matches!(err, AppError::Port(_)), "got {err:?}");
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        after.control_mode,
        ControlMode::Erg,
        "a refused gear write keeps the mode, like a refused release"
    );
    assert_eq!(after.live.as_ref().and_then(|live| live.gear_level), None);
}

#[test]
fn sim_power_is_learned_per_gear_after_the_settling_window() {
    let device = DeviceId::new("fake-kickr");
    let mut host = fresh_host().with_trainer_gear_watts(device.clone(), GearWattModel::new());
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);

    // Choose gear 3 at t = 0: the settling window starts now.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 3)
    })
    .unwrap();

    // t = 5 s: inside the settling window → ignored.
    clock.advance_ms(5_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(200),
        Some(90),
    );

    // t = 16 s: settled → 240 W counts.
    clock.advance_ms(11_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(240),
        Some(90),
    );

    // Zero cadence and zero power do not count.
    clock.advance_ms(1_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(300),
        Some(0),
    );
    clock.advance_ms(1_000);
    push_sample(&mut host, &mut trainer, &mut log, &clock, Some(0), Some(90));

    // t = 18 s: 260 W counts → mean (240 + 260) / 2 = 250 W.
    clock.advance_ms(1_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(260),
        Some(90),
    );

    // Pausing holds the learning until resume: the pump in pause is ignored.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    clock.advance_ms(2_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(400),
        Some(90),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();

    // Leaving SIM for ERG flushes the learned ride mean into the model.
    assert!(host.trainer_gear_watts().is_empty());
    let erg = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.control_mode, ControlMode::Erg);
    assert_eq!(
        host.trainer_gear_watts().watts(gear(3)),
        Some(watts(250)),
        "the ride mean of gear 3 is learned"
    );
    let updates = host.take_gear_watt_updates();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].device_id, device);
    assert_eq!(updates[0].model.watts(gear(3)), Some(watts(250)));
    assert_eq!(
        host.trainer_gear_watts_device(),
        Some(&DeviceId::new("fake-kickr"))
    );
}

#[test]
fn the_settling_window_restarts_on_a_gear_change_and_the_gear_teacher_merges() {
    let device = DeviceId::new("fake-kickr");
    let old = GearWattModel::from_pairs([(gear(2), watts(160))]);
    let mut host = fresh_host().with_trainer_gear_watts(device, old);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 2)
    })
    .unwrap();
    // t = 16 s: a settled 200 W sample counts for gear 2.
    clock.advance_ms(16_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(200),
        Some(90),
    );

    // A gear change at t = 16 s restarts the window: t = 17 s is ignored.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 4)
    })
    .unwrap();
    clock.advance_ms(1_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(500),
        Some(90),
    );

    // Finish flushes: gear 2 merges 160 → round(0.8·160 + 0.2·200) = 168 W;
    // gear 4 has no settled sample and stays unlearned.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(host.trainer_gear_watts().watts(gear(2)), Some(watts(168)));
    assert_eq!(host.trainer_gear_watts().watts(gear(4)), None);
    let updates = host.take_gear_watt_updates();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].model.watts(gear(2)), Some(watts(168)));
    assert!(
        host.take_gear_watt_updates().is_empty(),
        "updates drain once"
    );
}

#[test]
fn erg_samples_and_record_only_rides_do_not_learn() {
    let device = DeviceId::new("fake-kickr");
    let mut host = fresh_host().with_trainer_gear_watts(device, GearWattModel::new());
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);

    // ERG: power samples are never SIM gear samples.
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    clock.advance_ms(16_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(220),
        Some(90),
    );
    clock.advance_ms(1_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(220),
        Some(90),
    );
    assert!(host.trainer_gear_watts().is_empty());
    assert!(host.take_gear_watt_updates().is_empty());

    // Back to SIM: the gear is selected, then settled samples learn it.
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(2));
    clock.advance_ms(16_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(180),
        Some(90),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(host.trainer_gear_watts().watts(gear(2)), Some(watts(180)));
    let updates = host.take_gear_watt_updates();
    assert_eq!(updates.len(), 1);

    // A record-only ride (no device) never learns: no resolved power source.
    let mut no_device = fresh_host().with_no_device();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| {
        no_device.start_free_ride(ports)
    })
    .unwrap();
    assert_eq!(started.control_mode, ControlMode::Sim);
    clock.advance_ms(16_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| no_device
            .pump(ports, 1))
        .unwrap(),
        0,
        "record-only has no device to poll"
    );
    assert!(no_device.take_gear_watt_updates().is_empty());
    assert!(started.header_free_ride());
}

/// A tiny extension so the record-only assertion reads as intent without
/// reaching into the DTO.
trait FreeRideFlag {
    fn header_free_ride(&self) -> bool;
}

impl FreeRideFlag for SessionSnapshot {
    fn header_free_ride(&self) -> bool {
        self.workout_id.is_none() && self.plan.is_none()
    }
}

#[test]
fn a_trainer_without_the_resistance_target_shows_the_gear_but_writes_nothing_on_the_switch() {
    let mut host = fresh_host();
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: false,
        power: true,
        cadence: true,
        missing: sb_ports::MissingCharacteristics::TARGET_RESISTANCE,
        ..Capabilities::default()
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);

    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "the gear is still determined and displayed"
    );
    assert!(
        trainer.resistance_writes.is_empty(),
        "no gear is written without the resistance target capability"
    );
    assert_eq!(trainer.releases, 2);
}

#[test]
fn the_sim_notice_action_on_a_free_ride_releases_and_writes_the_selected_gear() {
    let mut host = fresh_host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    start_paired(&mut host, &mut trainer, &mut log, &clock);
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);

    // A permanent target refusal raises the actionable notice with the fixed
    // Pause / Sim slots.
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    let warned = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_free_target(ports, 320)
    })
    .unwrap();
    assert!(!warned.enforcing);
    let notice = host.notices()[0].clone();
    assert_eq!(notice.action_slots(), Some(erg_slots()));

    // Sim on the notice is the free ride's release + selected gear write.
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &notice.id, NoticeAction::Sim)
    })
    .unwrap();
    assert_eq!(after.control_mode, ControlMode::Sim);
    assert_eq!(
        after.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "unknown watt/gear relation answers gear 2"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(0), gear(2)],
        "the notice-driven switch writes the selected gear"
    );
    assert_eq!(trainer.releases, 2, "one release for the switch");
    assert_eq!(
        after.target_w,
        Some(watts(320)),
        "target stays as reference"
    );
    assert_eq!(
        host.notices()[0].state,
        sb_domain::NoticeState::Acknowledged
    );
}

#[test]
fn the_start_free_ride_source_is_an_override_not_a_workout_start() {
    let mut host = fresh_host();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let (_, started) = start_paired(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        host.start_mode(),
        Some((ControlMode::Sim, StartModeSource::Override))
    );
    assert!(started.live.as_ref().is_some_and(|live| live.free_ride));
}

// ---- planned rides in SIM (WKT-26, #346) ----------------------------------

fn steady_template(id: &str, percent: u16) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        "Gear Steady",
        "One ten-minute steady block.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Steady".into(),
            duration_s: 600,
            target: TargetSpec::Power(Target::PercentFtp(percent)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn ramp_template(id: &str, from: u16, to: u16) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        "Gear Ramp",
        "One ten-minute ramp.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Ramp".into(),
            duration_s: 600,
            target: TargetSpec::Ramp {
                from: Target::PercentFtp(from),
                to: Target::PercentFtp(to),
            },
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

fn planned_host(template: WorkoutTemplate) -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template]).unwrap(),
        SessionSettings::default(),
    )
}

/// Start a planned ride on the fake Kickr (paired, controllable, no gear
/// model yet) in `mode` (default `ERG`).
fn start_planned(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    mode: Option<ControlMode>,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_secs(3))
    })
    .unwrap();
    with_ports(trainer, log, clock, |ports| host.go_with_mode(ports, mode)).unwrap()
}

#[test]
fn a_planned_ride_erg_to_sim_selects_and_writes_the_gear_at_the_momentary_target() {
    let device = DeviceId::new("fake-kickr");
    let model = GearWattModel::from_pairs([
        (gear(1), watts(120)),
        (gear(3), watts(170)),
        (gear(5), watts(220)),
    ]);
    // FTP 200: a 50 → 100 % ramp runs 100 W → 200 W, 150 W at 5 minutes.
    let mut host = planned_host(ramp_template("test-gear-ramp", 50, 100))
        .with_trainer_gear_watts(device, model);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-ramp").unwrap();
    let started = start_planned(&mut host, &mut trainer, &mut log, &clock, None);
    let ride = started.ride_id.clone().unwrap();
    assert_eq!(started.control_mode, ControlMode::Erg);
    assert_eq!(started.target_w, Some(watts(100)));
    assert_eq!(
        started.live.as_ref().and_then(|live| live.gear_level),
        None,
        "a planned ride in ERG carries no gear"
    );
    assert!(trainer.resistance_writes.is_empty());

    // At t = 5 min the momentary target is 150 W: gear 1 (120 W) is the
    // greatest learned wattage at or below it — never above.
    clock.advance_ms(300_000);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(1),
        "the gear follows the momentary plan target, not the FTP"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(1)],
        "the ERG → SIM switch writes the selected gear"
    );
    assert_eq!(
        sim.target_w,
        Some(watts(150)),
        "the plan target stays as the reference in SIM"
    );
    assert!(!sim.enforcing);
    let switches: Vec<ControlMode> = log
        .interventions
        .iter()
        .filter(|(id, _)| id == &ride)
        .filter_map(|(_, row)| match row.kind {
            InterventionKind::ModeSwitch { to } => Some(to),
            _ => None,
        })
        .collect();
    assert_eq!(switches, vec![ControlMode::Sim]);

    // Roundtrip: ERG writes the plan target again, the remembered gear is
    // written back on the return to SIM.
    let erg = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(erg.written_target_w, Some(watts(150)));
    assert_eq!(erg.live.as_ref().and_then(|live| live.gear_level), None);
    let sim_again = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim_again.live.as_ref().and_then(|live| live.gear_level),
        Some(1)
    );
    assert_eq!(trainer.resistance_writes, vec![gear(1), gear(1)]);

    // The athlete's stepper choice is remembered across the round trip too.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 6)
    })
    .unwrap();
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    let remembered = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        remembered.live.as_ref().and_then(|live| live.gear_level),
        Some(6),
        "the athlete's gear is written back, not the rule gear"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(1), gear(1), gear(6), gear(6)]
    );
}

#[test]
fn a_planned_ride_selects_the_gear_from_the_ramp_position_and_falls_back_to_gear_two() {
    let device = DeviceId::new("fake-kickr");
    let model = GearWattModel::from_pairs([
        (gear(1), watts(100)),
        (gear(2), watts(130)),
        (gear(4), watts(180)),
    ]);

    // Switch at t = 0: the ramp is at its 40 % start = 80 W, below every
    // learned wattage → gear 0.
    let mut host = planned_host(ramp_template("test-gear-ramp-pos", 40, 100))
        .with_trainer_gear_watts(device.clone(), model.clone());
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-ramp-pos").unwrap();
    start_planned(&mut host, &mut trainer, &mut log, &clock, None);
    let at_start = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        at_start.live.as_ref().and_then(|live| live.gear_level),
        Some(0),
        "80 W is below every learned gear wattage → gear 0"
    );

    // Switch at t = 5 min: the ramp is at 140 W → gear 2 (130 W).
    let mut host = planned_host(ramp_template("test-gear-ramp-mid", 40, 100))
        .with_trainer_gear_watts(device.clone(), model);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-ramp-mid").unwrap();
    start_planned(&mut host, &mut trainer, &mut log, &clock, None);
    clock.advance_ms(300_000);
    let mid = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        mid.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "140 W at the ramp's midpoint → gear 2"
    );
    assert_eq!(mid.target_w, Some(watts(140)));
    assert_eq!(trainer.resistance_writes, vec![gear(2)]);

    // An unknown watt/gear relation on a planned ride answers gear 2.
    let mut host = planned_host(steady_template("test-gear-unknown", 80));
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-unknown").unwrap();
    start_planned(&mut host, &mut trainer, &mut log, &clock, None);
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "unknown watt/gear relation answers gear 2"
    );
    assert_eq!(trainer.resistance_writes, vec![gear(2)]);
}

#[test]
fn a_planned_ride_started_in_sim_selects_the_start_gear_and_writes_it() {
    let device = DeviceId::new("fake-kickr");
    let model = GearWattModel::from_pairs([(gear(1), watts(150)), (gear(3), watts(210))]);
    // The first block's target is the reference: 80 % of FTP 200 = 160 W.
    let mut host = planned_host(steady_template("test-gear-sim-start", 80))
        .with_trainer_gear_watts(device, model);
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-sim-start").unwrap();
    let started = start_planned(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(ControlMode::Sim),
    );
    assert_eq!(started.control_mode, ControlMode::Sim);
    assert_eq!(
        started.live.as_ref().and_then(|live| live.gear_level),
        Some(1),
        "160 W: gear 1 (150 W) is the greatest learned wattage at or below it"
    );
    assert_eq!(
        trainer.resistance_writes,
        vec![gear(1)],
        "the SIM start releases and writes the start gear"
    );
    assert_eq!(trainer.releases, 1);
    assert!(!started.enforcing);
    assert_eq!(started.target_w, Some(watts(160)));
    assert!(log.headers[0].start_mode == ControlMode::Sim);

    // Record-only (DEV-05 no device): the same gear rule selects and shows
    // the gear, nothing is written.
    let model = GearWattModel::from_pairs([(gear(1), watts(150)), (gear(3), watts(210))]);
    let mut host = planned_host(steady_template("test-gear-sim-record", 80))
        .with_trainer_gear_watts(DeviceId::new("fake-kickr"), model)
        .with_no_device();
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-sim-record").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.go_with_mode(ports, Some(ControlMode::Sim))
    })
    .unwrap();
    assert_eq!(
        started.live.as_ref().and_then(|live| live.gear_level),
        Some(1),
        "the start gear is shown on a record-only ride too"
    );
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(trainer.releases, 0);
    assert!(trainer.writes.is_empty());
}

#[test]
fn a_planned_ride_learns_its_gear_watts_and_flushes_on_the_switch_and_the_finish() {
    let device = DeviceId::new("fake-kickr");
    let mut host = planned_host(steady_template("test-gear-learn", 80))
        .with_trainer_gear_watts(device.clone(), GearWattModel::new());
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-learn").unwrap();
    start_planned(&mut host, &mut trainer, &mut log, &clock, None);

    // ERG: samples never count as SIM gear samples.
    clock.advance_ms(16_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(220),
        Some(90),
    );
    assert!(host.trainer_gear_watts().is_empty());

    // SIM (unknown map → gear 2), settled after 15 s: 180 W counts for gear 2.
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.live.as_ref().and_then(|live| live.gear_level), Some(2));
    // Inside the settling window the sample is ignored.
    clock.advance_ms(5_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(400),
        Some(90),
    );
    clock.advance_ms(11_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(180),
        Some(90),
    );
    assert!(host.trainer_gear_watts().is_empty(), "learned at the flush");
    // Leaving SIM for ERG merges the ride mean into the model.
    switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Erg);
    assert_eq!(host.trainer_gear_watts().watts(gear(2)), Some(watts(180)));
    let updates = host.take_gear_watt_updates();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].device_id, device);
    assert_eq!(updates[0].model.watts(gear(2)), Some(watts(180)));

    // Finish on a planned ride started in SIM flushes as well.
    let mut host = planned_host(steady_template("test-gear-finish", 80))
        .with_trainer_gear_watts(device.clone(), GearWattModel::new());
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-finish").unwrap();
    let started = start_planned(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(ControlMode::Sim),
    );
    assert_eq!(
        started.live.as_ref().and_then(|live| live.gear_level),
        Some(2)
    );
    clock.advance_ms(16_000);
    push_sample(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(200),
        Some(90),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(host.trainer_gear_watts().watts(gear(2)), Some(watts(200)));
    assert_eq!(host.take_gear_watt_updates().len(), 1);
}

#[test]
fn a_lost_trainer_link_on_the_switch_to_sim_still_commits_and_shows_the_gear() {
    let mut host = planned_host(steady_template("test-gear-link-lost", 80));
    let mut trainer = free_ride_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-link-lost").unwrap();
    start_planned(&mut host, &mut trainer, &mut log, &clock, None);

    // The link is gone when the gear write runs (DEV-07 lost link): there is
    // nothing to write to, so the switch still commits, the gear is selected
    // and shown, and the ride records it like a record-only switch.
    trainer.fail_next_resistance = Some(PortError::Disconnected("sim: not connected".into()));
    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(sim.control_mode, ControlMode::Sim);
    assert!(!sim.enforcing);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "the selected gear is shown even though the gone link takes no write"
    );
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(trainer.releases, 1);
}

#[test]
fn a_planned_ride_without_the_resistance_target_shows_the_gear_and_refuses_the_setter() {
    let capabilities = Capabilities {
        control: true,
        simulation: true,
        resistance: false,
        power: true,
        cadence: true,
        missing: sb_ports::MissingCharacteristics::TARGET_RESISTANCE,
        ..Capabilities::default()
    };
    let mut host = planned_host(steady_template("test-gear-no-cap", 80))
        .with_trainer_capabilities(&capabilities);
    let mut trainer = FakeTrainer::new(capabilities);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-no-cap").unwrap();
    start_planned(&mut host, &mut trainer, &mut log, &clock, None);

    let sim = switch_mode(&mut host, &mut trainer, &mut log, &clock, ControlMode::Sim);
    assert_eq!(
        sim.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "the gear is determined and displayed without the capability"
    );
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(trainer.releases, 1);

    let err = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 3)
    })
    .unwrap_err();
    assert_eq!(
        err,
        AppError::Port(PortError::Unsupported(
            sb_ports::MissingCharacteristic::TargetResistance.reason()
        )),
        "with a control channel the setter names the missing resistance target"
    );
    assert!(trainer.resistance_writes.is_empty());
}

#[test]
fn a_planned_ride_on_a_read_only_trainer_shows_the_gear_and_accepts_steps_without_a_write() {
    let capabilities = Capabilities {
        control: false,
        simulation: false,
        resistance: false,
        power: true,
        cadence: true,
        missing: sb_ports::MissingCharacteristics::CONTROL_POINT,
        ..Capabilities::default()
    };
    let mut host = planned_host(steady_template("test-gear-readonly", 80))
        .with_trainer_capabilities(&capabilities);
    let mut trainer = FakeTrainer::read_only();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("test-gear-readonly").unwrap();
    start_planned(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(ControlMode::Sim),
    );
    let before = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(
        before.live.as_ref().and_then(|live| live.gear_level),
        Some(2),
        "the gear baseline is shown on a read-only trainer"
    );
    assert!(trainer.resistance_writes.is_empty());
    assert_eq!(trainer.releases, 0);

    // The athlete's step is accepted and shown, nothing is written.
    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_gear(ports, 5)
    })
    .unwrap();
    assert_eq!(
        stepped.live.as_ref().and_then(|live| live.gear_level),
        Some(5)
    );
    assert!(trainer.resistance_writes.is_empty());
    assert!(trainer.writes.is_empty());
}

fn erg_slots() -> sb_domain::NoticeActionSlots {
    sb_domain::NoticeActionSlots {
        primary: sb_domain::NoticeAction::Pause,
        secondary: Some(sb_domain::NoticeAction::Sim),
    }
}
