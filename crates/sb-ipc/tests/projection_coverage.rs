//! Coverage of the two `sb-ipc` projections the contract suite never reached:
//! the live-row projection `SampleDto::from(&sb_domain::Sample)` and the
//! live session projection `ride_state(&sb_app::RideSession)`.
//!
//! RC-13 adds the setup contract's lines to `crates/sb-ipc/src/lib.rs` while
//! its golden tests live under `tests/`, which `cargo llvm-cov` excludes from
//! the report by default — the reported ratio only holds when the library's
//! own mapping lines are exercised from a test binary. No wall clock, no I/O:
//! the session reads the manual clock double.

use sb_app::{Capabilities, RideSession};
use sb_domain::{DeviceId, Metric, Millis, RideId, Sample, SourceId, Watt};
use sb_ipc::{SampleDto, ride_state};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("a valid watt value")
}

fn source() -> SourceId {
    SourceId::new(DeviceId::new("fake-kickr"), Metric::Power)
}

#[test]
fn sample_dto_projects_the_live_row_and_carries_no_speed_field() {
    let sample = Sample {
        seq: 7,
        at: Millis::from_millis(4_500),
        source: source(),
        power: Some(watts(210)),
        cadence_rpm: Some(88),
        heart_rate_bpm: Some(142),
        speed_kmh: Some(32),
    };

    let dto = SampleDto::from(&sample);
    assert_eq!(dto.seq, 7);
    assert_eq!(dto.t_ms, 4_500);
    assert_eq!(dto.power_w, Some(210));
    assert_eq!(dto.cadence_rpm, Some(88));
    assert_eq!(dto.heart_rate_bpm, Some(142));

    // The projection deliberately carries no speed: no v0.1 screen plots it
    // (ADR-0009) and the reading leaves the app through the export.
    let json = serde_json::to_value(&dto).expect("the row serialises");
    assert_eq!(
        json.as_object().expect("an object").len(),
        5,
        "seq, tMs, powerW, cadenceRpm, heartRateBpm — and nothing else"
    );
    assert!(json.get("speedKmh").is_none());
}

#[test]
fn ride_state_projects_a_just_opened_session() {
    let mut trainer = FakeTrainer::new(Capabilities {
        control: true,
        power: true,
        ..Default::default()
    });
    let mut log = InMemoryLog::default();
    let clock = ManualClock::new(1_792_596_000_000);
    let ride = RideId::new("ride-1792596000000").expect("a valid ride id");
    let session = RideSession::open(&mut trainer, &mut log, &clock, ride);
    clock.advance_ms(2_500);

    let dto = ride_state(&session);
    assert_eq!(dto.ride_id, "ride-1792596000000");
    assert_eq!(dto.setpoint, "idle");
    assert_eq!(dto.elapsed_ms, 2_500);
    assert_eq!(dto.target_w, None);
    assert!(!dto.paused);
    assert!(!dto.enforcing);
    assert_eq!(dto.samples, 0);

    let json = serde_json::to_value(&dto).expect("the view serialises");
    assert_eq!(json["setpoint"], "idle");
    assert!(json["targetW"].is_null());
}
