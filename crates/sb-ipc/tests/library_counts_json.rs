//! BE-23 — the library read contract reports the load counts of the folder
//! library (WKT-13): `loadedCount` and `failedCount`, including the path with
//! failures. Every golden file is the exact JSON the UI receives: an added,
//! renamed or dropped field fails the test.

use sb_app::WorkoutLibrary;
use sb_domain::{
    Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ipc::library_dto;
use sb_testkit::InMemoryLibrary;

const LIBRARY_GOLDEN: &str = include_str!("golden/workout_library_dto.json");
const LIBRARY_FAILED_GOLDEN: &str = include_str!("golden/workout_library_failed_dto.json");

fn own_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("own-steady").unwrap(),
        "Own Steady",
        "Ten minutes at 70 % FTP.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Steady,
            label: "10 min at 70 %".to_owned(),
            duration_s: 600,
            target: TargetSpec::Power(Target::PercentFtp(70)),
            cadence_rpm: Some(90),
        })],
    )
    .unwrap()
}

fn library_with(failed: u32) -> WorkoutLibrary {
    WorkoutLibrary::load(&InMemoryLibrary::new([own_template()]).with_failed(failed))
        .expect("the source answers")
}

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

#[test]
fn library_dto_golden_carries_loaded_and_failed_counts() {
    let dto = library_dto(&library_with(0), None, Watt::saturating(200));
    assert_eq!(dto.loaded_count, 1);
    assert_eq!(dto.failed_count, 0);
    let actual = serde_json::to_value(&dto).unwrap();
    assert_eq!(actual["loadedCount"], 1);
    assert_eq!(actual["failedCount"], 0);
    assert_golden(actual, LIBRARY_GOLDEN);
}

#[test]
fn library_dto_golden_pins_the_failure_path_with_a_non_zero_failed_count() {
    let dto = library_dto(&library_with(3), None, Watt::saturating(200));
    assert_eq!(dto.loaded_count, 1, "the valid file still loads");
    assert_eq!(
        dto.failed_count, 3,
        "WKT-13: three of four templates failed"
    );
    let actual = serde_json::to_value(&dto).unwrap();
    assert_eq!(actual["loadedCount"], 1);
    assert_eq!(actual["failedCount"], 3);
    assert_golden(actual, LIBRARY_FAILED_GOLDEN);
}

#[test]
fn the_library_dto_counts_match_the_library_it_was_built_from() {
    // The shell's library is the seeded folder: five starters, no failure.
    let dto = library_dto(&WorkoutLibrary::starter(), None, Watt::saturating(200));
    assert_eq!(dto.loaded_count, 5);
    assert_eq!(dto.failed_count, 0);
    assert_eq!(
        dto.slots
            .iter()
            .map(|slot| slot.workouts.len())
            .sum::<usize>(),
        5
    );

    // An empty library (a folder with no template file) reports 0 and 0.
    let empty = WorkoutLibrary::load(&InMemoryLibrary::default()).unwrap();
    let dto = library_dto(&empty, None, Watt::saturating(200));
    assert_eq!(dto.loaded_count, 0);
    assert_eq!(dto.failed_count, 0);
    assert!(dto.your_workouts.is_empty());
    assert!(dto.slots.iter().all(|slot| slot.workouts.is_empty()));
}
