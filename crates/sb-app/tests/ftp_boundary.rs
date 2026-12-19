//! BE-26 — a confirmed FTP edit is persisted the moment it is confirmed and
//! applied to every `% FTP` target from the **next segment boundary** (WKT-16,
//! NFR-33). Driven through `sb-testkit` doubles and a `ManualClock`: no wall
//! clock, no trainer, no webview.
//!
//! The acceptance cases:
//! * a confirmed edit mid-interval leaves the running block's target unchanged
//!   and nothing already written to the trainer is recomputed; the next
//!   boundary resolves against the new base FTP;
//! * `n = n0 + d` carries over to the new base, so a scale step after the
//!   confirmation still resolves on the running base and the boundary resolves
//!   on the new one (§8.9 "Interaction with an FTP change");
//! * before `GO` the selection is re-priced at once (effective FTP, total work
//!   kJ) and the ride that starts afterwards records the new base in its header;
//! * `Next` is the next segment boundary: it resolves the next block on the new
//!   base, and a refused `Next` moves nothing;
//! * pause and the resume lead-in keep the old target; the boundary after the
//!   lead-in applies the edit;
//! * a free ride has no boundary and follows the new base at once.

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
fn a_mid_interval_ftp_edit_keeps_the_running_target_and_applies_at_the_next_boundary() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);
    assert_eq!(trainer.writes, vec![watts(100)], "GO writes block 0 once");

    // Half-way through block 0 (50 % of the 200 W base) the athlete confirms
    // a new base FTP of 250 W.
    clock.advance_ms(5_000);
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .expect("a confirmed FTP edit is accepted mid-interval");
    assert_eq!(edited.state, SessionState::Running);
    assert_eq!(edited.block_index, Some(0), "still the running block");
    assert_eq!(
        edited.target_w,
        Some(watts(100)),
        "the running block keeps the target it started with (WKT-16)"
    );
    assert_eq!(
        edited.written_target_w,
        Some(watts(100)),
        "no written setpoint is recomputed (WKT-16)"
    );
    assert_eq!(
        edited.ftp,
        watts(200),
        "the snapshot keeps reporting the ride's base in force until the boundary (DATA-13)"
    );
    assert_eq!(edited.effective_ftp, watts(200));
    assert_eq!(
        trainer.writes,
        vec![watts(100)],
        "confirming the edit writes nothing to the trainer"
    );

    // Inside the block the edit stays pending: ticks write nothing and the
    // target does not move.
    tick(&mut host, &mut trainer, &mut log, &clock, 1_000);
    let inside = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(inside.block_index, Some(0));
    assert_eq!(inside.target_w, Some(watts(100)));
    assert_eq!(inside.ftp, watts(200));
    assert_eq!(trainer.writes, vec![watts(100)]);

    // The boundary at exactly 10 s resolves block 1 (100 % FTP) against the
    // new base: 100 % of 250 W = 250 W, written once, at the boundary tick.
    tick(&mut host, &mut trainer, &mut log, &clock, 4_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(
        boundary.target_w,
        Some(watts(250)),
        "the next boundary resolves against the new FTP"
    );
    assert_eq!(boundary.written_target_w, Some(watts(250)));
    assert_eq!(boundary.ftp, watts(250), "the new base is in force");
    assert_eq!(boundary.effective_ftp, watts(250));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(250)],
        "exactly one write for the boundary, on the new base"
    );

    // Block 2 (75 % FTP) keeps resolving on the new base: 75 % of 250 W = 188 W.
    tick(&mut host, &mut trainer, &mut log, &clock, 10_000);
    let cool_down = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(cool_down.block_index, Some(2));
    assert_eq!(cool_down.target_w, Some(watts(188)));
    assert_eq!(trainer.writes, vec![watts(100), watts(250), watts(188)]);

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
fn a_confirmation_back_to_the_base_in_force_clears_the_pending_edit() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);

    clock.advance_ms(4_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    // Confirm 250 W, then confirm the 200 W the ride is running on again: the
    // pending edit is gone and the boundary stays on 200 W.
    let back = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(200))
    })
    .unwrap();
    assert_eq!(back.ftp, watts(200));

    tick(&mut host, &mut trainer, &mut log, &clock, 6_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.target_w, Some(watts(200)));
    assert_eq!(boundary.ftp, watts(200));
    assert_eq!(trainer.writes, vec![watts(100), watts(200)]);
}

#[test]
fn a_scale_step_after_the_confirmation_still_resolves_on_the_running_base_and_n_carries_over() {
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
    .expect("the scale steps on the running base");
    assert_eq!(stepped.scale_percent, 110);
    assert_eq!(
        stepped.ftp,
        watts(200),
        "the step resolves on the base in force, not on the pending edit"
    );
    assert_eq!(stepped.effective_ftp, watts(220), "200 W at 110 %");
    assert_eq!(
        stepped.target_w,
        Some(watts(110)),
        "50 % of 220 W — the current block included"
    );
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(110)],
        "the step rewrites the current block's target once"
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
    assert_eq!(trainer.writes, vec![watts(100), watts(110), watts(275)]);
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
fn a_selected_edit_keeps_the_stored_start_scale_and_rebases_on_it() {
    // Base 250 W at the stored start scale 105 %: effective FTP 263 W, and an
    // edit to 300 W re-prices on the same n0 (300 W at 105 % = 315 W).
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = host_with(three_block_template(), SessionSettings::new(watts(250), 5));
    host.choose("test-ftp-boundary").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(300))
    })
    .unwrap();
    let view = host.pre_ride().expect("the selection is priced");
    assert_eq!(view.ftp, watts(300));
    assert_eq!(view.start_scale_percent, 105);
    assert_eq!(view.effective_ftp, watts(315));
}

#[test]
fn a_manual_next_is_the_next_segment_boundary() {
    let mut trainer = fake_trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut host = started(&mut trainer, &mut log, &clock);

    // Mid-block 0 the edit is confirmed; `Next` starts block 1 now, so the
    // next segment resolves against the new base.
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
    assert_eq!(skipped.target_w, Some(watts(250)));
    assert_eq!(skipped.written_target_w, Some(watts(250)));
    assert_eq!(skipped.ftp, watts(250), "the edit is applied at the Next");
    assert_eq!(trainer.writes, vec![watts(100), watts(250)]);

    // A refused `Next` (on the last block) moves nothing: the 300 W confirmed
    // mid-block 1 stays pending and block 1 keeps its 250 W target.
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
    assert_eq!(trainer.writes, vec![watts(100), watts(250), watts(225)]);

    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(280))
    })
    .unwrap();
    let refused = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.next_block(ports)
    })
    .expect_err("there is no block after the last one");
    assert!(matches!(refused, sb_app::AppError::NoNextBlock));
    let after = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(after.block_index, Some(2));
    assert_eq!(
        after.target_w,
        Some(watts(225)),
        "the last block keeps its target"
    );
    assert_eq!(after.ftp, watts(300), "the refused Next commits no re-base");
    assert_eq!(trainer.writes, vec![watts(100), watts(250), watts(225)]);
}

#[test]
fn a_paused_ride_keeps_the_old_target_through_pause_resume_and_the_lead_in() {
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

    // The edit is confirmed while paused: nothing is rewritten.
    let edited = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.set_ftp(ports, watts(250))
    })
    .unwrap();
    assert!(edited.paused);
    assert_eq!(edited.target_w, Some(watts(100)));
    assert_eq!(edited.written_target_w, Some(watts(20)));
    assert_eq!(trainer.writes, vec![watts(100), watts(20)]);

    // Resume restores the full target of the running block — the 100 W it
    // started with, not 125 W on the new base.
    let resumed = with_ports(&mut trainer, &mut log, &clock, |ports| host.resume(ports))
        .expect("resume restores the full target");
    assert_eq!(resumed.target_w, Some(watts(100)));
    assert_eq!(resumed.written_target_w, Some(watts(100)));
    assert_eq!(trainer.writes, vec![watts(100), watts(20), watts(100)]);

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
    assert_eq!(trainer.writes, vec![watts(100), watts(20), watts(100)]);

    // Two more seconds reach the 10 s boundary: block 1 resolves on 250 W.
    tick(&mut host, &mut trainer, &mut log, &clock, 1_000);
    tick(&mut host, &mut trainer, &mut log, &clock, 1_000);
    let boundary = snapshot(&mut host, &mut trainer, &mut log, &clock);
    assert_eq!(boundary.block_index, Some(1));
    assert_eq!(boundary.ftp, watts(250));
    assert_eq!(boundary.target_w, Some(watts(250)));
    assert_eq!(
        trainer.writes,
        vec![watts(100), watts(20), watts(100), watts(250)]
    );
}

#[test]
fn in_sim_the_displayed_target_follows_the_new_ftp_at_the_boundary_with_no_write() {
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
        Some(watts(100)),
        "the running block keeps its reference"
    );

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
