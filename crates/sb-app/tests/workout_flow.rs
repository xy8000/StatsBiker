//! Three-tap use cases at the application layer (PLT-15, NFR-31, WKT-19,
//! LIVE-12): list the library, choose/plan, start, pause/resume and the scale
//! stepper — all behind the ports through `sb-testkit` doubles.

use sb_app::{
    AppError, PreRideView, SessionSettings, SessionSnapshot, SessionState, WorkoutFlow,
    WorkoutLibrary, nearest_slot,
};
use sb_domain::{
    ControlMode, DomainError, PauseEvent, RepeatGroup, Segment, SegmentKind, StartModeSource,
    Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate, ZONE_MODEL, build_plan,
};
use sb_ports::{Capabilities, PortError};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        resistance: true,
        power: true,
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

/// One work block at 100 % FTP, 10 min: easy arithmetic for pause/scale tests.
fn simple_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-steady").unwrap(),
        "Test Steady",
        "One ten-minute block at 100 % FTP.",
        false,
        None,
        vec![TemplatePart::Segment(segment(
            SegmentKind::Work,
            "10 min at 100 %",
            600,
            100,
        ))],
    )
    .unwrap()
}

/// Warm-up 5 min at 50 %, three blocks of 2 min at 80 % with 1 min between,
/// cool-down 5 min at 50 %: a small adjustable custom workout.
fn interval_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-intervals").unwrap(),
        "Test Intervals",
        "Three two-minute blocks at 80 %.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 300, 50)),
            TemplatePart::Repeat(RepeatGroup {
                label: "Set".into(),
                repeats: 3,
                block: vec![segment(SegmentKind::Work, "Work", 120, 80)],
                between: Some(segment(SegmentKind::Recovery, "Between", 60, 50)),
            }),
            TemplatePart::Segment(segment(SegmentKind::Cooldown, "Cool-down", 300, 50)),
        ],
    )
    .unwrap()
}

fn library_with(template: WorkoutTemplate) -> WorkoutLibrary {
    WorkoutLibrary::new([template]).unwrap()
}

fn flow<'a>(
    trainer: &'a mut FakeTrainer,
    log: &'a mut InMemoryLog,
    clock: &'a ManualClock,
    library: WorkoutLibrary,
    settings: SessionSettings,
) -> WorkoutFlow<'a> {
    WorkoutFlow::new(trainer, log, clock, library, settings)
}

#[test]
fn library_lists_five_starter_sessions_in_slot_order() {
    let library = WorkoutLibrary::starter();
    let listing = library.list();

    assert!(listing.your_workouts.is_empty());
    assert_eq!(
        listing
            .slots
            .iter()
            .map(|slot| slot.slot_minutes)
            .collect::<Vec<_>>(),
        vec![30, 60, 90, 120],
        "WKT-27: the four slots in order"
    );
    // WKT-24/§8.12: five sessions; the 60-minute slot carries two (Norwegian
    // 4 × 4 first, by file name, then Over-Under 3 × 12). The row shows the
    // session's real duration, not the slot (WKT-20).
    let expected: [(&[(&str, u32)], u16); 4] = [
        (&[("VO₂max 30/15", 1800)], 30),
        (
            &[("Norwegian 4 × 4", 2280), ("Over-Under 3 × 12", 3600)],
            60,
        ),
        (&[("Sweet Spot 3 × 20", 5400)], 90),
        (&[("The Long Ride", 7200)], 120),
    ];
    for (slot, (rows, slot_minutes)) in listing.slots.iter().zip(expected) {
        assert_eq!(slot.slot_minutes, slot_minutes);
        assert_eq!(slot.workouts.len(), rows.len(), "slot {slot_minutes}");
        for (row, (name, duration)) in slot.workouts.iter().zip(rows) {
            assert_eq!(row.name, *name);
            assert_eq!(row.duration_s, *duration);
            assert!(row.starter);
            assert_eq!(row.slot_minutes, Some(slot.slot_minutes));
        }
    }

    // The 30/15 session has 3 adjustable sets; the Long Ride has no repeat group.
    let vo2 = &listing.slots[0].workouts[0];
    assert_eq!(vo2.repeat.unwrap().count, 3);
    assert_eq!(vo2.repeat.unwrap().min, 1);
    assert_eq!(vo2.repeat.unwrap().max, 99);
    assert!(listing.slots[3].workouts[0].repeat.is_none());
}

#[test]
fn user_workouts_sit_above_the_slots_and_empty_slots_stay_visible() {
    let library = WorkoutLibrary::new([simple_template()]).unwrap();
    let listing = library.list();
    assert_eq!(listing.your_workouts.len(), 1);
    assert_eq!(listing.your_workouts[0].id.as_str(), "test-steady");
    assert_eq!(listing.slots.len(), 4);
    assert!(listing.slots.iter().all(|slot| slot.workouts.is_empty()));

    let with_user = WorkoutLibrary::starter()
        .with_template(simple_template())
        .unwrap();
    let listing = with_user.list();
    assert_eq!(listing.your_workouts.len(), 1);
    assert_eq!(listing.your_workouts[0].duration_s, 600);
    assert_eq!(
        listing
            .slots
            .iter()
            .map(|slot| slot.workouts.len())
            .collect::<Vec<_>>(),
        vec![1, 2, 1, 1]
    );

    // Closest-slot fallback for a starter whose duration is not a slot; ties
    // go to the shorter slot and the row keeps its real duration.
    assert_eq!(nearest_slot(40 * 60), 30);
    assert_eq!(nearest_slot(45 * 60), 30);
    assert_eq!(nearest_slot(50 * 60), 60);
    assert_eq!(nearest_slot(2 * 3600), 120);
}

#[test]
fn three_tap_moves_idle_to_selected_to_running_and_writes_the_first_target() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::starter(),
        SessionSettings::default(),
    );

    assert_eq!(flow.state(), SessionState::Idle);
    assert_eq!(flow.snapshot().state.as_str(), "idle");
    assert_eq!(
        flow.preselect_id().unwrap().as_str(),
        "starter-vo2max-30-15",
        "PLT-15 fallback: the first template is highlighted"
    );

    // An unknown id is refused without leaving Idle.
    assert_eq!(
        flow.choose("does-not-exist").unwrap_err(),
        AppError::WorkoutNotFound("does-not-exist".into())
    );
    assert_eq!(flow.state(), SessionState::Idle);

    // Tap 2: choose the 90-minute Sweet Spot session.
    let view: PreRideView = flow.choose("starter-sweet-spot-3x20").unwrap();
    assert_eq!(flow.state(), SessionState::Selected);
    assert_eq!(view.plan.total_duration_s, 5_400);
    assert_eq!(view.plan.blocks.len(), 7);
    assert_eq!(view.plan.repeat_count, Some(3));
    assert_eq!(view.repeat.unwrap().count, 3);
    assert_eq!(view.ftp, watts(200));
    assert_eq!(view.start_scale_percent, 100);
    assert_eq!(view.effective_ftp, watts(200));
    assert_eq!(view.scale_min_percent, 50);
    assert_eq!(view.scale_max_percent, 200);
    // The FTP stepper's bounds travel with the check too (WKT-16).
    assert_eq!(view.ftp_min_w, 150);
    assert_eq!(view.ftp_max_w, 400);
    // Warm-up ramp 60→72 % of 200 W averages 132 W over 900 s; three 20-min
    // blocks at 180 W; two 5-min gaps at 120 W; 5 min down at 100 W = 869 kJ.
    assert_eq!(view.total_work_kj, 869);
    assert_eq!(view.plan.blocks[0].label, "Warm-up");
    assert_eq!(view.plan.blocks[1].label, "20 min at 90 %");
    assert_eq!(view.plan.blocks[1].duration_s, 1_200);

    // Tap 3: GO enters Running and writes the first block target.
    let snapshot: SessionSnapshot = flow.go().unwrap();
    assert_eq!(snapshot.state, SessionState::Running);
    assert_eq!(snapshot.state.as_str(), "running");
    assert_eq!(snapshot.ride_id.unwrap().as_str(), "ride-1766000000000");
    assert_eq!(snapshot.target_w, Some(watts(120)), "60 % of 200 W");
    assert_eq!(snapshot.written_target_w, Some(watts(120)));
    assert_eq!(snapshot.block_index, Some(0));
    assert_eq!(snapshot.block_count, 7);
    assert_eq!(snapshot.effective_ftp, watts(200));
    assert!(snapshot.enforcing);

    // The state machine refuses going backwards or restarting mid-ride.
    assert_eq!(
        flow.choose("starter-the-long-ride").unwrap_err(),
        AppError::WrongSessionState {
            state: "running",
            action: "choose a workout"
        }
    );
    assert_eq!(
        flow.go().unwrap_err(),
        AppError::WrongSessionState {
            state: "running",
            action: "start the workout"
        }
    );
    drop(flow);
    assert_eq!(trainer.writes, vec![watts(120)]);
    assert_eq!(log.headers.len(), 1, "GO opens the ride record once");
    let header = &log.headers[0];
    assert_eq!(header.ride_id.as_str(), "ride-1766000000000");
    assert_eq!(header.started_at_epoch_ms, 1_766_000_000_000);
    assert_eq!(header.base_ftp_w, watts(200));
    assert_eq!(header.start_scale_n, 0);
    assert_eq!(header.step_count, 0);
    assert_eq!(header.effective_ftp_w, watts(200));
    assert_eq!(header.zone_model, ZONE_MODEL);
    assert_eq!(
        header.max_hr_bpm, None,
        "Q19: no default max HR in the header"
    );
    assert_eq!(header.max_hr_source, None, "no max HR, no source");
    assert_eq!(header.start_mode, ControlMode::Erg);
    assert_eq!(header.start_mode_source, StartModeSource::Carried);
}

/// ANA-12 / BE-39: the ride header written at Start copies the athlete's
/// stored max HR and its source; with no max HR stored both stay null.
#[test]
fn go_copies_the_stored_max_hr_and_source_into_the_ride_header() {
    let mut ride_trainer = trainer();
    let mut ride_log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let settings =
        SessionSettings::default().with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()));
    let mut ride_flow = flow(
        &mut ride_trainer,
        &mut ride_log,
        &clock,
        WorkoutLibrary::starter(),
        settings,
    );
    ride_flow.choose("starter-sweet-spot-3x20").unwrap();
    ride_flow.go().unwrap();
    drop(ride_flow);

    let header = &ride_log.headers[0];
    assert_eq!(header.max_hr_bpm, Some(185));
    assert_eq!(
        header.max_hr_source,
        Some(sb_domain::MaxHrSource::Measured),
        "the header carries the source beside the value"
    );

    // With no max HR in the settings the header stores nulls.
    let mut plain_trainer = trainer();
    let mut plain_log = InMemoryLog::default();
    let mut plain_flow = flow(
        &mut plain_trainer,
        &mut plain_log,
        &clock,
        WorkoutLibrary::starter(),
        SessionSettings::default(),
    );
    plain_flow.choose("starter-sweet-spot-3x20").unwrap();
    plain_flow.go().unwrap();
    drop(plain_flow);
    let header = &plain_log.headers[0];
    assert_eq!(header.max_hr_bpm, None);
    assert_eq!(header.max_hr_source, None);
}

#[test]
fn go_records_the_start_settings_in_the_ride_header() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let settings = SessionSettings::new(watts(250)).with_control_mode(ControlMode::Sim);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::starter(),
        settings,
    );
    flow.choose("starter-sweet-spot-3x20").unwrap();
    flow.go().unwrap();
    drop(flow);

    let header = &log.headers[0];
    assert_eq!(header.base_ftp_w, watts(250), "WKT-16 base FTP");
    assert_eq!(
        header.start_scale_n, 0,
        "WKT-19: every new ride starts at 100 % (n0 = 0)"
    );
    assert_eq!(header.step_count, 0, "no in-ride steps before GO");
    assert_eq!(
        header.effective_ftp_w,
        watts(250),
        "the base FTP at the 100 % start scale"
    );
    assert_eq!(header.zone_model, ZONE_MODEL, "DATA-13 zone model");
    assert_eq!(header.start_mode, ControlMode::Sim, "WKT-17 start mode");
    assert_eq!(header.start_mode_source, StartModeSource::Carried);
}

#[test]
fn go_with_mode_records_a_pre_start_override_as_the_start_mode() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    // The carried mode is ERG; the athlete overrides it to SIM on the
    // pre-ride check (WKT-17).
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::starter(),
        SessionSettings::default(),
    );
    flow.choose("starter-sweet-spot-3x20").unwrap();
    let running = flow.go_with_mode(Some(ControlMode::Sim)).unwrap();
    assert_eq!(running.state, SessionState::Running);
    drop(flow);

    let header = &log.headers[0];
    assert_eq!(header.start_mode, ControlMode::Sim, "WKT-17 start mode");
    assert_eq!(
        header.start_mode_source,
        StartModeSource::Override,
        "WKT-17 start-mode source"
    );
}

#[test]
fn go_with_mode_equal_to_the_carried_mode_is_not_an_override() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::starter(),
        SessionSettings::default(),
    );
    flow.choose("starter-sweet-spot-3x20").unwrap();
    flow.go_with_mode(Some(ControlMode::Erg)).unwrap();
    drop(flow);

    let header = &log.headers[0];
    assert_eq!(header.start_mode, ControlMode::Erg);
    assert_eq!(
        header.start_mode_source,
        StartModeSource::Carried,
        "the carried mode requested back is still carried"
    );
}

#[test]
fn a_refused_first_target_writes_no_ride_header() {
    let mut trainer = trainer();
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::new([interval_template()]).unwrap(),
        SessionSettings::default(),
    );
    flow.choose("test-intervals").unwrap();
    assert!(flow.go().is_err());
    drop(flow);
    assert!(
        log.headers.is_empty(),
        "a refused first target starts no ride and leaves no header"
    );
}

#[test]
fn a_refused_first_target_keeps_the_selection_and_can_be_retried() {
    let mut trainer = trainer();
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::new([interval_template()]).unwrap(),
        SessionSettings::default(),
    );
    flow.choose("test-intervals").unwrap();

    let error = flow.go().unwrap_err();
    assert!(error.is_retryable(), "a timeout is transient (ERG-01)");
    assert_eq!(flow.state(), SessionState::Selected);
    assert_eq!(flow.snapshot().state, SessionState::Selected);

    // The ports came back with the selection: GO works on the retry.
    let snapshot = flow.go().unwrap();
    assert_eq!(snapshot.state, SessionState::Running);
    drop(flow);
    assert_eq!(trainer.writes, vec![watts(100)]);
    assert_eq!(
        log.headers.len(),
        1,
        "the retry opened the ride record once"
    );
}

#[test]
fn repeat_stepper_rebuilds_the_plan_and_honours_the_bounds() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::new([interval_template(), simple_template()]).unwrap(),
        SessionSettings::default(),
    );

    assert!(matches!(
        flow.set_repeats(5).unwrap_err(),
        AppError::WrongSessionState { state: "idle", .. }
    ));

    flow.choose("test-intervals").unwrap();
    let five = flow.set_repeats(5).unwrap();
    assert_eq!(five.repeat.unwrap().count, 5);
    assert_eq!(five.plan.blocks.len(), 1 + 5 + 4 + 1);
    assert_eq!(five.plan.total_duration_s, 300 + 5 * 120 + 4 * 60 + 300);
    let snapshot = flow.snapshot();
    assert_eq!(snapshot.block_count, five.plan.blocks.len());
    assert_eq!(snapshot.plan.unwrap().repeat_count, Some(5));

    for bad in [0_u16, 100] {
        assert_eq!(
            flow.set_repeats(bad).unwrap_err(),
            AppError::Domain(DomainError::RepeatCountOutOfRange(bad))
        );
    }
    assert_eq!(flow.snapshot().plan.unwrap().repeat_count, Some(5));

    flow.choose("test-steady").unwrap();
    assert_eq!(
        flow.set_repeats(2).unwrap_err(),
        AppError::Domain(DomainError::NoRepeatGroup)
    );
    assert!(flow.snapshot().repeat.is_none());

    // The default plan of the custom template matches the builder.
    let built = build_plan(&interval_template(), None).unwrap();
    assert_eq!(built.total_duration_s, 300 + 3 * 120 + 2 * 60 + 300);
}

#[test]
fn start_is_always_at_100_percent_and_steps_change_future_targets_only() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let settings = SessionSettings::new(watts(200));
    assert_eq!(settings.start_scale_percent(), 100);
    assert_eq!(settings.effective_ftp(), watts(200));

    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::starter(),
        settings,
    );
    let view = flow.choose("starter-sweet-spot-3x20").unwrap();
    assert_eq!(view.start_scale_percent, 100);
    assert_eq!(view.effective_ftp, watts(200));

    let started = flow.go().unwrap();
    // 60 % of 200 W = 120 W.
    assert_eq!(started.written_target_w, Some(watts(120)));
    assert_eq!(started.scale_percent, 100);
    assert_eq!(started.start_scale_percent, 100);

    // Step up ten percent: effective FTP 220 W, the running block follows now.
    let stepped = flow.step_scale(10).unwrap();
    assert_eq!(stepped.scale_percent, 110);
    assert_eq!(stepped.effective_ftp, watts(220));
    assert_eq!(stepped.start_scale_percent, 100, "d never writes n0 back");
    assert_eq!(stepped.target_w, Some(watts(132)), "60 % of 220 W");
    assert_eq!(stepped.written_target_w, Some(watts(132)));

    // The next block (90 % work) resolves against the same new scale.
    let next = flow.next_block().unwrap();
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(watts(198)), "90 % of 220 W");
    assert_eq!(next.written_target_w, Some(watts(198)));

    // Stepping back below 100 % changes future targets, not the start scale.
    let back = flow.step_scale(-15).unwrap();
    assert_eq!(back.scale_percent, 95);
    assert_eq!(back.effective_ftp, watts(190));
    assert_eq!(back.start_scale_percent, 100);
    assert_eq!(back.written_target_w, Some(watts(171)), "90 % of 190 W");
    let next = flow.next_block().unwrap();
    assert_eq!(next.written_target_w, Some(watts(114)), "60 % of 190 W");
    assert_eq!(flow.settings().start_scale_percent(), 100);
    drop(flow);
    assert_eq!(
        trainer.writes,
        vec![watts(120), watts(132), watts(198), watts(171), watts(114)]
    );
}

#[test]
fn the_scale_stepper_clamps_at_fifty_and_two_hundred_percent() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        library_with(simple_template()),
        SessionSettings::default(),
    );
    flow.choose("test-steady").unwrap();
    flow.go().unwrap();

    let high = flow.step_scale(500).unwrap();
    assert_eq!(high.scale_percent, 200);
    assert_eq!(high.effective_ftp, watts(400));
    assert_eq!(high.written_target_w, Some(watts(400)));
    assert!(!high.can_scale_up);
    assert!(high.can_scale_down);
    let unchanged = flow.step_scale(1).unwrap();
    assert_eq!(unchanged.scale_percent, 200);
    assert_eq!(unchanged.written_target_w, Some(watts(400)));

    let low = flow.step_scale(-500).unwrap();
    assert_eq!(low.scale_percent, 50);
    assert_eq!(low.effective_ftp, watts(100));
    assert_eq!(low.written_target_w, Some(watts(100)));
    assert!(!low.can_scale_down);
    assert!(low.can_scale_up);
    let unchanged = flow.step_scale(-1).unwrap();
    assert_eq!(unchanged.scale_percent, 50);
    assert_eq!(unchanged.written_target_w, Some(watts(100)));
    drop(flow);
    assert_eq!(
        trainer.writes,
        vec![watts(200), watts(400), watts(100)],
        "a disabled step writes nothing"
    );
}

#[test]
fn pause_and_resume_follow_live_12_including_the_frozen_lead_in() {
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        library_with(simple_template()),
        SessionSettings::default(),
    );
    flow.choose("test-steady").unwrap();
    assert_eq!(
        flow.lead_in_remaining_ms(),
        None,
        "no lead-in before the ride starts"
    );
    flow.go().unwrap();

    clock.advance_ms(10_000);
    let paused = flow.pause().unwrap();
    assert!(paused.paused);
    assert_eq!(paused.written_target_w, Some(watts(40)), "20 % of 200 W");
    assert_eq!(paused.target_w, Some(watts(200)));
    assert_eq!(paused.elapsed_ms, 10_000);

    // The scale stepper is reachable but inert while paused.
    assert_eq!(
        flow.step_scale(1).unwrap_err(),
        AppError::Domain(DomainError::RidePaused)
    );
    assert_eq!(flow.snapshot().scale_percent, 100);
    assert!(!flow.snapshot().can_scale_up);

    // Pause freezes the workout clock.
    clock.advance_ms(30_000);
    assert_eq!(flow.snapshot().elapsed_ms, 10_000);

    // Continue restores the full target immediately and starts the 5 s lead-in.
    assert_eq!(flow.lead_in_remaining_ms(), None, "no lead-in while paused");
    let resumed = flow.resume().unwrap();
    assert!(!resumed.paused);
    assert!(resumed.in_lead_in);
    assert_eq!(resumed.written_target_w, Some(watts(200)));
    assert_eq!(resumed.elapsed_ms, 10_000);
    assert_eq!(
        flow.lead_in_remaining_ms(),
        Some(5_000),
        "the tick loop reads the same remaining as the snapshot"
    );

    // The lead-in is not workout time: the clock stays frozen until 5 000 ms.
    clock.advance_ms(4_000);
    assert_eq!(flow.tick().unwrap(), None);
    assert_eq!(flow.snapshot().elapsed_ms, 10_000);
    assert_eq!(flow.lead_in_remaining_ms(), Some(1_000));
    clock.advance_ms(1_000);
    assert_eq!(flow.tick().unwrap(), Some(PauseEvent::LeadInComplete));
    assert_eq!(flow.snapshot().elapsed_ms, 10_000);
    assert_eq!(
        flow.lead_in_remaining_ms(),
        None,
        "cleared by the tick: nothing left to shorten the shell's wait for"
    );
    clock.advance_ms(1_000);
    assert_eq!(flow.snapshot().elapsed_ms, 11_000);
    assert!(!flow.snapshot().in_lead_in);
    drop(flow);
    assert_eq!(trainer.writes, vec![watts(200), watts(40), watts(200)]);
}

#[test]
fn next_block_is_forward_only_and_finish_keeps_the_resistance() {
    let mut trainer = trainer().with_samples(2);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut flow = flow(
        &mut trainer,
        &mut log,
        &clock,
        WorkoutLibrary::new([interval_template()]).unwrap(),
        SessionSettings::default(),
    );
    assert!(matches!(
        flow.next_block().unwrap_err(),
        AppError::WrongSessionState { state: "idle", .. }
    ));
    flow.choose("test-intervals").unwrap();
    flow.go().unwrap();
    assert_eq!(flow.current_block().unwrap().label, "Warm-up");

    let next = flow.next_block().unwrap();
    assert_eq!(next.block_index, Some(1));
    assert_eq!(next.target_w, Some(watts(160)), "80 % of 200 W");
    assert_eq!(next.written_target_w, Some(watts(160)));
    assert_eq!(flow.current_block().unwrap().label, "Work");

    // Pause makes Next inert as well.
    flow.pause().unwrap();
    assert_eq!(
        flow.next_block().unwrap_err(),
        AppError::Domain(DomainError::RidePaused)
    );
    flow.resume().unwrap();
    flow.tick().unwrap();
    clock.advance_ms(5_000);
    flow.tick().unwrap();

    assert_eq!(flow.pump(10).unwrap(), 2);
    assert_eq!(flow.snapshot().samples, 2);
    let first = flow.finish().unwrap();
    assert_eq!(first.last_seq, 2);
    assert_eq!(flow.finish().unwrap(), first, "DATA-02: finalised once");
    drop(flow);
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(160), watts(32), watts(160)]
    );
    assert_eq!(trainer.releases, 0, "WKT-22: no release at the end");
}
