//! BE-19 — DEV-06, NFR-06: gaps recorded with cause, never interpolated.
//!
//! What these tests pin on the use-case layer (no radio, no wall clock):
//! * a source that delivers nothing within twice its expected period (1 Hz →
//!   2 s) is in a gap; a 5 s silence records start, end and cause and names
//!   exactly the expected samples that did not arrive;
//! * the samples around a gap keep their sequence and no synthetic sample is
//!   inserted;
//! * two sources gap independently — a silent heart-rate strap gaps while the
//!   trainer's power keeps recording;
//! * a lost link (`link_lost`) and an OS-suspended stack (`os_suspended`) are
//!   each named as the cause, the suspended stack explicitly instead of
//!   showing stale values as live;
//! * a gap still open at the ride end is stored with the ride end, and the
//!   gap list round-trips through the stored record.

use std::time::Duration;

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::{
    DeviceId, GapCause, Metric, Millis, NoticeActionability, NoticeAnnouncement, NoticeCause,
    NoticeState, RideGap, Segment, SegmentKind, SourceId, Target, TargetSpec, TemplatePart, Watt,
    WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, RideLogPort, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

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

fn power_source() -> SourceId {
    SourceId::new(DeviceId::new("fake-kickr"), Metric::Power)
}

fn heart_source() -> SourceId {
    SourceId::new(DeviceId::new("fake-hr"), Metric::HeartRate)
}

fn trainer_tick() -> SampleTick {
    SampleTick {
        source: power_source(),
        at: Millis::ZERO,
        power: Some(watts(200)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn strap_tick(bpm: u8) -> SampleTick {
    SampleTick {
        source: heart_source(),
        at: Millis::ZERO,
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(bpm),
        speed_kmh: None,
    }
}

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-gaps").unwrap(),
        "Gap test",
        "One steady block for the DEV-06 gap tests.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "Steady".into(),
            duration_s: 600,
            target: TargetSpec::Power(Target::PercentFtp(100)),
            cadence_rpm: None,
        })],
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

fn start(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
) {
    with_ports(trainer, log, clock, |ports| {
        host.pair(ports, Duration::from_millis(50))
            .expect("the fake trainer pairs")
    });
    host.choose("test-gaps").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).expect("GO starts the ride");
}

/// One tick at the next second, then one pump of whatever the trainer queues
/// next. Returns the snapshot after the pump.
fn second(
    host: &mut SessionHost,
    trainer: &mut FakeTrainer,
    log: &mut InMemoryLog,
    clock: &ManualClock,
    tick: Option<SampleTick>,
) -> (usize, sb_app::SessionSnapshot) {
    clock.advance_ms(1_000);
    with_ports(trainer, log, clock, |ports| host.tick(ports)).unwrap();
    if let Some(tick) = tick {
        trainer.samples.push_back(tick);
    }
    let pumped = with_ports(trainer, log, clock, |ports| host.pump(ports, 1)).unwrap();
    let snapshot = with_ports(trainer, log, clock, |ports| host.snapshot(ports));
    (pumped, snapshot)
}

/// DEV-06, NFR-06: a 5 s silence records start, end and cause, names exactly
/// the four expected samples that did not arrive, keeps the sample sequence
/// contiguous and inserts no synthetic sample. The reader sees the source
/// stale, never a stale value as live.
#[test]
fn a_five_second_silence_records_a_gap_with_start_end_and_cause_and_no_synthetic_sample() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    // Four healthy 1 Hz samples at 1, 2, 3 and 4 s.
    for _ in 0..4 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }
    assert!(host.gaps().is_empty(), "no gap while the samples flow");

    // Silence: the clock runs 5 s on to 9 s and the next sample arrives there.
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let before_sample = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = before_sample
        .live
        .expect("a running ride has a live readout");
    assert!(
        live.power.stale,
        "the source is marked stale at 2 s, not shown as live (LIVE-06)"
    );
    assert_eq!(live.power.age_ms, Some(5_000));
    assert_eq!(
        live.power.value,
        Some(watts(200)),
        "the last value, marked stale"
    );
    assert!(
        host.gaps().is_empty(),
        "the gap is open — recorded with its end when the sample returns"
    );

    trainer.samples.push_back(trainer_tick());
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );

    let gaps = host.gaps().to_vec();
    assert_eq!(gaps.len(), 1, "one gap for the one silent source");
    let gap = &gaps[0];
    assert_eq!(
        gap,
        &RideGap::new(
            power_source(),
            ms(4_000),
            ms(9_000),
            GapCause::NoSample,
            1_000
        )
    );
    assert_eq!(gap.duration_ms(), 5_000);
    assert_eq!(
        gap.missed_samples(),
        vec![ms(5_000), ms(6_000), ms(7_000), ms(8_000)],
        "exactly the four expected 1 Hz samples that did not arrive"
    );
    assert_eq!(gap.missed_count(), 4);

    // The samples around the gap keep their sequence; nothing was inserted.
    let snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(snapshot.state, SessionState::Running);
    assert_eq!(snapshot.ride_id.as_ref(), Some(&ride_id));
    assert_eq!(snapshot.samples, 5, "5 real samples, no synthetic one");
    let record = log
        .read_record(&ride_id)
        .unwrap()
        .expect("the ride is stored");
    assert_eq!(
        record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5],
        "the sequence stays contiguous"
    );
    assert_eq!(
        record
            .samples
            .iter()
            .map(|s| s.at.as_millis())
            .collect::<Vec<_>>(),
        vec![1_000, 2_000, 3_000, 4_000, 9_000],
        "the log holds the real timestamps with a hole where the data is missing"
    );
    assert!(
        record
            .samples
            .iter()
            .all(|s| !(4_000 < s.at.as_millis() && s.at.as_millis() < 9_000)),
        "no synthetic sample was interpolated into the gap"
    );
    assert_eq!(record.gaps, gaps, "the stored gap list round-trips");
}

/// DEV-06: two sources gap independently. A silent heart-rate strap records
/// its own gap while the trainer's power keeps flowing with no gap of its own.
#[test]
fn two_sources_gap_independently() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.add_device(ports, &DeviceId::new("fake-hr"))
            .expect("the strap connects beside the trainer");
    });

    // 1 s: both sources deliver.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(trainer_tick());
    trainer.samples.push_back(strap_tick(142));
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 2)).unwrap(),
        2
    );

    // 2 to 5 s: only the trainer delivers; the strap is silent.
    for _ in 0..4 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }
    // 6 s: the strap returns with a new reading.
    let (pumped, snapshot) = second(
        &mut host,
        &mut trainer,
        &mut log,
        &clock,
        Some(strap_tick(146)),
    );
    assert_eq!(pumped, 1);
    let ride_id = snapshot.ride_id.expect("a ride id exists");

    let gaps = host.gaps();
    assert_eq!(gaps.len(), 1, "only the silent source has a gap");
    assert_eq!(
        gaps[0],
        RideGap::new(
            heart_source(),
            ms(1_000),
            ms(6_000),
            GapCause::NoSample,
            1_000
        )
    );
    assert_eq!(
        gaps[0].missed_samples(),
        vec![ms(2_000), ms(3_000), ms(4_000), ms(5_000)]
    );
    assert!(
        gaps.iter().all(|gap| gap.source != power_source()),
        "the trainer's stream did not gap"
    );

    // The trainer's six samples are all there, in sequence, and the strap's
    // two samples sit beside them: 8 real samples, no synthetic row.
    let record = log.read_record(&ride_id).unwrap().expect("stored ride");
    let powers: Vec<u64> = record
        .samples
        .iter()
        .filter(|s| s.source == power_source())
        .map(|s| s.seq)
        .collect();
    assert_eq!(powers, vec![1, 3, 4, 5, 6]);
    let straps: Vec<u64> = record
        .samples
        .iter()
        .filter(|s| s.source == heart_source())
        .map(|s| s.seq)
        .collect();
    assert_eq!(straps, vec![2, 7]);
    assert_eq!(record.samples.len(), 7);
    assert_eq!(record.gaps, gaps);
}

/// DEV-06, DEV-07: a lost control link records the gap with cause `link_lost`
/// and names the samples missed while the reconnect ladder ran; the sample
/// that returns closes the gap and the sequence stays contiguous.
#[test]
fn a_dropped_link_gaps_with_cause_link_lost_until_a_sample_returns() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    // Three healthy samples at 1, 2 and 3 s.
    for _ in 0..3 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }

    // 4 s: the link drops — the poll errors, the ride keeps running.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err(),
        "the dropped poll surfaces as the error of the tick"
    );
    assert!(host.reconnecting(), "the reconnect ladder took over");

    // The first reconnect attempt (5 s) fails; the second (7 s) succeeds.
    trainer
        .connect_errors
        .push_back(PortError::Disconnected("not yet".into()));
    for second in [5_i64, 6, 7] {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
        if second < 7 {
            assert!(host.reconnecting(), "still reconnecting at {second} s");
        }
    }
    // 7 s: the reconnect tick delivered no sample yet, only the reconnect.
    assert!(!host.reconnecting(), "the second attempt reconnected");
    let before_sample = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    assert_eq!(before_sample.state, SessionState::Running);
    assert_eq!(before_sample.ride_id.as_ref(), Some(&ride_id));
    assert!(
        host.gaps().is_empty(),
        "the gap closes with the returning sample"
    );

    trainer.samples.push_back(trainer_tick());
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );

    let gaps = host.gaps();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0],
        RideGap::new(
            power_source(),
            ms(3_000),
            ms(7_000),
            GapCause::LinkLost,
            1_000
        ),
        "the cause names the lost link, not a quiet sensor"
    );
    assert_eq!(
        gaps[0].missed_samples(),
        vec![ms(4_000), ms(5_000), ms(6_000)]
    );

    let record = log.read_record(&ride_id).unwrap().expect("stored ride");
    assert_eq!(
        record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2, 3, 4],
        "no second ride, no second segment, no synthetic sample"
    );
    assert_eq!(record.samples[3].at, ms(7_000));
    assert_eq!(record.gaps, gaps);
}

/// DEV-06, PLT-22: an OS-suspended stack is stated explicitly — the gap reads
/// `os_suspended`, names the missed samples, and the live readout shows the
/// source stale instead of the last value as live. The next silence after the
/// resume reads `no_sample` again.
#[test]
fn an_os_suspension_gaps_with_cause_os_suspended_and_names_the_missed_samples() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);

    for _ in 0..3 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }
    assert!(!host.stack_suspended());

    // The OS suspends the app and the BLE stack at 3 s; it runs 5 s on.
    host.note_os_suspended();
    assert!(host.stack_suspended(), "the suspended stack is stated");
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let suspended = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = suspended.live.expect("a running ride has a live readout");
    assert!(live.power.stale, "no stale value is shown as live");
    assert_eq!(live.power.age_ms, Some(5_000));

    // The app is back and the sample arrives at 8 s.
    host.note_os_resumed();
    assert!(!host.stack_suspended());
    trainer.samples.push_back(trainer_tick());
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );

    let gaps = host.gaps();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0],
        RideGap::new(
            power_source(),
            ms(3_000),
            ms(8_000),
            GapCause::OsSuspended,
            1_000
        )
    );
    assert_eq!(
        gaps[0].missed_samples(),
        vec![ms(4_000), ms(5_000), ms(6_000), ms(7_000)],
        "the gap list names exactly the samples the suspension missed"
    );
    assert_eq!(gaps[0].cause.word(), "os_suspended");

    // A later silence with the stack back in the foreground reads no_sample.
    clock.advance_ms(6_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(trainer_tick());
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
    let gaps = host.gaps();
    assert_eq!(gaps.len(), 2);
    assert_eq!(
        gaps[1],
        RideGap::new(
            power_source(),
            ms(8_000),
            ms(14_000),
            GapCause::NoSample,
            1_000
        )
    );
}

/// PLT-22, DEV-06, D-APK-12 (7): `note_os_suspended` raises the one standing
/// `Radio suspended` notice — standing-only, no announcement, no action slots,
/// recoverable — and the live readout carries its title and the one body
/// sentence beside the still-stale values (LIVE-06). `note_os_resumed`
/// resolves it, a second suspension raises a fresh record, and the ride end
/// removes it; outside a running ride both calls are no-ops.
#[test]
fn an_os_suspension_raises_one_standing_radio_suspended_notice_and_the_resume_resolves_it() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();

    // Outside a running ride both calls are no-ops: no ride, no notice.
    host.note_os_suspended();
    assert!(!host.stack_suspended());
    assert!(host.notices().is_empty(), "no notice before GO");
    host.note_os_resumed();
    assert!(host.notices().is_empty());

    start(&mut host, &mut trainer, &mut log, &clock);
    for _ in 0..3 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }
    assert!(
        host.notices().is_empty(),
        "no notice while the radio delivers"
    );

    // The OS suspends the stack at 3 s: one standing notice, raised at once.
    host.note_os_suspended();
    let raised: Vec<_> = host
        .notices()
        .iter()
        .filter(|notice| notice.cause == NoticeCause::StackSuspended)
        .collect();
    assert_eq!(raised.len(), 1, "one standing notice, never one per source");
    let notice = raised[0];
    assert_eq!(
        notice.announcement,
        NoticeAnnouncement::StandingOnly,
        "standing from the first millisecond — no announcement"
    );
    assert_eq!(notice.expires_at, notice.raised_at, "no 8 s deadline");
    assert_eq!(notice.state, NoticeState::Raised);
    assert_eq!(notice.actionability, NoticeActionability::Recoverable);
    assert_eq!(notice.action_slots(), None, "no Pause/Sim slots");
    assert!(notice.is_standing());
    let notice_id = notice.id.clone();

    // A second suspension signal while it stands raises no second record.
    host.note_os_suspended();
    assert_eq!(
        host.notices()
            .iter()
            .filter(|notice| notice.cause == NoticeCause::StackSuspended)
            .count(),
        1
    );

    // The live readout carries the notice copy beside the stale values —
    // the last value is never shown as live (LIVE-06).
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let suspended = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    let live = suspended.live.expect("a running ride has a live readout");
    let view = live
        .notices
        .iter()
        .find(|view| view.notice.cause == NoticeCause::StackSuspended)
        .expect("the live readout carries the suspended-radio notice");
    assert_eq!(view.title, "Radio suspended");
    assert_eq!(
        view.body,
        "Uploads are paused while the radio is off — nothing is dropped and no samples were invented."
    );
    assert!(view.notice.is_standing(), "the standing row stays");
    assert!(live.power.stale, "the stale value is not shown as live");
    assert_eq!(live.power.age_ms, Some(5_000));

    // The app is back: the notice resolves (acknowledged system + resolved).
    host.note_os_resumed();
    assert!(!host.stack_suspended());
    let resolved = host
        .notices()
        .iter()
        .find(|notice| notice.id == notice_id)
        .expect("the record stays in the ride's notice list");
    assert_eq!(resolved.state, NoticeState::Resolved);
    assert!(!resolved.is_standing(), "the standing state is gone");
    assert!(host.notices().iter().all(|notice| !notice.is_open()));

    // A second suspension raises a fresh record with its own id.
    host.note_os_suspended();
    let fresh = host
        .notices()
        .iter()
        .find(|notice| notice.is_open() && notice.cause == NoticeCause::StackSuspended)
        .expect("a new standing record");
    assert_ne!(fresh.id, notice_id);

    // The ride end removes the standing notice — no notice outlives its ride.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports))
        .expect("the ride finalises");
    assert!(
        host.notices().is_empty(),
        "the ride end resolves the suspended-radio notice"
    );
}

/// PLT-22, DEV-06: a sample arriving again resumes the suspended stack — the
/// radio is back even before an explicit resume signal — resolves the
/// standing notice, and the gap opened while suspended keeps `os_suspended`
/// and closes with that sample.
#[test]
fn a_sample_arriving_again_resumes_the_suspended_stack_and_resolves_the_notice() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    for _ in 0..3 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }

    host.note_os_suspended();
    assert!(host.stack_suspended());
    assert!(
        host.notices()
            .iter()
            .any(|notice| { notice.is_open() && notice.cause == NoticeCause::StackSuspended })
    );

    // The stack stays suspended for 5 s; the sample at 8 s arrives without a
    // separate resume signal and resumes it.
    clock.advance_ms(5_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(trainer_tick());
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );
    assert!(
        !host.stack_suspended(),
        "a sample arriving again resumes the suspended stack"
    );
    assert!(
        host.notices().iter().all(|notice| !notice.is_open()),
        "the standing notice resolves on the first sample"
    );
    let gaps = host.gaps();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].cause, GapCause::OsSuspended);
    assert_eq!(gaps[0].end, ms(8_000));

    // A later silence with the stack back reads no_sample again.
    clock.advance_ms(6_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(trainer_tick());
    with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap();
    let gaps = host.gaps();
    assert_eq!(gaps.len(), 2);
    assert_eq!(gaps[1].cause, GapCause::NoSample);
}

/// DEV-06: a source still silent when the ride ends has its gap stored with
/// the ride end as `end`, and the record's gap list matches what the host
/// recorded.
#[test]
fn a_gap_still_open_at_the_ride_end_is_stored_with_the_ride_end() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    for _ in 0..2 {
        let (pumped, _) = second(
            &mut host,
            &mut trainer,
            &mut log,
            &clock,
            Some(trainer_tick()),
        );
        assert_eq!(pumped, 1);
    }

    // Nothing arrives for 6 s and the athlete ends the ride at 8 s.
    clock.advance_ms(6_000);
    let finalised = with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports))
        .expect("the ride finalises");
    assert_eq!(finalised.ride, ride_id);

    let gaps = host.gaps();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0],
        RideGap::new(
            power_source(),
            ms(2_000),
            ms(8_000),
            GapCause::NoSample,
            1_000
        )
    );
    assert_eq!(
        gaps[0].missed_samples(),
        vec![ms(3_000), ms(4_000), ms(5_000), ms(6_000), ms(7_000)]
    );

    let record = log.read_record(&ride_id).unwrap().expect("stored ride");
    assert_eq!(record.gaps, gaps, "the stored gap list round-trips");
    assert_eq!(
        record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2],
        "two real samples, no synthetic row for the trailing gap"
    );
    assert_eq!(log.finalised, vec![ride_id]);
}
