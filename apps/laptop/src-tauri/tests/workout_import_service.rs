//! BE-86 — the Intervals.icu structured-workout import run over the real
//! SQLite store, the real template folder, the real `IntervalsUpload` client
//! and the local fake server (SYNC-17).
//!
//! The acceptance criteria of the card, end to end in the default build: with
//! `template/library download` off zero requests and no imported template; on,
//! the planned-workout events import as templates with their source ids; a
//! re-import updates an unedited template in place (the library — and so a
//! planned entry resolving it — reads the new structure) and never duplicates;
//! an edited template is byte-identical after the re-import; a refused workout
//! is counted once and has no template; a deleted source marks the template
//! `source removed` and the template stays in the library; one audit row is
//! written per run; and the credential appears in no template file, no audit
//! row and no answer.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::{SqliteStore, TemplateFolder, WORKOUTS_DIR_NAME};
use sb_app::{WorkoutImportStop, set_credential_for};
use sb_domain::{TemplatePart, WorkoutImportSource, WorkoutTemplate, build_plan};
use sb_ports::{
    ImportedTemplatePort, LibrarySourcePort, Secret, SyncDestination, SyncQueuePort,
    SyncSwitchKind, SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{
    FakeAnswer, FakeIntervalsServer, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock,
};

const DUMMY_KEY: &str = "intervals-test-key-not-real";
const INTERVALS: SyncDestination = SyncDestination::Intervals;
const SLOW_TICK: Duration = Duration::from_secs(600);
const NOW_MS: u64 = 1_767_000_000_000;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-workout-import-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn workouts_dir(&self) -> PathBuf {
        self.0.join(WORKOUTS_DIR_NAME)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One planned-workout event of the documented `/events` answer (§8.10,
/// `workout_doc`) — the shape read from the Intervals.icu guide *Downloading
/// planned workouts from the API* (13 March 2025).
fn event(id: u64, name: &str, work_percent: u32) -> String {
    format!(
        r#"{{
            "id": {id},
            "start_date_local": "2026-12-28T07:00:00",
            "type": "Ride",
            "category": "WORKOUT",
            "name": "{name}",
            "description": "- 5m 50-70%\n\n4x\n- 8m {work_percent}%\n- 4m 55%\n\n- 5m 45%",
            "icu_training_load": 96,
            "workout_doc": {{
                "description": "A structured session",
                "target": "POWER",
                "duration": 3600,
                "steps": [
                    {{ "text": "Warm up", "duration": 300, "warmup": true, "ramp": true,
                       "power": {{ "start": 50.0, "end": 70.0, "units": "%ftp" }} }},
                    {{ "reps": 4, "text": "Main set", "steps": [
                        {{ "text": "Work", "duration": 480, "intensity": "active",
                           "power": {{ "value": {work_percent}.0, "units": "%ftp" }},
                           "cadence": {{ "value": 95.0, "units": "rpm" }} }},
                        {{ "text": "Recovery", "duration": 240, "intensity": "rest",
                           "power": {{ "value": 55.0, "units": "%ftp" }} }}
                    ] }},
                    {{ "text": "Cool down", "duration": 300, "cooldown": true,
                       "power": {{ "value": 45.0, "units": "%ftp" }} }}
                ],
                "zoneTimes": [300, 0, 0, 1920, 1800, 0, 0, 0]
            }}
        }}"#
    )
}

/// An event whose workout the native model cannot express: a distance-based
/// step.
fn refused_event(id: u64) -> String {
    format!(
        r#"{{
            "id": {id},
            "start_date_local": "2026-12-29T07:00:00",
            "type": "Ride",
            "category": "WORKOUT",
            "name": "Distance session",
            "workout_doc": {{ "steps": [
                {{ "text": "2 km", "distance": 2000, "power": {{ "value": 80.0, "units": "%ftp" }} }}
            ] }}
        }}"#
    )
}

/// An event carrying no structured workout (a race note): skipped, never
/// counted, never imported.
fn unstructured_event(id: u64) -> String {
    format!(
        r#"{{ "id": {id}, "category": "WORKOUT", "name": "Race day", "description": "Go hard" }}"#
    )
}

fn events_body(events: &[String]) -> String {
    format!("[{}]", events.join(","))
}

fn prepared_dir(tag: &str, switch_on: bool) -> (DataDir, InMemorySecrets) {
    let dir = DataDir::new(tag);
    let mut secrets = InMemorySecrets::new();
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        if switch_on {
            store
                .set_sync_switch(INTERVALS, SyncSwitchKind::TemplateLibrary, true)
                .expect("the intervals switch row is written");
        }
        let key = Secret::new(DUMMY_KEY);
        set_credential_for(INTERVALS, &mut secrets, &mut store, &key, 1_000)
            .expect("the intervals credential is saved");
    }
    (dir, secrets)
}

fn runtime_in(dir: &DataDir, base_url: String, secrets: InMemorySecrets) -> Runtime {
    Runtime {
        clock: Arc::new(ManualClock::new(NOW_MS)),
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(FakeProbe::default()),
        library: sb_app::WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(secrets),
    }
}

fn shell_in(dir: &DataDir, server: &FakeIntervalsServer, secrets: InMemorySecrets) -> Shell {
    Shell::from_runtime(runtime_in(dir, server.base_url(), secrets), SLOW_TICK)
        .expect("the shell opens over the store")
}

fn library_in(dir: &DataDir) -> Vec<sb_domain::LibraryTemplate> {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let folder = TemplateFolder::open_in_data_dir(dir.path(), &store).expect("the folder opens");
    folder.library_templates().expect("the library reads")
}

fn imported_ids(dir: &DataDir) -> Vec<String> {
    library_in(dir)
        .into_iter()
        .filter(|entry| entry.provenance.is_some())
        .map(|entry| entry.template.id.as_str().to_owned())
        .collect()
}

fn template_file(dir: &DataDir, id: &str) -> PathBuf {
    dir.workouts_dir().join(format!("{id}.json"))
}

fn audit_entries(dir: &DataDir) -> Vec<sb_ports::SyncAuditEntry> {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    store.audit_read(None).expect("the audit log reads").entries
}

#[test]
fn with_the_switch_off_zero_requests_and_no_imported_template() {
    let (dir, secrets) = prepared_dir("off", false);
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        events_body(&[event(46696127, "Big Gear Grinds", 100)]),
    ));
    let shell = shell_in(&dir, &server, secrets);

    let run = shell.import_workouts_now().expect("the run answers");
    assert_eq!(run.stop, Some(WorkoutImportStop::SwitchOff));
    assert_eq!(run.added, 0);
    assert_eq!(
        server.request_count(),
        0,
        "switch off: zero requests (SYNC-17, PLT-11)"
    );
    assert!(
        imported_ids(&dir).is_empty(),
        "no imported template appears"
    );
    assert!(audit_entries(&dir).is_empty());
    // The library is the shipped starters only.
    let library = library_in(&dir);
    assert!(
        library.iter().all(|entry| entry.template.starter),
        "the library shows the shipped defaults"
    );
}

#[test]
fn the_import_adds_the_templates_with_their_source_ids_and_one_audit_row_per_run() {
    let (dir, secrets) = prepared_dir("on", true);
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 100),
            unstructured_event(46696199),
            refused_event(46696130),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let shell = shell_in(&dir, &server, secrets);

    let run = shell.import_workouts_now().expect("the run answers");
    assert_eq!(run.stop, None);
    assert_eq!(
        run.total, 3,
        "the event without a workout_doc is not a structured workout"
    );
    assert_eq!(run.added, 2);
    assert_eq!(
        run.refused, 1,
        "the distance-based workout is refused and counted once"
    );
    assert_eq!(run.updated, 0);
    assert_eq!(run.kept_edited, 0);

    // The one request: the documented events read of the whole calendar, by
    // category WORKOUT, with the key in the Authorization header only.
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "GET");
    assert_eq!(requests[0].path, "/api/v1/athlete/0/events");
    assert!(
        requests[0].query.contains("category=WORKOUT"),
        "query: {}",
        requests[0].query
    );
    assert!(requests[0].query.contains("oldest=2000-01-01"));
    assert!(requests[0].query.contains("newest=2099-12-31"));
    assert!(
        !requests[0].query.contains("resolve"),
        "resolve=true would turn % FTP into watts; the import keeps the source's targets"
    );
    let authorization = requests[0]
        .authorization()
        .expect("the read carries the credential");
    assert!(
        authorization.starts_with("Basic "),
        "HTTP Basic API_KEY:<key> (D-V4-6)"
    );

    // Two template files with the native v1 shape and the import block.
    assert_eq!(
        imported_ids(&dir),
        vec!["import-intervals-46696127", "import-intervals-46696128"]
    );
    let text = fs::read_to_string(template_file(&dir, "import-intervals-46696127")).unwrap();
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(document["version"], 1);
    assert_eq!(document["name"], "Big Gear Grinds");
    assert_eq!(document["import"]["source"], "intervals");
    assert_eq!(document["import"]["source_id"], "46696127");
    assert_eq!(document["import"]["revision"], 1);
    assert_eq!(document["import"]["source_removed"], false);
    // The refused workout has no file at all.
    assert!(!template_file(&dir, "import-intervals-46696130").exists());
    // The library load sees them as ordinary templates beside the starters.
    let store = SqliteStore::open_in_data_dir(dir.path()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.path(), &store).unwrap();
    let load = folder.load().unwrap();
    assert_eq!(load.failed, 0);
    assert_eq!(
        load.templates.len(),
        7,
        "five starters and two imported templates"
    );

    // One audit row for the run.
    let entries = audit_entries(&dir);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].category, "workoutImport");
    assert_eq!(entries[0].event, "import");
    assert_eq!(entries[0].outcome, "imported");
    assert_eq!(entries[0].http_status, Some(200));
    assert_eq!(entries[0].destination, INTERVALS);
    assert_eq!(entries[0].ride_id, None);

    // The credential is in no template file and no audit row.
    for entry in fs::read_dir(dir.workouts_dir()).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(
            !text.contains(DUMMY_KEY),
            "the key leaked into {}",
            path.display()
        );
    }
    for row in &entries {
        assert!(
            !row.error_text.as_deref().unwrap_or("").contains(DUMMY_KEY)
                && !row.outcome.contains(DUMMY_KEY),
            "the key leaked into an audit row"
        );
    }
}

#[test]
fn a_re_import_updates_an_unedited_template_in_place_and_never_duplicates() {
    let (dir, secrets) = prepared_dir("reimport", true);
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 100),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let shell = shell_in(&dir, &server, secrets);
    let first = shell.import_workouts_now().expect("the run answers");
    assert_eq!(first.added, 2);

    // A second run of the same answer: nothing changes and nothing duplicates.
    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 100),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let again = shell.import_workouts_now().expect("the run answers");
    assert_eq!(again.added, 0);
    assert_eq!(again.updated, 0);
    assert_eq!(again.unchanged, 2);
    assert_eq!(imported_ids(&dir).len(), 2, "a re-import never duplicates");
    assert_eq!(library_in(&dir).len(), 7);

    // The source changed the work step of one workout to 110 % FTP: the
    // unedited template is updated in place and its revision bumped, so a
    // planned entry pointing at it reads the new structure from its next
    // start.
    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 110),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let updated = shell.import_workouts_now().expect("the run answers");
    assert_eq!(updated.updated, 1);
    assert_eq!(updated.added, 0);
    assert_eq!(updated.unchanged, 1);
    assert_eq!(
        imported_ids(&dir).len(),
        2,
        "updated in place, never duplicated"
    );

    let document: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(template_file(&dir, "import-intervals-46696127")).unwrap(),
    )
    .unwrap();
    assert_eq!(document["import"]["revision"], 2);
    assert_eq!(document["import"]["source_id"], "46696127");
    // The library — what a planned entry resolves at its next start — holds
    // the 110 % structure now, and the plan builds from it.
    let entries = library_in(&dir);
    let template: WorkoutTemplate = entries
        .iter()
        .find(|entry| entry.template.id.as_str() == "import-intervals-46696127")
        .unwrap()
        .template
        .clone();
    let TemplatePart::Repeat(group) = &template.parts[1] else {
        panic!("expected the repeat group");
    };
    assert_eq!(
        group.block[0].target,
        sb_domain::TargetSpec::Power(sb_domain::Target::PercentFtp(110))
    );
    let plan = build_plan(&template, None).expect("the updated template builds a plan");
    assert!(plan.total_duration_s > 0);

    // Three runs: three audit rows, one per run.
    assert_eq!(audit_entries(&dir).len(), 3);
}

#[test]
fn an_edited_template_is_kept_byte_identical_and_a_deleted_source_marks_the_template() {
    let (dir, secrets) = prepared_dir("edited", true);
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 100),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let shell = shell_in(&dir, &server, secrets);
    shell.import_workouts_now().expect("the run answers");

    // The athlete edits one template locally (a renamed title): the import
    // must leave the file byte-identical on the next run, whatever the source
    // delivers.
    let edited_path = template_file(&dir, "import-intervals-46696127");
    let original = fs::read_to_string(&edited_path).unwrap();
    let edited = original.replace(
        "\"name\": \"Big Gear Grinds\"",
        "\"name\": \"My own title\"",
    );
    assert_ne!(edited, original);
    fs::write(&edited_path, &edited).unwrap();
    let before = fs::read(&edited_path).unwrap();

    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 120),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let run = shell.import_workouts_now().expect("the run answers");
    assert_eq!(
        run.kept_edited, 1,
        "the edited template is kept, not overwritten"
    );
    assert_eq!(run.updated, 0);
    assert_eq!(
        fs::read(&edited_path).unwrap(),
        before,
        "the file stays byte-identical"
    );

    // The source deleted the other workout: its template stays in the library
    // and is marked `source removed`.
    server.script(FakeAnswer::new(
        200,
        events_body(&[event(46696127, "Big Gear Grinds", 120)]),
    ));
    let removed = shell.import_workouts_now().expect("the run answers");
    assert_eq!(removed.removed, 1);
    let entries = library_in(&dir);
    let gone = entries
        .iter()
        .find(|entry| entry.template.id.as_str() == "import-intervals-46696128")
        .expect("a deleted source keeps the template");
    let provenance = gone.provenance.as_ref().unwrap();
    assert!(provenance.source_removed);
    assert_eq!(provenance.source, WorkoutImportSource::Intervals);
    let document: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(template_file(&dir, "import-intervals-46696128")).unwrap(),
    )
    .unwrap();
    assert_eq!(document["import"]["source_removed"], true);
    assert_eq!(
        document["import"]["revision"], 1,
        "the revision stays as it is"
    );
    assert_eq!(
        library_in(&dir).len(),
        7,
        "nothing was deleted from the library"
    );
}

#[test]
fn a_refused_read_changes_nothing_and_a_refused_credential_is_marked() {
    let (dir, secrets) = prepared_dir("refused", true);
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        events_body(&[event(46696127, "Big Gear Grinds", 100)]),
    ));
    let shell = shell_in(&dir, &server, secrets);
    shell.import_workouts_now().expect("the run answers");

    // A 401: the credential is marked rejected, nothing is marked removed,
    // the audit row carries the redacted refusal.
    server.script(FakeAnswer::status(401));
    let refused = shell.import_workouts_now().expect("the run answers");
    assert_eq!(refused.stop, Some(WorkoutImportStop::AuthRejected));
    assert_eq!(refused.removed, 0);
    let entries = library_in(&dir);
    assert!(
        !entries
            .iter()
            .find(|entry| entry.template.id.as_str() == "import-intervals-46696127")
            .unwrap()
            .provenance
            .as_ref()
            .unwrap()
            .source_removed
    );
    let audit = audit_entries(&dir);
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].outcome, "authRejected");
    let reason = audit[1].error_text.as_deref().unwrap_or("");
    assert!(
        !reason.contains(DUMMY_KEY),
        "the refusal never carries the key"
    );

    // The record now reads rejected: the next run makes no request at all.
    let after = shell.import_workouts_now().expect("the run answers");
    assert_eq!(after.stop, Some(WorkoutImportStop::CredentialRejected));
    assert_eq!(
        server.request_count(),
        2,
        "no request after the refusal (SYNC-09)"
    );
}

/// UI-50 (SYNC-17): the `workout_library` read the screen renders carries the
/// import provenance — `importEnabled` mirrors the `template/library download`
/// switch, an imported row names its source (`importSource: "intervals"`) and
/// a template whose workout the source deleted renders the `source removed`
/// state (`sourceRemoved: true`) while staying in the library. With the switch
/// off the read offers no import and names no source (the shipped defaults).
#[test]
fn the_library_read_marks_imported_rows_with_their_source_and_the_source_removed_state() {
    // Switch off: no import control, no imported row, starters carry no
    // provenance.
    let (off_dir, off_secrets) = prepared_dir("u50-off", false);
    let off_server = FakeIntervalsServer::start();
    let off_shell = shell_in(&off_dir, &off_server, off_secrets);
    let listing = off_shell.workout_library().expect("the library lists");
    assert!(
        !listing.import_enabled,
        "the template/library download switch is off"
    );
    assert!(listing.your_workouts.is_empty());
    assert!(
        listing
            .slots
            .iter()
            .flat_map(|slot| slot.workouts.iter())
            .all(|row| row.import_source.is_none() && !row.source_removed)
    );
    assert_eq!(
        off_server.request_count(),
        0,
        "reading the history of the library makes no request"
    );

    // Switch on: the run imports and the library read lists the rows with
    // their source word.
    let (dir, secrets) = prepared_dir("u50-on", true);
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(
        200,
        events_body(&[
            event(46696127, "Big Gear Grinds", 100),
            event(46696128, "Sweet Spot", 90),
        ]),
    ));
    let shell = shell_in(&dir, &server, secrets);
    let run = shell.import_workouts_now().expect("the run answers");
    assert_eq!(run.added, 2);

    let listing = shell.workout_library().expect("the library lists");
    assert!(listing.import_enabled, "the switch is on");
    assert_eq!(
        listing.your_workouts.len(),
        2,
        "the imported templates are the athlete's own rows"
    );
    let first = listing
        .your_workouts
        .iter()
        .find(|row| row.id == "import-intervals-46696127")
        .expect("the imported row is listed");
    assert_eq!(first.import_source.as_deref(), Some("intervals"));
    assert!(!first.source_removed);
    assert!(
        listing
            .slots
            .iter()
            .flat_map(|slot| slot.workouts.iter())
            .all(|row| row.import_source.is_none() && !row.source_removed),
        "a starter row carries no import provenance"
    );

    // The source deleted one workout: the template stays in the library and
    // the read marks it `source removed`; the one still at the source is not
    // marked.
    server.script(FakeAnswer::new(
        200,
        events_body(&[event(46696127, "Big Gear Grinds", 100)]),
    ));
    let removed = shell.import_workouts_now().expect("the run answers");
    assert_eq!(removed.removed, 1);

    let listing = shell.workout_library().expect("the library lists");
    assert_eq!(
        listing.your_workouts.len(),
        2,
        "a removed source keeps the row in the library"
    );
    let gone = listing
        .your_workouts
        .iter()
        .find(|row| row.id == "import-intervals-46696128")
        .expect("the removed-source row is listed");
    assert_eq!(gone.import_source.as_deref(), Some("intervals"));
    assert!(
        gone.source_removed,
        "the row renders the source removed state"
    );
    let kept = listing
        .your_workouts
        .iter()
        .find(|row| row.id == "import-intervals-46696127")
        .expect("the row still at the source is listed");
    assert_eq!(kept.import_source.as_deref(), Some("intervals"));
    assert!(!kept.source_removed);
}
