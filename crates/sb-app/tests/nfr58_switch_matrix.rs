//! NFR-58 — the ERG↔SIM switch disturbs neither the record nor the clock.
//!
//! The acceptance shape of NFR-58: **10 switches per direction at random
//! points — inside a ramp, inside a steady block, while paused, while a notice
//! is open — against an uninterrupted control ride on the same plan; diff the
//! sample log, the clock and the interval boundaries; read the mode-memory
//! record back after the ride.**
//!
//! Two rides are driven with the identical script — the same plan, one 1 Hz
//! sample per wall step, the same two pause/resume windows and the same
//! scripted permanent write refusal at the block 1 → 2 boundary (which raises
//! the standing notice) — except that the switched ride takes 10 ERG → SIM and
//! 10 SIM → ERG switches at seeded pseudo-random points inside those windows.
//! Any difference between the recorded sample log, the per-step clock and the
//! interval boundaries would then be the switch's doing; there must be none.
//! The stored start mode and the mode memory are read back afterwards.

use sb_app::{SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    ControlMode, DeviceId, InterventionKind, Metric, Millis, RideHeader, RideIntervention, Sample,
    Segment, SegmentKind, SetpointState, SourceId, StartModeSource, Target, TargetSpec,
    TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

/// Wall steps (1 Hz) driven for each ride: the 300 s plan plus the two frozen
/// pause spans and a few steps past the end.
const TOTAL_STEPS: usize = 322;

/// The wall step whose tick crosses into block 2 at ride time 180 000 ms; the
/// block boundary write is refused permanently in both rides, raising the
/// notice the "while a notice is open" switches happen under.
const FAULT_STEP: usize = 189;

/// Pause window 1: paused in block 0 from wall step 30 (ride time 30 s),
/// resume at wall step 34; the 5 s lead-in clears at wall step 39.
const PAUSE_1: usize = 30;
const RESUME_1: usize = 34;

/// Pause window 2: paused in block 2 from wall step 230 (ride time 221 s),
/// resume at wall step 234.
const PAUSE_2: usize = 230;
const RESUME_2: usize = 234;

const SEED: u64 = 0x4E46_5258_3538; // "NFR58"

fn fake_trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    })
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("nfr58-plan").unwrap(),
        "NFR-58 plan",
        "Steady 60 s, ramp 120 s, steady 120 s.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Warmup,
                label: "Steady".into(),
                duration_s: 60,
                target: TargetSpec::Power(Target::PercentFtp(75)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Ramp".into(),
                duration_s: 120,
                target: TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(100),
                },
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Steady".into(),
                duration_s: 120,
                target: TargetSpec::Power(Target::PercentFtp(85)),
                cadence_rpm: None,
            }),
        ],
    )
    .unwrap()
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

/// The seeded generator of the switch points (NFR-58: "at random points").
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn pick(&mut self, upper: usize) -> usize {
        (self.next() % upper as u64) as usize
    }
}

/// One observation per wall step, the same shape in both rides.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Observation {
    elapsed_ms: i64,
    block_index: Option<usize>,
    target_w: Option<Watt>,
    paused: bool,
    in_lead_in: bool,
    control_mode: ControlMode,
    notices_open: usize,
    setpoint: SetpointState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SwitchRecord {
    step: usize,
    to: ControlMode,
    elapsed_ms: i64,
    block_index: usize,
    paused: bool,
    in_lead_in: bool,
    /// Open notices in the switched ride at the moment before the switch.
    notices_open_before: usize,
}

struct RideResult {
    observations: Vec<Observation>,
    switches: Vec<SwitchRecord>,
    samples: Vec<Sample>,
    interventions: Vec<RideIntervention>,
    header: RideHeader,
    start_mode: (ControlMode, StartModeSource),
    memory: ControlMode,
    ride_mode: ControlMode,
}

fn run_ride(schedule: &[(usize, ControlMode)]) -> RideResult {
    let mut host = SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
        SessionSettings::default(),
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    host.choose("nfr58-plan").unwrap();
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(running.control_mode, ControlMode::Erg);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |_ports| host.start_mode()),
        Some((ControlMode::Erg, StartModeSource::Carried))
    );

    let mut observations = Vec::with_capacity(TOTAL_STEPS);
    let mut switches = Vec::new();

    for step in 1..=TOTAL_STEPS {
        clock.advance_ms(1_000);
        if step == FAULT_STEP {
            trainer.fail_next = Some(PortError::Rejected {
                code: 2,
                permanent: true,
            });
        }
        if step == PAUSE_1 || step == PAUSE_2 {
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
        }
        if step == RESUME_1 || step == RESUME_2 {
            with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
        }

        // Tick: lead-in, block executor (boundary / ramp writes) and notices.
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

        // One sample per wall step: it follows the target while the fault is
        // absent and sits 80 W below it from the fault on, so the permanent
        // refusal's notice never clears by the §9.3 hysteresis (both rides get
        // the same sample; only the switches differ).
        let target = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
            .target_w
            .expect("every block has a target");
        let power = if step >= FAULT_STEP {
            Watt::saturating(target.value().saturating_sub(80))
        } else {
            target
        };
        trainer.samples.push_back(SampleTick {
            source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
            at: Millis::ZERO,
            power: Some(power),
            cadence_rpm: Some(90),
            heart_rate_bpm: None,
            speed_kmh: None,
        });
        let pumped =
            with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
        assert_eq!(pumped, 1, "one sample per wall step");

        for &(_, mode) in schedule.iter().filter(|(at_step, _)| *at_step == step) {
            let before = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
            let notices_open_before = host
                .notices()
                .iter()
                .filter(|notice| notice.is_open())
                .count();
            switches.push(SwitchRecord {
                step,
                to: mode,
                elapsed_ms: before.elapsed_ms,
                block_index: before.block_index.unwrap_or(0),
                paused: before.paused,
                in_lead_in: before.in_lead_in,
                notices_open_before,
            });
            let after = with_ports(&mut trainer, &mut log, &clock, |ports| {
                host.set_control_mode(ports, mode)
            })
            .expect("the switch is available at every point of the ride");
            assert_eq!(after.control_mode, mode);
            assert_eq!(
                after.elapsed_ms, before.elapsed_ms,
                "a switch moves no clock"
            );
            assert_eq!(
                after.block_index, before.block_index,
                "a switch moves no block"
            );
            assert_eq!(after.samples, before.samples, "a switch drops no sample");
        }

        let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
        observations.push(Observation {
            elapsed_ms: snapshot.elapsed_ms,
            block_index: snapshot.block_index,
            target_w: snapshot.target_w,
            paused: snapshot.paused,
            in_lead_in: snapshot.in_lead_in,
            control_mode: snapshot.control_mode,
            notices_open: host
                .notices()
                .iter()
                .filter(|notice| notice.is_open())
                .count(),
            setpoint: snapshot.setpoint,
        });
    }

    let ride = observations.len();
    assert_eq!(ride, TOTAL_STEPS);
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("the ride has an id");
    let header = log
        .headers
        .iter()
        .find(|header| header.ride_id == ride_id)
        .expect("the header was written at GO")
        .clone();
    let samples = log
        .samples
        .iter()
        .find(|(id, _)| *id == ride_id)
        .map(|(_, samples)| samples.clone())
        .expect("the ride has a sample log");
    let interventions = log
        .interventions
        .iter()
        .filter(|(id, _)| *id == ride_id)
        .map(|(_, row)| row.clone())
        .collect();
    RideResult {
        observations,
        switches,
        samples,
        interventions,
        header,
        start_mode: with_ports(&mut trainer, &mut log, &clock, |_ports| host.start_mode())
            .expect("the ride is running"),
        memory: host.settings().control_mode,
        ride_mode: with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
            .control_mode,
    }
}

/// Ten bands of wall steps, one switch pair (ERG → SIM, then SIM → ERG) each,
/// covering the four contexts of NFR-58: steady blocks (0 and 2), the ramp
/// (block 1), the two pause windows and the open-notice span of block 2.
const BANDS: [(usize, usize, &str); 10] = [
    (3, 20, "steady block 0"),
    (30, 33, "paused in block 0"),
    (74, 105, "inside the ramp"),
    (115, 146, "inside the ramp"),
    (197, 205, "steady block 2, notice open"),
    (208, 216, "steady block 2"),
    (219, 228, "steady block 2"),
    (230, 233, "paused in block 2, notice open"),
    (246, 280, "steady block 2"),
    (282, 317, "steady block 2"),
];

fn switch_schedule() -> Vec<(usize, ControlMode)> {
    let mut rng = Lcg::new(SEED);
    let mut schedule = Vec::with_capacity(20);
    for (lo, hi, _) in BANDS {
        let span = hi - lo;
        assert!(span >= 1, "a band needs at least two wall steps");
        // Two distinct random points in the band, return switch later than
        // the outward switch.
        let first = rng.pick(span);
        let second = first + 1 + rng.pick(span - first);
        schedule.push((lo + first, ControlMode::Sim));
        schedule.push((lo + second, ControlMode::Erg));
    }
    schedule.sort_by_key(|(step, _)| *step);
    schedule
}

fn boundaries(observations: &[Observation]) -> Vec<(i64, usize)> {
    let mut out = Vec::new();
    let mut previous: Option<usize> = None;
    for observation in observations {
        let block = observation.block_index.unwrap_or(0);
        if previous.is_some_and(|prev| prev != block) {
            out.push((observation.elapsed_ms, block));
        }
        previous = Some(block);
    }
    out
}

#[test]
fn ten_switches_per_direction_at_random_points_disturb_neither_record_nor_clock() {
    // 1. The uninterrupted control ride: same plan, same script, no switches.
    let control = run_ride(&[]);
    assert!(control.switches.is_empty());
    assert!(
        control
            .observations
            .iter()
            .all(|observation| observation.control_mode == ControlMode::Erg),
        "the control ride is never in SIM"
    );
    assert!(
        control
            .interventions
            .iter()
            .all(|row| !matches!(row.kind, InterventionKind::ModeSwitch { .. })),
        "the control ride records no switch"
    );
    // Script sanity: the fault raised the notice at the block 1 → 2 boundary
    // and it stayed open until the second resume.
    let fault = &control.observations[FAULT_STEP - 1];
    assert_eq!(fault.elapsed_ms, 180_000);
    assert_eq!(fault.block_index, Some(2));
    assert_eq!(
        fault.notices_open, 1,
        "the refused boundary write raised the notice"
    );
    assert_eq!(
        control.observations[FAULT_STEP - 2].notices_open,
        0,
        "no notice before the refused boundary write"
    );

    // 2. The switched ride: the same script plus 10 switches per direction.
    let schedule = switch_schedule();
    assert_eq!(schedule.len(), 20);
    let to_sim = schedule
        .iter()
        .filter(|(_, mode)| *mode == ControlMode::Sim)
        .count();
    let to_erg = schedule
        .iter()
        .filter(|(_, mode)| *mode == ControlMode::Erg)
        .count();
    assert_eq!((to_sim, to_erg), (10, 10), "10 switches per direction");
    let switched = run_ride(&schedule);
    assert_eq!(switched.switches.len(), 20);

    // 3. Every band really sits in its context in the control ride.
    for (lo, hi, context) in BANDS {
        for step in lo..=hi {
            let observation = &control.observations[step - 1];
            if context.contains("paused") {
                assert!(observation.paused, "step {step} is not paused ({context})");
            } else {
                assert!(
                    !observation.paused,
                    "step {step} is unexpectedly paused ({context})"
                );
            }
            match context {
                "steady block 0" | "paused in block 0" => {
                    assert_eq!(observation.block_index, Some(0))
                }
                "inside the ramp" => assert_eq!(observation.block_index, Some(1)),
                _ => assert_eq!(observation.block_index, Some(2)),
            }
            if context.contains("notice open") && step <= RESUME_2 {
                assert_eq!(
                    observation.notices_open, 1,
                    "step {step} should be under the open notice ({context})"
                );
            }
        }
    }

    // 4. Diff the sample log: every sample, same count, same values, same
    //    ride-relative timestamp and sequence number — 0 dropped samples.
    assert_eq!(control.samples.len(), TOTAL_STEPS);
    assert_eq!(switched.samples.len(), TOTAL_STEPS);
    assert_eq!(
        switched.samples, control.samples,
        "the switch drops no sample and rewrites no sample"
    );

    // 5. Diff the clock: the per-step ride time is identical — 0 ms of
    //    discontinuity across every switch.
    let control_clock: Vec<i64> = control.observations.iter().map(|o| o.elapsed_ms).collect();
    let switched_clock: Vec<i64> = switched.observations.iter().map(|o| o.elapsed_ms).collect();
    assert_eq!(
        switched_clock, control_clock,
        "the clock neither pauses nor jumps at a switch"
    );
    assert_eq!(switched_clock.last(), Some(&304_000));
    for pair in switched_clock.windows(2) {
        let delta = pair[1] - pair[0];
        assert!(
            delta == 0 || delta == 1_000,
            "the clock advances 1 Hz or stands still, got {delta}"
        );
    }

    // 6. Diff the interval boundaries: same blocks at the same ride time.
    let control_boundaries = boundaries(&control.observations);
    assert_eq!(
        control_boundaries,
        vec![(60_000, 1), (180_000, 2)],
        "script check: the plan's two boundaries"
    );
    assert_eq!(
        boundaries(&switched.observations),
        control_boundaries,
        "a switch moves no interval boundary"
    );
    let control_blocks: Vec<Option<usize>> =
        control.observations.iter().map(|o| o.block_index).collect();
    let switched_blocks: Vec<Option<usize>> = switched
        .observations
        .iter()
        .map(|o| o.block_index)
        .collect();
    assert_eq!(switched_blocks, control_blocks);

    // 7. The interventions: the pause/resume rows are identical, and the
    //    switched ride adds exactly the 20 ModeSwitch rows at the recorded
    //    ride times and block indices.
    let without_switches = |rows: &[RideIntervention]| -> Vec<(i64, u32, InterventionKind)> {
        rows.iter()
            .filter(|row| !matches!(row.kind, InterventionKind::ModeSwitch { .. }))
            .map(|row| (row.at.as_millis(), row.block_index, row.kind.clone()))
            .collect()
    };
    let pause_rows = without_switches(&control.interventions);
    assert_eq!(pause_rows.len(), 4, "two pauses, two resumes");
    assert_eq!(without_switches(&switched.interventions), pause_rows);
    let mode_rows: Vec<&RideIntervention> = switched
        .interventions
        .iter()
        .filter(|row| matches!(row.kind, InterventionKind::ModeSwitch { .. }))
        .collect();
    assert_eq!(mode_rows.len(), 20, "one ModeSwitch row per switch");
    for (row, record) in mode_rows.iter().zip(&switched.switches) {
        assert_eq!(
            row.kind,
            InterventionKind::ModeSwitch { to: record.to },
            "switch order: the row carries the mode switched to"
        );
        assert_eq!(row.at.as_millis(), record.elapsed_ms);
        assert_eq!(row.block_index as usize, record.block_index);
    }

    // 8. Context coverage: each direction was switched inside a steady block,
    //    inside the ramp, while paused and while a notice was open.
    for direction in [ControlMode::Sim, ControlMode::Erg] {
        let in_context = |matcher: &dyn Fn(&SwitchRecord, &Observation) -> bool| -> usize {
            switched
                .switches
                .iter()
                .filter(|record| record.to == direction)
                .filter(|record| matcher(record, &control.observations[record.step - 1]))
                .count()
        };
        assert!(
            in_context(
                &|_, observation| matches!(observation.block_index, Some(0) | Some(2))
                    && !observation.paused
            ) >= 1,
            "no {direction:?} switch inside a steady block"
        );
        assert!(
            in_context(&|_, observation| observation.block_index == Some(1)) >= 1,
            "no {direction:?} switch inside the ramp"
        );
        assert!(
            in_context(&|record, _| record.paused) >= 1,
            "no {direction:?} switch while paused"
        );
    }
    // The notice-open context (NFR-58): the switch under the open notice is an
    // ERG → SIM switch. Operator answer 2026-12-27: a mode switch resets the
    // setpoint fault, and with the fault cleared its notice closes — so the
    // later switches of the same band see no open notice any more.
    let notice_switches: Vec<&SwitchRecord> = switched
        .switches
        .iter()
        .filter(|record| record.notices_open_before > 0)
        .collect();
    assert!(
        notice_switches
            .iter()
            .any(|record| record.to == ControlMode::Sim),
        "no ERG → SIM switch while a notice was open"
    );
    // The notice-open switches are real: the notice was open in the switched
    // ride before the switch and the control ride confirms the script.
    assert!(!notice_switches.is_empty());
    for record in &notice_switches {
        assert_eq!(
            control.observations[record.step - 1].notices_open,
            1,
            "step {}: the control ride carries the same open notice",
            record.step
        );
    }
    // The first switch under the notice closed it: the control ride keeps the
    // notice open, the switched ride is out from under it at the next step.
    let after_notice_switch = notice_switches[0].step + 1;
    assert_eq!(
        control.observations[after_notice_switch - 1].notices_open,
        1,
        "the control ride keeps the notice open"
    );
    assert_eq!(
        switched.observations[after_notice_switch - 1].notices_open,
        0,
        "the switch reset the setpoint fault and closed its notice"
    );

    // 9. Read the mode memory back after the ride: the stored start mode and
    //    the mode memory are what the ride started in, never a switch.
    assert_eq!(control.header.start_mode, ControlMode::Erg);
    assert_eq!(control.header.start_mode_source, StartModeSource::Carried);
    assert_eq!(switched.header.start_mode, ControlMode::Erg);
    assert_eq!(
        switched.header.start_mode_source,
        StartModeSource::Carried,
        "the stored start mode is unchanged by 20 switches"
    );
    assert_eq!(
        switched.start_mode,
        (ControlMode::Erg, StartModeSource::Carried)
    );
    assert_eq!(
        switched.memory,
        ControlMode::Erg,
        "mode memory is untouched"
    );
    assert_eq!(
        switched.ride_mode,
        ControlMode::Erg,
        "the ride ends in the mode last switched to"
    );
}
