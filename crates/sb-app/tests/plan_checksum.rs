//! BE-25 — plan checksum: preview equals execution (WKT-10).
//!
//! What these tests pin:
//! * the checksum the pre-ride check carries is the one the started ride
//!   executes and the one its immutable header records;
//! * a repeat adjustment changes the preview checksum, and the started ride
//!   carries the adjusted plan object — the previewed one, never a re-parse;
//! * two previews of the same template and repeat count agree;
//! * a free ride has no plan and therefore no checksum in its header.

use sb_app::{SessionHost, SessionPorts, SessionSettings, SessionState, WorkoutLibrary};
use sb_domain::PlanChecksum;
use sb_ports::Capabilities;
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn host() -> SessionHost {
    SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default())
}

fn trainer() -> FakeTrainer {
    FakeTrainer::new(Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Default::default()
    })
}

#[test]
fn the_previewed_checksum_is_the_checksum_of_the_started_plan_and_the_ride_header() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);

    let chosen = host.choose("starter-sweet-spot-3x20").unwrap();
    let before = chosen.plan.checksum();
    let adjusted = host.set_repeats(5).unwrap();
    let previewed = adjusted.plan.checksum();
    assert_ne!(
        before, previewed,
        "a repeat adjustment changes the checksum"
    );
    assert_eq!(
        PlanChecksum::parse(&previewed.to_string()),
        Some(previewed),
        "the preview checksum is the canonical text form"
    );
    assert_eq!(
        host.pre_ride().unwrap().plan.checksum(),
        previewed,
        "the re-read pre-ride check shows the adjusted plan's checksum"
    );

    let running = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.go(&mut ports).unwrap()
    };
    assert_eq!(host.state(), SessionState::Running);
    let executed = running
        .plan
        .as_ref()
        .expect("a planned ride executes a plan");
    assert_eq!(
        executed, &adjusted.plan,
        "the executed plan is the previewed plan object"
    );
    assert_eq!(executed.checksum(), previewed);
    assert_eq!(host.current_plan(), Some(executed));
    // BE-03: the immutable header records the checksum.
    let header = log.headers.first().expect("GO opened the ride record");
    assert_eq!(header.plan_checksum, Some(previewed));
    assert_eq!(
        header.plan_checksum.map(|c| c.to_string()),
        Some(previewed.to_string())
    );
}

#[test]
fn the_same_template_and_repeat_count_yield_the_same_checksum() {
    let mut a = host();
    a.choose("starter-over-under-3x12").unwrap();
    let va = a.set_repeats(4).unwrap();

    let mut b = host();
    b.choose("starter-over-under-3x12").unwrap();
    let vb = b.set_repeats(4).unwrap();

    assert_eq!(va.plan, vb.plan);
    assert_eq!(va.plan.checksum(), vb.plan.checksum());
}

#[test]
fn a_free_ride_has_no_plan_checksum() {
    let mut host = host();
    let mut trainer = trainer();
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_766_000_000_000);
    let running = {
        let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
        host.start_free_ride(&mut ports).unwrap()
    };
    assert!(running.plan.is_none());
    let header = log.headers.first().expect("the free ride opened a record");
    assert!(header.free_ride);
    assert_eq!(header.plan_checksum, None);
}
