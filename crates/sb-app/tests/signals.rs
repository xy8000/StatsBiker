//! BE-04 / WKT-21: the signal tracker raises the countdown and boundary
//! signals exactly once per interval, with a stable id and the countdown
//! timing the UI consumes. Driven through the public `WorkoutFlow` API and
//! `sb-testkit` doubles for the flow-level acceptance test, plus direct
//! tracker cases for the edges (suppression, manual skip, notices).

use sb_app::{
    RideSignal, SessionSettings, SessionState, SignalKind, SignalTick, SignalTracker, WorkoutFlow,
    WorkoutLibrary,
};
use sb_domain::{
    Plan, Segment, SegmentKind, Target, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
    build_plan,
};
use sb_ports::Capabilities;
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn segment(kind: SegmentKind, label: &str, duration_s: u32, percent: u16) -> Segment {
    Segment {
        kind,
        label: label.to_owned(),
        duration_s,
        target: TargetSpec::Power(Target::PercentFtp(percent)),
        cadence_rpm: None,
    }
}

fn template(durations: &[(&str, SegmentKind, u32)]) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-signals").unwrap(),
        "Signal test",
        "Blocks for the interval signals.",
        false,
        None,
        durations
            .iter()
            .map(|(label, kind, duration_s)| {
                TemplatePart::Segment(segment(*kind, label, *duration_s, 80))
            })
            .collect(),
    )
    .unwrap()
}

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    })
}

fn tick(block_index: usize, duration_s: u32, remaining_ms: i64) -> SignalTick {
    SignalTick {
        block_index,
        duration_s,
        remaining_ms,
        is_last_block: false,
        suppressed: false,
    }
}

fn kinds(signals: &[RideSignal]) -> Vec<SignalKind> {
    signals.iter().map(|signal| signal.kind).collect()
}

#[test]
fn the_countdown_and_boundary_signals_appear_exactly_once_per_interval() {
    // A 20 s interval then a 15 s interval: the long interval gets the 4 s
    // countdown on entering its last four seconds, the short interval gets
    // its bip at the start; each boundary fires once.
    let mut tracker = SignalTracker::new();
    let mut signals = Vec::new();

    // First interval: 20 s, block 0, not last.
    for i in (0..=199_i64).rev() {
        signals.extend(tracker.observe(tick(0, 20, i * 100)));
    }
    // Repeated polls at the boundary must not replay either event.
    for _ in 0..5 {
        signals.extend(tracker.observe(tick(0, 20, 0)));
    }
    assert_eq!(
        kinds(&signals),
        vec![SignalKind::CountdownStart, SignalKind::IntervalBoundary],
        "one countdown and one boundary for the 20 s interval"
    );
    let countdown = &signals[0];
    assert_eq!(countdown.block_index, Some(0));
    assert_eq!(countdown.countdown_ms, Some(4_000));
    assert_eq!(countdown.beep_interval_ms, Some(1_000));
    assert_eq!(countdowns_per_block(&signals, 0), 1);
    assert_eq!(boundaries_per_block(&signals, 0), 1);

    // Second interval: 15 s (<= 15 s), its own block id.
    for i in (0..=149_i64).rev() {
        signals.extend(tracker.observe(tick(1, 15, i * 100)));
    }
    assert_eq!(
        kinds(&signals),
        vec![
            SignalKind::CountdownStart,
            SignalKind::IntervalBoundary,
            SignalKind::ShortCountdownStart,
            SignalKind::IntervalBoundary
        ],
        "the short interval gets one short signal and one boundary"
    );
    let short_signals: Vec<&RideSignal> = signals
        .iter()
        .filter(|signal| signal.block_index == Some(1))
        .collect();
    assert_eq!(short_signals.len(), 2);
    assert_eq!(short_signals[0].kind, SignalKind::ShortCountdownStart);
    assert_eq!(short_signals[0].countdown_ms, Some(15_000));
    assert_eq!(short_signals[0].beep_interval_ms, None);
    assert_eq!(short_signals[1].kind, SignalKind::IntervalBoundary);
    assert!(short_signals[1].countdown_ms.is_none());

    // Every signal has a distinct, stable id, prefixed by its kind.
    let ids: Vec<&str> = signals.iter().map(|signal| signal.id.as_str()).collect();
    let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "ids never repeat");
    for signal in &signals {
        assert!(signal.id.starts_with(signal.kind.as_str()));
    }
}

fn countdowns_per_block(signals: &[RideSignal], block: usize) -> usize {
    signals
        .iter()
        .filter(|signal| {
            signal.block_index == Some(block)
                && matches!(
                    signal.kind,
                    SignalKind::CountdownStart | SignalKind::ShortCountdownStart
                )
        })
        .count()
}

fn boundaries_per_block(signals: &[RideSignal], block: usize) -> usize {
    signals
        .iter()
        .filter(|signal| {
            signal.block_index == Some(block) && signal.kind == SignalKind::IntervalBoundary
        })
        .count()
}

#[test]
fn the_last_interval_closes_with_workout_end_once() {
    let mut tracker = SignalTracker::new();
    let mut tick = tick(0, 20, 4_000);
    tick.is_last_block = true;
    let first = tracker.observe(tick);
    assert_eq!(kinds(&first), vec![SignalKind::CountdownStart]);

    let mut boundary = tick;
    boundary.remaining_ms = 0;
    let closed = tracker.observe(boundary);
    assert_eq!(kinds(&closed), vec![SignalKind::WorkoutEnd]);
    assert_eq!(closed[0].block_index, None, "workoutEnd names no block");
    assert!(closed[0].countdown_ms.is_none());

    // Polling the finished interval again raises nothing.
    assert!(tracker.observe(boundary).is_empty());
}

#[test]
fn an_interval_of_sixteen_seconds_gets_the_long_countdown() {
    let mut tracker = SignalTracker::new();
    assert!(tracker.observe(tick(0, 16, 16_000)).is_empty());
    let start = tracker.observe(tick(0, 16, 4_000));
    assert_eq!(kinds(&start), vec![SignalKind::CountdownStart]);
    assert_eq!(start[0].countdown_ms, Some(4_000));
}

#[test]
fn a_boundary_crossed_by_the_next_block_index_is_still_raised_once() {
    // BE-04 advances the block index on the boundary tick; the previous
    // interval's boundary must be emitted before the next interval starts.
    let mut tracker = SignalTracker::new();
    let first = tracker.observe(tick(0, 20, 400));
    assert_eq!(kinds(&first), vec![SignalKind::CountdownStart]);
    // Next tick reports block 1 (the boundary was crossed) without a remaining
    // of 0 being observed on block 0.
    let transition = tracker.observe(tick(1, 20, 20_000));
    assert_eq!(kinds(&transition), vec![SignalKind::IntervalBoundary]);
    assert_eq!(transition[0].block_index, Some(0));
    // Re-observing block 1 does not repeat it.
    assert!(tracker.observe(tick(1, 20, 19_900)).is_empty());
}

#[test]
fn suppressed_ticks_raise_nothing_and_do_not_consume_the_interval() {
    let mut tracker = SignalTracker::new();
    let mut paused = tick(0, 20, 4_000);
    paused.suppressed = true;
    assert!(tracker.observe(paused).is_empty());
    // The countdown threshold was not consumed while paused: after resume it
    // still fires exactly once.
    let resumed = tracker.observe(tick(0, 20, 4_000));
    assert_eq!(kinds(&resumed), vec![SignalKind::CountdownStart]);
    assert!(tracker.observe(tick(0, 20, 3_500)).is_empty());
}

#[test]
fn a_manual_next_block_does_not_sound_the_skipped_boundary() {
    let mut tracker = SignalTracker::new();
    let first = tracker.observe(tick(0, 20, 10_000));
    assert!(first.is_empty());
    tracker.skip_block();
    let next = tracker.observe(tick(1, 20, 20_000));
    assert!(
        next.is_empty(),
        "skipping an interval sounds no boundary beep"
    );
    let countdown = tracker.observe(tick(1, 20, 4_000));
    assert_eq!(kinds(&countdown), vec![SignalKind::CountdownStart]);
}

#[test]
fn a_work_phase_notice_raises_no_tone_signal_and_a_warmup_does() {
    let mut tracker = SignalTracker::new();
    assert_eq!(
        tracker.notice_tone("notice-07", Some(1), "work", true),
        None
    );
    assert_eq!(
        tracker.notice_tone("notice-08", Some(1), "warmup", false),
        None
    );

    let warm = tracker
        .notice_tone("notice-09", Some(1), "warmup", true)
        .expect("a warm-up notice with audio raises a tone");
    assert_eq!(warm.kind, SignalKind::NoticeTone);
    assert_eq!(warm.notice_id.as_deref(), Some("notice-09"));
    assert_eq!(warm.block_index, Some(1));
    assert!(warm.id.starts_with("noticeTone"));
    // A repeated call for the same notice occurrence is consumed once.
    assert_eq!(
        tracker.notice_tone("notice-09", Some(1), "warmup", true),
        None
    );
}

#[test]
fn the_flow_emits_wkt21_signals_through_the_ride_clock() {
    // Flow-level acceptance through the public WorkoutFlow API: a 20 s block
    // followed by a 15 s block, driven by the manual clock and testkit doubles.
    // Every signal reaches the caller in the snapshot's live read model,
    // exactly once (BE-04's per-poll list).
    let workout = template(&[
        ("Work 20 s", SegmentKind::Work, 20),
        ("Short 15 s", SegmentKind::Recovery, 15),
    ]);
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut flow = WorkoutFlow::new(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::new([workout]).unwrap(),
        SessionSettings::default(),
    );
    flow.choose("test-signals").unwrap();
    flow.go().unwrap();
    assert_eq!(flow.state(), SessionState::Running);

    // The first block starts: no signal yet.
    assert!(signals_of(&mut flow).is_empty());
    // Cross into the last four seconds of the 20 s interval.
    clock.advance_ms(16_000);
    let countdown = signals_of(&mut flow);
    assert_eq!(kinds(&countdown), vec![SignalKind::CountdownStart]);
    assert_eq!(countdown[0].countdown_ms, Some(4_000));
    assert_eq!(countdown[0].beep_interval_ms, Some(1_000));
    // Re-polling does not replay it.
    assert!(signals_of(&mut flow).is_empty());

    // The boundary at 20 s, exactly once.
    clock.advance_ms(4_000);
    let boundary = signals_of(&mut flow);
    assert_eq!(kinds(&boundary), vec![SignalKind::IntervalBoundary]);
    assert_eq!(boundary[0].block_index, Some(0));
    assert!(signals_of(&mut flow).is_empty());

    // Advance to the short 15 s interval: its bip fires at the start, in the
    // snapshot `next_block` returns.
    let short = flow.next_block().unwrap().live.unwrap().signals;
    assert_eq!(kinds(&short), vec![SignalKind::ShortCountdownStart]);
    assert_eq!(short[0].block_index, Some(1));
    assert_eq!(short[0].countdown_ms, Some(15_000));
    assert!(signals_of(&mut flow).is_empty());

    // Its boundary is the workout end (final interval), once.
    clock.advance_ms(15_000);
    let end = signals_of(&mut flow);
    assert_eq!(kinds(&end), vec![SignalKind::WorkoutEnd]);
    assert_eq!(end[0].block_index, None);
    assert!(signals_of(&mut flow).is_empty());
}

/// The signals of one poll: the live read model's per-poll list.
fn signals_of(flow: &mut WorkoutFlow<'_>) -> Vec<RideSignal> {
    flow.snapshot()
        .live
        .expect("a running ride carries the live read model")
        .signals
}

#[test]
fn plan_helper_uses_the_plan_blocks_and_marks_the_last() {
    let workout = template(&[
        ("Work 30 s", SegmentKind::Work, 30),
        ("Recovery 10 s", SegmentKind::Recovery, 10),
    ]);
    let plan: Plan = build_plan(&workout, None).unwrap();
    let mut tracker = SignalTracker::new();
    let signals = sb_app::observe_plan_block(&mut tracker, &plan, 0, 4_000, false);
    assert_eq!(kinds(&signals), vec![SignalKind::CountdownStart]);
    let signals = sb_app::observe_plan_block(&mut tracker, &plan, 0, 0, false);
    assert_eq!(kinds(&signals), vec![SignalKind::IntervalBoundary]);
    let signals = sb_app::observe_plan_block(&mut tracker, &plan, 1, 10_000, false);
    assert_eq!(kinds(&signals), vec![SignalKind::ShortCountdownStart]);
    let signals = sb_app::observe_plan_block(&mut tracker, &plan, 1, 0, false);
    assert_eq!(kinds(&signals), vec![SignalKind::WorkoutEnd]);
}
