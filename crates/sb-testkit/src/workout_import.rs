//! The structured-workout import doubles (SYNC-17, BE-86): a scripted
//! [`WorkoutImportSourcePort`] and the in-memory [`ImportedTemplatePort`].
//!
//! [`FakeWorkoutImportSource`] answers each read with the next scripted
//! [`WorkoutImportReport`] and records every call (the window and the
//! destination — never the credential, whose `Debug` prints `••••`).
//!
//! [`InMemoryImportedLibrary`] holds the library as the reconciliation sees
//! it: templates with their provenance, written back in place by id.
//! [`imported_template_port_contract`] is the suite every
//! [`ImportedTemplatePort`] implementation runs (the template folder adapter
//! calls it from `crates/sb-adapter-store/tests/imported_templates.rs`; the
//! test at the bottom of this module runs the same suite against the
//! in-memory double).

use std::cell::RefCell;
use std::sync::Mutex;

use sb_domain::ImportedWorkout;
use sb_domain::{
    ImportedTemplate, LibraryTemplate, RepeatGroup, Segment, SegmentKind, Target, TargetSpec,
    TemplatePart, TemplateProvenance, WorkoutId, WorkoutImportSource, WorkoutTemplate,
    convert_imported_workout, template_fingerprint,
};
use sb_ports::{
    ImportedTemplatePort, PortError, SyncDestination, WorkoutImportReport, WorkoutImportRequest,
    WorkoutImportSourcePort,
};

/// One read the run made (BE-86): the window it asked for and the destination
/// it addressed. No credential — the request's own `Debug` redacts it and the
/// raw key is never copied here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutImportCall {
    pub destination: SyncDestination,
    pub oldest: String,
    pub newest: String,
}

/// A scripted [`WorkoutImportSourcePort`] (BE-86).
#[derive(Default)]
pub struct FakeWorkoutImportSource {
    reports: Mutex<Vec<WorkoutImportReport>>,
    calls: Mutex<Vec<WorkoutImportCall>>,
}

impl FakeWorkoutImportSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script the answer of the next read.
    pub fn script(&self, report: WorkoutImportReport) {
        self.reports.lock().unwrap().push(report);
    }

    /// Every read the run made, in order.
    pub fn calls(&self) -> Vec<WorkoutImportCall> {
        self.calls.lock().unwrap().clone()
    }

    /// Whether the run made no read at all.
    pub fn made_no_call(&self) -> bool {
        self.calls().is_empty()
    }
}

impl WorkoutImportSourcePort for FakeWorkoutImportSource {
    fn read_structured_workouts(
        &self,
        request: &WorkoutImportRequest,
    ) -> Result<WorkoutImportReport, PortError> {
        self.calls.lock().unwrap().push(WorkoutImportCall {
            destination: request.destination,
            oldest: request.oldest.clone(),
            newest: request.newest.clone(),
        });
        let mut reports = self.reports.lock().unwrap();
        if reports.is_empty() {
            return Err(PortError::Unavailable(
                "FakeWorkoutImportSource: the read was not scripted",
            ));
        }
        Ok(reports.remove(0))
    }
}

/// The in-memory library the structured-workout import writes into (BE-86):
/// every template the library holds, imported ones with their provenance.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InMemoryImportedLibrary {
    entries: RefCell<Vec<LibraryTemplate>>,
    error: Option<PortError>,
}

impl InMemoryImportedLibrary {
    /// A library holding `entries` (imported and local templates).
    pub fn new(entries: impl IntoIterator<Item = LibraryTemplate>) -> Self {
        Self {
            entries: RefCell::new(entries.into_iter().collect()),
            error: None,
        }
    }

    /// An empty library.
    pub fn empty() -> Self {
        Self::default()
    }

    /// A library that cannot be read or written at all.
    pub fn failing(error: PortError) -> Self {
        Self {
            entries: RefCell::new(Vec::new()),
            error: Some(error),
        }
    }

    /// What the library holds now, in order.
    pub fn entries(&self) -> Vec<LibraryTemplate> {
        self.entries.borrow().clone()
    }

    /// How many templates the library holds.
    pub fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    /// Whether the library holds no template.
    pub fn is_empty(&self) -> bool {
        self.entries.borrow().is_empty()
    }

    /// The imported template of that id, when the library holds one.
    pub fn imported(&self, id: &str) -> Option<ImportedTemplate> {
        self.entries.borrow().iter().find_map(|entry| {
            entry.provenance.as_ref().and_then(|provenance| {
                (entry.template.id.as_str() == id).then(|| ImportedTemplate {
                    template: entry.template.clone(),
                    provenance: provenance.clone(),
                })
            })
        })
    }
}

impl ImportedTemplatePort for InMemoryImportedLibrary {
    fn library_templates(&self) -> Result<Vec<LibraryTemplate>, PortError> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        Ok(self.entries.borrow().clone())
    }

    fn write_imported_template(&self, imported: &ImportedTemplate) -> Result<(), PortError> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        imported
            .template
            .validate()
            .map_err(|error| PortError::Store(format!("imported library: {error}")))?;
        imported
            .provenance
            .validate()
            .map_err(|error| PortError::Store(format!("imported library: {error}")))?;
        let mut entries = self.entries.borrow_mut();
        let entry =
            LibraryTemplate::imported(imported.template.clone(), imported.provenance.clone());
        match entries
            .iter_mut()
            .find(|existing| existing.template.id == imported.template.id)
        {
            Some(slot) => *slot = entry,
            None => entries.push(entry),
        }
        // The library keeps its order: starters first, then the rest in the
        // order they entered the library (a replacement keeps its position).
        entries.sort_by_key(|entry| {
            (
                !entry.template.starter,
                entry.template.slot_minutes.unwrap_or(u16::MAX),
            )
        });
        Ok(())
    }
}

/// The `ImportedTemplatePort` contract (SYNC-17, BE-86).
///
/// `fresh` returns a new, empty library (for the folder adapter, an empty
/// folder; for the testkit, an empty [`InMemoryImportedLibrary`]).
pub fn imported_template_port_contract(mut fresh: impl FnMut() -> Box<dyn ImportedTemplatePort>) {
    // 1. An empty library holds no template.
    let library = fresh();
    assert_eq!(library.library_templates().unwrap().len(), 0);

    // 2. A written imported template is read back with the same structure and
    //    the same provenance (source, source id, revision, source state, the
    //    fingerprint of the structure the import wrote).
    let added = imported_template("46696127", "Big Gear Grinds", 1, false);
    library.write_imported_template(&added).unwrap();
    let held = library.library_templates().unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].template, added.template);
    assert_eq!(held[0].provenance, Some(added.provenance.clone()));

    // 3. A second template of another source workout id is added beside the
    //    first: two entries, two provenances.
    library
        .write_imported_template(&imported_template("46696128", "Second", 1, false))
        .unwrap();
    let held = library.library_templates().unwrap();
    assert_eq!(held.len(), 2);
    assert!(held[0].provenance.is_some());
    assert!(held[1].provenance.is_some());

    // 4. Writing the same template id again replaces it in place: one entry,
    //    the new revision and structure — never a second copy.
    let updated = imported_template("46696127", "Big Gear Grinds", 2, false);
    library.write_imported_template(&updated).unwrap();
    let held = library.library_templates().unwrap();
    assert_eq!(held.len(), 2, "a re-import never duplicates a template");
    let first = held
        .iter()
        .find(|entry| entry.template.id == added.template.id)
        .expect("the updated template is still there")
        .clone();
    assert_eq!(first.template, updated.template);
    assert_eq!(first.provenance, Some(updated.provenance.clone()));
    assert_eq!(first.provenance.unwrap().revision, 2);

    // 5. The `source removed` mark travels with the file and is cleared by a
    //    later write.
    let removed = imported_template("46696127", "Big Gear Grinds", 2, true);
    library.write_imported_template(&removed).unwrap();
    let held = library.library_templates().unwrap();
    let marked = held
        .iter()
        .find(|entry| entry.template.id == added.template.id)
        .unwrap()
        .clone();
    assert!(marked.provenance.unwrap().source_removed);
    assert_eq!(
        marked.template, added.template,
        "the segments stay as they are"
    );
    library.write_imported_template(&updated).unwrap();
    let held = library.library_templates().unwrap();
    let restored = held
        .iter()
        .find(|entry| entry.template.id == added.template.id)
        .unwrap()
        .clone();
    assert!(!restored.provenance.unwrap().source_removed);

    // 6. A template with a repeat group, a ramp, an absolute target and a
    //    cadence round-trips byte-identically through the store.
    let library = fresh();
    let complex = imported_template_with_group("46696129");
    library.write_imported_template(&complex).unwrap();
    let held = library.library_templates().unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].template, complex.template);
    assert_eq!(held[0].provenance, Some(complex.provenance.clone()));

    // 7. A refused template (the domain's §8.2 validation) is never written.
    let mut invalid = imported_template("46696130", "Empty", 1, false);
    invalid.template.parts.clear();
    assert!(library.write_imported_template(&invalid).is_err());
    assert_eq!(library.library_templates().unwrap().len(), 1);
}

/// One imported template for the contract: the converted structure of a
/// two-step pulled workout with the provenance of the given revision and
/// source state.
fn imported_template(
    source_id: &str,
    name: &str,
    revision: u32,
    source_removed: bool,
) -> ImportedTemplate {
    let pulled = ImportedWorkout {
        source: WorkoutImportSource::Intervals,
        source_workout_id: source_id.to_string(),
        name: name.to_string(),
        steps: vec![
            sb_domain::ImportedStep::Segment(sb_domain::ImportedSegment {
                kind: SegmentKind::Warmup,
                label: "Warm up".to_string(),
                duration: sb_domain::ImportedDuration::Seconds(300),
                target: sb_domain::ImportedTarget::Power(TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(70),
                }),
                cadence: sb_domain::ImportedCadence::None,
            }),
            sb_domain::ImportedStep::Segment(sb_domain::ImportedSegment {
                kind: SegmentKind::Steady,
                label: "Set".to_string(),
                duration: sb_domain::ImportedDuration::Seconds(600),
                target: sb_domain::ImportedTarget::Power(TargetSpec::Power(Target::Absolute(
                    sb_domain::Watt::new(240).unwrap(),
                ))),
                cadence: sb_domain::ImportedCadence::Rpm(90),
            }),
        ],
    };
    let template = convert_imported_workout(&pulled).unwrap();
    let provenance = TemplateProvenance {
        source: WorkoutImportSource::Intervals,
        source_workout_id: source_id.to_string(),
        revision,
        source_removed,
        imported_fingerprint: template_fingerprint(&template),
    };
    ImportedTemplate::new(template, provenance).unwrap()
}

/// One imported template carrying a repeat group and a `between` segment.
fn imported_template_with_group(source_id: &str) -> ImportedTemplate {
    let id = WorkoutId::new(format!("import-intervals-{source_id}")).unwrap();
    let work = Segment {
        kind: SegmentKind::Work,
        label: "Work".to_string(),
        duration_s: 480,
        target: TargetSpec::Power(Target::PercentFtp(100)),
        cadence_rpm: Some(95),
    };
    let recovery = Segment {
        kind: SegmentKind::Recovery,
        label: "Recovery".to_string(),
        duration_s: 240,
        target: TargetSpec::Power(Target::PercentFtp(55)),
        cadence_rpm: None,
    };
    let template = WorkoutTemplate::new(
        id,
        "Four by eight",
        "Four eight-minute blocks",
        false,
        None,
        vec![
            TemplatePart::Repeat(RepeatGroup {
                label: "Main set".to_string(),
                repeats: 4,
                block: vec![work],
                between: Some(recovery),
            }),
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Cooldown,
                label: "Cool down".to_string(),
                duration_s: 300,
                target: TargetSpec::Power(Target::PercentFtp(45)),
                cadence_rpm: None,
            }),
        ],
    )
    .unwrap();
    let provenance =
        TemplateProvenance::first_import(WorkoutImportSource::Intervals, source_id, &template)
            .unwrap();
    ImportedTemplate::new(template, provenance).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_in_memory_library_passes_the_imported_template_contract() {
        imported_template_port_contract(|| Box::new(InMemoryImportedLibrary::empty()));
    }

    #[test]
    fn a_failing_library_and_an_unscripted_source_answer_their_errors() {
        let failing = InMemoryImportedLibrary::failing(PortError::Store("disk full".to_string()));
        assert!(failing.library_templates().is_err());
        assert!(
            failing
                .write_imported_template(&imported_template("1", "One", 1, false))
                .is_err()
        );
        assert!(failing.entries().is_empty());

        let library = InMemoryImportedLibrary::new([LibraryTemplate::local(
            sb_domain::starter_templates().remove(0),
        )]);
        assert_eq!(library.len(), 1);
        assert!(!library.is_empty());
        assert!(library.imported("nope").is_none());
        assert!(library.entries()[0].provenance.is_none());

        let source = FakeWorkoutImportSource::new();
        let request = WorkoutImportRequest {
            destination: SyncDestination::Intervals,
            oldest: "2000-01-01".to_string(),
            newest: "2099-12-31".to_string(),
            api_key: sb_ports::Secret::new("test-key-not-real"),
        };
        assert!(source.read_structured_workouts(&request).is_err());
        assert_eq!(source.calls().len(), 1);
        assert!(!source.made_no_call());
    }
}
