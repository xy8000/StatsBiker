//! BE-26 + operator rule 2026-12-27 — a confirmed FTP edit is persisted the
//! moment it is confirmed and acts on a **running** ride at once: the running
//! target is re-priced against the new effective FTP and goes out through the
//! setpoint ladder (WKT-16, NFR-33). Driven through `sb-testkit` doubles and a
//! `ManualClock`: no wall clock, no trainer, no webview.
//!
//! The acceptance cases:
//! * a confirmed edit mid-interval re-prices the running block's target at
//!   once and writes it to the trainer through the setpoint ladder;
//! * `n = n0 + d` carries over to the new base, so a scale step after the
//!   confirmation resolves on the new base;
//! * before `GO` the selection is re-priced at once (effective FTP, total work
//!   kJ) and the ride that starts afterwards records the new base in its header;
//! * `Next` starts the next block on the scale in force and a refused `Next`
//!   changes nothing;
//! * pause keeps the 20 % hold on the trainer and resume restores the repriced
//!   target; the lead-in stays on the repriced target;
//! * SIM shows the repriced reference at once with no write;
//! * a free ride follows the new base at once.

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::{
    ControlMode, PauseEvent, Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt,
    WorkoutId, WorkoutTemplate,
};
use sb_ports::Capabilities;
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
        "FTP boundary test",
        "Blocks for the BE-26 FTP-boundary tests.",
        false,
        None,
        segments.into_iter().map(TemplatePart::Segment).collect(),
    )
    .unwrap()
}

/// Three 10 s steady blocks at the 200 W default FTP: 50 % (100 W), 100 %
/// (200 W), 75 % (150 W). Re-based on 250 W they resolve to 125, 250 and 188 W.
fn three_block_template() -> WorkoutTemplate {
    template(
        "test-ftp-boundary",
        vec![
            segment("Warm-up", 10, 50),
            segment("Work", 10, 100),
            segment("Cool-down", 10, 75),
        ],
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

fn host_with(template: WorkoutTemplate, settings: SessionSettings) -> SessionHost {
    SessionHost::new(WorkoutLibrary::new([template]).unwrap(), settings)
}

/// Start the three-block plan at the manual clock's origin: block 0 writes its
/// 100 W once.
fn started(trainer: &mut FakeTrainer, log: &mut InMemoryLog, clock: &ManualClock) -> SessionHost {
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-ftp-boundary").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).unwrap();
    host
}

fn tick(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    ms: u64,
) {
    clock.advance_ms(ms);
    with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
}

fn snapshot(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> sb_app::SessionSnapshot {
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

#[test]
fn a_mid_interval_ftp_edit_reprices_the_running_target_immediately() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);
    assert_eq!(trainer.writes, vec![watts(100)], "GO writes block 0 once");

    // Half-way through block 0 (50 % of the 200 W base) the athlete confirms
    // a new base FTP of 250 W: the running target is re-priced at once and
    // goes out through the setpoint ladder (operator rule 2026-12-27).
    clock.advance_ms(5_000);
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .expect("a confirmed FTP edit is accepted mid-interval");
    assert_eq!(edited.state, SessionState::Running);
    assert_eq!(edited.block_index, Some(0), "still the running block");
    assert_eq!(
        edited.target_w,
        Some(watts(125)),
        "50 % of 250 W — the running block is re-priced at once"
    );
    assert_eq!(
        edited.written_target_w,
        Some(watts(125)),
        "the repriced target went through the setpoint ladder"
    );
    assert_eq!(edited.ftp, watts(250), "the new base is in force at once");
    assert_eq!(edited.effective_ftp, watts(250));
    assert_eq!(edited.scale_percent, 100);
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125)],
        "exactly one write for the repriced running target"
    );

    // Inside the block the edit stays in force: ticks write nothing more and
    // the target does not move again.
    tick(&mut host, &mut trainer, &mut log, &clock, 1_000);
    let inside = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(inside.block_index, Some(0));
    assert_eq!(inside.target_w, Some(watts(125)));
    assert_eq!(inside.ftp, watts(250));
    assert_eq!(trainer.writes, vec![watts(100), watts(125)]);

    // The boundary at exactly 10 s resolves block 1 (100 % FTP) on the new
    // base: 100 % of 250 W = 250 W, written once, at the boundary tick.
    tick(&mut host, &mut trainer, &mut log, &clock, 4_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.target_w, Some(watts(250)));
    assert_eq!(boundary.written_target_w, Some(watts(250)));
    assert_eq!(boundary.ftp, watts(250));
    assert_eq!(boundary.effective_ftp, watts(250));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125), watts(250)],
        "exactly one write for the boundary, on the new base"
    );

    // Block 2 (75 % FTP) keeps resolving on the new base: 75 % of 250 W = 188 W.
    tick(&mut host, &mut trainer, &mut log, &clock, 10_000);
    let cool_down = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(cool_down.block_index, Some(2));
    assert_eq!(cool_down.target_w, Some(watts(188)));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125), watts(250), watts(188)]
    );

    // The ride's own record carries the FTP it started with (DATA-13): the
    // header is immutable and is not rewritten by the mid-ride edit.
    assert_eq!(
        log.headers.first().map(|header| header.base_ftp_w),
        Some(watts(200))
    );
    assert_eq!(
        log.headers.first().map(|header| header.effective_ftp_w),
        Some(watts(200))
    );
}

#[test]
fn a_confirmation_back_to_the_base_in_force_reprices_back_immediately() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);

    clock.advance_ms(4_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    // Confirm 250 W, then confirm the 200 W the ride was running on again:
    // the running target moves back at once.
    let back = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(200))
    })
    .unwrap();
    assert_eq!(back.ftp, watts(200));
    assert_eq!(back.target_w, Some(watts(100)));
    assert_eq!(back.written_target_w, Some(watts(100)));
    assert_eq!(trainer.writes, vec![watts(100), watts(125), watts(100)]);

    tick(&mut host, &mut trainer, &mut log, &clock, 6_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.target_w, Some(watts(200)));
    assert_eq!(boundary.ftp, watts(200));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125), watts(100), watts(200)]
    );
}

#[test]
fn a_scale_step_after_the_confirmation_resolves_on_the_new_base_and_n_carries_over() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);

    // Mid-interval: the FTP edit is confirmed and *then* the athlete steps the
    // scale by +10 % (§8.9: the step changes the current block's target; the
    // two never fight over one target).
    clock.advance_ms(4_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    let stepped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.step_scale(ports, 10)
    })
    .expect("the scale steps on the new base");
    assert_eq!(stepped.scale_percent, 110);
    assert_eq!(stepped.ftp, watts(250));
    assert_eq!(stepped.effective_ftp, watts(275), "250 W at 110 %");
    assert_eq!(
        stepped.target_w,
        Some(watts(138)),
        "50 % of 275 W = 137.5 W, rounded half-up"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125), watts(138)],
        "the edit and the step each rewrite the running target once"
    );

    // At the boundary `n = n0 + d = 10` carries over to the new base: the
    // 100 % block is 250 W at 110 % = 275 W.
    tick(&mut host, &mut trainer, &mut log, &clock, 6_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.ftp, watts(250));
    assert_eq!(boundary.scale_percent, 110, "n carries over");
    assert_eq!(boundary.effective_ftp, watts(275));
    assert_eq!(boundary.target_w, Some(watts(275)));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125), watts(138), watts(275)]
    );
}

#[test]
fn a_confirmed_edit_before_go_reprices_the_selection_and_the_header_carries_the_new_base() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-ftp-boundary").unwrap();
    let before = host.pre_ride().expect("the selection is priced");
    assert_eq!(before.ftp, watts(200));
    assert_eq!(before.effective_ftp, watts(200));
    let work_before = before.total_work_kj;

    // Confirming the edit re-prices the selection at once: effective FTP and
    // the estimates recomputed after confirmation use the new value (WKT-16,
    // WKT-09; Q18 = a: there is no load figure).
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    assert_eq!(edited.state, SessionState::Selected);
    assert_eq!(edited.ftp, watts(250));
    assert_eq!(edited.effective_ftp, watts(250));
    assert_eq!(edited.target_w, Some(watts(125)), "50 % of 250 W");
    let after = host.pre_ride().expect("the selection is still priced");
    assert_eq!(after.ftp, watts(250));
    assert_eq!(after.effective_ftp, watts(250));
    assert!(
        after.total_work_kj > work_before,
        "the work estimate follows the new base"
    );
    assert_eq!(after.total_work_kj, edited.total_work_kj.unwrap_or(0));
    assert_eq!(trainer.writes, Vec::new(), "no ride, no setpoint");

    // The ride started after the edit writes its first target and records the
    // new base FTP in its header.
    let running = with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).unwrap();
    assert_eq!(running.state, SessionState::Running);
    assert_eq!(running.target_w, Some(watts(125)));
    assert_eq!(running.ftp, watts(250));
    assert_eq!(trainer.writes, vec![watts(125)]);
    let header = log
        .headers
        .first()
        .expect("the ride header is written at GO");
    assert_eq!(header.base_ftp_w, watts(250));
    assert_eq!(header.effective_ftp_w, watts(250));
}

#[test]
fn a_selected_edit_rebases_on_the_always_100_percent_start_scale() {
    // Every new ride starts at 100 % (operator rule 2026-12-20): an edit to
    // 300 W re-prices the selection at that base (300 W at 100 % = 300 W).
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = host_with(three_block_template(), SessionSettings::new(watts(250)));
    host.choose("test-ftp-boundary").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(300))
    })
    .unwrap();
    let view = host.pre_ride().expect("the selection is priced");
    assert_eq!(view.ftp, watts(300));
    assert_eq!(view.start_scale_percent, 100);
    assert_eq!(view.effective_ftp, watts(300));
}

#[test]
fn a_manual_next_starts_the_next_block_on_the_scale_in_force() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);

    // Mid-block 0 the edit is confirmed (the running target is re-priced at
    // once); `Next` starts block 1 now on the scale in force.
    clock.advance_ms(3_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    let skipped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect("Next starts the next block");
    assert_eq!(skipped.block_index, Some(1));
    assert_eq!(skipped.target_w, Some(watts(250)), "100 % of 250 W");
    assert_eq!(skipped.written_target_w, Some(watts(250)));
    assert_eq!(skipped.ftp, watts(250));
    assert_eq!(trainer.writes, vec![watts(100), watts(125), watts(250)]);

    // A second edit mid-block 1 re-prices block 1 at once, and `Next` to the
    // last block resolves 75 % on the new base.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(300))
    })
    .unwrap();
    let skipped = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect("Next to the last block");
    assert_eq!(skipped.block_index, Some(2));
    assert_eq!(skipped.target_w, Some(watts(225)), "75 % of 300 W");
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(125), watts(250), watts(300), watts(225)]
    );

    // A refused `Next` (on the last block) moves nothing: the 280 W confirmed
    // mid-block 2 already re-priced block 2 to 75 % of 280 W = 210 W.
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(280))
    })
    .unwrap();
    assert_eq!(edited.target_w, Some(watts(210)));
    assert_eq!(edited.written_target_w, Some(watts(210)));
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect_err("there is no block after the last one");
    assert!(matches!(refused, sb_app::AppError::NoNextBlock));
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.block_index, Some(2));
    assert_eq!(after.target_w, Some(watts(210)));
    assert_eq!(after.ftp, watts(280));
    assert_eq!(
        trainer.writes,
        vec![
            watts(100),
            watts(125),
            watts(250),
            watts(300),
            watts(225),
            watts(210)
        ]
    );
}

#[test]
fn a_paused_ride_keeps_the_hold_and_resumes_the_repriced_target() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);

    // Pause at 8 s: the 20 % hold of the 100 W target (20 W).
    clock.advance_ms(8_000);
    let paused = with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports))
        .expect("pause writes the 20 % hold");
    assert_eq!(paused.written_target_w, Some(watts(20)));
    assert_eq!(trainer.writes, vec![watts(100), watts(20)]);

    // The edit is confirmed while paused: the hold stands on the trainer, the
    // running target is re-priced to 50 % of 250 W = 125 W at once, and resume
    // restores the repriced target (operator rule 2026-12-27).
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    assert!(edited.paused);
    assert_eq!(edited.target_w, Some(watts(125)));
    assert_eq!(edited.written_target_w, Some(watts(20)));
    assert_eq!(edited.ftp, watts(250));
    assert_eq!(trainer.writes, vec![watts(100), watts(20)]);

    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports))
        .expect("resume restores the repriced full target");
    assert_eq!(resumed.target_w, Some(watts(125)));
    assert_eq!(resumed.written_target_w, Some(watts(125)));
    assert_eq!(trainer.writes, vec![watts(100), watts(20), watts(125)]);

    // Five lead-in ticks clear the lead-in with the ride clock still frozen at
    // 8 s: no boundary, no write.
    for _ in 0..5 {
        clock.advance_ms(1_000);
        let event = with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.tick(ports).unwrap()
        });
        if event == Some(PauseEvent::LeadInComplete) {
            break;
        }
    }
    let cleared = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert!(!cleared.in_lead_in, "the 5 s lead-in has cleared");
    assert_eq!(cleared.elapsed_ms, 8_000, "the lead-in is not workout time");
    assert_eq!(cleared.block_index, Some(0));
    assert_eq!(trainer.writes, vec![watts(100), watts(20), watts(125)]);

    // Two more seconds reach the 10 s boundary: block 1 resolves on 250 W.
    tick(&mut host, &mut trainer, &mut log, &clock, 1_000);
    tick(&mut host, &mut trainer, &mut log, &clock, 1_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.ftp, watts(250));
    assert_eq!(boundary.target_w, Some(watts(250)));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(20), watts(125), watts(250)]
    );
}

#[test]
fn in_sim_the_displayed_target_follows_the_new_ftp_at_once_with_no_write() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    host.choose("test-ftp-boundary").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.go_with_mode(ports, Some(ControlMode::Sim))
    })
    .unwrap();
    assert_eq!(trainer.releases, 1);
    assert_eq!(trainer.writes, Vec::new(), "SIM writes no setpoint");

    clock.advance_ms(5_000);
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    assert_eq!(edited.control_mode, ControlMode::Sim);
    assert_eq!(
        edited.target_w,
        Some(watts(125)),
        "the SIM reference follows the new effective FTP at once"
    );
    assert_eq!(edited.ftp, watts(250));

    tick(&mut host, &mut trainer, &mut log, &clock, 5_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.ftp, watts(250));
    assert_eq!(boundary.target_w, Some(watts(250)));
    assert_eq!(boundary.written_target_w, None);
    assert_eq!(trainer.writes, Vec::new(), "SIM still writes no setpoint");
}

#[test]
fn a_free_ride_follows_the_new_base_at_once() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = host_with(three_block_template(), SessionSettings::default());
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.start_free_ride(ports)
    })
    .expect("the free ride starts");

    // No plan, no target and no boundary: the ride's scale follows the
    // confirmed base at once and no setpoint is written.
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    assert_eq!(edited.ftp, watts(250));
    assert_eq!(edited.effective_ftp, watts(250));
    assert_eq!(edited.target_w, None);
    assert_eq!(trainer.writes, Vec::new());
    assert_eq!(
        log.headers.first().map(|header| header.base_ftp_w),
        Some(watts(200))
    );
}
