//! BE-20 — DEV-10, ERG-04: the per-ride connection log is a projection of the
//! events the ride's state machines already record, written through the ride
//! record, and holds every logged event exactly once.
//!
//! * A setpoint refusal with the device's error code, the fault decision it
//!   produced and the notice raised for it each appear once — the same rows as
//!   `setpoint_attempts()`, `fault_events()` and `notice_log()`;
//! * a sensor connected mid-ride appears as its device state moves, the same
//!   rows as `devices().transitions()`;
//! * the drop/reconnect case adds the reconnect attempts and the device moves
//!   (`lost`, `reconnecting`, `ready`);
//! * the log round-trips through `read_record` and nothing is logged twice.

use std::time::Duration;

use sb_app::{SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    AttemptOutcome, ConnectionLogEntry, ConnectionLogEvent, DeviceId, DeviceState, Fault,
    FaultClass, FaultEvent, Millis, NoticeLogEvent, ReconnectAttempt, Segment, SegmentKind, Target,
    TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ports::{Capabilities, PortError, RideLogPort, SampleTick};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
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

fn template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("test-connection-log").unwrap(),
        "Connection log test",
        "Warm-up then work for the BE-20 connection-log tests.",
        false,
        None,
        vec![
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Warmup,
                label: "Warm-up".into(),
                duration_s: 10,
                target: TargetSpec::Power(Target::PercentFtp(50)),
                cadence_rpm: None,
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Work".into(),
                duration_s: 60,
                target: TargetSpec::Power(Target::PercentFtp(100)),
                cadence_rpm: None,
            }),
        ],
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
    host.choose("test-connection-log").unwrap();
    with_ports(trainer, log, clock, |ports| host.go(ports)).expect("GO starts the ride");
}

fn power_tick() -> SampleTick {
    SampleTick {
        source: sb_domain::SourceId::new(DeviceId::new("fake-kickr"), sb_domain::Metric::Power),
        at: Millis::ZERO,
        power: Some(watts(100)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// ERG-04, DEV-10: the setpoint refusal (with its error code), the fault
/// decision, the notice transition and the sensor connect each appear once in
/// the in-memory log and in the stored record — projected from the same event
/// lists the state machines hold.
#[test]
fn the_connection_log_projects_the_state_machine_events_once_into_the_ride_record() {
    let mut trainer =
        FakeTrainer::new(controllable()).with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);

    // A sensor connects mid-ride: the registry records connecting and ready.
    with_ports(&mut trainer, &mut log, &clock, |ports| {
        host.add_device(ports, &DeviceId::new("fake-hr"))
            .expect("the sensor connects beside the trainer")
    });

    // The warm-up boundary write is refused with FTMS invalid parameter (2):
    // the setpoint attempt, the fault decision and the notice raised on the
    // next observation all belong in the connection log.
    clock.advance_ms(10_000);
    trainer.fail_next = Some(PortError::Rejected {
        code: 2,
        permanent: true,
    });
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    let _snapshot = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));

    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    let log_entries = host.connection_log().to_vec();
    let attempts = host.setpoint_attempts().to_vec();
    let faults = host.fault_events().to_vec();
    let notices = host.notice_log().to_vec();

    // Every setpoint attempt is in the log exactly once, with its outcome and
    // device error code.
    let setpoint_entries: Vec<&ConnectionLogEntry> = log_entries
        .iter()
        .filter(|entry| entry.kind() == "setpoint")
        .collect();
    assert_eq!(setpoint_entries.len(), attempts.len());
    let mut expected_setpoint: Vec<ConnectionLogEntry> = attempts
        .iter()
        .map(ConnectionLogEntry::from_setpoint_attempt)
        .collect();
    expected_setpoint.sort_by_key(|entry| entry.at.as_millis());
    assert_eq!(
        setpoint_entries
            .iter()
            .map(|entry| (*entry).clone())
            .collect::<Vec<_>>(),
        expected_setpoint
    );
    let refused = setpoint_entries
        .iter()
        .find(|entry| {
            matches!(
                entry.event,
                ConnectionLogEvent::SetpointWrite {
                    outcome: AttemptOutcome::Refused { .. },
                    ..
                }
            )
        })
        .expect("the refused write is logged");
    match &refused.event {
        ConnectionLogEvent::SetpointWrite {
            target,
            write,
            outcome,
        } => {
            assert_eq!(*target, watts(200));
            assert_eq!(*write, 1);
            assert_eq!(
                *outcome,
                AttemptOutcome::Refused {
                    code: Some(2),
                    permanent: true
                },
                "ERG-04: the device error code is in the connection log"
            );
        }
        other => panic!("expected a setpoint row, got {other:?}"),
    }

    // Every fault decision is in the log exactly once (the permanent refusal
    // is `invalid_parameter`, `permanent`).
    let fault_entries: Vec<ConnectionLogEntry> = log_entries
        .iter()
        .filter(|entry| entry.kind() == "fault")
        .cloned()
        .collect();
    let expected_faults: Vec<ConnectionLogEntry> = faults
        .iter()
        .map(ConnectionLogEntry::from_fault_event)
        .collect();
    assert_eq!(fault_entries, expected_faults);
    match faults.first() {
        Some(FaultEvent::Detected { fault, class, .. }) => {
            assert_eq!(*fault, Fault::InvalidParameter);
            assert_eq!(*class, FaultClass::Permanent);
        }
        other => panic!("expected a fault detection, got {other:?}"),
    }

    // Every notice transition is in the log exactly once — the raised notice
    // from the same `NoticeBook::log` the state machine holds.
    let notice_entries: Vec<ConnectionLogEntry> = log_entries
        .iter()
        .filter(|entry| entry.kind() == "notice")
        .cloned()
        .collect();
    let expected_notices: Vec<ConnectionLogEntry> = notices
        .iter()
        .map(ConnectionLogEntry::from_notice_log_entry)
        .collect();
    assert_eq!(notice_entries, expected_notices);
    assert!(
        notices
            .iter()
            .any(|entry| entry.event == NoticeLogEvent::Raised)
    );

    // The mid-ride connect is logged as two device moves: connecting → ready.
    let device_entries: Vec<&ConnectionLogEntry> = log_entries
        .iter()
        .filter(|entry| entry.kind() == "device")
        .collect();
    assert_eq!(
        device_entries
            .iter()
            .filter_map(|entry| match &entry.event {
                ConnectionLogEvent::DeviceState { device, from, to }
                    if device.as_str() == "fake-hr" =>
                {
                    Some((*from, *to))
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![
            (DeviceState::Idle, DeviceState::Connecting),
            (DeviceState::Connecting, DeviceState::Ready)
        ],
        "the sensor connect is in the connection log"
    );

    // No reconnect attempt occurred, and the log holds no extra entry: the
    // entry count is exactly the sum of the source event counts.
    assert!(host.reconnect_attempts().is_empty());
    assert_eq!(
        log_entries.len(),
        attempts.len() + faults.len() + notices.len() + device_entries.len(),
        "every logged event appears exactly once"
    );
    // Timestamps are non-decreasing in stored order.
    assert!(
        log_entries
            .windows(2)
            .all(|pair| pair[0].at.as_millis() <= pair[1].at.as_millis()),
        "the log is in event order"
    );

    // Finishing writes the last events and finalises: the stored record
    // round-trips the whole log and the samples are untouched by it.
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();
    let record = log
        .read_record(&ride_id)
        .unwrap()
        .expect("the ride is stored");
    assert_eq!(record.connection_log, host.connection_log());
    assert_eq!(record.connection_log, log_entries);
    assert_eq!(
        log.connection_entries
            .iter()
            .filter(|(id, _)| id == &ride_id)
            .map(|(_, entry)| entry.clone())
            .collect::<Vec<_>>(),
        log_entries
    );
}

/// DEV-07, DEV-10: a dropped link reconnects on the backoff ladder; every
/// reconnect attempt and the device's `lost`, `reconnecting` and `ready`
/// moves appear once in the connection log and round-trip through the record.
#[test]
fn reconnect_attempts_and_device_moves_appear_once_in_the_connection_log() {
    let mut trainer = FakeTrainer::new(controllable());
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(EPOCH_MS);
    let mut host = host();
    start(&mut host, &mut trainer, &mut log, &clock);
    let ride_id = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports))
        .ride_id
        .expect("a ride id exists");

    // 1 s: a healthy sample.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer.samples.push_back(power_tick());
    assert_eq!(
        with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).unwrap(),
        1
    );

    // 2 s: the link drops. The first reconnect attempt (at 3 s) fails; the
    // second (at 5 s) succeeds.
    clock.advance_ms(1_000);
    with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("link dropped".into()));
    assert!(with_ports(&mut trainer, &mut log, &clock, |ports| host.pump(ports, 1)).is_err());
    trainer
        .connect_errors
        .push_back(PortError::Disconnected("not yet".into()));
    for _ in 0..3 {
        clock.advance_ms(1_000);
        with_ports(&mut trainer, &mut log, &clock, |ports| host.tick(ports)).unwrap();
    }
    let _ = with_ports(&mut trainer, &mut log, &clock, |ports| host.snapshot(ports));
    with_ports(&mut trainer, &mut log, &clock, |ports| host.finish(ports)).unwrap();

    let log_entries = host.connection_log().to_vec();
    let attempts = host.reconnect_attempts().to_vec();
    assert_eq!(attempts.len(), 2, "one failed, one successful attempt");
    let reconnect_entries: Vec<ConnectionLogEntry> = log_entries
        .iter()
        .filter(|entry| entry.kind() == "reconnect")
        .cloned()
        .collect();
    let expected: Vec<ConnectionLogEntry> = attempts
        .iter()
        .map(ConnectionLogEntry::from_reconnect_attempt)
        .collect();
    assert_eq!(reconnect_entries, expected);
    assert!(matches!(
        &reconnect_entries[0].event,
        ConnectionLogEvent::Reconnect(ReconnectAttempt {
            outcome: sb_domain::ReconnectOutcome::Failed { .. },
            ..
        })
    ));

    let control_device_events: Vec<(DeviceState, DeviceState)> = log_entries
        .iter()
        .filter_map(|entry| match &entry.event {
            ConnectionLogEvent::DeviceState { device, from, to }
                if device.as_str() == "fake-kickr" =>
            {
                Some((*from, *to))
            }
            _ => None,
        })
        .collect();
    assert!(
        control_device_events.contains(&(DeviceState::Ready, DeviceState::Lost)),
        "the disconnect is logged as ready → lost: {control_device_events:?}"
    );
    assert!(
        control_device_events.contains(&(DeviceState::Lost, DeviceState::Reconnecting)),
        "the reconnecting state is logged"
    );
    assert!(
        control_device_events
            .iter()
            .any(|(_, to)| *to == DeviceState::Ready),
        "the reconnect back to ready is logged"
    );

    let record = log.read_record(&ride_id).unwrap().expect("stored ride");
    assert_eq!(record.connection_log, log_entries);
}
