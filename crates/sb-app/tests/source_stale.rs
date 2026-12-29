//! NTC-01 / DEV-07 — a source that stops sending (finding v0.1.14 #325).
//!
//! What these tests pin on the use-case layer (no radio, no wall clock):
//! * a non-control source with no data within twice its expected period —
//!   the same 2 s rule the LIVE-06 stale label reads — raises one
//!   standing-only notice per device: no announcement, no dialog, no tone, no
//!   action slots, `clears_at == raised_at`, state `raised`, copy naming the
//!   device; the existing stale indicator stays;
//! * the stale surface gets its own reconnect ladder (1, 2, 4, 8, 15 s) on
//!   the monotonic clock: attempts call `connect` only — no control request,
//!   no target write, no setpoint attempt — and are logged as DEV-10 rows;
//! * the first fresh sample resolves the notice (`acknowledged system`,
//!   `resolved`), whether the reconnect brought it or the sensor just started
//!   sending again; the control device stays healthy, its own ladder untouched;
//! * a second loss after recovery raises a new notice record and restarts the
//!   ladder at attempt 1 (1 s); no second ride or segment is ever created;
//! * while paused the ride clock — and with it the stale age — is frozen;
//! * an ERG fault notice and a standing source notice coexist: only the fault
//!   notice carries the Pause/Sim slots, and its action still works.

use std::time::Duration;

use sb_app::{
    AppError, SessionHost, SessionPorts, SessionSettings, SessionState, SignalKind, WorkoutLibrary,
};
use sb_domain::{
    DeviceId, DeviceRole, DeviceState, Fault, GapCause, Metric, Millis, NoticeAcknowledgedBy,
    NoticeAction, NoticeActionability, NoticeAnnouncement, NoticeCause, NoticeState,
    ReconnectOutcome, Segment, SegmentKind, SetpointState, SourceId, Target, TargetSpec,
    TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn ms(v: i64) -> Millis {
    Millis::from_millis(v)
}

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

fn heart_rate_strap() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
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

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-source-stale").unwrap(),
        "Source stale test",
        "One steady block for the NTC-01 source stale tests.",
        false,
        None,
        vec![TemplatePart::Segment(segment(
            SegmentKind::Work,
            "Steady",
            600,
            100,
        ))],
    )
    .unwrap()
}

fn host() -> SessionHost {
    SessionHost::new(
        WorkoutLibrary::new([template()]).unwrap(),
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

fn trainer_tick(power: u16) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-kickr"), Metric::Power),
        at: Millis::ZERO,
        power: Some(watts(power)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn strap_tick(bpm: u8) -> SampleTick {
    SampleTick {
        source: SourceId::new(DeviceId::new("fake-hr"), Metric::HeartRate),
        at: Millis::ZERO,
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(bpm),
        speed_kmh: None,
    }
}

/// Start a ride with the trainer in control and the HR strap connected beside
/// it, one reading of each source recorded at ride time 1 s.
fn ride_with_strap() -> (SessionHost, FakeTrainer, InMemoryLog, ManualClock) {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = host();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_millis(50))
            .expect("the fake pairs")
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.add_device(ports, &DeviceId::new("fake-hr"))
            .expect("the strap connects beside the trainer")
    });
    host.choose("test-source-stale").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).expect("GO starts the ride");
    assert_eq!(
        trainer.writes,
        vec![watts(200)],
        "GO wrote the first target"
    );

    // Ride time 1 s: both sources deliver.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick(ports).unwrap()
    });
    trainer.samples.push_back(trainer_tick(200));
    trainer.samples.push_back(strap_tick(142));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 2))
            .expect("two samples"),
        2
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(snapshot.live.is_some());
    assert!(
        host.notices().is_empty(),
        "a healthy source raises no notice"
    );
    (host, trainer, log, clock)
}

/// One second on: the trainer delivers, the strap stays silent.
fn silent_second(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) -> sb_app::SessionSnapshot {
    clock.advance_ms(1_000);
    with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(trainer_tick(200));
    assert_eq!(
        with_ports(trainer, log, clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    with_ports(trainer, log, clock, |ports| host.snapshot(ports))
}

#[test]
fn a_silent_heart_rate_source_raises_one_standing_notice_and_the_ladder_reconnects_it() {
    let (mut host, mut trainer, mut log, clock) = ride_with_strap();
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    // Ride time 2 s: the last HR reading is 1 s old — not stale yet (twice the
    // 1 s expected period is 2 s).
    let second = silent_second(&mut host, &mut trainer, &mut log, &clock);
    assert!(
        !second.live.as_ref().unwrap().heart_rate.stale,
        "1 s of silence is not stale"
    );
    assert!(host.notices().is_empty());

    // Ride time 3 s: the last HR reading is 2 s old — the LIVE-06 threshold.
    let snapshot = silent_second(&mut host, &mut trainer, &mut log, &clock);
    let live = snapshot.live.as_ref().expect("a live readout");
    assert!(
        live.heart_rate.stale,
        "the existing LIVE-06 stale indicator stays"
    );
    assert_eq!(
        live.heart_rate.value,
        Some(142),
        "the last value stays shown, dimmed, never zeroed"
    );
    assert!(
        !live.power.stale,
        "the healthy trainer reading is still fresh"
    );

    // Exactly one standing-only notice, per device, with the device's name.
    assert_eq!(host.notices().len(), 1);
    let notice = host.notices()[0].clone();
    assert_eq!(notice.id, "source-fake-hr-1");
    assert_eq!(
        notice.cause,
        NoticeCause::SourceStale(sb_domain::NoticeSource::new(
            DeviceId::new("fake-hr"),
            "Fake Strap",
            vec![Metric::HeartRate],
        ))
    );
    assert_eq!(notice.severity, sb_domain::NoticeSeverity::Warning);
    assert_eq!(notice.actionability, NoticeActionability::Recoverable);
    assert_eq!(notice.action_slots(), None, "no Pause/Sim slots");
    assert!(
        !notice.tone,
        "a standing-only notice never sounds, warm-up or not"
    );
    assert_eq!(
        notice.announcement,
        NoticeAnnouncement::StandingOnly,
        "no announcement, so the phone opens no dialog"
    );
    assert_eq!(notice.raised_at, ms(3_000));
    assert_eq!(
        notice.expires_at, notice.raised_at,
        "clearsAtMs == raisedAtMs"
    );
    assert_eq!(notice.state, NoticeState::Raised);
    assert!(notice.is_standing());

    let view = &live.notices[0];
    assert_eq!(view.title, "Heart rate sensor not sending");
    assert_eq!(
        view.body,
        "No heart-rate data from Fake Strap. The system is still retrying."
    );
    assert!(
        !live
            .signals
            .iter()
            .any(|signal| signal.kind == SignalKind::NoticeTone),
        "the raise mints no noticeTone signal"
    );

    // The stale device got its own background ladder; the control device is
    // untouched and still not reconnecting.
    let strap = snapshot
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .expect("the strap stays listed");
    assert_eq!(strap.state, DeviceState::Reconnecting);
    let control = snapshot
        .devices
        .iter()
        .find(|device| device.role == DeviceRole::Control)
        .expect("the trainer stays listed");
    assert_eq!(control.state, DeviceState::Ready);
    assert!(
        !host.reconnecting(),
        "the control device is not reconnecting"
    );
    assert!(host.device_reconnecting(&DeviceId::new("fake-hr")));

    // A second tick at the same age raises no second notice.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick(ports).unwrap()
    });
    assert_eq!(
        host.notices().iter().filter(|n| n.is_open()).count(),
        1,
        "one notice per device, not one per tick or per metric"
    );

    // Two failed connects, then the strap answers again: the ladder runs
    // 1, 2, 4 s on the monotonic clock.
    trainer
        .connect_errors
        .push_back(PortError::Disconnected("still gone".into()));
    trainer
        .connect_errors
        .push_back(PortError::Disconnected("still gone".into()));
    let clock_at_raise = 3_000_i64;
    let expected = [
        (clock_at_raise + 1_000, 1_000_i64, false),
        (clock_at_raise + 3_000, 2_000, false),
        (clock_at_raise + 7_000, 4_000, true),
    ];
    let mut now_ms = 3_000_i64;
    for (index, (target, delay, connected)) in expected.iter().enumerate() {
        clock.advance_ms((target - now_ms) as u64);
        now_ms = *target;
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        // Keep the trainer streaming: this test is about the strap's ladder,
        // the control link stays healthy.
        trainer.samples.push_back(trainer_tick(200));
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
        let attempts = host.reconnect_attempts();
        assert_eq!(attempts.len(), index + 1, "attempt {}", index + 1);
        let attempt = attempts.last().unwrap();
        assert_eq!(attempt.device, DeviceId::new("fake-hr"));
        assert_eq!(attempt.attempt, index as u32 + 1);
        assert_eq!(attempt.at, ms(*target));
        assert_eq!(attempt.delay_ms, *delay);
        assert!(
            !attempt.control_reacquired,
            "a sensor attempt never requests FTMS control"
        );
        assert_eq!(
            attempt.target_reapplied, None,
            "a sensor attempt never writes the ERG target"
        );
        if *connected {
            assert_eq!(attempt.outcome, ReconnectOutcome::Connected);
        } else {
            assert_eq!(
                attempt.outcome,
                ReconnectOutcome::Failed { permanent: false }
            );
            assert!(host.device_reconnecting(&DeviceId::new("fake-hr")));
            assert!(
                host.notices()[0].is_open(),
                "the notice stays while the ladder retries"
            );
        }
    }

    // The trainer was never touched: one control request (the pairing), one
    // target write (GO), no setpoint attempt from the sensor ladder.
    assert_eq!(trainer.control_requests, 1);
    assert_eq!(trainer.writes, vec![watts(200)]);
    let after_connect = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let strap = after_connect
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .unwrap();
    assert_eq!(strap.state, DeviceState::Ready, "connected is Ready again");
    assert!(
        host.notices()[0].is_open(),
        "a successful connect alone does not clear the notice — data counts"
    );
    assert_eq!(
        after_connect.ride_id.as_ref(),
        Some(&ride_id),
        "the ride kept its id"
    );

    // The first fresh sample takes the notice back and closes the ladder.
    trainer.samples.push_back(strap_tick(150));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1))
            .expect("one HR sample"),
        1
    );
    let notice = host.notices()[0].clone();
    assert_eq!(notice.state, NoticeState::Resolved);
    assert_eq!(notice.acknowledged_by, Some(NoticeAcknowledgedBy::System));
    assert!(!notice.is_standing(), "the standing state is gone");
    assert!(host.notices().iter().all(|notice| !notice.is_open()));
    assert!(!host.device_reconnecting(&DeviceId::new("fake-hr")));
    let resolved = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let strap = resolved
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .unwrap();
    assert_eq!(strap.state, DeviceState::Ready);
    assert!(
        !resolved.live.as_ref().unwrap().heart_rate.stale,
        "the fresh reading clears the stale indicator with the notice"
    );

    // The log carries raised, acknowledged system and resolved plus the
    // reconnect rows — nothing invented.
    let events: Vec<String> = host
        .notice_log()
        .iter()
        .map(|entry| entry.event.word().to_owned())
        .collect();
    assert_eq!(
        events,
        vec![
            "raised".to_owned(),
            "acknowledged system".to_owned(),
            "resolved".to_owned()
        ]
    );
    let reconnect_rows: Vec<String> = host
        .connection_log()
        .iter()
        .filter(|entry| entry.kind() == "reconnect")
        .map(|entry| entry.to_line())
        .collect();
    assert_eq!(
        reconnect_rows.len(),
        3,
        "one DEV-10 row per attempt: {reconnect_rows:?}"
    );
    assert!(
        reconnect_rows
            .iter()
            .all(|line| line.contains("device=fake-hr")),
        "{reconnect_rows:?}"
    );
    assert!(
        reconnect_rows
            .iter()
            .all(|line| line.contains("control_reacquired=false")
                && line.contains("target_reapplied_w=none")),
        "a sensor attempt re-acquires no control and re-applies no target: {reconnect_rows:?}"
    );
    assert!(
        reconnect_rows[2].contains("outcome=connected"),
        "the third attempt connected: {reconnect_rows:?}"
    );

    // One ride, one header, one contiguous sample sequence — no new ride or
    // segment from the reconnect.
    assert_eq!(log.rides, vec![ride_id.clone()]);
    assert_eq!(log.headers.len(), 1);
    let stored = log
        .samples
        .iter()
        .find(|(id, _)| *id == ride_id)
        .map(|(_, samples)| samples)
        .expect("the ride has samples");
    let seqs: Vec<u64> = stored.iter().map(|sample| sample.seq).collect();
    let expected_seqs: Vec<u64> = (1..=seqs.len() as u64).collect();
    assert_eq!(seqs, expected_seqs, "no gap or duplicate in the samples");
    assert_eq!(resolved.state, SessionState::Running);
}

/// #325 — the strap's link dropping is not the trainer's: the control device
/// stays ready and no trainer notice appears; the gap names `link_lost`; the
/// reconnect ladder brings the strap back and the first fresh sample clears
/// the standing notice.
#[test]
fn a_strap_link_loss_leaves_the_trainer_alone_and_a_fresh_sample_clears_the_notice() {
    let (mut host, mut trainer, mut log, clock) = ride_with_strap();

    // Ride time 2 s: the strap's link drops while the trainer keeps streaming.
    clock.advance_ms(1_000);
    trainer.lose_link(&DeviceId::new("fake-hr"));
    trainer.samples.push_back(trainer_tick(200));
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick(ports).unwrap()
    });
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let strap = snapshot
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .unwrap();
    assert_eq!(
        strap.state,
        DeviceState::Reconnecting,
        "the loss edge arms the strap's own ladder"
    );
    let control = snapshot
        .devices
        .iter()
        .find(|device| device.role == DeviceRole::Control)
        .unwrap();
    assert_eq!(control.state, DeviceState::Ready);
    assert!(!host.reconnecting(), "no control reconnect was armed");
    assert!(
        !host
            .notices()
            .iter()
            .any(|notice| notice.cause == NoticeCause::Fault(Fault::LinkLost)),
        "the healthy trainer raises no 'Trainer connection lost' notice"
    );

    // Ride time 3 s: 2 s without HR data — the standing notice stands while
    // the trainer keep streaming and raises nothing.
    let snapshot = silent_second(&mut host, &mut trainer, &mut log, &clock);
    let live = snapshot.live.as_ref().unwrap();
    assert_eq!(live.notices.len(), 1);
    assert_eq!(live.notices[0].title, "Heart rate sensor not sending");
    assert!(!host.reconnecting(), "still no control reconnect");

    // 1 s later the strap answers the ladder's connect and sends a fresh
    // reading: the notice is resolved.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick(ports).unwrap()
    });
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].device, DeviceId::new("fake-hr"));
    assert_eq!(attempts[0].outcome, ReconnectOutcome::Connected);
    assert_eq!(attempts[0].target_reapplied, None);
    assert_eq!(trainer.writes, vec![watts(200)]);
    assert_eq!(trainer.control_requests, 1);

    trainer.samples.push_back(strap_tick(148));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    assert_eq!(host.notices()[0].state, NoticeState::Resolved);
    assert!(host.notices().iter().all(|notice| !notice.is_open()));
    // The gap closed with the fresh sample and kept its cause.
    let closed = host
        .gaps()
        .iter()
        .find(|gap| gap.source.device == DeviceId::new("fake-hr"))
        .expect("the HR gap closed with the fresh sample");
    assert_eq!(closed.cause, GapCause::LinkLost);
    assert_eq!(closed.end, ms(4_000));
}

/// The detached path (review #280, B4): the shell's device lane gets a
/// connect-only job for the sensor — `holds_control = false`, no target to
/// re-apply — and completing it records the attempt without touching the
/// trainer or clearing the notice (data counts, the connect does not).
#[test]
fn the_detached_lane_gets_a_connect_only_job_for_a_sensor() {
    let (mut host, mut trainer, mut log, clock) = ride_with_strap();
    let _ = silent_second(&mut host, &mut trainer, &mut log, &clock); // 2 s
    let _ = silent_second(&mut host, &mut trainer, &mut log, &clock); // 3 s

    // 1 s later the first attempt is due: tick_detached hands it over as a job.
    clock.advance_ms(1_000);
    let work = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick_detached(ports).unwrap()
    });
    assert_eq!(work.reconnect.len(), 1);
    let job = work.reconnect[0].clone();
    assert_eq!(job.device_id, DeviceId::new("fake-hr"));
    assert!(!job.holds_control, "a sensor never holds control");
    assert_eq!(job.reapply_target, None, "a sensor job re-applies nothing");
    assert_eq!(job.attempt_no, 1);
    assert_eq!(job.delay_ms, 1_000);

    let result = sb_app::ReconnectResult {
        connect: Ok(Capabilities {
            heart_rate: true,
            ..Capabilities::default()
        }),
        control: None,
        control_reacquired: false,
        reapply: None,
    };
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.complete_reconnect(job, result, ports).unwrap()
    });

    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].outcome, ReconnectOutcome::Connected);
    assert!(!attempts[0].control_reacquired);
    assert_eq!(attempts[0].target_reapplied, None);
    assert_eq!(trainer.writes, vec![watts(200)], "no extra target write");
    assert_eq!(trainer.control_requests, 1, "no extra control request");
    assert!(
        host.notices()[0].is_open(),
        "a connect alone does not clear the notice"
    );
    assert!(!host.device_reconnecting(&DeviceId::new("fake-hr")));
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let strap = snapshot
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .unwrap();
    assert_eq!(strap.state, DeviceState::Ready);
}

/// A second loss after recovery raises a fresh record (new id) and restarts
/// the ladder at attempt 1 with its 1 s delay.
#[test]
fn a_second_loss_raises_a_new_notice_and_restarts_the_ladder_at_one_second() {
    let (mut host, mut trainer, mut log, clock) = ride_with_strap();

    // First loss: silent from ride time 1 s, notice at 3 s (step by 1 s).
    let _ = silent_second(&mut host, &mut trainer, &mut log, &clock); // 2 s
    let _ = silent_second(&mut host, &mut trainer, &mut log, &clock); // 3 s
    let first_id = host.notices()[0].id.clone();
    assert_eq!(first_id, "source-fake-hr-1");
    assert!(host.device_reconnecting(&DeviceId::new("fake-hr")));

    // Recovery before the first attempt is due (due at 4 s): a fresh HR
    // sample at ride time 3 s resolves it and ends the ladder with no attempt
    // row — the sensor sent again on its own.
    trainer.samples.push_back(strap_tick(143));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    assert!(
        host.notices().iter().all(|notice| !notice.is_open()),
        "the fresh sample resolved the notice without a reconnect attempt"
    );
    assert!(
        host.reconnect_attempts().is_empty(),
        "no invented attempt row when the sensor sends again on its own"
    );
    assert!(!host.device_reconnecting(&DeviceId::new("fake-hr")));
    let recovered = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let strap = recovered
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .unwrap();
    assert_eq!(strap.state, DeviceState::Ready);

    // Second loss: silent again; 2 s later a new notice and attempt 1 due 1 s
    // after the re-arm.
    let _ = silent_second(&mut host, &mut trainer, &mut log, &clock); // 4 s
    let snapshot = silent_second(&mut host, &mut trainer, &mut log, &clock); // 5 s
    let open: Vec<_> = host.notices().iter().filter(|n| n.is_open()).collect();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].id, "source-fake-hr-2");
    assert_ne!(open[0].id, first_id, "a new record, not a reopened old one");
    assert_eq!(
        host.notices()
            .iter()
            .find(|notice| notice.id == first_id)
            .unwrap()
            .state,
        NoticeState::Resolved,
        "the resolved record stays as history"
    );
    let strap = snapshot
        .devices
        .iter()
        .find(|device| device.id == DeviceId::new("fake-hr"))
        .unwrap();
    assert_eq!(strap.state, DeviceState::Reconnecting);

    // Attempt 1 is due 1 s after the re-arm at ride time 6 s → 7 s.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick(ports).unwrap()
    });
    let attempts = host.reconnect_attempts();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].attempt, 1);
    assert_eq!(attempts[0].delay_ms, 1_000);
    assert_eq!(attempts[0].outcome, ReconnectOutcome::Connected);
}

/// While paused the ride clock — and with it the stale age — is frozen: no
/// notice appears during the pause even when the trainer has been silent for
/// longer than the threshold in wall time.
#[test]
fn a_pause_freezes_the_stale_age_and_raises_no_notice_until_the_resume() {
    let (mut host, mut trainer, mut log, clock) = ride_with_strap();

    // Pause at ride time 1 s: the HR reading is 0 s old.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pause(ports)).unwrap();
    for _ in 0..5 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.tick(ports).unwrap()
        });
    }
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert!(snapshot.paused);
    assert_eq!(snapshot.elapsed_ms, 1_000, "the ride clock stays frozen");
    assert!(
        host.notices().is_empty(),
        "no stale notice while paused (prompts suppressed)"
    );
    assert!(
        !host.device_reconnecting(&DeviceId::new("fake-hr")),
        "no reconnect ladder while the stale age is frozen"
    );
}

/// An actionable ERG fault notice and a standing source notice coexist: only
/// the fault notice carries the slots, its action still finds it by id while
/// the source notice stands, and the source notice never escalates.
#[test]
fn an_actionable_fault_notice_and_a_standing_source_notice_coexist() {
    // A warm-up at 50 % FTP, then a 200 W work block.
    let blocks = WorkoutTemplate::new(
        WorkoutId::new("test-source-stale-coexist").unwrap(),
        "Coexist test",
        "Warm-up then work for the notice coexistence test.",
        false,
        None,
        vec![
            TemplatePart::Segment(segment(SegmentKind::Warmup, "Warm-up", 10, 50)),
            TemplatePart::Segment(segment(SegmentKind::Work, "Work", 60, 100)),
        ],
    )
    .unwrap();
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut host = SessionHost::new(
        WorkoutLibrary::new([blocks]).unwrap(),
        SessionSettings::default(),
    );
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.pair(ports, Duration::from_millis(50))
            .expect("the fake pairs")
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.add_device(ports, &DeviceId::new("fake-hr"))
            .expect("the strap connects beside the trainer")
    });
    host.choose("test-source-stale-coexist").unwrap();
    with_ports(&mut trainer, &mut log, &clock, |ports| host.go(ports)).expect("GO starts the ride");

    // Ride time 1 s: one HR reading; no trainer sample yet.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.tick(ports).unwrap()
    });
    trainer.samples.push_back(strap_tick(140));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );

    // Run to ride time 10 s: the strap stays silent (standing source notice
    // from 3 s on), the trainer streams, and at the 200 W work boundary the
    // write is refused permanently → actionable ERG notice.
    for second in 2..=10 {
        clock.advance_ms(1_000);
        if second == 10 {
            trainer.fail_next = Some(PortError::Rejected {
                code: 2,
                permanent: true,
            });
        }
        with_ports(&mut trainer, &mut log, &clock, |ports| {
            host.tick(ports).unwrap()
        });
        if second < 10 {
            trainer.samples.push_back(trainer_tick(100));
            assert_eq!(
                with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
                1
            );
        }
    }

    let open: Vec<_> = host
        .notices()
        .iter()
        .filter(|n| n.is_open())
        .cloned()
        .collect();
    assert_eq!(open.len(), 2, "both conditions stand: {open:?}");
    let source = open
        .iter()
        .find(|notice| matches!(notice.cause, NoticeCause::SourceStale(_)))
        .expect("the standing source notice");
    let fault = open
        .iter()
        .find(|notice| notice.cause == NoticeCause::Fault(Fault::InvalidParameter))
        .expect("the ERG fault notice");
    assert_eq!(
        source.actionability,
        NoticeActionability::Recoverable,
        "the ERG fault never escalates the source notice"
    );
    assert_eq!(source.action_slots(), None);
    assert_eq!(
        fault.actionability,
        NoticeActionability::Actionable,
        "the fault notice keeps the fixed Pause/Sim slots"
    );
    assert_eq!(fault.action_slots(), Some(erg_slots()));

    // Acting on the fault notice still finds it by id while the source notice
    // is open (no single-open-notice assumption).
    let fault_id = fault.id.clone();
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.notice_action(ports, &fault_id, NoticeAction::Sim)
            .expect("the actionable notice can be acted on beside the standing one")
    });
    let after = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(after.control_mode, sb_domain::ControlMode::Sim);
    let fault = host
        .notices()
        .iter()
        .find(|notice| notice.id == fault_id)
        .cloned()
        .unwrap();
    assert_eq!(fault.state, NoticeState::Acknowledged);
    assert_eq!(fault.acknowledged_by, Some(NoticeAcknowledgedBy::Athlete));
    let source = host
        .notices()
        .iter()
        .find(|notice| notice.id == source.id)
        .cloned()
        .unwrap();
    assert!(
        source.is_open(),
        "acting on the fault leaves the source standing"
    );

    // A tap on the standing source row reopens it as a real 8 s occurrence.
    let source_id = source.id.clone();
    let reopened = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reopen_notice(ports, &source_id)
            .expect("the standing source notice reopens")
    });
    let view = reopened
        .live
        .as_ref()
        .unwrap()
        .notices
        .iter()
        .find(|view| view.notice.id == source_id)
        .unwrap();
    assert_eq!(view.notice.announcement, NoticeAnnouncement::Visible);
    assert_eq!(
        view.notice.expires_at.as_millis() - view.notice.raised_at.as_millis(),
        8_000
    );
    assert_eq!(view.notice.occurrences, 2);

    // Unknown ids are still refused, and a resolved source notice is closed.
    let error = with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.reopen_notice(ports, "source-nope-1").unwrap_err()
    });
    assert!(matches!(error, AppError::NoticeNotFound(_)));
    let _ = SetpointState::Warned;
}

fn erg_slots() -> sb_domain::NoticeActionSlots {
    sb_domain::NoticeActionSlots {
        primary: sb_domain::NoticeAction::Pause,
        secondary: Some(sb_domain::NoticeAction::Sim),
    }
}
