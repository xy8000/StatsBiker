//! BE-04: the owned session host and the live read model (RC-02, LIVE-01,
//! LIVE-04, LIVE-06, LIVE-10, LIVE-12, WKT-12, WKT-21, WKT-29).
//!
//! Every test drives the public `SessionHost` API with the `sb-testkit` doubles
//! only and builds the `SessionPorts` bundle afresh for each call — nothing is
//! borrowed across calls, which is the property the shell needs to hold the
//! host in its `AppState` across Tauri commands.

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionSnapshot, SessionState,
    WorkoutLibrary,
};
use sb_domain::{
    DeviceId, DomainError, Metric, Millis, PauseEvent, RepeatGroup, Segment, SegmentKind, SourceId,
    Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate, Zone,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    })
}

fn segment(kind: SegmentKind, label: &str, duration_s: u32, target: TargetSpec) -> Segment {
    Segment {
        kind,
        label: label.to_owned(),
        duration_s,
        target,
        cadence_rpm: None,
    }
}

fn percent(kind: SegmentKind, label: &str, duration_s: u32, percent: u16) -> Segment {
    segment(
        kind,
        label,
        duration_s,
        TargetSpec::Power(Target::PercentFtp(percent)),
    )
}

fn template(id: &str, parts: Vec<TemplatePart>) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        "Live read model test",
        "Blocks for the read model.",
        false,
        None,
        parts,
    )
    .unwrap()
}

/// Warm-up 120 s at 50 %, work 60 s at 90 %, cool-down 60 s at 50 % — 240 s in
/// total, easy arithmetic on the clock.
fn three_block_template() -> WorkoutTemplate {
    template(
        "test-three-blocks",
        vec![
            TemplatePart::Segment(percent(SegmentKind::Warmup, "Warm-up", 120, 50)),
            TemplatePart::Segment(percent(SegmentKind::Work, "Work", 60, 90)),
            TemplatePart::Segment(percent(SegmentKind::Cooldown, "Cool-down", 60, 50)),
        ],
    )
}

/// A 20 s work block, a 15 s recovery (the short interval) and a 16 s work
/// block: the last one is the final interval, so its boundary is `workoutEnd`.
fn signal_template() -> WorkoutTemplate {
    template(
        "test-signals",
        vec![
            TemplatePart::Segment(percent(SegmentKind::Work, "Work 20 s", 20, 80)),
            TemplatePart::Segment(percent(SegmentKind::Recovery, "Short 15 s", 15, 60)),
            TemplatePart::Segment(percent(SegmentKind::Work, "Work 16 s", 16, 90)),
        ],
    )
}

/// One trainer reading with the metrics this tick carries.
fn tick(power: Option<u16>, cadence: Option<u8>, heart_rate: Option<u8>) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::ZERO,
        power: power.map(watts),
        cadence_rpm: cadence,
        heart_rate_bpm: heart_rate,
        speed_kmh: None,
    }
}

/// Run one host call behind a freshly borrowed `SessionPorts` bundle. The
/// bundle dies at the end of the call, so the host must carry its own state.
fn with_ports<R>(
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    call: impl FnOnce(&mut SessionPorts<'_>) -> R,
) -> R {
    let mut ports = SessionPorts::new(trainer, log, clock);
    call(&mut ports)
}

fn snapshot(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

fn live_of(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> sb_app::LiveReadout {
    snapshot(host, trainer, log, clock)
        .live
        .expect("a running ride carries the live read model")
}

fn host_with(template: WorkoutTemplate) -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template]).unwrap(),
        SessionSettings::default(),
    )
}

#[test]
fn the_host_survives_between_calls_through_fresh_ports() {
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);

    // Pure calls need no ports at all.
    assert_eq!(host.state(), SessionState::Idle);
    assert_eq!(host.list_library().slots.len(), 4, "WKT-27: four slots");
    assert_eq!(
        host.preselect_id().unwrap().as_str(),
        "starter-vo2max-30-15",
        "PLT-15: the first starter is highlighted"
    );
    assert!(host.pre_ride().is_none(), "nothing chosen yet");

    let before = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(before.state, SessionState::Idle);
    assert!(before.live.is_none(), "no live readout before GO");

    // Tap 2: choose. The selection lives in the host, not in a borrow.
    let view = host.choose("starter-sweet-spot-3x20").unwrap();
    assert_eq!(host.state(), SessionState::Selected);
    let selected = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(selected.state, SessionState::Selected);
    assert_eq!(selected.block_count, 7);
    assert!(selected.live.is_none(), "still no live readout before GO");
    assert_eq!(
        host.pre_ride().as_ref(),
        Some(&view),
        "BE-06's pre_ride_check rebuilds the view from the host"
    );

    // Tap 3: GO. A fresh ports bundle, and the ride starts inside the host.
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(running.state, SessionState::Running);
    assert_eq!(running.target_w, Some(watts(120)), "60 % of 200 W");
    assert!(running.live.is_some(), "GO returns the live read model");
    assert!(host.pre_ride().is_none(), "no pre-ride check while running");

    // Samples pumped in a later call land in the ride and the read model of
    // the call after that.
    trainer
        .samples
        .push_back(tick(Some(120), Some(90), Some(140)));
    let pumped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 8)).unwrap();
    assert_eq!(pumped, 1);
    // The borrow is over: the trainer is inspectable again.
    assert_eq!(trainer.writes, vec![watts(120)]);

    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.samples, 1);
    let readout = after.live.expect("a running ride carries the live readout");
    assert_eq!(readout.power.value, Some(watts(120)));
    assert_eq!(
        readout.power.source,
        Some(DeviceId::new("fake-kickr")),
        "the device the sample came from"
    );
    assert_eq!(readout.power.age_ms, Some(0));
    assert!(!readout.power.stale);

    // Finish in yet another call; the ride was finalised once.
    let finished = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert_eq!(finished.last_seq, 1);
    assert_eq!(log.finalised.len(), 1);
    assert_eq!(log.headers.len(), 1, "GO wrote the ride header once");
}

#[test]
fn live_metrics_carry_value_source_and_age_and_a_missing_metric_is_none_not_zero() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // A single sample with power and cadence, no heart rate.
    clock.advance_ms(1_000);
    trainer.samples.push_back(tick(Some(180), Some(88), None));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap(),
        1
    );

    clock.advance_ms(500);
    let readout = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(readout.power.value, Some(watts(180)));
    assert_eq!(readout.power.source, Some(DeviceId::new("fake-kickr")));
    assert_eq!(readout.power.age_ms, Some(500));
    assert!(!readout.power.stale);
    assert_eq!(readout.cadence.value, Some(88));
    assert_eq!(readout.cadence.age_ms, Some(500));
    assert!(!readout.cadence.stale);

    // The strap never sent a sample: value, source and age are all none and
    // the metric is not stale — the screen shows N.A., never a zero (LIVE-06).
    assert_eq!(readout.heart_rate.value, None);
    assert_eq!(readout.heart_rate.source, None);
    assert_eq!(readout.heart_rate.age_ms, None);
    assert!(!readout.heart_rate.stale);
}

#[test]
fn a_stale_source_shows_stale_while_the_other_sources_keep_updating() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // t = 1 s: all three metrics arrive.
    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(tick(Some(200), Some(90), Some(140)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();

    // t = 2 s: power and cadence keep coming, the strap is silent.
    clock.advance_ms(1_000);
    trainer.samples.push_back(tick(Some(205), Some(91), None));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    let early = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        early.heart_rate.value,
        Some(140),
        "the last heart rate is kept"
    );
    assert_eq!(early.heart_rate.age_ms, Some(1_000));
    assert!(!early.heart_rate.stale, "one second old is not stale yet");
    assert_eq!(early.power.value, Some(watts(205)));
    assert_eq!(early.power.age_ms, Some(0));

    // t = 3 s: the heart-rate sample is now two seconds old — stale at 2 000 ms
    // (LIVE-06), while power and cadence keep updating.
    clock.advance_ms(1_000);
    trainer.samples.push_back(tick(Some(210), Some(92), None));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    let stale = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(stale.heart_rate.value, Some(140));
    assert_eq!(stale.heart_rate.age_ms, Some(2_000));
    assert!(stale.heart_rate.stale, "2 000 ms old is stale");
    assert_eq!(stale.power.value, Some(watts(210)));
    assert_eq!(stale.power.age_ms, Some(0));
    assert!(!stale.power.stale, "a stale source never stops the others");
    assert_eq!(stale.cadence.value, Some(92));
    assert!(!stale.cadence.stale);

    // Time passes without a sample: the age grows and power goes stale too.
    clock.advance_ms(2_000);
    let silent = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(silent.power.age_ms, Some(2_000));
    assert!(silent.power.stale, "a dropout is visible within 2 s");
    assert_eq!(silent.heart_rate.age_ms, Some(4_000));
    assert!(silent.heart_rate.stale);

    // The strap returns: the stale flag clears automatically (LIVE-06).
    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(tick(Some(215), Some(93), Some(150)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    let recovered = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(recovered.heart_rate.value, Some(150));
    assert_eq!(recovered.heart_rate.age_ms, Some(0));
    assert!(!recovered.heart_rate.stale, "cleared when samples resume");
    assert!(!recovered.power.stale);
    assert_eq!(recovered.power.value, Some(watts(215)));

    // The interval averages cover the samples of this block, half-up: power
    // 200, 205, 210, 215 → 207.5 → 208; heart rate 140, 150 → 145; cadence
    // 90, 91, 92, 93 → 91.5 → 92.
    assert_eq!(recovered.interval_avg.power_w, Some(watts(208)));
    assert_eq!(recovered.interval_avg.heart_rate_bpm, Some(145));
    assert_eq!(recovered.interval_avg.cadence_rpm, Some(92));
}

#[test]
fn interval_averages_reset_at_the_block_start() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // Two samples in the warm-up block.
    clock.advance_ms(1_000);
    trainer.samples.push_back(tick(Some(100), Some(80), None));
    clock.advance_ms(1_000);
    trainer.samples.push_back(tick(Some(110), Some(82), None));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 8)).unwrap();

    let warmup = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(warmup.interval_avg.power_w, Some(watts(105)));
    assert_eq!(warmup.interval_avg.cadence_rpm, Some(81));
    assert_eq!(
        warmup.interval_avg.heart_rate_bpm, None,
        "no heart-rate sample in the interval is none, not zero"
    );

    // Skip to the work block: the warm-up's samples are not this interval's.
    clock.advance_ms(118_000);
    let work = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    let work_live = work.live.expect("running");
    assert_eq!(work_live.block_remaining_ms, 60_000);
    assert_eq!(work_live.interval_avg.power_w, None);
    assert_eq!(work_live.interval_avg.cadence_rpm, None);

    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(tick(Some(180), Some(90), Some(150)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(tick(Some(190), Some(92), Some(152)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();

    let after = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.interval_avg.power_w, Some(watts(185)));
    assert_eq!(after.interval_avg.heart_rate_bpm, Some(151));
    assert_eq!(after.interval_avg.cadence_rpm, Some(91));
}

#[test]
fn the_remaining_times_and_progress_are_plan_math_on_the_manual_clock() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    let live = started.live.expect("running");
    assert_eq!(live.block_remaining_ms, 120_000, "120 s warm-up ahead");
    assert_eq!(live.workout_remaining_ms, 240_000, "120 + 60 + 60 s");
    assert_eq!(live.progress_permille, 0);

    // 30 s in: 90 s of the warm-up left, 210 s of the workout, 125 per-mille.
    clock.advance_ms(30_000);
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.block_remaining_ms, 90_000);
    assert_eq!(live.workout_remaining_ms, 210_000);
    assert_eq!(live.progress_permille, 125, "30 / 240 = 125 per-mille");

    // Exactly at the warm-up boundary: the block holds at zero until it
    // advances, and the workout keeps the later blocks.
    clock.advance_ms(90_000);
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(live.workout_remaining_ms, 120_000);
    assert_eq!(live.progress_permille, 500);

    // `Next`: the work block starts now, at 120 s of ride time.
    let next = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    let live = next.live.expect("running");
    assert_eq!(live.block_remaining_ms, 60_000);
    assert_eq!(live.workout_remaining_ms, 120_000);
    assert_eq!(live.progress_permille, 500);

    clock.advance_ms(60_000);
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(live.workout_remaining_ms, 60_000, "the cool-down is left");
    assert_eq!(live.progress_permille, 750, "180 / 240 = 750");

    let cool = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    let live = cool.live.expect("running");
    assert_eq!(live.block_remaining_ms, 60_000);
    assert_eq!(live.workout_remaining_ms, 60_000);
    assert_eq!(live.progress_permille, 750);

    clock.advance_ms(60_000);
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(live.workout_remaining_ms, 0);
    assert_eq!(live.progress_permille, 1_000);
}

#[test]
fn the_plan_clock_runs_past_the_plan_end_while_remaining_time_and_progress_stay_clamped() {
    // ISSUE-332: a ride that continues past the plan end. `plan_elapsed_ms` is
    // the unclamped plan clock — the same `plan_time_of` the graph samples are
    // stamped with — so the live graph's x axis extends with the ridden time,
    // while the remaining time and the progress hold at the end of the plan.
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(started.live.as_ref().unwrap().plan_elapsed_ms, Some(0));

    // 250 s of riding: 10 s past the 240 s plan. One tick carries the ride
    // through its two block boundaries into the cool-down.
    clock.advance_ms(250_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer
        .samples
        .push_back(tick(Some(150), Some(90), Some(150)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 8)).unwrap();
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.block_remaining_ms, 0);
    assert_eq!(
        live.workout_remaining_ms, 0,
        "the remaining time holds at the plan end"
    );
    assert_eq!(
        live.progress_permille, 1_000,
        "the overview progress stays at 1000"
    );
    assert_eq!(
        live.plan_elapsed_ms,
        Some(250_000),
        "the plan clock keeps counting past the plan length"
    );
    let newest = live
        .graph
        .last()
        .expect("the pumped sample is in the graph");
    assert_eq!(newest.t_ms, 250_000);
    assert_eq!(
        newest.plan_t_ms,
        Some(250_000),
        "the sample carries the same clock, 10 s past the 240 s plan"
    );
}

#[test]
fn the_plan_clock_after_a_skip_matches_the_graph_sample_past_the_plan_end() {
    // ISSUE-332 with a manual skip: `Next` adds the skipped remainder to the
    // plan clock, so a ride that skips the warm-up and rides on passes the
    // plan end earlier — the readout's clock stays the samples' own clock.
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // Skip the 120 s warm-up 5 s in: the plan clock jumps to 120 s (+115 s).
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(
        live_of(&mut host, &mut trainer, &mut log, &clock).plan_elapsed_ms,
        Some(120_000),
        "the skip offset is part of the plan clock"
    );

    // Ride on to 130 s of ride time: plan clock 245 s, 5 s past the 240 s plan.
    clock.advance_ms(125_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(tick(Some(150), Some(90), None));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 8)).unwrap();
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(live.workout_remaining_ms, 0);
    assert_eq!(live.progress_permille, 1_000);
    assert_eq!(live.plan_elapsed_ms, Some(245_000));
    let newest = live
        .graph
        .last()
        .expect("the pumped sample is in the graph");
    assert_eq!(newest.t_ms, 130_000);
    assert_eq!(newest.plan_t_ms, Some(245_000));
}

#[test]
fn pause_freezes_the_remaining_times_and_the_lead_in_counts_down_in_the_readout() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    clock.advance_ms(10_000);
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(paused.paused);
    let live = paused.live.expect("running");
    assert_eq!(live.block_remaining_ms, 110_000);
    assert_eq!(live.workout_remaining_ms, 230_000);
    assert_eq!(live.lead_in_remaining_ms, 0, "no lead-in while paused");

    // 30 s pass: every remaining time is frozen (LIVE-12).
    clock.advance_ms(30_000);
    let frozen = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(frozen.block_remaining_ms, 110_000);
    assert_eq!(frozen.workout_remaining_ms, 230_000);
    assert_eq!(frozen.progress_permille, 42, "10 / 240 = 41.67 → 42");

    // Continue: the full target at once and the 5 s lead-in counts down.
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(resumed.in_lead_in);
    assert_eq!(
        resumed.live.as_ref().unwrap().lead_in_remaining_ms,
        5_000,
        "5 000 ms of lead-in at Continue"
    );

    clock.advance_ms(2_000);
    let lead_in = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(lead_in.lead_in_remaining_ms, 3_000);
    assert_eq!(
        lead_in.block_remaining_ms, 110_000,
        "the lead-in is not workout time"
    );

    clock.advance_ms(3_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );
    let cleared = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(cleared.lead_in_remaining_ms, 0);
    assert_eq!(cleared.block_remaining_ms, 110_000, "still the frozen time");

    clock.advance_ms(10_000);
    let running = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(running.block_remaining_ms, 100_000);
    assert_eq!(running.workout_remaining_ms, 220_000);
    assert_eq!(running.lead_in_remaining_ms, 0);
}

#[test]
fn the_target_zone_and_the_overview_follow_the_plan_and_the_scale() {
    // A 10-minute warm-up ramp 50 → 75 % and a 2-minute block at 90 %.
    let ramp = template(
        "test-ramp",
        vec![
            TemplatePart::Segment(segment(
                SegmentKind::Warmup,
                "Warm-up",
                600,
                TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(75),
                },
            )),
            TemplatePart::Segment(percent(SegmentKind::Work, "Sweet Spot", 120, 90)),
        ],
    );
    let mut host = host_with(ramp);
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-ramp").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    let live = started.live.expect("running");
    // The target zone follows the current target (a ramp's start — the watts
    // the target cell shows): 50 % of 200 W is Z1.
    assert_eq!(live.target_zone, Some(Zone::Z1));
    assert_eq!(started.target_w, Some(watts(100)));
    // The overview is the plan's profile: the ramp's mean height 625 (Z2) and
    // the 90 % block at 900 (Z3).
    assert_eq!(live.overview.len(), 2);
    assert_eq!(live.overview[0].label, "Warm-up");
    assert_eq!(live.overview[0].kind, "warmup");
    assert_eq!(live.overview[0].duration_s, 600);
    assert_eq!(live.overview[0].height_permille, 625);
    assert_eq!(live.overview[0].zone, Zone::Z2);
    assert_eq!(live.overview[1].label, "Sweet Spot");
    assert_eq!(live.overview[1].kind, "work");
    assert_eq!(live.overview[1].duration_s, 120);
    assert_eq!(live.overview[1].height_permille, 900);
    assert_eq!(live.overview[1].zone, Zone::Z3);

    // Next: the 90 % block. 90 % FTP is Z3.
    let work = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(work.live.as_ref().unwrap().target_zone, Some(Zone::Z3));
    assert_eq!(work.target_w, Some(watts(180)));

    // A scale step to 110 % moves the effective FTP to 220 W; a `% FTP` target
    // keeps its zone and the overview keeps its profile heights.
    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 10)
    })
    .unwrap();
    let live = stepped.live.expect("running");
    assert_eq!(stepped.effective_ftp, watts(220));
    assert_eq!(stepped.target_w, Some(watts(198)), "90 % of 220 W");
    assert_eq!(live.target_zone, Some(Zone::Z3), "90 % FTP is still Z3");
    assert_eq!(
        live.overview[0].height_permille, 625,
        "heights stay profile-relative"
    );
    assert_eq!(
        live.overview[1].height_permille, 900,
        "heights stay profile-relative"
    );
    assert_eq!(
        live.overview[1].target_w,
        watts(198),
        "watts follow the effective FTP"
    );
}

#[test]
fn the_tolerance_band_is_the_erg_rule_on_the_running_target_and_follows_the_scale() {
    // A 60 s block at 50 % FTP and one at 150 %: on the 200 W default they
    // resolve to 100 W (the 10 W floor) and 300 W (5 % = 15 W).
    let two_blocks = template(
        "test-tolerance",
        vec![
            TemplatePart::Segment(percent(SegmentKind::Warmup, "Easy", 60, 50)),
            TemplatePart::Segment(percent(SegmentKind::Work, "Hard", 60, 150)),
        ],
    );
    let mut host = host_with(two_blocks);
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-tolerance").unwrap();
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let live = started.live.expect("running");
    assert_eq!(started.target_w, Some(watts(100)));
    assert_eq!(
        live.tolerance_w,
        Some(watts(10)),
        "100 W target: 5 % is 5 W, so the 10 W floor wins (ERG-02)"
    );

    // Next: the 150 % block at 300 W -> 5 % = 15 W.
    let work = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert_eq!(work.target_w, Some(watts(300)));
    assert_eq!(work.live.as_ref().unwrap().tolerance_w, Some(watts(15)));

    // A scale step to 110 % moves the effective FTP to 220 W: the 150 %
    // target becomes 330 W and its band 16.5 W -> 17 W (half-up).
    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 10)
    })
    .unwrap();
    assert_eq!(stepped.target_w, Some(watts(330)));
    assert_eq!(stepped.live.as_ref().unwrap().tolerance_w, Some(watts(17)));
}

#[test]
fn the_signals_appear_once_per_interval_and_the_short_interval_gets_the_short_signal() {
    let mut host = host_with(signal_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-signals").unwrap();

    // GO opens the 20 s block: nothing due yet.
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert!(started.live.unwrap().signals.is_empty());

    // 15 s in (5 s left): still outside the 4 s countdown.
    clock.advance_ms(15_000);
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // 16 s in: the 20 s interval enters its last four seconds — one countdown.
    clock.advance_ms(1_000);
    let countdown = live_of(&mut host, &mut trainer, &mut log, &clock).signals;
    assert_eq!(countdown.len(), 1);
    assert_eq!(countdown[0].kind, sb_app::SignalKind::CountdownStart);
    assert_eq!(countdown[0].block_index, Some(0));
    assert_eq!(countdown[0].countdown_ms, Some(4_000));
    assert_eq!(countdown[0].beep_interval_ms, Some(1_000));
    // A second poll at the same clock does not replay it.
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // The boundary at 20 s, exactly once.
    clock.advance_ms(4_000);
    let boundary = live_of(&mut host, &mut trainer, &mut log, &clock).signals;
    assert_eq!(boundary.len(), 1);
    assert_eq!(boundary[0].kind, sb_app::SignalKind::IntervalBoundary);
    assert_eq!(boundary[0].block_index, Some(0));
    assert!(boundary[0].countdown_ms.is_none());
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // The 15 s interval (≤ 15 s) gets the short `bip` at its start, in the
    // snapshot that enters it — and no boundary beep for the block left behind.
    let short = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    let short_signals = short.live.unwrap().signals;
    assert_eq!(short_signals.len(), 1);
    assert_eq!(
        short_signals[0].kind,
        sb_app::SignalKind::ShortCountdownStart
    );
    assert_eq!(short_signals[0].block_index, Some(1));
    assert_eq!(short_signals[0].countdown_ms, Some(15_000));
    assert_eq!(short_signals[0].beep_interval_ms, None);
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // Its boundary after 15 s is the long interval boundary, once.
    clock.advance_ms(15_000);
    let boundary = live_of(&mut host, &mut trainer, &mut log, &clock).signals;
    assert_eq!(boundary.len(), 1);
    assert_eq!(boundary[0].kind, sb_app::SignalKind::IntervalBoundary);
    assert_eq!(boundary[0].block_index, Some(1));
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // The final 16 s interval is long: no signal at its start.
    let last = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    assert!(last.live.unwrap().signals.is_empty());

    // Its 4 s countdown, then the workout end (no block index) — each once.
    clock.advance_ms(12_000);
    let countdown = live_of(&mut host, &mut trainer, &mut log, &clock).signals;
    assert_eq!(countdown.len(), 1);
    assert_eq!(countdown[0].kind, sb_app::SignalKind::CountdownStart);
    assert_eq!(countdown[0].block_index, Some(2));

    clock.advance_ms(4_000);
    let end = live_of(&mut host, &mut trainer, &mut log, &clock).signals;
    assert_eq!(end.len(), 1);
    assert_eq!(end[0].kind, sb_app::SignalKind::WorkoutEnd);
    assert_eq!(end[0].block_index, None);
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );
}

#[test]
fn signals_stop_while_paused_and_the_short_signal_of_a_resumed_block_is_not_lost() {
    let mut host = host_with(signal_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-signals").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // 16 s in, then pause before the countdown poll: the clock freezes before
    // the threshold and prompts are suppressed (LIVE-12).
    clock.advance_ms(16_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty(),
        "paused rides raise no prompt"
    );
    clock.advance_ms(5_000);
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // Continue: still inside the lead-in, so still nothing.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports)).unwrap();
    assert!(
        live_of(&mut host, &mut trainer, &mut log, &clock)
            .signals
            .is_empty()
    );

    // The lead-in clears and the clock runs again: the countdown still fires
    // exactly once at the threshold the pause held back.
    clock.advance_ms(5_000);
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap(),
        Some(PauseEvent::LeadInComplete)
    );
    let countdown = live_of(&mut host, &mut trainer, &mut log, &clock).signals;
    assert_eq!(countdown.len(), 1);
    assert_eq!(countdown[0].kind, sb_app::SignalKind::CountdownStart);
    assert_eq!(countdown[0].block_index, Some(0));
}

#[test]
fn a_planned_ride_has_no_free_ride_fields_and_no_resistance() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert!(!live.free_ride, "a planned workout is not a free ride");
    assert_eq!(live.gear_level, None, "no gear in ERG");
    assert!(!live.overview.is_empty(), "a planned ride has an overview");
}

#[test]
fn a_planned_ride_in_sim_reports_the_gear_and_keeps_the_plan_reference() {
    let mut host = host_with(three_block_template());
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        ..Capabilities::default()
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let erg = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(
        erg.gear_level, None,
        "a planned ride in ERG carries no gear"
    );

    // ERG → SIM: the unknown watt/gear relation selects gear 2 and the read
    // model reports it as the live gear of a planned ride (#346).
    let sim = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_control_mode(ports, sb_domain::ControlMode::Sim)
    })
    .unwrap();
    assert!(!sim.enforcing);
    assert_eq!(
        sim.target_w,
        Some(watts(100)),
        "the plan target (50 % of 200 W) stays as the reference"
    );
    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    assert!(!live.free_ride, "a planned workout is not a free ride");
    assert_eq!(live.gear_level, Some(2), "the SIM gear is reported");
    assert!(
        !live.overview.is_empty(),
        "a planned ride keeps its overview"
    );
    assert!(live.block_remaining_ms > 0, "the plan clock keeps running");
}

#[test]
fn calls_in_the_wrong_state_are_refused_and_leave_no_ride_behind() {
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);

    // Idle: GO, pause, pump and finish are all wrong-state refusals.
    for error in [
        with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap_err(),
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap_err(),
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap_err(),
        with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap_err(),
    ] {
        assert!(matches!(error, AppError::WrongSessionState { .. }));
    }
    assert_eq!(host.state(), SessionState::Idle);
    assert!(trainer.writes.is_empty());
    assert!(log.headers.is_empty());

    // A refused first target keeps the selection for a retry (BE-03 shape).
    host.choose("test-three-blocks").unwrap();
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap_err();
    assert!(refused.is_retryable());
    assert_eq!(host.state(), SessionState::Selected);
    assert!(log.headers.is_empty(), "a refused GO writes no ride header");
    assert_eq!(
        host.pre_ride()
            .expect("the selection survived")
            .plan
            .total_duration_s,
        240
    );

    // The retry starts the ride; the selection is now spent.
    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(started.state, SessionState::Running);
    assert_eq!(log.headers.len(), 1);

    // While running, choosing another workout is refused.
    let error = host.choose("test-three-blocks").unwrap_err();
    assert_eq!(
        error,
        AppError::WrongSessionState {
            state: "running",
            action: "choose a workout"
        }
    );

    // Paused: the scale stepper is reachable but inert.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host
            .step_scale(ports, 1))
        .unwrap_err(),
        AppError::Domain(DomainError::RidePaused)
    );
}

#[test]
fn a_repeat_group_is_still_steppable_through_the_host() {
    let template = template(
        "test-repeat",
        vec![
            TemplatePart::Segment(percent(SegmentKind::Warmup, "Warm-up", 60, 50)),
            TemplatePart::Repeat(RepeatGroup {
                label: "Set".into(),
                repeats: 2,
                block: vec![percent(SegmentKind::Work, "Work", 120, 90)],
                between: Some(percent(SegmentKind::Recovery, "Between", 60, 50)),
            }),
            TemplatePart::Segment(percent(SegmentKind::Cooldown, "Cool-down", 60, 50)),
        ],
    );
    let mut host = host_with(template);
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);

    host.choose("test-repeat").unwrap();
    let view = host.set_repeats(3).unwrap();
    assert_eq!(view.repeat.unwrap().count, 3);
    assert_eq!(view.plan.blocks.len(), 1 + 3 + 2 + 1);
    assert_eq!(view.plan.total_duration_s, 60 + 3 * 120 + 2 * 60 + 60);
    assert_eq!(
        host.pre_ride().unwrap().plan.total_duration_s,
        view.plan.total_duration_s,
        "the rebuilt plan is what GO will execute"
    );

    let started = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    let live = started.live.expect("running");
    assert_eq!(live.overview.len(), 7);
    assert_eq!(
        live.workout_remaining_ms, 600_000,
        "60 + 3 × 120 + 2 × 60 + 60 s"
    );
    assert_eq!(live.overview[1].zone, Zone::Z3, "the 90 % work block");
}

#[test]
fn the_live_graph_samples_carry_the_plan_clock_across_a_next_skip() {
    // ISSUE-274: the core stamps every graph sample with the plan clock, so a
    // manual `Next` moves the trace together with the playhead. Before the
    // skip plan time equals ride time; the skip adds the skipped remainder.
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    clock.advance_ms(1_000);
    trainer.samples.push_back(tick(Some(100), Some(80), None));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    clock.advance_ms(500);
    trainer.samples.push_back(tick(Some(102), Some(80), None));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();

    // Next at ride 2 s skips the 118 s left of the 120 s warm-up: the work
    // block starts at plan 120 s, so every later sample is ride + 118 s.
    clock.advance_ms(500);
    let skipped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .unwrap();
    let live = skipped.live.expect("running");
    assert_eq!(
        live.graph
            .iter()
            .map(|point| (point.t_ms, point.plan_t_ms))
            .collect::<Vec<_>>(),
        vec![(1_500, Some(1_500))],
        "samples before the skip stay on the ride clock (the two 500 ms apart \
         share one 1 s update window, LIVE-02, #678)"
    );

    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(tick(Some(180), Some(90), Some(150)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    // The natural boundary of the 60 s work block at ride 62 s (plan 180 s)
    // keeps the offset: 180 000 − 62 000 = 118 000, the same 118 s as the skip.
    clock.advance_ms(59_000);
    trainer
        .samples
        .push_back(tick(Some(185), Some(90), Some(152)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    clock.advance_ms(1_000);
    trainer
        .samples
        .push_back(tick(Some(110), Some(88), Some(140)));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();

    let live = live_of(&mut host, &mut trainer, &mut log, &clock);
    let plan_times: Vec<Option<i64>> = live.graph.iter().map(|point| point.plan_t_ms).collect();
    assert_eq!(
        plan_times,
        vec![Some(1_500), Some(121_000), Some(180_000), Some(181_000)],
        "the two pre-skip samples share one 1 s window (LIVE-02, #678); plan time runs 118 s ahead of ride time after the skip, across the natural boundary"
    );
    assert_eq!(
        live.graph.last().map(|point| point.t_ms),
        Some(63_000),
        "the ride clock stays the ride clock"
    );
}

#[test]
fn live01_a_four_hz_batch_reads_the_mean_and_still_stores_every_raw_sample() {
    // Issue #678: the shell pumps every reading of one 1 s tick as a batch
    // stamped with the same ride time. The live read model reads the half-up
    // mean of that 1 s window (LIVE-01) and draws one averaged graph point
    // (LIVE-02), while the log keeps every raw sample (DATA-01).
    let mut host = host_with(three_block_template());
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    host.choose("test-three-blocks").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    clock.advance_ms(1_000);
    for (power, heart) in [(200u16, 140u8), (210, 150), (220, 140), (230, 150)] {
        trainer
            .samples
            .push_back(tick(Some(power), Some(90), Some(heart)));
    }
    let pumped = with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 4)).unwrap();
    assert_eq!(pumped, 4, "all four 4 Hz readings of the tick were pumped");

    let snap = snapshot(&mut host, &mut trainer, &mut log, &clock);
    let live = snap.live.as_ref().expect("a running ride");
    assert_eq!(
        live.power.value,
        Some(watts(215)),
        "LIVE-01: 200 + 210 + 220 + 230 W / 4 = 215 W, not the last 230 W"
    );
    assert_eq!(live.heart_rate.value, Some(145), "140 + 150 / 2");
    assert_eq!(live.cadence.value, Some(90));
    assert_eq!(
        live.graph.len(),
        1,
        "LIVE-02: one graph point for the 1 s update window"
    );
    assert_eq!(live.graph[0].t_ms, 1_000);
    assert_eq!(live.graph[0].power_w, Some(watts(215)));
    assert_eq!(live.graph[0].heart_rate_bpm, Some(145));

    assert_eq!(snap.samples, 4, "DATA-01: the log holds every raw sample");
    let stored: usize = log.samples.iter().map(|(_, samples)| samples.len()).sum();
    assert_eq!(stored, 4, "no raw sample was dropped by the averaging");
}
