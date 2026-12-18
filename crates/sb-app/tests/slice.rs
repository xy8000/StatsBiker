//! The W1 vertical slice, end to end, against doubles.
//!
//! "Pair one trainer, drive one ERG setpoint, append samples" is not a
//! metaphor here: these tests call the same `pair` and `RideSession` the shell
//! calls, and only the four port implementations differ.

use std::time::Duration;

use sb_app::{AppError, RideSession, pair};
use sb_domain::{
    ControlMode, DeviceId, Metric, Millis, PauseEvent, RideHeader, RideId, SourceId,
    StartModeSource, Target, Watt,
};
use sb_ports::{Capabilities, PortError, SampleTick, TrainerPort};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn session<'a>(
    trainer: &'a mut FakeTrainer,
    log: &'a mut InMemoryLog,
    clock: &'a ManualClock,
) -> RideSession<'a> {
    let ride_id = RideId::new("ride-0001").unwrap();
    let mut ride = RideSession::open(trainer, log, clock, ride_id.clone());
    let header = RideHeader::at_start(
        ride_id,
        clock.epoch,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    );
    ride.open_record(&header).expect("the ride header opens");
    ride
}

#[test]
fn pairs_a_controllable_trainer_and_takes_control() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    });
    let paired = pair(&mut trainer, Duration::from_secs(3)).unwrap();
    assert_eq!(paired.device.as_str(), "fake-kickr");
    assert!(paired.control);
    assert_eq!(trainer.state(), sb_domain::DeviceState::Ready);
}

#[test]
fn a_read_only_trainer_pairs_and_records_without_control() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: false,
        power: true,
        ..Default::default()
    });
    let paired = pair(&mut trainer, Duration::from_secs(3)).unwrap();
    assert!(
        !paired.control,
        "DEV-01: read-only is a label, not a failure"
    );
    assert_eq!(trainer.state(), sb_domain::DeviceState::Ready);
}

#[test]
fn no_trainer_is_reported_as_such() {
    let mut trainer = FakeTrainer::new(Capabilities::default());
    trainer.discoverable.clear();
    assert_eq!(
        pair(&mut trainer, Duration::from_secs(2)).unwrap_err(),
        AppError::NoTrainer(2000)
    );
}

#[test]
fn one_setpoint_is_written_and_samples_are_appended_in_order() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    })
    .with_samples(3);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    pair(&mut trainer, Duration::from_secs(3)).unwrap();

    let mut ride = session(&mut trainer, &mut log, &clock);
    // 88 % of 200 W = 176 W, the athlete's sweet spot target (WKT-19).
    ride.apply_target(Target::PercentFtp(88), watts(200))
        .unwrap();
    assert_eq!(ride.setpoint().target(), Some(watts(176)));

    assert_eq!(ride.pump(10).unwrap(), 3);
    assert_eq!(ride.samples().len(), 3);
    assert_eq!(
        ride.samples().iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert!(ride.samples().windows(2).all(|w| w[0].at <= w[1].at));
    drop(ride);
    assert_eq!(trainer.last_write(), Some(watts(176)));
}

/// A speed reading arrives through the same port as every other metric and is
/// appended as a sample carrying its value under `SourceId(device,
/// Metric::Speed)` — the reading is recorded, not dropped at the use-case
/// boundary (DEV-02, DATA-01, ADR-0009).
#[test]
fn a_speed_reading_is_appended_as_a_sample_with_its_value() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    });
    trainer.samples.push_back(SampleTick {
        source: SourceId::new(DeviceId::new("fake-csc"), Metric::Speed),
        at: Millis::ZERO,
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: Some(34),
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let mut ride = session(&mut trainer, &mut log, &clock);

    assert_eq!(ride.pump(10).unwrap(), 1);
    let stored = ride.samples().to_vec();
    drop(ride);
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].source.device.as_str(), "fake-csc");
    assert_eq!(stored[0].source.metric, Metric::Speed);
    assert_eq!(stored[0].speed_kmh, Some(34));
    assert_eq!(
        (
            stored[0].power,
            stored[0].cadence_rpm,
            stored[0].heart_rate_bpm
        ),
        (None, None, None),
        "a speed sample carries no other metric"
    );
    assert_eq!(
        log.batches[0], stored,
        "the same sample reached the durable append (NFR-02)"
    );
}

#[test]
fn one_pump_is_one_transaction() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    })
    .with_samples(5);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut ride = session(&mut trainer, &mut log, &clock);

    ride.pump(10).unwrap();
    assert_eq!(
        log.batches.len(),
        1,
        "five samples, one durable append (NFR-02)"
    );
    assert_eq!(log.batches[0].len(), 5);
}

#[test]
fn pause_writes_twenty_percent_and_freezes_the_clock() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut ride = session(&mut trainer, &mut log, &clock);

    ride.write_target(watts(200)).unwrap();
    clock.advance_ms(10_000);
    assert_eq!(ride.ride_time().as_millis(), 10_000);

    assert_eq!(ride.pause().unwrap(), watts(40));

    clock.advance_ms(30_000);
    assert_eq!(
        ride.ride_time().as_millis(),
        10_000,
        "pause freezes the workout clock"
    );

    let resume = ride.resume().unwrap();
    assert_eq!(
        resume.target,
        watts(200),
        "resume restores the full target at once"
    );
    assert_eq!(
        resume.lead_in_ends.as_millis(),
        45_000,
        "the 5 s lead-in starts at Continue on the monotonic clock"
    );
    assert_eq!(
        ride.ride_time().as_millis(),
        10_000,
        "Continue does not move the workout clock"
    );

    clock.advance_ms(1_000);
    assert_eq!(
        ride.tick(),
        None,
        "the lead-in has not cleared after one second"
    );
    assert_eq!(
        ride.ride_time().as_millis(),
        10_000,
        "the workout clock stays frozen through the lead-in"
    );

    clock.advance_ms(3_999);
    assert_eq!(ride.tick(), None, "4 999 ms is still inside the lead-in");
    assert_eq!(
        ride.ride_time().as_millis(),
        10_000,
        "still frozen just before the 5 000 ms clear"
    );

    clock.advance_ms(1);
    assert_eq!(
        ride.tick(),
        Some(PauseEvent::LeadInComplete),
        "the lead-in clears at 5 000 ms on the monotonic clock"
    );
    assert_eq!(
        ride.ride_time().as_millis(),
        10_000,
        "the resumed interval keeps the time the pause froze"
    );

    clock.advance_ms(1_000);
    assert_eq!(
        ride.ride_time().as_millis(),
        11_000,
        "time resumes only after the clear"
    );
    drop(ride);
    assert_eq!(
        &trainer.writes[..],
        &[watts(200), watts(40), watts(200)],
        "the paused write is 20 %, the resumed write is the full target"
    );
}

#[test]
fn the_lead_in_moves_no_block_boundary_and_samples_start_at_the_clear() {
    const BLOCK_BOUNDARY_MS: i64 = 12_000;

    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    })
    .with_samples(2);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut ride = session(&mut trainer, &mut log, &clock);

    ride.write_target(watts(200)).unwrap();
    clock.advance_ms(10_000);
    ride.pause().unwrap();
    clock.advance_ms(20_000);

    let resume = ride.resume().unwrap();
    assert_eq!(
        resume.lead_in_ends.as_millis(),
        35_000,
        "Continue at 30 000 ms opens a 5 s lead-in"
    );
    clock.advance_ms(5_000);
    assert_eq!(ride.tick(), Some(PauseEvent::LeadInComplete));

    // Samples resumed after the clear carry the frozen workout time: the first
    // one is written at 10 000 ms, where the pause stopped the clock, not at
    // the tap or at the end of the lead-in.
    assert_eq!(ride.pump(1).unwrap(), 1);
    clock.advance_ms(1_000);
    assert_eq!(ride.pump(1).unwrap(), 1);
    assert_eq!(
        ride.samples()
            .iter()
            .map(|s| s.at.as_millis())
            .collect::<Vec<_>>(),
        vec![10_000, 11_000],
        "samples start at the clear, not at Continue"
    );

    // A boundary 2 s ahead of the frozen clock does not move under the pause
    // or the lead-in: it is still 2 s of workout time away at the clear.
    assert_eq!(ride.ride_time().as_millis(), 11_000);
    assert!(
        ride.ride_time().as_millis() < BLOCK_BOUNDARY_MS,
        "the block boundary did not move on the workout clock"
    );
    clock.advance_ms(999);
    assert_eq!(
        ride.ride_time().as_millis(),
        11_999,
        "one millisecond before the boundary"
    );
    clock.advance_ms(1);
    assert_eq!(
        ride.ride_time().as_millis(),
        BLOCK_BOUNDARY_MS,
        "the boundary arrives after exactly the paused amount of workout time"
    );
}

#[test]
fn a_transient_refusal_does_not_lose_the_ride() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    });
    trainer.fail_next = Some(PortError::Timeout(2_000));
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut ride = session(&mut trainer, &mut log, &clock);

    let err = ride.write_target(watts(200)).unwrap_err();
    assert!(err.is_retryable(), "a timeout is transient (ERG-01)");
    assert_eq!(trainer.writes.len(), 0);
}

#[test]
fn a_permanent_refusal_is_not_retried() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    });
    trainer.fail_next = Some(PortError::Rejected {
        code: 3,
        permanent: true,
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut ride = session(&mut trainer, &mut log, &clock);
    assert!(!ride.write_target(watts(200)).unwrap_err().is_retryable());
}

#[test]
fn finishing_finalises_exactly_once() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    })
    .with_samples(4);
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(0);
    let mut ride = session(&mut trainer, &mut log, &clock);

    ride.pump(2).unwrap();
    let first = ride.finish().unwrap();
    assert_eq!(first.last_seq, 2);
    // DATA-02: finalising again returns the same summary, not a new one.
    assert_eq!(ride.finish().unwrap(), first);
    // ...and the log is immutable afterwards, even with samples still queued.
    assert!(
        ride.pump(2).is_err(),
        "a finalised log refuses new samples (DATA-02)"
    );
    assert_eq!(
        trainer.releases, 0,
        "WKT-22: no release, the trainer keeps its resistance"
    );
}
