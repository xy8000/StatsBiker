//! BE-86 — the imported-template provenance in the library folder (SYNC-17):
//! the shared `ImportedTemplatePort` contract against a real temp folder, the
//! file itself (its `import` block: `source`, `source_id`, `revision`,
//! `source_removed`, `fingerprint`), a local template reading as local, a
//! malformed provenance never loading, and a template edited locally being
//! kept and recognised through its fingerprint.

use std::fs;
use std::path::{Path, PathBuf};

use sb_adapter_store::{SqliteStore, TemplateFolder, WORKOUTS_DIR_NAME};
use sb_domain::{
    ImportedCadence, ImportedDuration, ImportedSegment, ImportedStep, ImportedTarget,
    ImportedTemplate, ImportedWorkout, SegmentKind, Target, TargetSpec, TemplateProvenance,
    WorkoutImportSource, WorkoutTemplate,
};
use sb_ports::{ImportedTemplatePort, LibrarySourcePort};
use sb_testkit::imported_template_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-imported-templates-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn dir(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An empty folder (no starters seeded) behind the adapter.
fn empty_folder(tag: &str) -> (TempDir, TemplateFolder) {
    let dir = TempDir::new(tag);
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    for entry in fs::read_dir(folder.dir()).unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            fs::remove_file(path).unwrap();
        }
    }
    (dir, folder)
}

fn imported(source_id: &str, name: &str) -> ImportedTemplate {
    let pulled = ImportedWorkout {
        source: WorkoutImportSource::Intervals,
        source_workout_id: source_id.to_string(),
        name: name.to_string(),
        steps: vec![
            ImportedStep::Segment(ImportedSegment {
                kind: SegmentKind::Warmup,
                label: "Warm up".to_string(),
                duration: ImportedDuration::Seconds(300),
                target: ImportedTarget::Power(TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(70),
                }),
                cadence: ImportedCadence::None,
            }),
            ImportedStep::Repeat {
                label: "Set".to_string(),
                repeats: 4,
                steps: vec![ImportedStep::Segment(ImportedSegment {
                    kind: SegmentKind::Work,
                    label: "Work".to_string(),
                    duration: ImportedDuration::Seconds(480),
                    target: ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(100))),
                    cadence: ImportedCadence::Rpm(95),
                })],
            },
        ],
    };
    let template = sb_domain::convert_imported_workout(&pulled).unwrap();
    let provenance =
        TemplateProvenance::first_import(WorkoutImportSource::Intervals, source_id, &template)
            .unwrap();
    ImportedTemplate::new(template, provenance).unwrap()
}

#[test]
fn the_template_folder_passes_the_imported_template_port_contract() {
    imported_template_port_contract(|| Box::new(empty_folder("contract").1));
}

#[test]
fn the_file_carries_the_import_block_beside_the_native_v1_template() {
    let (dir, folder) = empty_folder("file");
    let added = imported("46696127", "Big Gear Grinds");
    folder.write_imported_template(&added).unwrap();

    let path = dir
        .dir()
        .join(WORKOUTS_DIR_NAME)
        .join("import-intervals-46696127.json");
    let text = fs::read_to_string(&path).unwrap();
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        document["version"], 1,
        "the native template format version holds (WKT-02)"
    );
    assert_eq!(document["name"], "Big Gear Grinds");
    assert_eq!(document["sport"], "bike");
    assert_eq!(document["starter"], false);
    assert_eq!(document["import"]["source"], "intervals");
    assert_eq!(document["import"]["source_id"], "46696127");
    assert_eq!(document["import"]["revision"], 1);
    assert_eq!(document["import"]["source_removed"], false);
    assert_eq!(
        document["import"]["fingerprint"],
        added.provenance.imported_fingerprint
    );
    // The structure is the native v1 shape the library loader reads.
    assert_eq!(document["segments"][0]["type"], "warmup");
    assert_eq!(document["segments"][0]["target"]["kind"], "ramp");
    assert_eq!(document["segments"][0]["target"]["from"], "50%");
    assert_eq!(document["segments"][1]["repeat"], 4);
    assert_eq!(document["segments"][1]["block"][0]["cadence_rpm"], 95);

    // The library load counts it as an ordinary template, and the import port
    // reads the same structure back with its provenance.
    let load = folder.load().unwrap();
    assert_eq!(load.failed, 0);
    assert_eq!(load.templates.len(), 1);
    assert_eq!(load.templates[0], added.template);
    let held = folder.library_templates().unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].provenance.as_ref(), Some(&added.provenance));
}

#[test]
fn local_and_imported_templates_are_told_apart_by_the_import_block() {
    let (dir, folder) = empty_folder("local");
    // The three starter seeds the folder was opened with were removed; write
    // one local template of the athlete's own beside the imported one.
    fs::write(
        dir.dir().join(WORKOUTS_DIR_NAME).join("my-own.json"),
        r#"{ "version": 1, "name": "My own", "description": "", "sport": "bike",
             "segments": [ { "type": "steady", "label": "20 min", "duration_s": 1200,
                             "target": { "kind": "power", "value": "90%" } } ] }"#,
    )
    .unwrap();
    folder
        .write_imported_template(&imported("46696127", "Big Gear Grinds"))
        .unwrap();

    let held = folder.library_templates().unwrap();
    assert_eq!(held.len(), 2);
    let local = held
        .iter()
        .find(|entry| entry.template.id.as_str() == "my-own")
        .unwrap();
    assert!(
        local.provenance.is_none(),
        "an athlete's template carries no provenance"
    );
    let imported_entry = held
        .iter()
        .find(|entry| entry.template.id.as_str() == "import-intervals-46696127")
        .unwrap();
    assert!(imported_entry.provenance.is_some());
}

#[test]
fn a_template_file_with_a_bad_import_block_fails_to_load_and_is_counted() {
    let (dir, folder) = empty_folder("bad");
    let write = |name: &str, import: &str| {
        fs::write(
            dir.dir().join(WORKOUTS_DIR_NAME).join(name),
            format!(
                r#"{{ "version": 1, "name": "Bad", "sport": "bike",
                     "segments": [ {{ "type": "steady", "duration_s": 60,
                                     "target": {{ "kind": "power", "value": "70%" }} }} ],
                     "import": {import} }}"#
            ),
        )
        .unwrap();
    };
    // An unknown source word, a revision below the first import's and a
    // missing fingerprint are all invalid — never guessed at (WKT-02's rule).
    write(
        "import-intervals-unknown.json",
        r#"{ "source": "garmin", "source_id": "1", "revision": 1, "fingerprint": "fnv1a64:00" }"#,
    );
    write(
        "import-intervals-revision.json",
        r#"{ "source": "intervals", "source_id": "2", "revision": 0, "fingerprint": "fnv1a64:00" }"#,
    );
    write(
        "import-intervals-nofingerprint.json",
        r#"{ "source": "intervals", "source_id": "3", "revision": 1 }"#,
    );

    let load = folder.load().unwrap();
    assert_eq!(load.templates.len(), 0);
    assert_eq!(load.failed, 3, "each bad file is counted, never shown");
    assert!(folder.library_templates().unwrap().is_empty());
}

#[test]
fn a_removed_source_mark_and_a_local_edit_travel_in_the_file() {
    let (dir, folder) = empty_folder("mark");
    let added = imported("46696127", "Big Gear Grinds");
    folder.write_imported_template(&added).unwrap();

    // Marked removed: the segments stay, the flag flips on disk.
    let mut removed = added.clone();
    removed.provenance.source_removed = true;
    folder.write_imported_template(&removed).unwrap();
    let text = fs::read_to_string(
        dir.dir()
            .join(WORKOUTS_DIR_NAME)
            .join("import-intervals-46696127.json"),
    )
    .unwrap();
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(document["import"]["source_removed"], true);
    let held = folder.library_templates().unwrap();
    assert_eq!(held.len(), 1, "one file, replaced in place");
    assert_eq!(held[0].template, added.template);
    assert!(held[0].provenance.as_ref().unwrap().source_removed);

    // The athlete edits the file locally (a renamed template): the provenance
    // stays as the import wrote it, the structure no longer matches its
    // fingerprint, so the next import recognises the edit and keeps the file.
    let edited = text.replace("Big Gear Grinds", "My own title");
    assert_ne!(edited, text);
    fs::write(
        dir.dir()
            .join(WORKOUTS_DIR_NAME)
            .join("import-intervals-46696127.json"),
        edited,
    )
    .unwrap();
    let held = folder.library_templates().unwrap();
    let edited_template: WorkoutTemplate = held[0].template.clone();
    assert_eq!(edited_template.name, "My own title");
    assert!(
        held[0]
            .provenance
            .as_ref()
            .unwrap()
            .is_edited(&edited_template)
    );
    assert!(
        !held[0]
            .provenance
            .as_ref()
            .unwrap()
            .is_edited(&added.template)
    );
    assert_eq!(
        held[0].provenance.as_ref().unwrap().imported_fingerprint,
        added.provenance.imported_fingerprint
    );
    assert_eq!(held.len(), 1, "still one file");
}

#[test]
fn an_absent_folder_is_an_empty_library_and_an_unknown_import_field_fails_to_load() {
    let (dir, folder) = empty_folder("absent");
    // The folder itself is gone: no folder, no template — never an error.
    fs::remove_dir_all(folder.dir()).unwrap();
    assert!(folder.library_templates().unwrap().is_empty());

    // A file whose `import` block carries a field this build does not know
    // fails to load like any other invalid template (WKT-02) and is counted.
    let (dir2, folder2) = empty_folder("unknown");
    fs::write(
        dir2.dir()
            .join(WORKOUTS_DIR_NAME)
            .join("import-intervals-9.json"),
        r#"{ "version": 1, "name": "Future", "sport": "bike",
             "segments": [ { "type": "steady", "duration_s": 60,
                             "target": { "kind": "power", "value": "70%" } } ],
             "import": { "source": "intervals", "source_id": "9", "revision": 1,
                         "fingerprint": "fnv1a64:00", "future_field": true } }"#,
    )
    .unwrap();
    let load = folder2.load().unwrap();
    assert_eq!(load.templates.len(), 0);
    assert_eq!(load.failed, 1);
    assert!(folder2.library_templates().unwrap().is_empty());
    let _ = dir;
}

#[test]
fn the_read_only_folder_creates_nothing_and_seeds_nothing() {
    // SYNC-17 (UI-50): the library read names the import provenance through
    // the read-only folder — no directory, no starter seed, no file.
    let dir = TempDir::new("readonly");
    let folder = TemplateFolder::open_existing_in_data_dir(dir.dir());
    assert_eq!(folder.dir(), dir.dir().join(WORKOUTS_DIR_NAME));
    assert!(folder.library_templates().unwrap().is_empty());
    assert!(
        !dir.dir().join(WORKOUTS_DIR_NAME).exists(),
        "a read creates no template folder"
    );
    assert_eq!(fs::read_dir(dir.dir()).unwrap().count(), 0);
}

#[test]
fn an_id_that_cannot_name_a_file_is_refused_and_nothing_is_written() {
    let (dir, folder) = empty_folder("badid");
    let mut imported = imported("46696127", "Big Gear Grinds");
    imported.template.id = sb_domain::WorkoutId::new("../escape").unwrap();
    let error = folder.write_imported_template(&imported).unwrap_err();
    assert!(matches!(error, sb_ports::PortError::Store(_)));
    let files: Vec<String> = fs::read_dir(folder.dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(files.is_empty(), "nothing was written: {files:?}");
    // The same template (a plain id) is written without trouble.
    let mut good = imported;
    good.template.id = sb_domain::WorkoutId::new("import-intervals-46696127").unwrap();
    folder.write_imported_template(&good).unwrap();
    assert_eq!(folder.library_templates().unwrap().len(), 1);
    let _ = dir;
}

#[test]
fn an_empty_fingerprint_is_an_invalid_import_block_and_a_slotted_imported_template_round_trips() {
    let (dir, folder) = empty_folder("fingerprint");
    fs::write(
        dir.dir()
            .join(WORKOUTS_DIR_NAME)
            .join("import-intervals-5.json"),
        r#"{ "version": 1, "name": "No fingerprint", "sport": "bike",
             "segments": [ { "type": "steady", "duration_s": 60,
                             "target": { "kind": "power", "value": "70%" } } ],
             "import": { "source": "intervals", "source_id": "5", "revision": 1, "fingerprint": "" } }"#,
    )
    .unwrap();
    let load = folder.load().unwrap();
    assert_eq!(load.templates.len(), 0);
    assert_eq!(
        load.failed, 1,
        "an empty fingerprint fails the domain's provenance check"
    );
    assert!(folder.library_templates().unwrap().is_empty());

    // A template that carries a starter flag and a slot (fields the writer
    // keeps when they are set) round-trips through the file unchanged.
    let (dir2, folder2) = empty_folder("slotted");
    let mut slotted = imported("46696127", "Slotted");
    slotted.template.starter = true;
    slotted.template.slot_minutes = Some(90);
    folder2.write_imported_template(&slotted).unwrap();
    let held = folder2.library_templates().unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].template, slotted.template);
    assert_eq!(held[0].template.slot_minutes, Some(90));
    assert_eq!(held[0].provenance.as_ref(), Some(&slotted.provenance));
    let document: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            dir2.dir()
                .join(WORKOUTS_DIR_NAME)
                .join("import-intervals-46696127.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(document["starter"], true);
    assert_eq!(document["slot_minutes"], 90);
}
