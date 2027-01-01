//! SYNC-18 — the short-ride end decision contract: the tagged `outcome` of
//! `end_workout`, the `discard` / `save` words of the athlete's answer and
//! the answer DTO's two shapes.
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_app::{Capabilities, SessionHost, SessionPorts, SessionSettings, WorkoutLibrary};
use sb_domain::{
    ControlMode, DeviceId, EndedBy, InterventionKind, Metric, Millis, RideHeader, RideId,
    RideIntervention, RideRecord, Sample, SourceId, StartModeSource, Watt, summarize_ride,
};
use sb_ipc::{EndDecisionAnswerDto, EndDecisionDto, EndWorkoutDto, session_state, summary_dto};
use sb_testkit::{FakeTrainer, InMemoryLog, ManualClock};

const DECISION_REQUIRED_GOLDEN: &str =
    include_str!("golden/end_workout_decision_required_dto.json");
const DISCARD_GOLDEN: &str = include_str!("golden/end_decision_dto_discard.json");
const SAVE_GOLDEN: &str = include_str!("golden/end_decision_dto_save.json");

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// A one-minute free ride, finalised: the summary the `save` path answers.
fn saved_summary() -> sb_ipc::SummaryDto {
    let header = RideHeader::at_start(
        RideId::new("ride-short-0001").unwrap(),
        1_797_444_000_000,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_free_ride();
    let record = RideRecord {
        header,
        interventions: vec![RideIntervention::new(
            Millis::from_millis(60_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        )],
        samples: vec![Sample {
            seq: 1,
            at: Millis::from_millis(1_000),
            source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
            power: Some(Watt::new(180).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(140),
            speed_kmh: None,
        }],
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };
    summary_dto(&summarize_ride(&record, None, true), &[])
}

#[test]
fn sync18_the_decision_requirement_serialises_as_the_tagged_outcome() {
    let json = serde_json::to_value(EndWorkoutDto::DecisionRequired).unwrap();
    assert_golden(json.clone(), DECISION_REQUIRED_GOLDEN);
    assert_eq!(json["outcome"], "decisionRequired");
    assert_eq!(
        sorted_keys(&json),
        ["outcome"],
        "no ride facts before the choice"
    );
}

#[test]
fn sync18_the_athletes_answer_words_are_discard_and_save() {
    assert_golden(
        serde_json::to_value(EndDecisionDto::Discard).unwrap(),
        DISCARD_GOLDEN,
    );
    assert_golden(
        serde_json::to_value(EndDecisionDto::Save).unwrap(),
        SAVE_GOLDEN,
    );
    for (raw, decision) in [
        ("\"discard\"", EndDecisionDto::Discard),
        ("\"save\"", EndDecisionDto::Save),
    ] {
        let parsed: EndDecisionDto = serde_json::from_str(raw).expect("a known word parses");
        assert_eq!(parsed, decision);
    }
    // An unknown word is refused: the core accepts only the two actions.
    assert!(serde_json::from_str::<EndDecisionDto>("\"keep\"").is_err());
    assert!(serde_json::from_str::<EndDecisionDto>("\"Discard\"").is_err());
}

#[test]
fn sync18_a_finished_end_workout_carries_the_summary_under_the_outcome_tag() {
    let summary = saved_summary();
    let json = serde_json::to_value(EndWorkoutDto::Finished {
        summary: Box::new(summary.clone()),
    })
    .unwrap();
    assert_eq!(json["outcome"], "finished");
    assert_eq!(sorted_keys(&json), ["outcome", "summary"]);
    assert_eq!(json["summary"], serde_json::to_value(&summary).unwrap());
}

#[test]
fn sync18_the_answer_carries_the_summary_on_save_and_the_idle_session_on_discard() {
    let summary = saved_summary();
    let saved = serde_json::to_value(EndDecisionAnswerDto::Saved {
        summary: Box::new(summary.clone()),
    })
    .unwrap();
    assert_eq!(saved["outcome"], "saved");
    assert_eq!(sorted_keys(&saved), ["outcome", "summary"]);
    assert_eq!(saved["summary"], serde_json::to_value(&summary).unwrap());

    // The discard answer carries the idle session snapshot with no ride.
    let clock = ManualClock::new(1_797_444_000_000);
    let mut trainer = FakeTrainer::new(Capabilities::default());
    let mut log = InMemoryLog::default();
    let mut host = SessionHost::new(WorkoutLibrary::starter(), SessionSettings::default());
    let mut ports = SessionPorts::new(&mut trainer, &mut log, &clock);
    let idle = session_state(&host.snapshot(&mut ports));
    let discarded = serde_json::to_value(EndDecisionAnswerDto::Discarded {
        session: Box::new(idle.clone()),
    })
    .unwrap();
    assert_eq!(discarded["outcome"], "discarded");
    assert_eq!(sorted_keys(&discarded), ["outcome", "session"]);
    assert_eq!(discarded["session"], serde_json::to_value(&idle).unwrap());
    assert_eq!(discarded["session"]["state"], "idle");
    assert!(discarded["session"]["rideId"].is_null());
}
