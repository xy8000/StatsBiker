//! BE-11 — notices: announcement, 8 s cooldown, standing state and automatic
//! clearing (NTC-01, NTC-03, NTC-04; §9.2, §9.5, §9.7), driven through
//! `sb-testkit` doubles and a `ManualClock`: no wall clock, no trainer, no
//! webview.
//!
//! The acceptance cases at the use-case layer:
//! * a notice is raised only when the fault reaches `advisory`/`warned` —
//!   the retry ladder is silent (§9.2) — and its 8 s announcement ends at
//!   exactly +8 000 ms with no user action, logging `cleared automatically`
//!   while the record stays standing;
//! * polling (and the client-local dialog) never pauses or extends the
//!   deadline, and a tap while the announcement is visible does not restart it;
//! * a recoverable notice escalates in place to the two fixed slots Pause
//!   then Sim without reordering anything; a notice raised not recoverable
//!   skips `escalated`;
//! * the standing notice persists across the clear and reopens as a new
//!   occurrence with its own 8 s, and is removed when the condition clears
//!   (resolved) or the ride ends;
//! * the tone flag is true only for a warm-up notice with audio enabled —
//!   false once the first interval has begun — and a `noticeTone` signal is
//!   raised only then;
//! * the `live.notices` list of the snapshot matches the notice records.

use sb_app::{
    NoticeView, SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary,
};
use sb_domain::{
    DeviceId, Fault, Millis, NoticeAction, NoticeActionability, NoticeAnnouncement, NoticeCause,
    NoticeLogEvent, NoticePhase, NoticeSeverity, NoticeState, Segment, SegmentKind, SetpointState,
    SourceId, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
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
        "Notice test",
        "Blocks for the BE-11 notice tests.",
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

fn host_with_settings(template: WorkoutTemplate, settings: SessionSettings) -> SessionHost {
    SessionHost::new(WorkoutLibrary::new([template]).unwrap(), settings)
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
        source: SourceId::new(DeviceId::new("fake-kickr"), sb_domain::Metric::Power),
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

/// Drive a 100 % FTP target to a D1 detection at the 6 s settle boundary, then
/// fail every remaining write of the §9.4 ladder at 0.5, 1, 2, 4 and 8 s.
/// After the last failure (detection + 15.5 s) the setpoint machine is
/// `advisory` and the notice is raised.
fn detect_and_exhaust_ladder(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    measured: u16,
) {
    for _ in 0..6 {
        tick_sample(host, trainer, log, clock, measured, 90);
    }
    assert_eq!(
        host.notices().len(),
        0,
        "the retrying ladder is silent (§9.2: no notice before advisory)"
    );
    for delay_ms in [500, 1_000, 2_000, 4_000, 8_000] {
        clock.advance_ms(delay_ms);
        trainer.fail_next = Some(PortError::Timeout(2_000));
        with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
    }
}

fn count_event(host: &SessionHost, event: NoticeLogEvent) -> usize {
    host.notice_log()
        .iter()
        .filter(|entry| entry.event == event)
        .count()
}

#[test]
fn the_announcement_clears_automatically_at_eight_seconds_and_the_log_says_so() {
    let blocks = template(
        "test-notice-cooldown",
        vec![segment(SegmentKind::Work, "Steady", 120, 100)], // 200 W at default FTP
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-cooldown").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    // D1 at 6 s; the ladder fails all six writes; advisory at 21.5 s raises
    // the notice then, not at the detection.
    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);
    assert_eq!(host.notices().len(), 1);
    let id = host.notices()[0].id.clone();
    let raised = host.notices()[0].clone();
    assert_eq!(raised.raised_at, Millis::from_millis(21_500));
    assert_eq!(
        raised.expires_at,
        Millis::from_millis(29_500),
        "the deadline is fixed at raise time: raised_at + 8 000 ms"
    );
    assert_eq!(raised.cause, NoticeCause::Fault(Fault::Deviation));
    assert_eq!(raised.severity, NoticeSeverity::Warning);
    assert_eq!(raised.phase, NoticePhase::Work);
    assert!(!raised.tone, "no tone once the work phase has begun");
    assert_eq!(raised.actionability, NoticeActionability::Recoverable);
    assert_eq!(
        raised.action_slots(),
        None,
        "no action slots while recoverable"
    );
    assert_eq!(raised.state, NoticeState::Raised);
    assert_eq!(raised.target_w, watts(200));
    assert_eq!(raised.measured_w, Some(watts(185)));
    assert_eq!(raised.block_index, 0);
    assert_eq!(raised.announcement, NoticeAnnouncement::Visible);
    assert!(raised.is_standing());

    // The snapshot carries the notice list one-to-one with the copy.
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = snapshot
        .live
        .clone()
        .expect("running ride carries the live model");
    assert_eq!(
        live.notices,
        host.notices()
            .iter()
            .map(NoticeView::from_notice)
            .collect::<Vec<_>>(),
        "the snapshot's notice list matches the notice record"
    );
    assert_eq!(live.notices.len(), 1);
    let view = &live.notices[0];
    assert_eq!(view.notice.id, id);
    assert!(!view.title.is_empty());
    assert!(view.body.contains("Target 200 W"), "{}", view.body);
    assert!(view.body.contains("measured 185 W"), "{}", view.body);
    assert!(view.body.contains("attempt 6"), "{}", view.body);
    assert!(
        view.body.contains("still retrying"),
        "a recoverable notice says the system is still retrying: {}",
        view.body
    );
    assert!(!view.body.contains("Pause") && !view.body.contains("Sim"));
    // No tone signal for a work-phase notice (NTC-03).
    assert!(
        live.signals
            .iter()
            .all(|signal| signal.kind != sb_app::SignalKind::NoticeTone),
        "a work-phase notice raises no noticeTone"
    );

    // A dialog is a client-local surface: the core has no call for opening or
    // dismissing it, and polling never moves the deadline. 1 ms before the
    // deadline the announcement is still visible.
    clock.advance_ms(7_999);
    assert_eq!(host.notices()[0].raised_at, raised.raised_at);
    let before = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let before_notice = &before.live.unwrap().notices[0].notice;
    assert_eq!(before_notice.raised_at, raised.raised_at);
    assert_eq!(before_notice.expires_at, raised.expires_at);
    assert_eq!(before_notice.announcement, NoticeAnnouncement::Visible);
    assert_eq!(count_event(&host, NoticeLogEvent::AnnouncementCleared), 0);

    // Exactly at +8 000 ms the announcement ends with no user action.
    clock.advance_ms(1);
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let cleared = host.notices()[0].clone();
    assert_eq!(cleared.id, id);
    assert_eq!(
        cleared.announcement,
        NoticeAnnouncement::ClearedAutomatically
    );
    assert_eq!(
        cleared.state,
        NoticeState::Raised,
        "the notice record is not dismissed with its announcement"
    );
    assert!(
        cleared.is_standing(),
        "the standing state stays after the clear"
    );
    let live = after.live.unwrap();
    assert_eq!(live.notices.len(), 1, "the standing record is still listed");
    let dto_like = &live.notices[0].notice;
    assert_eq!(dto_like.raised_at, Millis::from_millis(21_500));
    assert_eq!(dto_like.expires_at, Millis::from_millis(29_500));
    assert!(dto_like.is_standing());
    assert!(dto_like.state != NoticeState::Resolved);

    // The ride log recorded `cleared automatically` at the deadline itself.
    let entry = host
        .notice_log()
        .iter()
        .find(|entry| entry.event == NoticeLogEvent::AnnouncementCleared)
        .expect("cleared automatically in the notice log");
    assert_eq!(entry.at, Millis::from_millis(29_500));
    assert_eq!(entry.notice_id, id);
    assert_eq!(entry.event.word(), "cleared automatically");
    assert_eq!(count_event(&host, NoticeLogEvent::AnnouncementCleared), 1);

    // Later polls log nothing twice and never extend the deadline.
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(count_event(&host, NoticeLogEvent::AnnouncementCleared), 1);
    assert_eq!(host.notices()[0].raised_at, Millis::from_millis(21_500));
    assert_eq!(host.notices()[0].expires_at, Millis::from_millis(29_500));
}

#[test]
fn a_recoverable_notice_escalates_in_place_without_reordering_the_slots() {
    let blocks = template(
        "test-notice-escalate",
        vec![segment(SegmentKind::Work, "Steady", 180, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-escalate").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();

    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);
    let before = host.notices()[0].clone();
    assert_eq!(before.actionability, NoticeActionability::Recoverable);
    assert_eq!(before.action_slots(), None);

    // The next advisory retry is due 15 s after advisory (36.5 s) and fails
    // with a link loss: C2 turns false, the same notice escalates in place.
    clock.advance_ms(15_000);
    trainer.fail_next = Some(PortError::Disconnected("trainer link down".into()));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.setpoint, SetpointState::Warned);

    let after = host.notices()[0].clone();
    assert_eq!(after.id, before.id, "same notice_id");
    assert_eq!(after.phase, before.phase, "same frozen phase");
    assert_eq!(after.tone, before.tone, "same frozen tone decision");
    assert_eq!(after.raised_at, before.raised_at, "not re-raised");
    assert_eq!(
        after.expires_at, before.expires_at,
        "the deadline is not moved by escalation"
    );
    assert_eq!(after.state, NoticeState::Escalated);
    assert_eq!(after.escalated_at, Some(Millis::from_millis(36_500)));
    assert_eq!(after.actionability, NoticeActionability::Actionable);
    assert_eq!(
        after.action_slots(),
        Some(erg_slots()),
        "the two fixed slots, Pause then Sim"
    );
    assert_eq!(after.primary_action, Some(NoticeAction::Pause));
    assert_eq!(after.secondary_action, Some(NoticeAction::Sim));

    // The snapshot's DTO shape carries the action group in fixed order.
    let live = snapshot.live.clone().unwrap();
    let view = &live.notices[0];
    assert_eq!(view.notice.actionability.word(), "actionable");
    assert_eq!(
        view.notice
            .action_slots()
            .map(|slots| slots.iter().map(|a| a.word()).collect::<Vec<_>>()),
        Some(vec!["pause", "sim"])
    );
    assert!(view.body.contains("Choose Pause or Sim."), "{}", view.body);
    assert!(view.body.find("Pause") < view.body.find("Sim"));

    // A repeated evaluation logs no second escalation and changes nothing.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(count_event(&host, NoticeLogEvent::Escalated), 1);
    assert_eq!(host.notices()[0], after);
}

#[test]
fn a_permanent_fault_raises_an_actionable_notice_without_escalated() {
    let blocks = template(
        "test-notice-permanent",
        vec![
            segment(SegmentKind::Warmup, "Warm-up", 10, 50),
            segment(SegmentKind::Work, "Work", 60, 100),
        ],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-permanent").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(trainer.writes, vec![watts(100)]);

    // At the 10 s boundary the 200 W target is refused with FTMS invalid
    // parameter (code 2, permanent): warned on first observation.
    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();

    assert_eq!(host.notices().len(), 1);
    let notice = host.notices()[0].clone();
    assert_eq!(notice.cause, NoticeCause::Fault(Fault::InvalidParameter));
    assert_eq!(notice.raised_at, Millis::from_millis(10_000));
    assert_eq!(notice.expires_at, Millis::from_millis(18_000));
    assert_eq!(
        notice.phase,
        NoticePhase::Work,
        "the work segment has begun"
    );
    assert!(!notice.tone);
    assert_eq!(notice.actionability, NoticeActionability::Actionable);
    assert_eq!(notice.action_slots(), Some(erg_slots()));
    assert_eq!(
        notice.state,
        NoticeState::Raised,
        "a notice raised not recoverable skips escalated"
    );
    assert_eq!(count_event(&host, NoticeLogEvent::Escalated), 0);
    assert_eq!(host.open_fault(), Some(Fault::InvalidParameter));

    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.setpoint, SetpointState::Warned);
    assert_eq!(snapshot.written_target_w, Some(watts(100)));
    let live = snapshot.live.unwrap();
    assert_eq!(live.notices.len(), 1);
    assert_eq!(live.notices[0].title, "Target rejected by the trainer");
    assert!(live.notices[0].body.contains("Choose Pause or Sim."));
}

#[test]
fn a_standing_notice_reopens_as_a_new_occurrence_and_clears_when_the_condition_clears() {
    let blocks = template(
        "test-notice-standing",
        vec![segment(SegmentKind::Work, "Steady", 180, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-standing").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);

    let id = host.notices()[0].id.clone();
    // An unknown id is a non-retryable error, not a silent no-op.
    let missing = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reopen_notice(ports, "erg-deviation-99")
    });
    assert!(matches!(missing, Err(sb_app::AppError::NoticeNotFound(_))));

    // The announcement clears at 29.5 s; the standing state stays.
    clock.advance_ms(8_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let standing = host.notices()[0].clone();
    assert_eq!(
        standing.announcement,
        NoticeAnnouncement::ClearedAutomatically
    );
    assert!(standing.is_standing());
    assert_eq!(
        standing.state,
        NoticeState::Raised,
        "clearing the announcement does not dismiss the record"
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = snapshot.live.unwrap();
    assert_eq!(live.notices.len(), 1);
    assert!(live.notices[0].notice.is_standing());

    // Tapping the standing row reopens the announcement as a new occurrence
    // with its own 8 s (same record, same id).
    clock.advance_ms(500);
    let reopened = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reopen_notice(ports, &id)
    })
    .unwrap();
    let opened = host.notices()[0].clone();
    assert_eq!(opened.id, id);
    assert_eq!(opened.raised_at, Millis::from_millis(30_000));
    assert_eq!(opened.expires_at, Millis::from_millis(38_000));
    assert_eq!(opened.announcement, NoticeAnnouncement::Visible);
    assert_eq!(opened.occurrences, 2);
    assert!(opened.is_standing());
    let reopened_live = reopened.live.unwrap();
    assert_eq!(
        reopened_live.notices[0].notice.raised_at,
        Millis::from_millis(30_000)
    );
    assert_eq!(
        reopened_live.notices[0].notice.expires_at,
        Millis::from_millis(38_000)
    );
    let last = host.notice_log().last().unwrap();
    assert_eq!(last.at, Millis::from_millis(30_000));
    assert_eq!(last.event, NoticeLogEvent::Reopened);

    // A second tap while that announcement is visible does not restart or
    // extend its deadline (NTC-01: the deadline is fixed at raise time).
    let again = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reopen_notice(ports, &id)
    })
    .unwrap();
    assert_eq!(
        again.live.unwrap().notices[0].notice.raised_at,
        Millis::from_millis(30_000)
    );
    assert_eq!(host.notices()[0].expires_at, Millis::from_millis(38_000));
    assert_eq!(host.notices()[0].occurrences, 2);

    // The trainer follows for 5 s: inside the band, the condition clears at
    // the hysteresis boundary (36 s) and the notice resolves automatically —
    // the standing state is removed.
    for _ in 0..6 {
        tick_sample(&mut host, &mut trainer, &mut log, &clock, 200, 90);
    }
    let resolved = host.notices()[0].clone();
    assert_eq!(resolved.state, NoticeState::Resolved);
    assert!(
        !resolved.is_standing(),
        "standing removed when the condition clears"
    );
    assert_eq!(
        resolved.acknowledged_by,
        Some(sb_domain::NoticeAcknowledgedBy::System)
    );
    assert_eq!(resolved.acknowledged_at, Some(Millis::from_millis(36_000)));
    assert_eq!(count_event(&host, NoticeLogEvent::Resolved), 1);
    let resolved_entry = host
        .notice_log()
        .iter()
        .find(|entry| entry.event == NoticeLogEvent::Resolved)
        .unwrap();
    assert_eq!(resolved_entry.at, Millis::from_millis(36_000));

    // The resolution happened before the second deadline: no second
    // `cleared automatically` row is ever written for the resolved notice.
    clock.advance_ms(10_000);
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(count_event(&host, NoticeLogEvent::AnnouncementCleared), 1);
    let live = after.live.unwrap();
    assert_eq!(live.notices.len(), 1);
    assert_eq!(live.notices[0].notice.state, NoticeState::Resolved);
    assert!(!live.notices[0].notice.is_standing());
}

#[test]
fn the_ride_end_removes_the_standing_state() {
    let blocks = template(
        "test-notice-finish",
        vec![segment(SegmentKind::Work, "Steady", 120, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(blocks);
    host.choose("test-notice-finish").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);
    assert!(host.notices()[0].is_standing());

    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    assert!(host.notices().is_empty(), "no notice outlives its ride");
    assert_eq!(
        count_event(&host, NoticeLogEvent::Resolved),
        0,
        "an open notice is not resolved by the ride end (§9.2 rule 5)"
    );
    assert_eq!(count_event(&host, NoticeLogEvent::Raised), 1);
}

#[test]
fn the_tone_flag_sounds_only_for_a_warmup_notice_with_audio_enabled() {
    // Warm-up, audio on: the notice carries the tone flag and mints one
    // `noticeTone` signal linked to the notice.
    let warmup_blocks = template(
        "test-notice-tone-warmup",
        vec![
            segment(SegmentKind::Warmup, "Warm-up", 60, 100),
            segment(SegmentKind::Work, "Work", 60, 100),
        ],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(warmup_blocks.clone());
    host.choose("test-notice-tone-warmup").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);
    let notice = host.notices()[0].clone();
    assert_eq!(notice.phase, NoticePhase::Warmup);
    assert!(
        notice.tone,
        "warm-up notice with audio enabled sounds a tone"
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = snapshot.live.unwrap();
    let tones: Vec<_> = live
        .signals
        .iter()
        .filter(|signal| signal.kind == sb_app::SignalKind::NoticeTone)
        .collect();
    assert_eq!(tones.len(), 1, "one noticeTone signal for the announcement");
    assert_eq!(tones[0].notice_id.as_deref(), Some(notice.id.as_str()));
    assert_eq!(tones[0].block_index, Some(0));

    // Warm-up, audio off (the stored category): no tone flag, no signal.
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with_settings(
        warmup_blocks,
        SessionSettings::default().with_audio_notice(false),
    );
    host.choose("test-notice-tone-warmup").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);
    assert_eq!(host.notices()[0].phase, NoticePhase::Warmup);
    assert!(!host.notices()[0].tone, "audio disabled is silent");
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = snapshot.live.unwrap();
    assert!(
        live.signals
            .iter()
            .all(|signal| signal.kind != sb_app::SignalKind::NoticeTone)
    );

    // Work phase from Start (no warm-up): no tone flag, no signal, even with
    // audio enabled.
    let work_blocks = template(
        "test-notice-tone-work",
        vec![segment(SegmentKind::Work, "Work", 120, 100)],
    );
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host_with(work_blocks);
    host.choose("test-notice-tone-work").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    detect_and_exhaust_ladder(&mut host, &mut trainer, &mut log, &clock, 185);
    let notice = host.notices()[0].clone();
    assert_eq!(notice.phase, NoticePhase::Work);
    assert!(
        !notice.tone,
        "the tone flag is false after the first interval"
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = snapshot.live.unwrap();
    assert!(
        live.signals
            .iter()
            .all(|signal| signal.kind != sb_app::SignalKind::NoticeTone)
    );
    assert_eq!(host.state(), SessionState::Running);
}

fn erg_slots() -> sb_domain::NoticeActionSlots {
    sb_domain::NoticeActionSlots {
        primary: sb_domain::NoticeAction::Pause,
        secondary: Some(sb_domain::NoticeAction::Sim),
    }
}
