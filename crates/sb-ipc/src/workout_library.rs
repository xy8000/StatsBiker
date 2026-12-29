//! Workout library, plan and the three-tap flow (PLT-15, WKT-19)

use sb_app::{
    LibraryListing, RepeatControl, StarterRestoreDto as AppStarterRestore, WorkoutLibrary,
    WorkoutRow,
};
use sb_domain::{Plan, TemplatePart, Watt, WorkoutId, WorkoutTemplate, zone_of_permille};
use serde::Serialize;
use ts_rs::TS;

/// The repeat stepper state before Start (WKT-06, WKT-08): whole blocks only,
/// `1..=99`, with the bounds the UI disables at.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct RepeatControlDto {
    pub count: u16,
    pub min: u16,
    pub max: u16,
}

/// A workout's render-ready profile (WKT-03, WKT-04, WKT-05): every block of
/// the plan as a rectangle the renderer only has to place — width is
/// `durationS`, height is `heightPermille` of FTP — plus the one repeat
/// group's span when the template has one. Generated from the template model
/// at load time; no stored image (WKT-05).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutProfileDto {
    pub blocks: Vec<ProfileBlockDto>,
    pub repeat: Option<ProfileRepeatDto>,
    /// The athlete's base FTP in watts that `height_permille` was computed
    /// against (ADR-0008): the full profile labels its watts axis from it.
    /// Never `effectiveFtpW` (§8.9, WKT-19); the use case resolves the
    /// WKT-16 200 W default before `profile_dto`.
    pub ftp_w: u16,
}

/// One block of a profile. `kind` is the segment kind word (`warmup`, `work`,
/// `recovery`, `steady`, `cooldown`); `height_permille` is the block's target
/// as per-mille of FTP — a `% FTP` target is its percentage × 10, an absolute
/// target is converted by the core against the athlete's FTP, and a ramp is
/// the mean of its two endpoints — so the profile renderer does no domain
/// arithmetic (ADR-0006). `from_permille` and `to_permille` carry the target's
/// endpoints in the same unit (`from == to == height_permille` for a steady
/// block, `550`/`700` for a 55 → 70 % ramp), so the renderer draws a ramp as a
/// slope instead of a flat step at the mean (ADR-0008, issue #324).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ProfileBlockDto {
    pub index: usize,
    pub label: String,
    pub kind: &'static str,
    pub duration_s: u32,
    /// The block's target as per-mille of FTP (90 % FTP → 900); a ramp's mean.
    pub height_permille: u32,
    /// The target's start height as per-mille of FTP (steady: the height).
    pub from_permille: u32,
    /// The target's end height as per-mille of FTP (steady: the height).
    pub to_permille: u32,
    /// The block's ANA-11 zone word (`z1` … `z7`, style guide §13), computed
    /// from `height_permille` by the domain zone model. The renderer colours
    /// the block from this word and never re-derives a zone from the height.
    pub zone: &'static str,
    pub cadence_rpm: Option<u8>,
}

/// The one repeat group's span in `blocks`, for the bracket of WKT-04: the
/// bracket covers `blocks[firstIndex .. firstIndex + blockCount]` — every
/// block the group expands to, including the segments placed between
/// repetitions — and `times` is the repeat count in force.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ProfileRepeatDto {
    pub first_index: usize,
    pub block_count: usize,
    pub times: u16,
}

/// One row of the workout library (WKT-03, WKT-27), with the thumbnail
/// profile its row draws (WKT-03, WKT-05).
///
/// **Import provenance (SYNC-17, UI-50).** `import_source` is the source word
/// of an imported template (`intervals`) and `null` for a starter or an
/// athlete-made template; `source_removed` is the `source removed` mark of a
/// template whose workout was deleted at the source (it stays in the library).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutSummaryDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub starter: bool,
    pub slot_minutes: Option<u16>,
    pub duration_s: u32,
    pub block_count: usize,
    pub repeat: Option<RepeatControlDto>,
    pub profile: WorkoutProfileDto,
    /// The import source word (`intervals`) of an imported template; `null`
    /// for a starter or the athlete's own template (SYNC-17, UI-50).
    pub import_source: Option<String>,
    /// The imported template's workout was deleted at its source: the row
    /// stays in the library marked `source removed` (SYNC-17, UI-50).
    pub source_removed: bool,
}

/// One starter slot group; an empty list is still a group on screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct LibrarySlotDto {
    pub slot_minutes: u16,
    pub workouts: Vec<WorkoutSummaryDto>,
}

/// The chooser list: `yourWorkouts` above the four slots (WKT-27), with the
/// PLT-15 pre-selected entry when the shell has one and the WKT-13 load
/// counts of the folder library (BE-23).
///
/// `importEnabled` is the `template/library download` switch of the intervals
/// destination (SYNC-16, SYNC-17): the library offers the import control only
/// while it is on.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutLibraryDto {
    pub your_workouts: Vec<WorkoutSummaryDto>,
    pub slots: Vec<LibrarySlotDto>,
    pub preselected_id: Option<String>,
    /// Template files parsed into templates on the last load (WKT-13, BE-23).
    pub loaded_count: u32,
    /// Template files that failed to load on the last load (WKT-13, BE-23) —
    /// the count of `Could not load N files` over `N of M templates`
    /// (`M = failedCount + loadedCount`). A failed file is never described:
    /// the count is everything the loader reports (no per-file reason).
    /// `loadedCount + failedCount` is the number of template files the
    /// library attempted to read.
    pub failed_count: u32,
    /// The `template/library download` switch is on: the import control
    /// exists on the library only then (SYNC-17, UI-50).
    pub import_enabled: bool,
}

/// The answer of `import_workouts_now {}` (SYNC-17, UI-50; BE-86's run): the
/// counts of one Intervals.icu structured-workout import run and the word of
/// the reason when it stopped early.
///
/// **`refused` is a count only** (WKT-13, SYNC-17): a refused workout has no
/// template and no per-workout reason in this answer. `stop` is the
/// `WorkoutImportStop` word — `switchOff`, `noCredential`, `credentialRejected`,
/// `authRejected`, `rateLimited`, `failed` — and `null` when the read answered
/// and every decision was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct WorkoutImportRunDto {
    /// How many structured workouts the source delivered.
    pub total: u32,
    /// Templates added to the library (first import of that source id).
    pub added: u32,
    /// Unedited imported templates updated in place (revision bumped by one).
    pub updated: u32,
    /// Templates edited locally and kept byte-identical (the incoming
    /// structure stayed a proposal, PLT-17).
    pub kept_edited: u32,
    /// Imported templates the source still holds unchanged.
    pub unchanged: u32,
    /// Templates the source no longer holds, now marked `source removed`.
    pub removed: u32,
    /// Templates whose source workout came back, the mark cleared.
    pub restored: u32,
    /// How many workouts of the batch were refused whole (count only).
    pub refused: u32,
    /// The `WorkoutImportStop` word of an early stop; `null` when the run
    /// completed.
    pub stop: Option<String>,
}

/// The answer of `restore_starter_workouts {}` (WKT-25, BE-74, D-V4-14): the
/// starter template ids that were missing and re-added from the shipped
/// seeds, and those already present and left untouched (an edited copy
/// included). The screen shows the lengths as the `added` / `kept` counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct StarterRestoreDto {
    /// The starter template ids re-added from the shipped seeds.
    pub added: Vec<String>,
    /// The starter template ids already present and left untouched.
    pub kept: Vec<String>,
}

// --- Home: planned entries and remembered device lines (RC-01) -------------

impl From<&RepeatControl> for RepeatControlDto {
    fn from(control: &RepeatControl) -> Self {
        Self {
            count: control.count,
            min: control.min,
            max: control.max,
        }
    }
}

/// The render-ready profile of a plan (WKT-03, WKT-04, WKT-05).
///
/// `template` supplies the repeat group's position — the plan is the expanded
/// queue and carries no group boundary — and `ftp` is the athlete's FTP in
/// watts, so an absolute target becomes per-mille of FTP here and the
/// renderer does no domain arithmetic (ADR-0006). `ftp` is also stamped as
/// `ftp_w` — the base FTP the heights were computed against — so the full
/// profile can label its watts tick axis without a second conversion
/// (ADR-0008).
pub fn profile_dto(plan: &Plan, template: &WorkoutTemplate, ftp: Watt) -> WorkoutProfileDto {
    let blocks = plan
        .blocks
        .iter()
        .map(|block| {
            let height_permille = block.target.permille_of(ftp);
            let (from_permille, to_permille) = block.target.permille_range_of(ftp);
            ProfileBlockDto {
                index: block.index,
                label: block.label.clone(),
                kind: block.kind.as_str(),
                duration_s: block.duration_s,
                height_permille,
                from_permille,
                to_permille,
                zone: zone_of_permille(height_permille).word(),
                cadence_rpm: block.cadence_rpm,
            }
        })
        .collect();
    WorkoutProfileDto {
        blocks,
        repeat: repeat_dto(plan, template),
        ftp_w: ftp.value(),
    }
}

fn repeat_dto(plan: &Plan, template: &WorkoutTemplate) -> Option<ProfileRepeatDto> {
    let group = template.repeat_group()?;
    let mut first_index = 0usize;
    let mut after = 0usize;
    let mut seen = false;
    for part in &template.parts {
        match part {
            TemplatePart::Segment(_) if seen => after += 1,
            TemplatePart::Segment(_) => first_index += 1,
            TemplatePart::Repeat(_) => seen = true,
        }
    }
    Some(ProfileRepeatDto {
        first_index,
        block_count: plan.blocks.len().saturating_sub(first_index + after),
        times: plan.repeat_count.unwrap_or(group.repeats),
    })
}

/// One library row with its thumbnail profile (WKT-03, WKT-05): the row's
/// own fields plus the profile of `template`'s default plan at `ftp`.
pub fn workout_summary_dto(
    row: &WorkoutRow,
    template: &WorkoutTemplate,
    ftp: Watt,
) -> WorkoutSummaryDto {
    let plan = template
        .default_plan()
        .expect("a validated template builds its default plan");
    WorkoutSummaryDto {
        id: row.id.as_str().to_owned(),
        name: row.name.clone(),
        description: row.description.clone(),
        starter: row.starter,
        slot_minutes: row.slot_minutes,
        duration_s: row.duration_s,
        block_count: row.block_count,
        repeat: row.repeat.as_ref().map(RepeatControlDto::from),
        profile: profile_dto(&plan, template, ftp),
        import_source: None,
        source_removed: false,
    }
}

/// The import provenance one library row carries (SYNC-17, UI-50): the
/// source word and the `source removed` mark, read from the template file's
/// `import` block (BE-86) and keyed by the template's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRowImport {
    /// The source word (`intervals`).
    pub source: &'static str,
    /// The workout was deleted at the source: the row stays in the library
    /// marked `source removed`.
    pub source_removed: bool,
}

/// The import provenance of the library read and whether the import is on
/// (SYNC-17, UI-50): what [`library_dto_with_imports`] stamps onto the rows
/// and the DTO's `importEnabled` flag.
///
/// The default is the library without any imported template and with the
/// `template/library download` switch off — the shipped-defaults picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryImports {
    /// The provenance per imported template id; a starter or the athlete's
    /// own template has no entry.
    pub rows: std::collections::BTreeMap<String, LibraryRowImport>,
    /// The `template/library download` switch is on: the library offers the
    /// import control only then.
    pub enabled: bool,
}

impl LibraryImports {
    /// The provenance of one row, `None` for a local template.
    pub fn row(&self, id: &str) -> Option<&LibraryRowImport> {
        self.rows.get(id)
    }
}

fn summary_for(
    library: &WorkoutLibrary,
    row: &WorkoutRow,
    ftp: Watt,
    imports: &LibraryImports,
) -> WorkoutSummaryDto {
    let template = library
        .get(row.id.as_str())
        .expect("a library row names one of its templates");
    let mut summary = workout_summary_dto(row, template, ftp);
    if let Some(import) = imports.row(row.id.as_str()) {
        summary.import_source = Some(import.source.to_owned());
        summary.source_removed = import.source_removed;
    }
    summary
}

/// The chooser list (tap 1, PLT-15) with the pre-selected entry highlighted
/// and every row carrying its thumbnail profile (WKT-03). `ftp` is the
/// athlete's FTP in watts; a row that uses `% FTP` only is independent of it,
/// an absolute target is converted to per-mille of it.
///
/// This is the read without any import provenance: no row is marked as
/// imported and `importEnabled` is `false` (the shipped defaults).
pub fn library_dto(
    library: &WorkoutLibrary,
    preselected: Option<&WorkoutId>,
    ftp: Watt,
) -> WorkoutLibraryDto {
    library_dto_with_imports(library, preselected, ftp, &LibraryImports::default())
}

/// The chooser list with the import provenance of the folder library (SYNC-17,
/// UI-50): each imported row carries its source word and `source removed` mark
/// from `imports`, and `importEnabled` says whether the `template/library
/// download` switch is on.
pub fn library_dto_with_imports(
    library: &WorkoutLibrary,
    preselected: Option<&WorkoutId>,
    ftp: Watt,
    imports: &LibraryImports,
) -> WorkoutLibraryDto {
    let listing: LibraryListing = library.list();
    WorkoutLibraryDto {
        your_workouts: listing
            .your_workouts
            .iter()
            .map(|row| summary_for(library, row, ftp, imports))
            .collect(),
        slots: listing
            .slots
            .iter()
            .map(|slot| LibrarySlotDto {
                slot_minutes: slot.slot_minutes,
                workouts: slot
                    .workouts
                    .iter()
                    .map(|row| summary_for(library, row, ftp, imports))
                    .collect(),
            })
            .collect(),
        preselected_id: preselected.map(|id| id.as_str().to_owned()),
        loaded_count: library.loaded_count(),
        failed_count: library.failed_count(),
        import_enabled: imports.enabled,
    }
}

/// The [`StarterRestoreDto`] of one starter restore (WKT-25, BE-74): the
/// re-added and kept starter template ids, unchanged from the use case's answer.
pub fn starter_restore_dto(restore: &AppStarterRestore) -> StarterRestoreDto {
    StarterRestoreDto {
        added: restore.added.clone(),
        kept: restore.kept.clone(),
    }
}

/// Map the core's structured-workout import run onto the contract's
/// [`WorkoutImportRunDto`] (SYNC-17, UI-50): the run's counts and the stop
/// word when it stopped early. **The refused workouts are a count only**
/// (WKT-13) — the run has no per-workout reason to carry and none is added.
pub fn workout_import_run_dto(run: &sb_app::WorkoutImportRun) -> WorkoutImportRunDto {
    WorkoutImportRunDto {
        total: run.total,
        added: run.added,
        updated: run.updated,
        kept_edited: run.kept_edited,
        unchanged: run.unchanged,
        removed: run.removed,
        restored: run.restored,
        refused: run.refused,
        stop: run.stop.map(|stop| stop.word().to_owned()),
    }
}
