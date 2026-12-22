//! BE-74 — the `restore_starters` use case through the testkit double only
//! (WKT-25, D-V4-14): no path, no file I/O above the port, the added/kept
//! counts match the files, an edited starter and an athlete template named
//! like a starter stay untouched, and a second run adds nothing.

use sb_app::{AppError, WorkoutLibrary, restore_starters};
use sb_domain::{
    Segment, SegmentKind, Target, TargetSpec, TemplatePart, WorkoutTemplate, starter_templates,
};
use sb_ports::PortError;
use sb_testkit::InMemoryLibrary;

fn starter_ids() -> Vec<String> {
    starter_templates()
        .iter()
        .map(|template| template.id.as_str().to_owned())
        .collect()
}

fn own_template_named_like_a_starter() -> WorkoutTemplate {
    WorkoutTemplate::new(
        sb_domain::WorkoutId::new("my-vo2").unwrap(),
        "VO₂max 30/15",
        "My own version of the short intervals.",
        false,
        None,
        vec![TemplatePart::Segment(Segment {
            kind: SegmentKind::Work,
            label: "30 s".into(),
            duration_s: 30,
            target: TargetSpec::Power(Target::PercentFtp(120)),
            cadence_rpm: None,
        })],
    )
    .unwrap()
}

#[test]
fn a_fresh_library_restores_all_five_starters() {
    let source = InMemoryLibrary::default();
    let answer = restore_starters(&source).expect("restore answers");
    assert_eq!(answer.added, starter_ids());
    assert!(answer.kept.is_empty());
    assert_eq!(answer.added_count(), 5);
    assert_eq!(answer.kept_count(), 0);

    let library = WorkoutLibrary::load(&source).unwrap();
    assert_eq!(library.loaded_count(), 5);
    assert_eq!(library.failed_count(), 0);
    assert_eq!(library.templates(), starter_templates().as_slice());
}

#[test]
fn two_missing_starters_are_the_only_ones_added() {
    let mut templates = starter_templates();
    templates.remove(1); // Norwegian 4 × 4
    templates.remove(2); // Sweet Spot 3 × 20 (index 2 after the first removal)
    let source = InMemoryLibrary::new(templates);

    let answer = restore_starters(&source).unwrap();
    assert_eq!(
        answer.added,
        vec!["starter-norwegian-4x4", "starter-sweet-spot-3x20"]
    );
    assert_eq!(
        answer.kept,
        vec![
            "starter-vo2max-30-15",
            "starter-over-under-3x12",
            "starter-the-long-ride"
        ]
    );
    assert_eq!(answer.added_count(), 2);
    assert_eq!(answer.kept_count(), 3);

    let library = WorkoutLibrary::load(&source).unwrap();
    assert_eq!(library.loaded_count(), 5, "no duplicate id is loaded");
    assert_eq!(library.failed_count(), 0);
    for template in starter_templates() {
        assert!(library.get(template.id.as_str()).is_some());
    }
}

#[test]
fn an_edited_starter_is_kept_byte_for_byte() {
    let mut templates = starter_templates();
    templates[0].name = "My Edited VO₂max".to_owned();
    templates[0].description = "An edited copy of the starter.".to_owned();
    let source = InMemoryLibrary::new(templates);

    let answer = restore_starters(&source).unwrap();
    assert!(answer.added.is_empty());
    assert_eq!(answer.kept, starter_ids());

    let library = WorkoutLibrary::load(&source).unwrap();
    let edited = library.get("starter-vo2max-30-15").unwrap();
    assert_eq!(edited.name, "My Edited VO₂max");
    assert_eq!(edited.description, "An edited copy of the starter.");
    assert!(edited.starter);
}

#[test]
fn an_athlete_template_named_like_a_starter_is_kept() {
    let own = own_template_named_like_a_starter();
    let mut templates: Vec<WorkoutTemplate> = starter_templates()
        .into_iter()
        .filter(|template| template.id.as_str() != "starter-vo2max-30-15")
        .collect();
    templates.push(own.clone());
    let source = InMemoryLibrary::new(templates);

    let answer = restore_starters(&source).unwrap();
    assert_eq!(
        answer.added,
        vec!["starter-vo2max-30-15"],
        "matched by starter identity, never by the shared display name"
    );
    assert_eq!(
        answer.kept,
        vec![
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride"
        ]
    );

    let library = WorkoutLibrary::load(&source).unwrap();
    assert_eq!(library.loaded_count(), 6, "no duplicate id is loaded");
    let kept_own = library.get("my-vo2").expect("the athlete's template stays");
    assert_eq!(kept_own.name, own.name);
    assert!(!kept_own.starter);
    assert!(library.get("starter-vo2max-30-15").is_some());
}

#[test]
fn running_restore_twice_yields_no_new_additions() {
    let source = InMemoryLibrary::default();
    let first = restore_starters(&source).unwrap();
    assert_eq!(first.added_count(), 5);

    let second = restore_starters(&source).unwrap();
    assert!(second.added.is_empty(), "the second run adds nothing");
    assert_eq!(second.kept, first.added);
    assert_eq!(second.added_count(), 0);
    assert_eq!(second.kept_count(), 5);
    assert_eq!(WorkoutLibrary::load(&source).unwrap().loaded_count(), 5);
}

#[test]
fn a_source_error_is_a_permanent_port_error() {
    let source = InMemoryLibrary::failing(PortError::Store("unreadable folder".into()));
    let error = restore_starters(&source).expect_err("an unreadable source is an error");
    assert!(
        matches!(error, AppError::Port(PortError::Store(_))),
        "got {error:?}"
    );
    assert!(!error.is_retryable(), "a store error is permanent (ERG-01)");
}
