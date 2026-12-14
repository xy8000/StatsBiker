//! The W1 vertical slice, end to end, against doubles.
//!
//! "Pair one trainer, drive one ERG setpoint, append samples" is not a
//! metaphor here: these tests call the same `pair` and `RideSession` the shell
//! calls, and only the four port implementations differ.

use std::time::Duration;

use sb_app::{AppError, RideSession, pair};
use sb_domain::{RideId, Target, Watt};
use sb_ports::{Capabilities, PortError, TrainerPort};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(v: u16) -> Watt {
    Watt::new(v).unwrap()
}

fn session<'a>(
    trainer: &'a mut FakeTrainer,
    log: &'a mut InMemoryLog,
    clock: &'a ManualClock,
) -> RideSession<'a> {
    RideSession::open(trainer, log, clock, RideId::new("ride-0001").unwrap())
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
    assert_eq!(ride.ride_time().as_millis(), 10_000);
    clock.advance_ms(1_000);
    assert_eq!(
        ride.ride_time().as_millis(),
        11_000,
        "time resumes after the pause"
    );
    drop(ride);
    assert_eq!(
        &trainer.writes[..],
        &[watts(200), watts(40), watts(200)],
        "the paused write is 20 %, the resumed write is the full target"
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
