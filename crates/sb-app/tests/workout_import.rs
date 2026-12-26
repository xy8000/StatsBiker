//! BE-86 — the structured-workout import run over the testkit doubles
//! (SYNC-17): the switch gates the run (off → zero requests, nothing added),
//! a missing or refused credential makes no call, an import behind the on
//! switch adds the templates with their source ids and one audit row, a
//! re-import updates unedited ones in place and never duplicates, a template
//! edited locally is kept untouched, a refused workout is counted (no
//! per-workout reason), a deleted source marks the template `source removed`
//! and a returning one clears the mark, and a read that did not answer changes
//! nothing.
//!
//! The wire format itself (the events answer, `workout_doc`) is proved against
//! the local fake server in `sb-adapter-sync`'s own tests and in
//! `apps/laptop/tests/workout_import_service.rs`; here the source is the
//! scripted double.

use sb_app::{
    WORKOUT_IMPORT_AUDIT_CATEGORY, WORKOUT_IMPORT_AUDIT_EVENT, WORKOUT_IMPORT_NEWEST,
    WORKOUT_IMPORT_OLDEST, WorkoutImportPorts, WorkoutImportRun, WorkoutImportStop,
    run_workout_import, set_credential_for,
};
use sb_domain::{
    FIRST_IMPORT_REVISION, ImportedCadence, ImportedDuration, ImportedSegment, ImportedStep,
    ImportedTarget, ImportedWorkout, Target, TargetSpec, TemplatePart, WorkoutImportSource,
    WorkoutTemplate, template_fingerprint,
};
use sb_ports::{
    ImportedTemplatePort, PortError, Secret, SyncCredentialsPort, SyncDestination, SyncQueuePort,
    SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{
    FakeWorkoutImportSource, InMemoryImportedLibrary, InMemorySecrets, InMemorySyncCredentials,
    InMemorySyncQueue, InMemorySyncSwitches,
};

const DUMMY_KEY: &str = "intervals-test-key-not-real";
const INTERVALS: SyncDestination = SyncDestination::Intervals;

fn power(percent: u16) -> ImportedTarget {
    ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(percent)))
}

/// One structured workout as the adapter hands it over: a warm-up ramp, a
/// four-step set inside a repeat group and a cool-down.
fn workout(source_id: &str, name: &str, work_percent: u16) -> ImportedWorkout {
    ImportedWorkout {
        source: WorkoutImportSource::Intervals,
        source_workout_id: source_id.to_string(),
        name: name.to_string(),
        steps: vec![
            ImportedStep::Segment(ImportedSegment {
                kind: sb_domain::SegmentKind::Warmup,
                label: "Warm up".to_string(),
                duration: ImportedDuration::Seconds(300),
                target: ImportedTarget::Power(TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(70),
                }),
                cadence: ImportedCadence::None,
            }),
            ImportedStep::Repeat {
                label: "Main set".to_string(),
                repeats: 4,
                steps: vec![
                    ImportedStep::Segment(ImportedSegment {
                        kind: sb_domain::SegmentKind::Work,
                        label: "Work".to_string(),
                        duration: ImportedDuration::Seconds(480),
                        target: power(work_percent),
                        cadence: ImportedCadence::Rpm(95),
                    }),
                    ImportedStep::Segment(ImportedSegment {
                        kind: sb_domain::SegmentKind::Recovery,
                        label: "Recovery".to_string(),
                        duration: ImportedDuration::Seconds(240),
                        target: power(55),
                        cadence: ImportedCadence::None,
                    }),
                ],
            },
        ],
    }
}

fn refused_workout(source_id: &str) -> ImportedWorkout {
    ImportedWorkout {
        source: WorkoutImportSource::Intervals,
        source_workout_id: source_id.to_string(),
        name: "Distance".to_string(),
        steps: vec![ImportedStep::Segment(ImportedSegment {
            kind: sb_domain::SegmentKind::Steady,
            label: "2 km".to_string(),
            duration: ImportedDuration::DistanceMeters(2000),
            target: power(80),
            cadence: ImportedCadence::None,
        })],
    }
}

fn read_report(workouts: Vec<ImportedWorkout>) -> sb_ports::WorkoutImportReport {
    sb_ports::WorkoutImportReport {
        outcome: sb_ports::WorkoutReadOutcome::Read,
        http_status: Some(200),
        workouts,
        retry_after_s: None,
        error_text: None,
    }
}

fn refused_report(
    outcome: sb_ports::WorkoutReadOutcome,
    error_text: &str,
) -> sb_ports::WorkoutImportReport {
    sb_ports::WorkoutImportReport {
        outcome,
        http_status: Some(401),
        workouts: Vec::new(),
        retry_after_s: None,
        error_text: Some(error_text.to_string()),
    }
}

struct Harness {
    switches: InMemorySyncSwitches,
    records: InMemorySyncCredentials,
    secrets: InMemorySecrets,
    source: FakeWorkoutImportSource,
    library: InMemoryImportedLibrary,
    audit: InMemorySyncQueue,
}

impl Harness {
    fn new() -> Self {
        Self {
            switches: InMemorySyncSwitches::new(),
            records: InMemorySyncCredentials::new(),
            secrets: InMemorySecrets::new(),
            source: FakeWorkoutImportSource::new(),
            library: InMemoryImportedLibrary::empty(),
            audit: InMemorySyncQueue::new(),
        }
    }

    fn library_switch(&mut self, on: bool) {
        self.switches
            .set_sync_switch(INTERVALS, SyncSwitchKind::TemplateLibrary, on)
            .unwrap();
    }

    fn save_credential(&mut self) {
        let key = Secret::new(DUMMY_KEY);
        set_credential_for(INTERVALS, &mut self.secrets, &mut self.records, &key, 1_000).unwrap();
    }

    fn run(&mut self, now_ms: i64) -> WorkoutImportRun {
        let mut ports = WorkoutImportPorts {
            switches: &self.switches,
            records: &mut self.records,
            secrets: &self.secrets,
            source: &self.source,
            library: &self.library,
            audit: &mut self.audit,
        };
        run_workout_import(&mut ports, now_ms).expect("the run answers")
    }

    fn audit_entries(&self) -> Vec<sb_ports::SyncAuditEntry> {
        self.audit
            .audit_read(None)
            .expect("the audit log reads")
            .entries
    }

    fn template(&self, id: &str) -> Option<WorkoutTemplate> {
        self.library
            .entries()
            .into_iter()
            .find(|entry| entry.template.id.as_str() == id)
            .map(|entry| entry.template)
    }
}

#[test]
fn with_the_library_switch_off_the_run_makes_no_request_and_adds_nothing() {
    let mut harness = Harness::new();
    harness.save_credential();
    harness.source.script(read_report(vec![workout(
        "46696127",
        "Big Gear Grinds",
        100,
    )]));

    let run = harness.run(5_000);
    assert_eq!(run.stop, Some(WorkoutImportStop::SwitchOff));
    assert_eq!(run.added, 0);
    assert!(
        harness.source.made_no_call(),
        "switch off: zero requests (SYNC-17, PLT-11)"
    );
    assert!(
        harness.library.is_empty(),
        "no imported template is added or shown"
    );
    assert!(
        harness.audit_entries().is_empty(),
        "nothing happened: no audit row"
    );

    // The other three switches do not open the workout import: only
    // `template/library download` does (SYNC-17, BE-86).
    for kind in [
        SyncSwitchKind::Metadata,
        SyncSwitchKind::PlannedWorkouts,
        SyncSwitchKind::RideUpload,
    ] {
        harness
            .switches
            .set_sync_switch(INTERVALS, kind, true)
            .unwrap();
    }
    let run = harness.run(5_000);
    assert_eq!(run.stop, Some(WorkoutImportStop::SwitchOff));
    assert!(harness.source.made_no_call());
    assert!(harness.library.is_empty());
}

#[test]
fn without_a_credential_or_with_a_refused_one_the_run_makes_no_call() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    let run = harness.run(5_000);
    assert_eq!(run.stop, Some(WorkoutImportStop::NoCredential));
    assert!(harness.source.made_no_call());

    harness.save_credential();
    harness.records.mark_rejected(INTERVALS).unwrap();
    let run = harness.run(5_000);
    assert_eq!(run.stop, Some(WorkoutImportStop::CredentialRejected));
    assert!(harness.source.made_no_call());
    assert!(harness.audit_entries().is_empty());

    // A keystore that is unavailable reads no key and makes no request: the
    // credential state folds the keystore into `none` (Q41 = a, no plain-text
    // fallback).
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    harness.secrets.set_available(false);
    let run = harness.run(5_000);
    assert_eq!(run.stop, Some(WorkoutImportStop::NoCredential));
    assert!(harness.source.made_no_call());
}

#[test]
fn the_run_reads_the_whole_calendar_window_and_one_audit_row_records_it() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    harness.source.script(read_report(vec![workout(
        "46696127",
        "Big Gear Grinds",
        100,
    )]));
    harness.run(5_000);

    let calls = harness.source.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].destination, INTERVALS);
    assert_eq!(calls[0].oldest, WORKOUT_IMPORT_OLDEST);
    assert_eq!(calls[0].newest, WORKOUT_IMPORT_NEWEST);

    let entries = harness.audit_entries();
    assert_eq!(entries.len(), 1, "one audit row per import run");
    assert_eq!(entries[0].destination, INTERVALS);
    assert_eq!(entries[0].category, WORKOUT_IMPORT_AUDIT_CATEGORY);
    assert_eq!(entries[0].event, WORKOUT_IMPORT_AUDIT_EVENT);
    assert_eq!(entries[0].outcome, "imported");
    assert_eq!(entries[0].http_status, Some(200));
    assert_eq!(entries[0].at_ms, 5_000);
    assert_eq!(entries[0].ride_id, None);
    assert!(entries[0].error_text.is_none());
}

#[test]
fn the_import_adds_the_templates_with_their_source_ids_and_a_re_import_changes_nothing() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    let batch = vec![
        workout("46696127", "Big Gear Grinds", 100),
        workout("46696128", "Sweet Spot", 90),
    ];
    harness.source.script(read_report(batch.clone()));

    let run = harness.run(5_000);
    assert_eq!(run.stop, None);
    assert_eq!(run.total, 2);
    assert_eq!(run.added, 2);
    assert_eq!(run.refused, 0);
    assert_eq!(
        harness.library.len(),
        2,
        "two templates, matched by their source id"
    );

    let held = harness
        .library
        .imported("import-intervals-46696127")
        .expect("added");
    assert_eq!(held.provenance.source, WorkoutImportSource::Intervals);
    assert_eq!(held.provenance.source_workout_id, "46696127");
    assert_eq!(held.provenance.revision, FIRST_IMPORT_REVISION);
    assert!(!held.provenance.source_removed);
    assert_eq!(held.template.name, "Big Gear Grinds");
    let held_other = harness
        .library
        .imported("import-intervals-46696128")
        .expect("added");
    assert_eq!(held_other.provenance.source_workout_id, "46696128");

    // A second run of the same batch: nothing changes, no duplicate, one more
    // audit row for the run.
    harness.source.script(read_report(batch));
    let again = harness.run(6_000);
    assert_eq!(again.stop, None);
    assert_eq!(again.added, 0);
    assert_eq!(again.updated, 0);
    assert_eq!(again.unchanged, 2);
    assert_eq!(harness.library.len(), 2, "a re-import never duplicates");
    assert_eq!(harness.audit_entries().len(), 2, "one audit row per run");
}

#[test]
fn a_re_import_updates_an_unedited_template_in_place_and_bumps_its_revision() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    harness.source.script(read_report(vec![workout(
        "46696127",
        "Big Gear Grinds",
        100,
    )]));
    harness.run(5_000);
    let before = harness.template("import-intervals-46696127").unwrap();

    // The source changed the work step to 105 % FTP and renamed the workout.
    harness.source.script(read_report(vec![workout(
        "46696127",
        "Big Gear Grinds (harder)",
        105,
    )]));
    let run = harness.run(6_000);
    assert_eq!(run.updated, 1);
    assert_eq!(run.added, 0);
    assert_eq!(
        harness.library.len(),
        1,
        "updated in place, never duplicated"
    );

    let after = harness
        .library
        .imported("import-intervals-46696127")
        .unwrap();
    assert_eq!(after.provenance.revision, 2);
    assert_eq!(after.template.name, "Big Gear Grinds (harder)");
    assert_eq!(
        after.template.id, before.id,
        "the template's id (file name) is kept"
    );
    let TemplatePart::Repeat(group) = &after.template.parts[1] else {
        panic!("expected the repeat group");
    };
    assert_eq!(
        group.block[0].target,
        TargetSpec::Power(Target::PercentFtp(105))
    );
    assert_eq!(
        after.provenance.imported_fingerprint,
        template_fingerprint(&after.template)
    );
}

#[test]
fn a_template_edited_locally_is_never_overwritten() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    harness.source.script(read_report(vec![workout(
        "46696127",
        "Big Gear Grinds",
        100,
    )]));
    harness.run(5_000);
    let imported = harness
        .library
        .imported("import-intervals-46696127")
        .unwrap();

    // The athlete renamed the template locally: its structure no longer hashes
    // to the fingerprint the import wrote.
    let mut edited = imported.template.clone();
    edited.name = "My own title".to_string();
    assert!(imported.provenance.is_edited(&edited));
    harness
        .library
        .write_imported_template(&sb_domain::ImportedTemplate {
            template: edited.clone(),
            provenance: imported.provenance.clone(),
        })
        .unwrap();

    harness.source.script(read_report(vec![workout(
        "46696127",
        "Big Gear Grinds",
        110,
    )]));
    let run = harness.run(6_000);
    assert_eq!(run.kept_edited, 1);
    assert_eq!(run.updated, 0);
    let kept = harness
        .library
        .imported("import-intervals-46696127")
        .unwrap();
    assert_eq!(
        kept.template, edited,
        "the athlete's template stays as it is"
    );
    assert_eq!(kept.provenance.revision, 1);
}

#[test]
fn a_refused_workout_is_counted_and_the_rest_of_the_batch_still_imports() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    harness.source.script(read_report(vec![
        refused_workout("46696130"),
        workout("46696127", "Big Gear Grinds", 100),
    ]));
    let run = harness.run(5_000);
    assert_eq!(run.stop, None);
    assert_eq!(run.total, 2);
    assert_eq!(run.refused, 1, "the refused workout is counted once");
    assert_eq!(run.added, 1);
    assert_eq!(
        harness.library.len(),
        1,
        "the refused workout has no template"
    );
    assert!(
        harness
            .library
            .imported("import-intervals-46696130")
            .is_none()
    );
}

#[test]
fn a_deleted_source_marks_the_template_source_removed_and_a_returning_one_clears_it() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    harness.source.script(read_report(vec![
        workout("46696127", "Big Gear Grinds", 100),
        workout("46696128", "Sweet Spot", 90),
    ]));
    harness.run(5_000);

    // The source deleted one workout: the template stays, marked.
    harness
        .source
        .script(read_report(vec![workout("46696128", "Sweet Spot", 90)]));
    let run = harness.run(6_000);
    assert_eq!(run.removed, 1);
    assert_eq!(
        harness.library.len(),
        2,
        "a deleted source keeps the template"
    );
    let removed = harness
        .library
        .imported("import-intervals-46696127")
        .unwrap();
    assert!(removed.provenance.source_removed);
    assert_eq!(
        removed.provenance.revision, 1,
        "the revision stays as it is"
    );
    let still = harness
        .library
        .imported("import-intervals-46696128")
        .unwrap();
    assert!(!still.provenance.source_removed);

    // A second run with the same answer: already marked, nothing new.
    harness
        .source
        .script(read_report(vec![workout("46696128", "Sweet Spot", 90)]));
    let again = harness.run(7_000);
    assert_eq!(again.removed, 0);
    assert_eq!(again.unchanged, 2);

    // The workout is back at the source: the mark is cleared.
    harness.source.script(read_report(vec![
        workout("46696127", "Big Gear Grinds", 100),
        workout("46696128", "Sweet Spot", 90),
    ]));
    let back = harness.run(8_000);
    assert_eq!(back.restored, 1);
    let restored = harness
        .library
        .imported("import-intervals-46696127")
        .unwrap();
    assert!(!restored.provenance.source_removed);
}

#[test]
fn a_read_that_did_not_answer_marks_nothing_removed_and_stops_the_run() {
    // An empty answer WOULD mark the imported template removed — prove the
    // refused, rate-limited and failed reads never get that far.
    for (outcome, stop) in [
        (
            sb_ports::WorkoutReadOutcome::AuthRejected,
            WorkoutImportStop::AuthRejected,
        ),
        (
            sb_ports::WorkoutReadOutcome::RateLimited,
            WorkoutImportStop::RateLimited,
        ),
        (
            sb_ports::WorkoutReadOutcome::Failed,
            WorkoutImportStop::ReadFailed,
        ),
    ] {
        let mut harness = Harness::new();
        harness.library_switch(true);
        harness.save_credential();
        harness.source.script(read_report(vec![workout(
            "46696127",
            "Big Gear Grinds",
            100,
        )]));
        harness.run(5_000);

        harness
            .source
            .script(refused_report(outcome, "redacted: refused"));
        let run = harness.run(6_000);
        assert_eq!(run.stop, Some(stop));
        assert_eq!(run.removed, 0);
        assert_eq!(run.added, 0);
        let held = harness
            .library
            .imported("import-intervals-46696127")
            .unwrap();
        assert!(
            !held.provenance.source_removed,
            "a read that did not answer changes nothing"
        );
        let entries = harness.audit_entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].outcome, stop.word());
        assert_eq!(entries[1].error_text.as_deref(), Some("redacted: refused"));

        if stop == WorkoutImportStop::AuthRejected {
            assert_eq!(
                harness
                    .records
                    .credential_record(INTERVALS)
                    .unwrap()
                    .unwrap()
                    .state,
                sb_domain::SyncCredentialState::Rejected,
                "a refused credential is marked rejected (SYNC-09)"
            );
        }
    }
}

#[test]
fn a_port_failure_is_an_error_and_writes_nothing() {
    let mut harness = Harness::new();
    harness.library_switch(true);
    harness.save_credential();
    let mut ports = WorkoutImportPorts {
        switches: &harness.switches,
        records: &mut harness.records,
        secrets: &harness.secrets,
        source: &harness.source,
        library: &harness.library,
        audit: &mut harness.audit,
    };
    let error = run_workout_import(&mut ports, 5_000).unwrap_err();
    assert!(matches!(
        error,
        sb_app::AppError::Port(PortError::Unavailable(_))
    ));
    assert!(harness.audit_entries().is_empty());
}
