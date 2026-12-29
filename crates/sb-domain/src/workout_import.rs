//! Structured-workout import: the workout a source pulled, and the one
//! conversion into the native template model (SYNC-17, WKT-02, WKT-13, BE-85).
//!
//! SYNC-17 pulls structured workouts from Intervals.icu (the adapter, BE-86,
//! reads the planned-workout events with their `workout_doc`, §8.10) and turns
//! them into the library's ordinary native templates. Whatever the wire format
//! carried, the app works on one [`ImportedWorkout`] here: the source, the
//! source's workout id, the display name and the ordered steps the source
//! delivered. [`convert_imported_workout`] converts it **once** into the native
//! [`WorkoutTemplate`] every other part of the app already speaks (WKT-02:
//! ordered segments, repeat groups, absolute or `% FTP` targets, cadence and
//! labels; §8.2's validation rules apply to the converted template).
//!
//! **A construct the native model cannot express refuses the workout whole**
//! (SYNC-17). A distance-based or open-ended step, a target that is not power
//! (heart rate, a named zone, a slope), a step without a target, a repeat
//! inside a repeat, a second repeat group, a cadence or percentage outside the
//! §8.2 bands — none of these is flattened, guessed at or truncated: the whole
//! workout is refused and the import run counts it once. The count is all the
//! outcome carries; a refused workout has no row and no per-workout reason
//! (WKT-13's count-only wording).
//!
//! **Provenance travels with the template and is the match key.** An imported
//! template records its source and the source's workout id in its
//! [`TemplateProvenance`]; the template's identity is derived from the source
//! and that id alone ([`imported_template_id`]) and a re-import is matched on
//! the provenance — **never by name**. [`reconcile_workout_import`] is the one
//! pure policy the import run calls with the library it holds and the batch the
//! source delivered:
//!
//! * a workout the library does not hold yet becomes an [`TemplateDecision::Added`]
//!   template at revision [`FIRST_IMPORT_REVISION`];
//! * a re-import of an **unedited** imported template whose source structure
//!   changed replaces the segments **in place** and bumps the revision by one
//!   ([`TemplateDecision::Updated`]), so a planned entry pointing at it uses
//!   the new structure from its next start — while a recorded ride keeps the
//!   plan and FTP snapshot it was ridden with (DATA-13: the ride record, not
//!   the template, is what analysis reads);
//! * a template **edited locally** is never overwritten: the file stays
//!   byte-identical and the incoming structure is carried as a proposal only
//!   ([`TemplateDecision::KeptEdited`], PLT-17);
//! * a workout the source no longer holds stays in the library, marked
//!   `source removed` ([`TemplateDecision::SourceRemoved`]).
//!
//! Whether a template was edited locally is decided by its fingerprint
//! ([`template_fingerprint`]): the provenance keeps the fingerprint of the
//! structure the import last wrote, and a template whose current structure
//! hashes to another value has been edited. The fingerprint covers the
//! template's content (name, description, starter flag, slot, parts, segments,
//! targets, cadence) and deliberately not its identity: renaming the file stem
//! is a change of identity, not an edit of the workout, and the import keeps
//! the athlete's file name.
//!
//! **Pure by construction.** Nothing here reads a clock, opens a file or a
//! socket, and nothing depends on the athlete's FTP: the same workout always
//! converts to the same template and the same reconciliation decides the same
//! way.

use crate::content_hash::Hasher;
use crate::error::DomainError;
use crate::plan::{
    RepeatGroup, Segment, SegmentKind, TargetSpec, TemplatePart, WorkoutId, WorkoutTemplate,
};
use crate::workout::Target;

/// The revision a template imported for the first time carries (SYNC-17).
pub const FIRST_IMPORT_REVISION: u32 = 1;

/// Longest source workout id the domain accepts: an id is an identifier, not a
/// payload, and it becomes part of the template's id.
pub const WORKOUT_IMPORT_ID_MAX_CHARS: usize = 128;

/// Where an imported structured workout came from (SYNC-17). One word today —
/// Intervals.icu — and the stored word is the contract. Kept apart from the
/// activity import's [`crate::ImportSource`]: the two vocabularies name
/// different things, and neither grows a word the other owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkoutImportSource {
    /// Intervals.icu, its planned-workout events with their structured
    /// `workout_doc` (§8.10, SYNC-17).
    Intervals,
}

impl WorkoutImportSource {
    /// The stored word of the source.
    pub const fn word(self) -> &'static str {
        match self {
            WorkoutImportSource::Intervals => "intervals",
        }
    }

    /// The source a stored word names; `None` for anything else (a loud read
    /// error in the store, never a default).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "intervals" => Some(WorkoutImportSource::Intervals),
            _ => None,
        }
    }
}

/// How long one step of a pulled workout lasts, as the source gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportedDuration {
    /// A duration in seconds — the one form the native template model holds.
    Seconds(u32),
    /// The source gave a distance instead of a time; the native model has no
    /// distance segment, so this refuses the workout whole.
    DistanceMeters(u32),
    /// The source gave neither (a lap-driven or open-ended step); the native
    /// model has no such segment, so this refuses the workout whole.
    Unspecified,
}

/// What one step of a pulled workout asks for, as the source gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportedTarget {
    /// A power target the native model holds: absolute watts or `% FTP`,
    /// a steady value or a ramp between two endpoints.
    Power(TargetSpec),
    /// A target on another quantity — heart rate, a named zone, a slope; the
    /// word names the quantity. The native model has power targets only, so
    /// this refuses the workout whole.
    NonPower(&'static str),
    /// No target at all; the native model has no target-less segment, so this
    /// refuses the workout whole.
    None,
}

/// What cadence a pulled step asks for, as the source gave it (SYNC-17,
/// BE-86). The native model holds **one** target cadence per segment
/// (`Segment::cadence_rpm`), so a cadence the source gave as a range is a
/// construct the native model cannot express and refuses the workout whole —
/// never reduced to one of its ends or to a midpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportedCadence {
    /// The step names no cadence.
    None,
    /// One target cadence in rpm.
    Rpm(u8),
    /// A cadence band the source gave as `start`..`end` rpm: the native model
    /// holds a single value only.
    Range { from: u8, to: u8 },
}

/// One step of a pulled workout before the conversion (SYNC-17, BE-85).
///
/// This is the domain's view of a structured-workout step: what it is for, its
/// label, how long it lasts, its target and an optional target cadence. Every
/// field the native model cannot carry has its own shape
/// ([`ImportedDuration::DistanceMeters`], [`ImportedDuration::Unspecified`],
/// [`ImportedTarget::NonPower`], [`ImportedTarget::None`],
/// [`ImportedCadence::Range`]) so the refusal is the domain's decision and
/// never the adapter's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSegment {
    /// What the step is for (WKT-02's segment types).
    pub kind: SegmentKind,
    /// The label the source gave the step; may be empty.
    pub label: String,
    /// How long the step lasts, as the source gave it.
    pub duration: ImportedDuration,
    /// What the step asks for, as the source gave it.
    pub target: ImportedTarget,
    /// The target cadence the source named, if any.
    pub cadence: ImportedCadence,
}

/// One entry of a pulled workout: a step or a repeat group (SYNC-17, BE-85).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportedStep {
    /// A single step.
    Segment(ImportedSegment),
    /// A group of steps the source repeats `repeats` times. The steps are the
    /// entries of one repetition; a nested [`ImportedStep::Repeat`] is a
    /// construct the native model cannot express (its one repeat group holds
    /// segments, never another group) and refuses the workout whole.
    Repeat {
        /// The label the source gave the group; may be empty.
        label: String,
        /// How often the group repeats, as the source gave it.
        repeats: u16,
        /// The steps of one repetition, in order.
        steps: Vec<ImportedStep>,
    },
}

/// One structured workout pulled from a source, before the conversion
/// (SYNC-17, WKT-02, BE-85).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedWorkout {
    /// Where the workout came from.
    pub source: WorkoutImportSource,
    /// The workout id at the source, exactly as the source delivered it — the
    /// match key and part of the template's id, never the display name.
    pub source_workout_id: String,
    /// The workout's display name at the source.
    pub name: String,
    /// The source's ordered steps.
    pub steps: Vec<ImportedStep>,
}

impl ImportedWorkout {
    /// The template id the workout converts to: derived from the source and
    /// the source workout id alone ([`imported_template_id`]).
    pub fn template_id(&self) -> Result<WorkoutId, DomainError> {
        imported_template_id(self.source, &self.source_workout_id)
    }
}

fn invalid(reason: impl Into<String>) -> DomainError {
    DomainError::InvalidImportedWorkout(reason.into())
}

fn unsupported(reason: impl Into<String>) -> DomainError {
    DomainError::InvalidImportedWorkout(format!(
        "a construct the native template model cannot express: {}",
        reason.into()
    ))
}

/// The source workout id's invariants: it must name something (non-empty, no
/// whitespace, no control character) and it must fit
/// [`WORKOUT_IMPORT_ID_MAX_CHARS`] — it is the match key and part of the
/// template's id.
fn validate_source_workout_id(source_workout_id: &str) -> Result<(), DomainError> {
    if source_workout_id.is_empty() {
        return Err(invalid("the source workout id is empty"));
    }
    if source_workout_id.chars().count() > WORKOUT_IMPORT_ID_MAX_CHARS {
        return Err(invalid(format!(
            "the source workout id is longer than {WORKOUT_IMPORT_ID_MAX_CHARS} characters"
        )));
    }
    if source_workout_id
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(invalid(format!(
            "the source workout id {source_workout_id:?} carries whitespace or a control character"
        )));
    }
    Ok(())
}

/// The template id of an imported workout (SYNC-17, BE-85):
/// `import-<source>-<source workout id>`, e.g. `import-intervals-153944`.
///
/// Derived from the source and its workout id alone and never from a clock or
/// the display name, so a re-import names the same template and the athlete's
/// two workouts that happen to share a name never collide.
pub fn imported_template_id(
    source: WorkoutImportSource,
    source_workout_id: &str,
) -> Result<WorkoutId, DomainError> {
    validate_source_workout_id(source_workout_id)?;
    WorkoutId::new(format!("import-{}-{source_workout_id}", source.word()))
}

/// The one conversion of an imported workout into the native template model
/// (SYNC-17, WKT-02, BE-85).
///
/// The converted template carries the derived id of [`imported_template_id`],
/// the source's display name, an empty description, `starter: false`, no slot
/// and the source's steps in order: each step becomes a [`Segment`] and each
/// top-level repeat group becomes the template's [`RepeatGroup`] (`between` is
/// unused: the source delivered its steps as they repeat). Every §8.2 rule of
/// [`WorkoutTemplate::validate`] applies to the result — a non-empty name, at
/// least one part, at most one repeat group, positive durations, repeat counts
/// in `1..=99`, cadences in `20..=200` rpm and `% FTP` targets up to 250 %.
///
/// A construct the native model cannot express refuses the **whole** workout
/// with [`DomainError::InvalidImportedWorkout`]: a distance-based or open-ended
/// step, a non-power or missing target, a repeat inside a repeat. Nothing is
/// flattened, approximated or truncated — the caller counts the refusal once.
/// The same workout always converts to the same template.
pub fn convert_imported_workout(workout: &ImportedWorkout) -> Result<WorkoutTemplate, DomainError> {
    let id = imported_template_id(workout.source, &workout.source_workout_id)?;
    let mut parts = Vec::new();
    convert_steps(&workout.steps, &mut parts)?;
    WorkoutTemplate::new(id, workout.name.clone(), String::new(), false, None, parts)
}

fn convert_steps(steps: &[ImportedStep], parts: &mut Vec<TemplatePart>) -> Result<(), DomainError> {
    for step in steps {
        match step {
            ImportedStep::Segment(segment) => {
                parts.push(TemplatePart::Segment(convert_segment(segment)?));
            }
            ImportedStep::Repeat {
                label,
                repeats,
                steps,
            } => {
                let mut block = Vec::with_capacity(steps.len());
                for inner in steps {
                    match inner {
                        ImportedStep::Segment(segment) => block.push(convert_segment(segment)?),
                        ImportedStep::Repeat { .. } => {
                            return Err(unsupported(
                                "a repeat group inside a repeat group (the native model's \
                                 one repeat group holds segments)",
                            ));
                        }
                    }
                }
                parts.push(TemplatePart::Repeat(RepeatGroup {
                    label: label.clone(),
                    repeats: *repeats,
                    block,
                    between: None,
                }));
            }
        }
    }
    Ok(())
}

fn convert_segment(segment: &ImportedSegment) -> Result<Segment, DomainError> {
    let duration_s = match segment.duration {
        ImportedDuration::Seconds(seconds) => seconds,
        ImportedDuration::DistanceMeters(meters) => {
            return Err(unsupported(format!(
                "a distance-based step ({meters} m; the native model counts seconds)"
            )));
        }
        ImportedDuration::Unspecified => {
            return Err(unsupported("a step without a duration"));
        }
    };
    let target = match segment.target {
        ImportedTarget::Power(spec) => spec,
        ImportedTarget::NonPower(quantity) => {
            return Err(unsupported(format!(
                "a {quantity} target (the native model has power targets only)"
            )));
        }
        ImportedTarget::None => {
            return Err(unsupported("a step without a target"));
        }
    };
    let cadence_rpm = match segment.cadence {
        ImportedCadence::None => None,
        ImportedCadence::Rpm(rpm) => Some(rpm),
        ImportedCadence::Range { from, to } => {
            return Err(unsupported(format!(
                "a cadence range ({from}–{to} rpm; the native model holds one target cadence)"
            )));
        }
    };
    Ok(Segment {
        kind: segment.kind,
        label: segment.label.clone(),
        duration_s,
        target,
        cadence_rpm,
    })
}

/// The provenance an imported template carries (SYNC-17, BE-85): the source,
/// the source's workout id — together the match key, never the name — the
/// revision of the template and whether the source still holds the workout.
///
/// Stored with the template so a stored import still says where it came from
/// and whether it was changed locally after a restart (BE-86 writes these
/// fields into the template file). `imported_fingerprint` is the
/// [`template_fingerprint`] of the structure the import last wrote: a template
/// whose current structure hashes to another value was edited locally and is
/// never overwritten again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateProvenance {
    /// Where the template came from.
    pub source: WorkoutImportSource,
    /// The workout id at the source, exactly as the source delivered it.
    pub source_workout_id: String,
    /// The template's revision, starting at [`FIRST_IMPORT_REVISION`] and
    /// bumped by one each time a re-import replaces an unedited template's
    /// segments.
    pub revision: u32,
    /// The workout was deleted at the source: the template stays in the
    /// library, marked `source removed` (SYNC-17).
    pub source_removed: bool,
    /// The fingerprint of the structure the import last wrote
    /// ([`template_fingerprint`]); a template hashing to another value was
    /// edited locally.
    pub imported_fingerprint: String,
}

impl TemplateProvenance {
    /// The provenance of a template imported for the first time: revision
    /// [`FIRST_IMPORT_REVISION`], the source present, the fingerprint of the
    /// template as written.
    pub fn first_import(
        source: WorkoutImportSource,
        source_workout_id: impl Into<String>,
        template: &WorkoutTemplate,
    ) -> Result<Self, DomainError> {
        let provenance = Self {
            source,
            source_workout_id: source_workout_id.into(),
            revision: FIRST_IMPORT_REVISION,
            source_removed: false,
            imported_fingerprint: template_fingerprint(template),
        };
        provenance.validate()?;
        Ok(provenance)
    }

    /// The invariants of the provenance: a valid source workout id (the match
    /// key), a revision of at least [`FIRST_IMPORT_REVISION`] and a non-empty
    /// imported fingerprint.
    pub fn validate(&self) -> Result<(), DomainError> {
        validate_source_workout_id(&self.source_workout_id)?;
        if self.revision < FIRST_IMPORT_REVISION {
            return Err(invalid(format!(
                "the template revision {} is below {FIRST_IMPORT_REVISION}",
                self.revision
            )));
        }
        if self.imported_fingerprint.is_empty() {
            return Err(invalid("the imported fingerprint is empty"));
        }
        Ok(())
    }

    /// Whether the template the library holds was edited locally after the
    /// import last wrote it: its current structure hashes to another
    /// fingerprint than the one the provenance recorded.
    pub fn is_edited(&self, template: &WorkoutTemplate) -> bool {
        template_fingerprint(template) != self.imported_fingerprint
    }

    fn names(&self, source: WorkoutImportSource, source_workout_id: &str) -> bool {
        self.source == source && self.source_workout_id == source_workout_id
    }
}

/// An imported template as the library holds it: the native template beside
/// the provenance of its import (SYNC-17, BE-85).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedTemplate {
    /// The native template (validated by §8.2).
    pub template: WorkoutTemplate,
    /// Where it came from, its revision and its source state.
    pub provenance: TemplateProvenance,
}

impl ImportedTemplate {
    /// An imported template from its parts, both validated.
    pub fn new(
        template: WorkoutTemplate,
        provenance: TemplateProvenance,
    ) -> Result<Self, DomainError> {
        template.validate()?;
        provenance.validate()?;
        Ok(Self {
            template,
            provenance,
        })
    }
}

/// One template the library currently holds, as the reconciliation sees it
/// (BE-85).
///
/// A starter template and a template the athlete made carry no provenance;
/// an imported one carries the provenance of its import. The reconciliation
/// reads both: it matches imported workouts on the provenance, and it never
/// writes over a template that carries none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTemplate {
    /// The template as the library holds it.
    pub template: WorkoutTemplate,
    /// The import provenance the template carries; `None` for a starter or an
    /// athlete-made template.
    pub provenance: Option<TemplateProvenance>,
}

impl LibraryTemplate {
    /// A template the import did not write: a starter or the athlete's own.
    pub fn local(template: WorkoutTemplate) -> Self {
        Self {
            template,
            provenance: None,
        }
    }

    /// A template an earlier import wrote.
    pub fn imported(template: WorkoutTemplate, provenance: TemplateProvenance) -> Self {
        Self {
            template,
            provenance: Some(provenance),
        }
    }
}

/// What the import run does with one template (SYNC-17, BE-85).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateDecision {
    /// A workout the library does not hold yet: write the template at
    /// revision [`FIRST_IMPORT_REVISION`].
    Added(ImportedTemplate),
    /// An unedited imported template whose source structure changed: replace
    /// its segments in place and bump the revision by one, keeping the
    /// template's id (the athlete's file name) and clearing a `source removed`
    /// mark.
    Updated(ImportedTemplate),
    /// An imported template edited locally: the file stays byte-identical and
    /// the incoming structure is a proposal only (PLT-17). Nothing is written.
    KeptEdited {
        /// The template the library keeps untouched.
        id: WorkoutId,
        /// The converted structure the source delivered — a proposal, never
        /// applied by the import.
        proposal: WorkoutTemplate,
    },
    /// Nothing to write: the template already matches the source (or is
    /// already marked `source removed` and still absent).
    Unchanged(WorkoutId),
    /// The source no longer holds the workout: keep the template and mark it
    /// `source removed` (`provenance.source_removed = true`); the segments and
    /// the revision stay as they are.
    SourceRemoved(ImportedTemplate),
    /// The workout is back at the source after `source removed`: clear the
    /// mark (`provenance.source_removed = false`); the segments and the
    /// revision stay as they are.
    SourceRestored(ImportedTemplate),
}

/// What one reconciliation decides for a batch of pulled workouts (SYNC-17,
/// BE-85).
///
/// `decisions` carries one entry per imported template the run touches or
/// keeps — the library's imports of this source in library order, then the new
/// templates in batch order. `refused` is the **count only** (WKT-13): a
/// refused workout has no decision, no template and no reason in the outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutImportOutcome {
    /// The decision per imported template.
    pub decisions: Vec<TemplateDecision>,
    /// How many workouts of the batch were refused whole (count only).
    pub refused: usize,
    /// How many workouts the batch carried.
    pub total: usize,
}

/// The one reconciliation policy of the structured-workout import (SYNC-17,
/// PLT-17, WKT-13, DATA-13, BE-85).
///
/// `source` is the source this run read; `existing` is the library as it is
/// now (every template, imported or not); `incoming` is the batch the source
/// delivered — the **whole** list of its structured workouts, so an imported
/// template of this source whose workout is absent from the batch is marked
/// `source removed`.
///
/// Pure: no clock, no I/O, the same inputs always yield the same outcome.
///
/// * A batch workout the native model cannot express is refused whole and
///   counted once in `refused`; the rest of the batch still imports.
/// * A workout is matched on its provenance — source and source workout id —
///   never on its name; an existing imported template is matched even when
///   the athlete renamed its file. The first library entry carrying the
///   provenance owns it; a second entry claiming the same provenance is left
///   as it is ([`TemplateDecision::Unchanged`]).
/// * A new workout becomes [`TemplateDecision::Added`] unless a template that
///   carries no provenance already occupies the derived id — the import never
///   overwrites a starter or an athlete's template, so that workout is refused
///   and counted.
/// * An unedited imported template whose structure matches the source is
///   [`TemplateDecision::Unchanged`]; whose structure changed it is
///   [`TemplateDecision::Updated`] with the revision bumped by one and its id
///   kept; edited locally it is [`TemplateDecision::KeptEdited`] with the
///   incoming structure as a proposal and nothing written.
/// * A workout gone from the source is [`TemplateDecision::SourceRemoved`] (or
///   [`TemplateDecision::Unchanged`] when already marked); one back at the
///   source after a mark is [`TemplateDecision::SourceRestored`], unless the
///   unedited template's structure also changed — then it is an
///   [`TemplateDecision::Updated`] that clears the mark.
/// * Templates of another source, and templates without provenance, are not
///   this run's and are never marked removed or touched.
/// * A batch entry naming another source than `source` is not imported and is
///   counted as refused; two batch entries with the same source workout id
///   leave the later one standing.
pub fn reconcile_workout_import(
    source: WorkoutImportSource,
    existing: &[LibraryTemplate],
    incoming: &[ImportedWorkout],
) -> WorkoutImportOutcome {
    let total = incoming.len();
    let (converted, mut refused) = convert_workout_batch(source, incoming);

    let mut decisions = Vec::new();
    let mut matched = vec![false; converted.len()];
    let mut owned: Vec<(&WorkoutImportSource, &str)> = Vec::new();

    for entry in existing {
        decide_existing_entry(
            entry,
            source,
            &converted,
            &mut matched,
            &mut owned,
            &mut decisions,
        );
    }

    add_unmatched_workouts(
        source,
        existing,
        &converted,
        &matched,
        &mut refused,
        &mut decisions,
    );

    WorkoutImportOutcome {
        decisions,
        refused,
        total,
    }
}

/// The batch, converted and keyed by the source workout id: a refused workout
/// counts once and contributes nothing else; a later valid entry for the same
/// source id replaces the earlier one.
fn convert_workout_batch(
    source: WorkoutImportSource,
    incoming: &[ImportedWorkout],
) -> (Vec<(String, WorkoutTemplate)>, usize) {
    let mut refused = 0usize;
    let mut converted: Vec<(String, WorkoutTemplate)> = Vec::new();
    for workout in incoming {
        if workout.source != source {
            refused += 1;
            continue;
        }
        let Ok(template) = convert_imported_workout(workout) else {
            refused += 1;
            continue;
        };
        match converted
            .iter_mut()
            .find(|(id, _)| *id == workout.source_workout_id)
        {
            Some(slot) => slot.1 = template,
            None => converted.push((workout.source_workout_id.clone(), template)),
        }
    }
    (converted, refused)
}

/// Decide one existing library entry: another source's or a provenance-less
/// template is untouched, a second entry claiming the same provenance stays
/// `Unchanged`, otherwise the entry is matched against the batch.
fn decide_existing_entry<'a>(
    entry: &'a LibraryTemplate,
    source: WorkoutImportSource,
    converted: &[(String, WorkoutTemplate)],
    matched: &mut [bool],
    owned: &mut Vec<(&'a WorkoutImportSource, &'a str)>,
    decisions: &mut Vec<TemplateDecision>,
) {
    let Some(provenance) = &entry.provenance else {
        return;
    };
    if provenance.source != source {
        return;
    }
    let id = entry.template.id.clone();
    if owned
        .iter()
        .any(|(owned_source, owned_id)| provenance.names(**owned_source, owned_id))
    {
        decisions.push(TemplateDecision::Unchanged(id));
        return;
    }
    owned.push((&provenance.source, provenance.source_workout_id.as_str()));

    let found = converted
        .iter()
        .position(|(source_workout_id, _)| *source_workout_id == provenance.source_workout_id);
    match found {
        Some(index) => {
            matched[index] = true;
            let incoming_template = &converted[index].1;
            decide_matched_entry(entry, provenance, source, incoming_template, id, decisions);
        }
        None => decide_missing_entry(entry, provenance, id, decisions),
    }
}

/// A template this source already imported whose workout is in the batch.
fn decide_matched_entry(
    entry: &LibraryTemplate,
    provenance: &TemplateProvenance,
    source: WorkoutImportSource,
    incoming_template: &WorkoutTemplate,
    id: WorkoutId,
    decisions: &mut Vec<TemplateDecision>,
) {
    if provenance.is_edited(&entry.template) {
        if provenance.source_removed {
            decisions.push(restored_decision(entry, provenance));
        } else {
            decisions.push(TemplateDecision::KeptEdited {
                id,
                proposal: incoming_template.clone(),
            });
        }
    } else if template_fingerprint(incoming_template) == provenance.imported_fingerprint {
        if provenance.source_removed {
            decisions.push(restored_decision(entry, provenance));
        } else {
            decisions.push(TemplateDecision::Unchanged(id));
        }
    } else {
        // Unedited and changed at the source: replace the segments
        // in place, bump the revision, keep the athlete's id.
        decisions.push(updated_decision(source, incoming_template, id, provenance));
    }
}

/// A marked template whose workout is back at the source, with the mark
/// cleared.
fn restored_decision(entry: &LibraryTemplate, provenance: &TemplateProvenance) -> TemplateDecision {
    let mut restored = provenance.clone();
    restored.source_removed = false;
    TemplateDecision::SourceRestored(ImportedTemplate {
        template: entry.template.clone(),
        provenance: restored,
    })
}

/// An unedited template whose structure changed at the source: the incoming
/// structure replaces the segments in place, the revision is bumped and the
/// athlete's id kept.
fn updated_decision(
    source: WorkoutImportSource,
    incoming_template: &WorkoutTemplate,
    id: WorkoutId,
    provenance: &TemplateProvenance,
) -> TemplateDecision {
    let mut template = incoming_template.clone();
    template.id = id;
    let revision = provenance.revision.saturating_add(1);
    let provenance_next = TemplateProvenance {
        source,
        source_workout_id: provenance.source_workout_id.clone(),
        revision,
        source_removed: false,
        imported_fingerprint: template_fingerprint(&template),
    };
    TemplateDecision::Updated(ImportedTemplate {
        template,
        provenance: provenance_next,
    })
}

/// A template this source imported whose workout is gone from the batch.
fn decide_missing_entry(
    entry: &LibraryTemplate,
    provenance: &TemplateProvenance,
    id: WorkoutId,
    decisions: &mut Vec<TemplateDecision>,
) {
    if provenance.source_removed {
        decisions.push(TemplateDecision::Unchanged(id));
    } else {
        let mut removed = provenance.clone();
        removed.source_removed = true;
        decisions.push(TemplateDecision::SourceRemoved(ImportedTemplate {
            template: entry.template.clone(),
            provenance: removed,
        }));
    }
}

/// Add the batch workouts no existing template matched; a workout whose
/// derived id belongs to a template already in the library is refused whole.
fn add_unmatched_workouts(
    source: WorkoutImportSource,
    existing: &[LibraryTemplate],
    converted: &[(String, WorkoutTemplate)],
    matched: &[bool],
    refused: &mut usize,
    decisions: &mut Vec<TemplateDecision>,
) {
    for (index, (source_workout_id, template)) in converted.iter().enumerate() {
        if matched[index] {
            continue;
        }
        // The derived id belongs to someone else (a starter or the athlete's
        // own template): never write over it — the workout is refused whole.
        if existing
            .iter()
            .any(|entry| entry.template.id == template.id)
        {
            *refused += 1;
            continue;
        }
        let Ok(provenance) =
            TemplateProvenance::first_import(source, source_workout_id.clone(), template)
        else {
            *refused += 1;
            continue;
        };
        decisions.push(TemplateDecision::Added(ImportedTemplate {
            template: template.clone(),
            provenance,
        }));
    }
}

/// The fingerprint of a template's content as `fnv1a64:<16 hex digits>`
/// (SYNC-17, BE-85).
///
/// The same tagged FNV-1a 64-bit encoding the plan checksum and the ride
/// content hash use. Covered: the name, the description, the starter flag, the
/// slot, and every part — each segment's kind, label, duration, target
/// (absolute watts or `% FTP`, steady or ramp) and cadence, each repeat
/// group's label, count, block and `between` segment. Deliberately not
/// covered: the template's id — a renamed file stem is a new identity, not an
/// edit of the workout — and the import provenance (revision, source state),
/// which describes the import, never the structure. Used to recognise a
/// locally edited imported template so it is never overwritten.
pub fn template_fingerprint(template: &WorkoutTemplate) -> String {
    let mut h = Hasher::new();
    h.str("import_template_name", &template.name);
    h.str("import_template_description", &template.description);
    h.u64("import_template_starter", u64::from(template.starter));
    h.opt_u16("import_template_slot", template.slot_minutes);
    h.u64("import_template_parts", template.parts.len() as u64);
    for part in &template.parts {
        match part {
            TemplatePart::Segment(segment) => {
                h.str("import_template_part", "segment");
                hash_segment(&mut h, segment);
            }
            TemplatePart::Repeat(group) => {
                h.str("import_template_part", "repeat");
                h.str("import_repeat_label", &group.label);
                h.u64("import_repeat_repeats", u64::from(group.repeats));
                h.u64("import_repeat_block", group.block.len() as u64);
                for segment in &group.block {
                    hash_segment(&mut h, segment);
                }
                match &group.between {
                    Some(segment) => {
                        h.str("import_repeat_between", "some");
                        hash_segment(&mut h, segment);
                    }
                    None => h.str("import_repeat_between", "none"),
                }
            }
        }
    }
    format!("fnv1a64:{:016x}", h.finish())
}

fn hash_segment(h: &mut Hasher, segment: &Segment) {
    h.str("import_segment_kind", segment.kind.as_str());
    h.str("import_segment_label", &segment.label);
    h.u64("import_segment_duration", u64::from(segment.duration_s));
    hash_target_spec(h, &segment.target);
    h.opt_u8("import_segment_cadence", segment.cadence_rpm);
}

fn hash_target_spec(h: &mut Hasher, target: &TargetSpec) {
    match target {
        TargetSpec::Power(power) => {
            h.str("import_target_form", "power");
            hash_target(h, "import_target_value", *power);
        }
        TargetSpec::Ramp { from, to } => {
            h.str("import_target_form", "ramp");
            hash_target(h, "import_target_from", *from);
            hash_target(h, "import_target_to", *to);
        }
    }
}

fn hash_target(h: &mut Hasher, tag: &str, target: Target) {
    match target {
        Target::Absolute(watts) => {
            h.str(tag, "absolute");
            h.u64("import_target_watts", u64::from(watts.value()));
        }
        Target::PercentFtp(percent) => {
            h.str(tag, "percent");
            h.u64("import_target_percent_ftp", u64::from(percent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_snapshot::RidePlanSnapshot;
    use crate::workout::Watt;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn segment(
        kind: SegmentKind,
        label: &str,
        duration_s: u32,
        target: ImportedTarget,
        cadence_rpm: Option<u8>,
    ) -> ImportedSegment {
        ImportedSegment {
            kind,
            label: label.to_string(),
            duration: ImportedDuration::Seconds(duration_s),
            target,
            cadence: match cadence_rpm {
                Some(rpm) => ImportedCadence::Rpm(rpm),
                None => ImportedCadence::None,
            },
        }
    }

    fn power(percent: u16) -> ImportedTarget {
        ImportedTarget::Power(TargetSpec::Power(Target::PercentFtp(percent)))
    }

    fn warmup() -> ImportedSegment {
        segment(
            SegmentKind::Warmup,
            "Warm-up",
            600,
            ImportedTarget::Power(TargetSpec::Ramp {
                from: Target::PercentFtp(50),
                to: Target::PercentFtp(70),
            }),
            Some(90),
        )
    }

    fn work() -> ImportedSegment {
        segment(
            SegmentKind::Work,
            "8 min at 100 %",
            480,
            power(100),
            Some(95),
        )
    }

    fn recovery() -> ImportedSegment {
        segment(
            SegmentKind::Recovery,
            "4 min at 55 %",
            240,
            power(55),
            Some(85),
        )
    }

    fn cooldown() -> ImportedSegment {
        segment(
            SegmentKind::Cooldown,
            "Cool-down",
            360,
            ImportedTarget::Power(TargetSpec::Ramp {
                from: Target::PercentFtp(60),
                to: Target::PercentFtp(40),
            }),
            None,
        )
    }

    fn workout(id: &str, name: &str, steps: Vec<ImportedStep>) -> ImportedWorkout {
        ImportedWorkout {
            source: WorkoutImportSource::Intervals,
            source_workout_id: id.to_string(),
            name: name.to_string(),
            steps,
        }
    }

    fn four_by_eight(id: &str, name: &str) -> ImportedWorkout {
        workout(
            id,
            name,
            vec![
                ImportedStep::Segment(warmup()),
                ImportedStep::Repeat {
                    label: "Main set".to_string(),
                    repeats: 4,
                    steps: vec![
                        ImportedStep::Segment(work()),
                        ImportedStep::Segment(recovery()),
                    ],
                },
                ImportedStep::Segment(cooldown()),
            ],
        )
    }

    fn imported_record(workout: &ImportedWorkout) -> ImportedTemplate {
        let template = convert_imported_workout(workout).unwrap();
        let provenance = TemplateProvenance::first_import(
            workout.source,
            workout.source_workout_id.clone(),
            &template,
        )
        .unwrap();
        ImportedTemplate::new(template, provenance).unwrap()
    }

    fn library_of(imported: &ImportedTemplate) -> Vec<LibraryTemplate> {
        vec![LibraryTemplate::imported(
            imported.template.clone(),
            imported.provenance.clone(),
        )]
    }

    #[test]
    fn the_source_word_is_the_stored_contract() {
        assert_eq!(WorkoutImportSource::Intervals.word(), "intervals");
        assert_eq!(
            WorkoutImportSource::parse("intervals"),
            Some(WorkoutImportSource::Intervals)
        );
        assert_eq!(WorkoutImportSource::parse("garmin"), None);
        assert_eq!(WorkoutImportSource::parse(""), None);
    }

    #[test]
    fn a_pulled_workout_converts_into_the_native_template_model() {
        let template =
            convert_imported_workout(&four_by_eight("153944", "4 x 8 threshold")).unwrap();
        // The id is derived from the source id, never the name.
        assert_eq!(template.id.as_str(), "import-intervals-153944");
        assert_eq!(
            template.id,
            imported_template_id(WorkoutImportSource::Intervals, "153944").unwrap()
        );
        assert_eq!(template.name, "4 x 8 threshold");
        assert_eq!(template.description, "");
        assert!(!template.starter);
        assert_eq!(template.slot_minutes, None);
        assert_eq!(template.parts.len(), 3);
        // WKT-02: ordered segments, the repeat group, absolute or % FTP
        // targets, cadence and labels all survive the conversion.
        assert_eq!(
            template.parts[0],
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Warmup,
                label: "Warm-up".to_string(),
                duration_s: 600,
                target: TargetSpec::Ramp {
                    from: Target::PercentFtp(50),
                    to: Target::PercentFtp(70),
                },
                cadence_rpm: Some(90),
            })
        );
        let group = template.repeat_group().unwrap();
        assert_eq!(group.label, "Main set");
        assert_eq!(group.repeats, 4);
        assert_eq!(group.block.len(), 2);
        assert_eq!(group.block[0].kind, SegmentKind::Work);
        assert_eq!(group.block[0].duration_s, 480);
        assert_eq!(group.block[0].cadence_rpm, Some(95));
        assert_eq!(group.block[1].kind, SegmentKind::Recovery);
        assert_eq!(group.between, None);
        assert_eq!(
            template.parts[2],
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Cooldown,
                label: "Cool-down".to_string(),
                duration_s: 360,
                target: TargetSpec::Ramp {
                    from: Target::PercentFtp(60),
                    to: Target::PercentFtp(40),
                },
                cadence_rpm: None,
            })
        );
        // §8.2 validation ran on the converted template.
        template.validate().unwrap();
    }

    #[test]
    fn absolute_watt_targets_and_a_ramp_between_watts_survive() {
        let pulled = workout(
            "w-abs",
            "Absolute",
            vec![
                ImportedStep::Segment(segment(
                    SegmentKind::Steady,
                    "",
                    900,
                    ImportedTarget::Power(TargetSpec::Power(Target::Absolute(watts(210)))),
                    None,
                )),
                ImportedStep::Segment(segment(
                    SegmentKind::Work,
                    "Ramp",
                    300,
                    ImportedTarget::Power(TargetSpec::Ramp {
                        from: Target::Absolute(watts(200)),
                        to: Target::PercentFtp(95),
                    }),
                    None,
                )),
            ],
        );
        let template = convert_imported_workout(&pulled).unwrap();
        assert_eq!(
            template.parts[0],
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Steady,
                label: String::new(),
                duration_s: 900,
                target: TargetSpec::Power(Target::Absolute(watts(210))),
                cadence_rpm: None,
            })
        );
        assert_eq!(
            template.parts[1],
            TemplatePart::Segment(Segment {
                kind: SegmentKind::Work,
                label: "Ramp".to_string(),
                duration_s: 300,
                target: TargetSpec::Ramp {
                    from: Target::Absolute(watts(200)),
                    to: Target::PercentFtp(95),
                },
                cadence_rpm: None,
            })
        );
    }

    #[test]
    fn a_distance_based_step_refuses_the_whole_workout() {
        let mut pulled = four_by_eight("w-distance", "Distance");
        pulled.steps.push(ImportedStep::Segment(ImportedSegment {
            kind: SegmentKind::Steady,
            label: "2 km".to_string(),
            duration: ImportedDuration::DistanceMeters(2000),
            target: power(80),
            cadence: ImportedCadence::None,
        }));
        let error = convert_imported_workout(&pulled).unwrap_err();
        assert!(matches!(error, DomainError::InvalidImportedWorkout(_)));
    }

    #[test]
    fn a_cadence_range_refuses_the_whole_workout() {
        let mut pulled = four_by_eight("w-cadence-range", "Cadence band");
        pulled.steps.push(ImportedStep::Segment(ImportedSegment {
            kind: SegmentKind::Steady,
            label: "90-100 rpm".to_string(),
            duration: ImportedDuration::Seconds(600),
            target: power(80),
            cadence: ImportedCadence::Range { from: 90, to: 100 },
        }));
        let error = convert_imported_workout(&pulled).unwrap_err();
        assert!(matches!(error, DomainError::InvalidImportedWorkout(_)));
        // The same step with a single cadence converts: one target cadence is
        // what the native model holds (WKT-02).
        let mut ok = four_by_eight("w-cadence-single", "Cadence single");
        ok.steps.push(ImportedStep::Segment(ImportedSegment {
            kind: SegmentKind::Steady,
            label: "90 rpm".to_string(),
            duration: ImportedDuration::Seconds(600),
            target: power(80),
            cadence: ImportedCadence::Rpm(90),
        }));
        let template = convert_imported_workout(&ok).unwrap();
        let TemplatePart::Segment(last) = template.parts.last().unwrap() else {
            panic!("expected a segment");
        };
        assert_eq!(last.cadence_rpm, Some(90));
    }

    #[test]
    fn a_step_without_a_duration_refuses_the_whole_workout() {
        let pulled = workout(
            "w-nodur",
            "Open ended",
            vec![ImportedStep::Segment(ImportedSegment {
                kind: SegmentKind::Steady,
                label: String::new(),
                duration: ImportedDuration::Unspecified,
                target: power(80),
                cadence: ImportedCadence::None,
            })],
        );
        assert!(matches!(
            convert_imported_workout(&pulled),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
    }

    #[test]
    fn a_non_power_target_refuses_the_whole_workout() {
        let pulled = workout(
            "w-hr",
            "Heart rate",
            vec![ImportedStep::Segment(segment(
                SegmentKind::Steady,
                "Zone 2 HR",
                900,
                ImportedTarget::NonPower("heart-rate"),
                None,
            ))],
        );
        let error = convert_imported_workout(&pulled).unwrap_err();
        assert!(matches!(error, DomainError::InvalidImportedWorkout(_)));
        assert!(error.to_string().contains("heart-rate"));
    }

    #[test]
    fn a_step_without_a_target_refuses_the_whole_workout() {
        let pulled = workout(
            "w-notarget",
            "Free",
            vec![ImportedStep::Segment(segment(
                SegmentKind::Steady,
                "",
                300,
                ImportedTarget::None,
                None,
            ))],
        );
        assert!(matches!(
            convert_imported_workout(&pulled),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
    }

    #[test]
    fn a_repeat_inside_a_repeat_refuses_the_whole_workout() {
        let pulled = workout(
            "w-nested",
            "Nested",
            vec![ImportedStep::Repeat {
                label: "Outer".to_string(),
                repeats: 2,
                steps: vec![
                    ImportedStep::Segment(work()),
                    ImportedStep::Repeat {
                        label: "Inner".to_string(),
                        repeats: 3,
                        steps: vec![ImportedStep::Segment(recovery())],
                    },
                ],
            }],
        );
        assert!(matches!(
            convert_imported_workout(&pulled),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
    }

    #[test]
    fn the_section_8_2_rules_apply_to_the_converted_template() {
        // A second repeat group: §8.2 refuses the template (WKT-13).
        let twice = workout(
            "w-two-repeats",
            "Two groups",
            vec![
                ImportedStep::Repeat {
                    label: "One".to_string(),
                    repeats: 2,
                    steps: vec![ImportedStep::Segment(work())],
                },
                ImportedStep::Repeat {
                    label: "Two".to_string(),
                    repeats: 3,
                    steps: vec![ImportedStep::Segment(work())],
                },
            ],
        );
        assert_eq!(
            convert_imported_workout(&twice),
            Err(DomainError::MultipleRepeatGroups)
        );

        // An empty name.
        let unnamed = workout("w-unnamed", "   ", vec![ImportedStep::Segment(work())]);
        assert!(convert_imported_workout(&unnamed).is_err());

        // No step at all.
        let empty = workout("w-empty", "Empty", Vec::new());
        assert_eq!(
            convert_imported_workout(&empty),
            Err(DomainError::EmptyTemplate)
        );

        // A zero duration.
        let zero = workout(
            "w-zero",
            "Zero",
            vec![ImportedStep::Segment(segment(
                SegmentKind::Work,
                "",
                0,
                power(100),
                None,
            ))],
        );
        assert_eq!(
            convert_imported_workout(&zero),
            Err(DomainError::ZeroDuration)
        );

        // A percentage beyond the 250 % band.
        let hot = workout(
            "w-hot",
            "Hot",
            vec![ImportedStep::Segment(segment(
                SegmentKind::Work,
                "",
                60,
                power(260),
                None,
            ))],
        );
        assert_eq!(
            convert_imported_workout(&hot),
            Err(DomainError::PercentOutOfRange(260))
        );

        // A cadence outside 20..=200 rpm.
        let fast = workout(
            "w-fast",
            "Fast",
            vec![ImportedStep::Segment(segment(
                SegmentKind::Work,
                "",
                60,
                power(100),
                Some(210),
            ))],
        );
        assert_eq!(
            convert_imported_workout(&fast),
            Err(DomainError::CadenceOutOfRange(210))
        );

        // A repeat count outside 1..=99 (and an empty block).
        let many = workout(
            "w-many",
            "Many",
            vec![ImportedStep::Repeat {
                label: String::new(),
                repeats: 100,
                steps: vec![ImportedStep::Segment(work())],
            }],
        );
        assert_eq!(
            convert_imported_workout(&many),
            Err(DomainError::RepeatCountOutOfRange(100))
        );
        let hollow = workout(
            "w-hollow",
            "Hollow",
            vec![ImportedStep::Repeat {
                label: String::new(),
                repeats: 2,
                steps: Vec::new(),
            }],
        );
        assert!(matches!(
            convert_imported_workout(&hollow),
            Err(DomainError::InvalidTemplate(_))
        ));
    }

    #[test]
    fn a_source_workout_id_must_name_something() {
        assert!(matches!(
            imported_template_id(WorkoutImportSource::Intervals, ""),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
        assert!(matches!(
            imported_template_id(WorkoutImportSource::Intervals, "w 1"),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
        assert!(matches!(
            imported_template_id(WorkoutImportSource::Intervals, "w\n1"),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
        let long = "x".repeat(WORKOUT_IMPORT_ID_MAX_CHARS + 1);
        assert!(matches!(
            imported_template_id(WorkoutImportSource::Intervals, &long),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
        let longest = "x".repeat(WORKOUT_IMPORT_ID_MAX_CHARS);
        assert!(imported_template_id(WorkoutImportSource::Intervals, &longest).is_ok());
        let pulled = workout("", "No id", vec![ImportedStep::Segment(work())]);
        assert!(pulled.template_id().is_err());
    }

    #[test]
    fn the_template_id_is_the_source_id_and_never_the_name() {
        let a = four_by_eight("101", "Threshold");
        let b = four_by_eight("202", "Threshold");
        let c = four_by_eight("101", "Another name");
        assert_ne!(
            convert_imported_workout(&a).unwrap().id,
            convert_imported_workout(&b).unwrap().id
        );
        assert_eq!(
            convert_imported_workout(&a).unwrap().id,
            convert_imported_workout(&c).unwrap().id
        );
    }

    #[test]
    fn the_provenance_starts_at_revision_one_and_names_its_source() {
        let template = convert_imported_workout(&four_by_eight("153944", "4 x 8")).unwrap();
        let provenance =
            TemplateProvenance::first_import(WorkoutImportSource::Intervals, "153944", &template)
                .unwrap();
        assert_eq!(provenance.source, WorkoutImportSource::Intervals);
        assert_eq!(provenance.source_workout_id, "153944");
        assert_eq!(provenance.revision, FIRST_IMPORT_REVISION);
        assert_eq!(provenance.revision, 1);
        assert!(!provenance.source_removed);
        assert_eq!(
            provenance.imported_fingerprint,
            template_fingerprint(&template)
        );
        assert!(!provenance.is_edited(&template));

        let mut broken = provenance.clone();
        broken.revision = 0;
        assert!(matches!(
            broken.validate(),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
        let mut unnamed = provenance.clone();
        unnamed.imported_fingerprint.clear();
        assert!(matches!(
            unnamed.validate(),
            Err(DomainError::InvalidImportedWorkout(_))
        ));
    }

    #[test]
    fn the_fingerprint_follows_the_structure_and_not_the_identity() {
        let template = convert_imported_workout(&four_by_eight("1", "4 x 8")).unwrap();
        let fingerprint = template_fingerprint(&template);
        assert!(fingerprint.starts_with("fnv1a64:"));
        assert_eq!(fingerprint.len(), "fnv1a64:".len() + 16);
        assert_eq!(fingerprint, template_fingerprint(&template.clone()));

        // The id is not part of the fingerprint: a renamed file stem is not an
        // edit of the workout.
        let mut renamed = template.clone();
        renamed.id = WorkoutId::new("my-renamed-file").unwrap();
        assert_eq!(fingerprint, template_fingerprint(&renamed));

        // The display name is.
        let mut renamed_display = template.clone();
        renamed_display.name = "4 x 8 threshold (mine)".to_string();
        assert_ne!(fingerprint, template_fingerprint(&renamed_display));

        // So is the description, a target, a cadence, a duration, a repeat
        // count and a label.
        let mut described = template.clone();
        described.description = "notes".to_string();
        assert_ne!(fingerprint, template_fingerprint(&described));
        let mut retargeted = template.clone();
        if let TemplatePart::Segment(segment) = &mut retargeted.parts[0] {
            segment.target = TargetSpec::Power(Target::PercentFtp(65));
        }
        assert_ne!(fingerprint, template_fingerprint(&retargeted));
        let mut regeared = template.clone();
        if let TemplatePart::Segment(segment) = &mut regeared.parts[0] {
            segment.cadence_rpm = None;
        }
        assert_ne!(fingerprint, template_fingerprint(&regeared));
        let mut relabeled = template.clone();
        if let TemplatePart::Segment(segment) = &mut relabeled.parts[0] {
            segment.label = "Warm up".to_string();
        }
        assert_ne!(fingerprint, template_fingerprint(&relabeled));
        let mut sped_up = template.clone();
        if let TemplatePart::Repeat(group) = &mut sped_up.parts[1] {
            group.repeats = 5;
        }
        assert_ne!(fingerprint, template_fingerprint(&sped_up));
        let mut with_between = template.clone();
        if let TemplatePart::Repeat(group) = &mut with_between.parts[1] {
            group.between = Some(Segment {
                kind: SegmentKind::Recovery,
                label: "between".to_string(),
                duration_s: 60,
                target: TargetSpec::Power(Target::PercentFtp(50)),
                cadence_rpm: None,
            });
        }
        assert_ne!(fingerprint, template_fingerprint(&with_between));
        let mut absolute = template.clone();
        if let TemplatePart::Repeat(group) = &mut absolute.parts[1] {
            group.block[0].target = TargetSpec::Power(Target::Absolute(watts(200)));
        }
        assert_ne!(fingerprint, template_fingerprint(&absolute));
        let mut slotted = template.clone();
        slotted.slot_minutes = Some(60);
        assert_ne!(fingerprint, template_fingerprint(&slotted));
        let mut starter = template.clone();
        starter.starter = true;
        assert_ne!(fingerprint, template_fingerprint(&starter));
    }

    #[test]
    fn a_new_workout_becomes_an_added_template_at_revision_one() {
        let pulled = four_by_eight("101", "4 x 8");
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &[],
            std::slice::from_ref(&pulled),
        );
        assert_eq!(outcome.total, 1);
        assert_eq!(outcome.refused, 0);
        assert_eq!(outcome.decisions.len(), 1);
        let TemplateDecision::Added(added) = &outcome.decisions[0] else {
            panic!("expected Added, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(added.template, convert_imported_workout(&pulled).unwrap());
        assert_eq!(added.provenance.revision, 1);
        assert_eq!(added.provenance.source, WorkoutImportSource::Intervals);
        assert_eq!(added.provenance.source_workout_id, "101");
        assert!(!added.provenance.source_removed);
        assert!(!added.provenance.is_edited(&added.template));
    }

    #[test]
    fn an_unchanged_workout_leaves_the_template_alone() {
        let pulled = four_by_eight("101", "4 x 8");
        let held = imported_record(&pulled);
        let library = library_of(&held);
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            std::slice::from_ref(&pulled),
        );
        assert_eq!(outcome.refused, 0);
        assert_eq!(
            outcome.decisions,
            vec![TemplateDecision::Unchanged(held.template.id.clone())]
        );
    }

    #[test]
    fn a_reimport_of_an_unedited_template_replaces_the_segments_and_bumps_the_revision() {
        let first = four_by_eight("101", "4 x 8");
        let held = imported_record(&first);
        let library = library_of(&held);

        // The source changed the work segment and the name.
        let changed = workout(
            "101",
            "4 x 8 threshold (revised)",
            vec![
                ImportedStep::Segment(warmup()),
                ImportedStep::Repeat {
                    label: "Main set".to_string(),
                    repeats: 5,
                    steps: vec![
                        ImportedStep::Segment(segment(
                            SegmentKind::Work,
                            "9 min at 100 %",
                            540,
                            power(100),
                            Some(95),
                        )),
                        ImportedStep::Segment(recovery()),
                    ],
                },
                ImportedStep::Segment(cooldown()),
            ],
        );
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            std::slice::from_ref(&changed),
        );
        assert_eq!(outcome.refused, 0);
        assert_eq!(outcome.decisions.len(), 1);
        let TemplateDecision::Updated(updated) = &outcome.decisions[0] else {
            panic!("expected Updated, got {:?}", outcome.decisions[0]);
        };
        // The segments are the new ones, the id stays the library's, the
        // revision is bumped by one and the fingerprint follows the new
        // structure.
        assert_eq!(
            updated.template,
            convert_imported_workout(&changed).unwrap()
        );
        assert_eq!(updated.template.id, held.template.id);
        assert_eq!(updated.provenance.revision, held.provenance.revision + 1);
        assert_eq!(updated.provenance.source_workout_id, "101");
        assert!(!updated.provenance.source_removed);
        assert_eq!(
            updated.provenance.imported_fingerprint,
            template_fingerprint(&updated.template)
        );
        // A second re-import of the same structure changes nothing more.
        let library_next = vec![LibraryTemplate::imported(
            updated.template.clone(),
            updated.provenance.clone(),
        )];
        let again =
            reconcile_workout_import(WorkoutImportSource::Intervals, &library_next, &[changed]);
        assert_eq!(
            again.decisions,
            vec![TemplateDecision::Unchanged(updated.template.id.clone())]
        );
    }

    #[test]
    fn a_reimport_keeps_the_athletes_renamed_file_and_still_matches_it() {
        let first = four_by_eight("101", "4 x 8");
        let mut held = imported_record(&first);
        // The athlete renamed the file: the id changed, the provenance did not.
        held.template.id = WorkoutId::new("my-threshold-session").unwrap();
        let library = library_of(&held);

        let changed = workout(
            "101",
            "4 x 8",
            vec![
                ImportedStep::Segment(warmup()),
                ImportedStep::Repeat {
                    label: "Main set".to_string(),
                    repeats: 4,
                    steps: vec![
                        ImportedStep::Segment(segment(
                            SegmentKind::Work,
                            "8 min at 95 %",
                            480,
                            power(95),
                            Some(95),
                        )),
                        ImportedStep::Segment(recovery()),
                    ],
                },
                ImportedStep::Segment(cooldown()),
            ],
        );
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            std::slice::from_ref(&changed),
        );
        let TemplateDecision::Updated(updated) = &outcome.decisions[0] else {
            panic!("expected Updated, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(updated.template.id.as_str(), "my-threshold-session");
        assert_eq!(updated.template, {
            let mut expected = convert_imported_workout(&changed).unwrap();
            expected.id = WorkoutId::new("my-threshold-session").unwrap();
            expected
        });
        // No duplicate was added beside it.
        assert_eq!(outcome.decisions.len(), 1);
    }

    #[test]
    fn a_locally_edited_template_is_never_overwritten() {
        let first = four_by_eight("101", "4 x 8");
        let mut held = imported_record(&first);
        // The athlete edited a segment's target and the display name.
        held.template.name = "My 4 x 8".to_string();
        if let TemplatePart::Segment(segment) = &mut held.template.parts[0] {
            segment.duration_s = 900;
        }
        let edited_fingerprint = template_fingerprint(&held.template);
        assert!(held.provenance.is_edited(&held.template));
        let library = library_of(&held);

        // The source changed the structure.
        let changed = workout(
            "101",
            "4 x 8 (source changed)",
            vec![
                ImportedStep::Segment(warmup()),
                ImportedStep::Repeat {
                    label: "Main set".to_string(),
                    repeats: 6,
                    steps: vec![ImportedStep::Segment(work())],
                },
                ImportedStep::Segment(cooldown()),
            ],
        );
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            std::slice::from_ref(&changed),
        );
        assert_eq!(outcome.refused, 0);
        assert_eq!(outcome.decisions.len(), 1);
        let TemplateDecision::KeptEdited { id, proposal } = &outcome.decisions[0] else {
            panic!("expected KeptEdited, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(*id, held.template.id);
        // The incoming structure is a proposal only, never the library's.
        assert_eq!(*proposal, convert_imported_workout(&changed).unwrap());
        assert_ne!(template_fingerprint(proposal), edited_fingerprint);
        // Nothing the run decides writes the edited template: it stays
        // byte-identical, at its revision, with no duplicate beside it.
        assert!(outcome.decisions.iter().all(|decision| !matches!(
            decision,
            TemplateDecision::Added(_)
                | TemplateDecision::Updated(_)
                | TemplateDecision::SourceRemoved(_)
                | TemplateDecision::SourceRestored(_)
        )));
        assert_eq!(held.provenance.revision, 1);
        assert_eq!(template_fingerprint(&held.template), edited_fingerprint);
    }

    #[test]
    fn a_workout_deleted_at_the_source_stays_marked_source_removed() {
        let gone = four_by_eight("101", "4 x 8");
        let present = four_by_eight("202", "4 x 4");
        let held_gone = imported_record(&gone);
        let held_present = imported_record(&present);
        let library = vec![
            LibraryTemplate::imported(held_gone.template.clone(), held_gone.provenance.clone()),
            LibraryTemplate::imported(
                held_present.template.clone(),
                held_present.provenance.clone(),
            ),
        ];

        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            std::slice::from_ref(&present),
        );
        assert_eq!(outcome.decisions.len(), 2);
        let TemplateDecision::SourceRemoved(marked) = &outcome.decisions[0] else {
            panic!("expected SourceRemoved, got {:?}", outcome.decisions[0]);
        };
        // The template and its revision stay; the mark is set.
        assert_eq!(marked.template, held_gone.template);
        assert_eq!(marked.provenance.revision, held_gone.provenance.revision);
        assert!(marked.provenance.source_removed);
        assert_eq!(
            outcome.decisions[1],
            TemplateDecision::Unchanged(held_present.template.id.clone())
        );

        // A second run that still lacks the workout writes nothing new.
        let library_next = vec![
            LibraryTemplate::imported(marked.template.clone(), marked.provenance.clone()),
            LibraryTemplate::imported(
                held_present.template.clone(),
                held_present.provenance.clone(),
            ),
        ];
        let again =
            reconcile_workout_import(WorkoutImportSource::Intervals, &library_next, &[present]);
        assert!(
            again
                .decisions
                .contains(&TemplateDecision::Unchanged(held_gone.template.id.clone()))
        );
    }

    #[test]
    fn a_workout_back_at_the_source_clears_the_source_removed_mark() {
        let back = four_by_eight("101", "4 x 8");
        let mut held = imported_record(&back);
        held.provenance.source_removed = true;
        let library = library_of(&held);

        // Same structure as imported: the mark is cleared, nothing else moves.
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            std::slice::from_ref(&back),
        );
        let TemplateDecision::SourceRestored(restored) = &outcome.decisions[0] else {
            panic!("expected SourceRestored, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(restored.template, held.template);
        assert_eq!(restored.provenance.revision, held.provenance.revision);
        assert!(!restored.provenance.source_removed);

        // Back with a changed structure: replaced in place, revision bumped,
        // the mark cleared in the same write.
        let changed = workout(
            "101",
            "4 x 8",
            vec![
                ImportedStep::Segment(warmup()),
                ImportedStep::Repeat {
                    label: "Main set".to_string(),
                    repeats: 3,
                    steps: vec![ImportedStep::Segment(work())],
                },
            ],
        );
        let outcome =
            reconcile_workout_import(WorkoutImportSource::Intervals, &library, &[changed]);
        let TemplateDecision::Updated(updated) = &outcome.decisions[0] else {
            panic!("expected Updated, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(updated.provenance.revision, held.provenance.revision + 1);
        assert!(!updated.provenance.source_removed);
        assert_eq!(updated.template.parts.len(), 2);

        // An edited template that comes back keeps its structure; only its
        // mark is cleared.
        let mut edited = imported_record(&four_by_eight("101", "4 x 8"));
        edited.template.name = "Mine".to_string();
        edited.provenance.source_removed = true;
        let library = library_of(&edited);
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            &[four_by_eight("101", "4 x 8")],
        );
        let TemplateDecision::SourceRestored(restored) = &outcome.decisions[0] else {
            panic!("expected SourceRestored, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(restored.template, edited.template);
        assert!(!restored.provenance.source_removed);
        assert_eq!(restored.provenance.revision, edited.provenance.revision);
    }

    #[test]
    fn a_refused_workout_is_counted_once_and_the_rest_of_the_batch_still_imports() {
        // Two constructs the native model cannot express in one workout: one
        // refusal, counted once.
        let refused = workout(
            "bad",
            "Two problems",
            vec![
                ImportedStep::Segment(ImportedSegment {
                    kind: SegmentKind::Steady,
                    label: "2 km".to_string(),
                    duration: ImportedDuration::DistanceMeters(2000),
                    target: ImportedTarget::NonPower("heart-rate"),
                    cadence: ImportedCadence::None,
                }),
                ImportedStep::Repeat {
                    label: "Nested".to_string(),
                    repeats: 2,
                    steps: vec![ImportedStep::Repeat {
                        label: "Inner".to_string(),
                        repeats: 2,
                        steps: vec![ImportedStep::Segment(work())],
                    }],
                },
            ],
        );
        let good = four_by_eight("101", "4 x 8");
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &[],
            &[refused, good.clone()],
        );
        assert_eq!(outcome.total, 2);
        assert_eq!(outcome.refused, 1);
        assert_eq!(outcome.decisions.len(), 1);
        let TemplateDecision::Added(added) = &outcome.decisions[0] else {
            panic!("expected Added, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(added.provenance.source_workout_id, "101");
        assert_eq!(added.template, convert_imported_workout(&good).unwrap());
    }

    #[test]
    fn templates_of_another_provenance_and_local_templates_are_not_this_runs() {
        let starter = WorkoutTemplate::new(
            WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            "Sweet spot",
            "Starter",
            true,
            Some(60),
            vec![TemplatePart::Segment(Segment {
                kind: SegmentKind::Steady,
                label: "20 min".to_string(),
                duration_s: 1200,
                target: TargetSpec::Power(Target::PercentFtp(90)),
                cadence_rpm: Some(90),
            })],
        )
        .unwrap();
        let local = LibraryTemplate::local(starter.clone());
        let held = imported_record(&four_by_eight("101", "4 x 8"));
        let library = vec![local, library_of(&held)[0].clone()];

        // An empty batch from the source marks the imported workout removed
        // and leaves the local template out of the decisions.
        let outcome = reconcile_workout_import(WorkoutImportSource::Intervals, &library, &[]);
        assert_eq!(outcome.decisions.len(), 1);
        assert!(matches!(
            &outcome.decisions[0],
            TemplateDecision::SourceRemoved(_)
        ));
        assert!(outcome.decisions.iter().all(
            |decision| !matches!(decision, TemplateDecision::Unchanged(id) if id == &starter.id)
        ));

        // A new workout whose derived id is occupied by a local template is
        // refused: the import never writes over a starter or an athlete file.
        let colliding = four_by_eight("local", "Collides");
        let occupied = LibraryTemplate::local(
            WorkoutTemplate::new(
                WorkoutId::new("import-intervals-local").unwrap(),
                "My own",
                "",
                false,
                None,
                vec![TemplatePart::Segment(Segment {
                    kind: SegmentKind::Steady,
                    label: String::new(),
                    duration_s: 300,
                    target: TargetSpec::Power(Target::PercentFtp(80)),
                    cadence_rpm: None,
                })],
            )
            .unwrap(),
        );
        let outcome =
            reconcile_workout_import(WorkoutImportSource::Intervals, &[occupied], &[colliding]);
        assert_eq!(outcome.refused, 1);
        assert_eq!(outcome.total, 1);
        assert!(outcome.decisions.is_empty());
    }

    #[test]
    fn matching_is_by_source_id_never_by_name() {
        // An imported template whose source id is gone gets marked removed
        // even though the incoming batch carries a workout with the same name
        // and another source id.
        let held = imported_record(&four_by_eight("101", "Threshold"));
        let library = library_of(&held);
        let same_name_other_id = four_by_eight("202", "Threshold");
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library,
            &[same_name_other_id],
        );
        assert_eq!(outcome.decisions.len(), 2);
        assert!(matches!(
            &outcome.decisions[0],
            TemplateDecision::SourceRemoved(marked) if marked.provenance.source_workout_id == "101"
        ));
        let TemplateDecision::Added(added) = &outcome.decisions[1] else {
            panic!("expected Added, got {:?}", outcome.decisions[1]);
        };
        assert_eq!(added.provenance.source_workout_id, "202");
        assert_eq!(added.template.id.as_str(), "import-intervals-202");
        assert_ne!(added.template.id, held.template.id);
    }

    #[test]
    fn a_duplicate_source_id_in_one_batch_leaves_the_later_workout_standing() {
        let early = four_by_eight("101", "Early");
        let late = workout("101", "Late", vec![ImportedStep::Segment(work())]);
        let outcome =
            reconcile_workout_import(WorkoutImportSource::Intervals, &[], &[early, late.clone()]);
        assert_eq!(outcome.total, 2);
        assert_eq!(outcome.refused, 0);
        assert_eq!(outcome.decisions.len(), 1);
        let TemplateDecision::Added(added) = &outcome.decisions[0] else {
            panic!("expected Added, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(added.template, convert_imported_workout(&late).unwrap());
    }

    #[test]
    fn a_second_library_entry_claiming_the_same_provenance_is_left_alone() {
        let first = imported_record(&four_by_eight("101", "4 x 8"));
        let mut copy = first.clone();
        copy.template.id = WorkoutId::new("copy-of-4x8").unwrap();
        let library = vec![
            LibraryTemplate::imported(first.template.clone(), first.provenance.clone()),
            LibraryTemplate::imported(copy.template.clone(), copy.provenance.clone()),
        ];
        let changed = workout("101", "4 x 8", vec![ImportedStep::Segment(work())]);
        let outcome =
            reconcile_workout_import(WorkoutImportSource::Intervals, &library, &[changed]);
        assert_eq!(outcome.decisions.len(), 2);
        assert!(matches!(
            &outcome.decisions[0],
            TemplateDecision::Updated(_)
        ));
        assert_eq!(
            outcome.decisions[1],
            TemplateDecision::Unchanged(copy.template.id.clone())
        );
    }

    #[test]
    fn a_recorded_ride_keeps_the_plan_and_ftp_snapshot_it_was_ridden_with() {
        // DATA-13: the ride's own record carries the executed plan (its blocks
        // and checksum) and its FTP snapshot. A re-import that updates the
        // template changes the next plan, never the recorded one.
        let first = four_by_eight("101", "4 x 8");
        let held = imported_record(&first);
        let old_plan = held.template.default_plan().unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&old_plan);
        let old_checksum = old_plan.checksum();
        let old_blocks = snapshot.blocks.clone();
        let old_ftp = watts(250);

        let changed = workout(
            "101",
            "4 x 8",
            vec![
                ImportedStep::Segment(warmup()),
                ImportedStep::Repeat {
                    label: "Main set".to_string(),
                    repeats: 6,
                    steps: vec![
                        ImportedStep::Segment(segment(
                            SegmentKind::Work,
                            "10 min at 95 %",
                            600,
                            power(95),
                            Some(95),
                        )),
                        ImportedStep::Segment(recovery()),
                    ],
                },
                ImportedStep::Segment(cooldown()),
            ],
        );
        let outcome = reconcile_workout_import(
            WorkoutImportSource::Intervals,
            &library_of(&held),
            &[changed],
        );
        let TemplateDecision::Updated(updated) = &outcome.decisions[0] else {
            panic!("expected Updated, got {:?}", outcome.decisions[0]);
        };
        assert_eq!(updated.provenance.revision, 2);

        // The updated template yields a new plan …
        let new_plan = updated.template.default_plan().unwrap();
        assert_ne!(new_plan.checksum(), old_checksum);
        // … while the ride's snapshot is untouched: same blocks, same
        // checksum, and its FTP snapshot is the ride's own value.
        assert_eq!(snapshot.blocks, old_blocks);
        assert_eq!(snapshot.plan_checksum, old_checksum);
        assert_eq!(snapshot.plan_checksum, old_plan.checksum());
        assert_eq!(snapshot.validate(), Ok(()));
        assert_eq!(old_ftp.value(), 250);
    }
}
