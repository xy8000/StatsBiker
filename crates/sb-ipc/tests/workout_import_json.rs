//! UI-50 (SYNC-17) — the library read's import provenance and the
//! `import_workouts_now {}` answer. Every golden file is the exact JSON the UI
//! receives: an added, renamed or dropped field fails the test.
//!
//! No `std::fs` here — arch rule R5 scans test code too, so the golden files
//! are read with `include_str!`.

use sb_app::{WorkoutImportRun, WorkoutImportStop, WorkoutLibrary};
use sb_domain::{
    Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
};
use sb_ipc::{
    LibraryImports, LibraryRowImport, WorkoutImportRunDto, library_dto, library_dto_with_imports,
    workout_import_run_dto,
};
use sb_testkit::InMemoryLibrary;

const IMPORT_RUN_GOLDEN: &str = include_str!("golden/workout_import_run_dto.json");
const LIBRARY_IMPORTED_GOLDEN: &str = include_str!("golden/workout_library_imported_dto.json");

fn template(id: &str, name: &str) -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new(id).unwrap(),
        name,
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

fn library() -> WorkoutLibrary {
    WorkoutLibrary::load(&InMemoryLibrary::new([template(
        "intervals-steady",
        "Intervals Steady",
    )]))
    .expect("the source answers")
}

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

/// The sorted key names of one JSON object, so an extra or missing field is
/// named in the failure.
fn sorted_keys(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("the DTO is a JSON object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[test]
fn workout_import_run_dto_golden_carries_every_count_and_a_null_stop() {
    let run = WorkoutImportRun {
        total: 3,
        added: 2,
        refused: 1,
        ..WorkoutImportRun::default()
    };
    let dto: WorkoutImportRunDto = workout_import_run_dto(&run);
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(
        sorted_keys(&json),
        [
            "added",
            "keptEdited",
            "refused",
            "removed",
            "restored",
            "stop",
            "total",
            "unchanged",
            "updated",
        ]
    );
    assert_eq!(json["total"], 3);
    assert_eq!(json["added"], 2);
    assert_eq!(json["refused"], 1);
    assert!(json["stop"].is_null());
    assert_golden(json, IMPORT_RUN_GOLDEN);
}

#[test]
fn workout_import_run_dto_carries_the_stop_word_of_an_early_stop() {
    for (stop, word) in [
        (WorkoutImportStop::SwitchOff, "switchOff"),
        (WorkoutImportStop::NoCredential, "noCredential"),
        (WorkoutImportStop::CredentialRejected, "credentialRejected"),
        (WorkoutImportStop::AuthRejected, "authRejected"),
        (WorkoutImportStop::RateLimited, "rateLimited"),
        (WorkoutImportStop::ReadFailed, "failed"),
    ] {
        let run = WorkoutImportRun {
            stop: Some(stop),
            ..WorkoutImportRun::default()
        };
        let json = serde_json::to_value(workout_import_run_dto(&run)).unwrap();
        assert_eq!(json["stop"], word);
        assert_eq!(json["total"], 0);
        assert_eq!(json["refused"], 0);
    }
}

#[test]
fn library_dto_with_imports_marks_the_imported_row_and_the_source_removed_state() {
    let imports = LibraryImports {
        rows: [(
            "intervals-steady".to_owned(),
            LibraryRowImport {
                source: "intervals",
                source_removed: true,
            },
        )]
        .into_iter()
        .collect(),
        enabled: true,
    };

    let dto = library_dto_with_imports(&library(), None, Watt::saturating(200), &imports);
    assert!(dto.import_enabled, "the switch is on");
    let row = &dto.your_workouts[0];
    assert_eq!(row.import_source.as_deref(), Some("intervals"));
    assert!(row.source_removed);

    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["yourWorkouts"][0]["importSource"], "intervals");
    assert_eq!(json["yourWorkouts"][0]["sourceRemoved"], true);
    assert_eq!(json["importEnabled"], true);
    assert_golden(json, LIBRARY_IMPORTED_GOLDEN);
}

#[test]
fn library_dto_without_provenance_marks_no_row_as_imported_and_keeps_the_import_off() {
    let dto = library_dto(&library(), None, Watt::saturating(200));
    assert!(!dto.import_enabled, "the shipped default is the switch off");
    let row = &dto.your_workouts[0];
    assert_eq!(row.import_source, None);
    assert!(!row.source_removed);

    // An imported row with the mark cleared: the source is still named.
    let imports = LibraryImports {
        rows: [(
            "intervals-steady".to_owned(),
            LibraryRowImport {
                source: "intervals",
                source_removed: false,
            },
        )]
        .into_iter()
        .collect(),
        enabled: false,
    };
    let dto = library_dto_with_imports(&library(), None, Watt::saturating(200), &imports);
    assert_eq!(
        dto.your_workouts[0].import_source.as_deref(),
        Some("intervals")
    );
    assert!(!dto.your_workouts[0].source_removed);
    assert!(!dto.import_enabled);
}
