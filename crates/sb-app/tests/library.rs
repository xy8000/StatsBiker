//! BE-23 — the library use case through the testkit double only (NFR-64):
//! loading from a library source, the loaded/failed counts the WKT-13 dialog
//! reads, and no path or file I/O above the port.

use sb_app::{AppError, WorkoutLibrary};
use sb_domain::{
    Segment, SegmentKind, Target, TargetSpec, TemplatePart, Watt, WorkoutId, WorkoutTemplate,
    starter_templates,
};
use sb_ports::PortError;
use sb_testkit::InMemoryLibrary;

fn own_template() -> WorkoutTemplate {
    WorkoutTemplate::new(
        WorkoutId::new("own-steady").unwrap(),
        "Own Steady",
        "One steady block.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Steady,
            label: "Steady".into(),
            duration_s: 600,
            target: TargetSpec::Power(Target::Absolute(Watt::new(150).unwrap())),
            cadence_rpm: Some(90),
        })],
    )
    .unwrap()
}

#[test]
fn a_library_loads_the_valid_templates_and_counts_the_failed_files() {
    let mut templates = starter_templates();
    templates.push(own_template());
    let source = InMemoryLibrary::new(templates.clone()).with_failed(4);

    let library = WorkoutLibrary::load(&source).expect("the source answers");
    assert_eq!(library.loaded_count(), 6);
    assert_eq!(library.failed_count(), 4);
    assert_eq!(
        library.templates(),
        templates.as_slice(),
        "every valid template of the source is in the library, in its order"
    );
    // WKT-13's dialog: `Could not load 4 files` over `4 of 10 templates`.
    assert_eq!(library.loaded_count() + library.failed_count(), 10);
    // The failed files never hide the rest of the library (WKT-13).
    let listing = library.list();
    assert_eq!(listing.your_workouts.len(), 1);
    assert_eq!(listing.your_workouts[0].id.as_str(), "own-steady");
    assert_eq!(
        listing
            .slots
            .iter()
            .map(|slot| slot.workouts.len())
            .collect::<Vec<_>>(),
        vec![1, 2, 1, 1]
    );
}

#[test]
fn a_library_built_in_memory_counts_its_templates_and_no_failures() {
    let library = WorkoutLibrary::starter();
    assert_eq!(library.loaded_count(), 5);
    assert_eq!(library.failed_count(), 0);

    let empty = WorkoutLibrary::load(&InMemoryLibrary::default()).unwrap();
    assert_eq!(empty.loaded_count(), 0);
    assert_eq!(empty.failed_count(), 0);
    assert_eq!(empty.templates(), &[] as &[WorkoutTemplate]);
    assert!(empty.preselect_default().is_none());
}

#[test]
fn a_source_that_cannot_be_read_is_a_port_error_and_loads_no_library() {
    let source = InMemoryLibrary::failing(PortError::Store("unreadable folder".into()));
    let error = WorkoutLibrary::load(&source).expect_err("an unreadable source is an error");
    assert!(matches!(error, AppError::Port(PortError::Store(_))));
    assert!(!error.is_retryable(), "a store error is permanent (ERG-01)");
}

#[test]
fn a_loaded_library_keeps_the_starter_slots_and_the_preselection_fallback() {
    let library = WorkoutLibrary::load(&InMemoryLibrary::new(starter_templates())).unwrap();
    assert_eq!(
        library.preselect_default().map(|t| t.id.as_str()),
        Some("starter-vo2max-30-15"),
        "WKT-20/PLT-15: the first template in the library"
    );
    let listing = library.list();
    assert!(listing.your_workouts.is_empty());
    assert_eq!(
        listing
            .slots
            .iter()
            .map(|slot| slot.slot_minutes)
            .collect::<Vec<_>>(),
        vec![30, 60, 90, 120]
    );
}
