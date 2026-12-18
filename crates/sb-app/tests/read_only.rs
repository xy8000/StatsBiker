//! BE-14 — DEV-01 read-only trainer: FTMS without Control Point is a label,
//! not a failure. Pairing succeeds, every control write is refused with the
//! labelled reason and reaches no port, and the ride still starts and records
//! samples.

use std::time::Duration;

use sb_app::{
    MissingCharacteristic, MissingCharacteristics, SessionHost, SessionPorts, SessionSettings,
    SessionState, WorkoutLibrary, pair,
};
use sb_domain::{SetpointState, Watt};
use sb_ports::{PortError, TrainerPort};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in-range watt")
}

#[test]
fn a_read_only_testkit_trainer_pairs_refuses_writes_and_records_the_ride() {
    let mut trainer = FakeTrainer::read_only().with_samples(3);
    let reason = MissingCharacteristic::ControlPoint.reason();

    // Pairing succeeds: a trainer without Control Point is labelled read-only,
    // never refused (DEV-01).
    let paired = pair(&mut trainer, Duration::from_secs(3)).expect("pairing succeeds");
    assert!(!paired.control, "read-only is control = false");
    assert_eq!(paired.read_only_reason(), Some(reason));
    assert!(
        paired
            .capabilities
            .missing
            .contains(MissingCharacteristics::CONTROL_POINT),
        "the missing Control Point is named"
    );
    assert!(
        paired.capabilities.power && paired.capabilities.cadence,
        "recording stays allowed: the Feature still reports power and cadence"
    );

    // No failure path calls a write first: pairing checked the capability and
    // neither requested control nor wrote a target.
    assert_eq!(
        trainer.control_requests, 0,
        "pairing must not call Request Control on a read-only trainer"
    );
    assert!(trainer.writes.is_empty(), "pairing must not write a target");

    // A control write itself is refused with the labelled reason and writes
    // nothing.
    assert_eq!(
        trainer.request_control(),
        Err(PortError::Unsupported(reason))
    );
    assert_eq!(
        trainer.set_target(watts(200)),
        Err(PortError::Unsupported(reason))
    );
    assert_eq!(trainer.release(), Err(PortError::Unsupported(reason)));
    assert!(trainer.writes.is_empty(), "no write reached the trainer");

    // The use case starts a record-only ride: the clock and the record run,
    // no setpoint is written.
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
        .with_trainer_capabilities(&paired.capabilities);
    host.choose("starter-vo2max-30-15")
        .expect("the 30 min starter is in the library");
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_797_444_000_000);
    {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);

        let running = host.go(&mut ports).expect("GO starts a record-only ride");
        assert_eq!(running.state, SessionState::Running);
        assert_eq!(
            running.written_target_w, None,
            "no setpoint was written to the read-only trainer"
        );
        assert_eq!(running.setpoint, SetpointState::Idle);
        assert!(!running.enforcing);

        assert_eq!(host.pump(&mut ports, 3).expect("samples record"), 3);
        assert_eq!(host.snapshot(&mut ports).samples, 3);

        // Pause and resume freeze the clock but write no setpoint either.
        clock.advance_ms(5_000);
        let paused = host.pause(&mut ports).expect("pause the record-only ride");
        assert!(paused.paused);
        assert_eq!(paused.written_target_w, None);
        let resumed = host
            .resume(&mut ports)
            .expect("resume the record-only ride");
        assert!(!resumed.paused);
        assert!(resumed.in_lead_in);
        assert_eq!(resumed.written_target_w, None);

        host.finish(&mut ports).expect("the ride finalises");
    }

    assert_eq!(log.finalised.len(), 1);
    assert_eq!(log.batches.len(), 1, "one durable batch per pump (NFR-02)");
    assert_eq!(log.batches[0].len(), 3);
    assert!(
        trainer.writes.is_empty(),
        "no setpoint reached the read-only trainer across the whole ride"
    );
    assert_eq!(
        trainer.control_requests, 1,
        "only the explicit refusal check above ever requested control"
    );
}
