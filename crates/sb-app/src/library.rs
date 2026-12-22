//! The workout library use case (WKT-01, WKT-24, WKT-27).
//!
//! A library is an ordered list of validated templates. The listing partitions
//! it the way both clients render it: the athlete's own templates first under
//! `YOUR WORKOUTS`, then the four fixed starter slots — 30, 60, 90 and 120
//! minutes — in that order, with empty slots still present so a missing group
//! never reads as a bug.

use sb_domain::{DomainError, MAX_REPEATS, MIN_REPEATS, WorkoutId, WorkoutTemplate, build_plan};
use sb_ports::{LibrarySourcePort, StarterRestore};

use crate::error::AppError;

/// The four time slots of WKT-27, in display order.
pub const SLOT_MINUTES: [u16; 4] = [30, 60, 90, 120];

/// The repeat stepper's state before Start (WKT-06, WKT-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatControl {
    pub count: u16,
    pub min: u16,
    pub max: u16,
}

impl RepeatControl {
    pub fn new(count: u16) -> Self {
        Self {
            count,
            min: MIN_REPEATS,
            max: MAX_REPEATS,
        }
    }
}

/// One row of the library list (WKT-03, WKT-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutRow {
    pub id: WorkoutId,
    pub name: String,
    pub description: String,
    pub starter: bool,
    pub slot_minutes: Option<u16>,
    pub duration_s: u32,
    pub block_count: usize,
    pub repeat: Option<RepeatControl>,
}

/// One starter slot group; an empty `workouts` list is still rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySlot {
    pub slot_minutes: u16,
    pub workouts: Vec<WorkoutRow>,
}

/// The grouped library view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryListing {
    pub your_workouts: Vec<WorkoutRow>,
    pub slots: Vec<LibrarySlot>,
}

/// The answer of [`restore_starters`] (WKT-25, BE-74, D-V4-14): the starter
/// template ids that were missing and re-added, and those already present
/// and left untouched. The strings are template ids (seed file stems); the
/// `added` and `kept` counts the screen shows are their lengths.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StarterRestoreDto {
    pub added: Vec<String>,
    pub kept: Vec<String>,
}

impl StarterRestoreDto {
    /// How many starters were re-added — WKT-25's `added` count.
    pub fn added_count(&self) -> u32 {
        u32::try_from(self.added.len()).unwrap_or(u32::MAX)
    }

    /// How many starters were already there — WKT-25's `kept` count.
    pub fn kept_count(&self) -> u32 {
        u32::try_from(self.kept.len()).unwrap_or(u32::MAX)
    }
}

impl From<StarterRestore> for StarterRestoreDto {
    fn from(restore: StarterRestore) -> Self {
        Self {
            added: restore.added,
            kept: restore.kept,
        }
    }
}

/// Restore the five starter workouts of the library (WKT-25, BE-74,
/// D-V4-14): re-add each missing starter by starter identity (the `starter`
/// flag true plus the seed stem, never by display name), leave every existing
/// file and edit untouched, delete nothing and never overwrite a file. The
/// use case names no path and no file: the source port owns the folder.
pub fn restore_starters(source: &dyn LibrarySourcePort) -> Result<StarterRestoreDto, AppError> {
    Ok(source.restore_starter_workouts()?.into())
}

/// A validated workout library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkoutLibrary {
    templates: Vec<WorkoutTemplate>,
    /// Template files of the source that failed to parse or validate on the
    /// last load (WKT-13, BE-23). Zero for a library built in memory from
    /// templates, which read no file.
    failed: u32,
}

impl WorkoutLibrary {
    /// Build a library from parsed templates (WKT-13 validates every one).
    pub fn new(templates: impl IntoIterator<Item = WorkoutTemplate>) -> Result<Self, AppError> {
        let templates: Vec<WorkoutTemplate> = templates.into_iter().collect();
        let mut seen = std::collections::HashSet::new();
        for template in &templates {
            template.validate()?;
            template.default_plan()?;
            if !seen.insert(template.id.clone()) {
                return Err(DomainError::InvalidTemplate("duplicate workout id").into());
            }
        }
        Ok(Self {
            templates,
            failed: 0,
        })
    }

    /// Load the library from its source (WKT-01, WKT-02, WKT-13, BE-23): the
    /// folder is the library, every valid template file appears without an
    /// import step, and the files that failed to load are **counted** —
    /// never surfaced one by one, never hiding the rest of the library.
    pub fn load(source: &dyn LibrarySourcePort) -> Result<Self, AppError> {
        let load = source.load()?;
        let mut library = Self::new(load.templates)?;
        library.failed = load.failed;
        Ok(library)
    }

    /// The shipped starter library (§8.12, WKT-24): five ordinary templates.
    /// The app ships the same five as seeded native files (BE-23); this is
    /// the in-memory reference set the seed test pins them to.
    pub fn starter() -> Self {
        Self {
            templates: sb_domain::starter_templates(),
            failed: 0,
        }
    }

    /// The same library with one more template appended, e.g. a user copy.
    pub fn with_template(mut self, template: WorkoutTemplate) -> Result<Self, AppError> {
        template.validate()?;
        template.default_plan()?;
        if self
            .templates
            .iter()
            .any(|existing| existing.id == template.id)
        {
            return Err(DomainError::InvalidTemplate("duplicate workout id").into());
        }
        self.templates.push(template);
        Ok(self)
    }

    pub fn templates(&self) -> &[WorkoutTemplate] {
        &self.templates
    }

    /// Template files parsed into templates — WKT-13's `loadedCount`. A
    /// library built in memory reports the templates it holds; a loaded
    /// library reports the valid files of its folder.
    pub fn loaded_count(&self) -> u32 {
        u32::try_from(self.templates.len()).unwrap_or(u32::MAX)
    }

    /// Template files that failed to load — WKT-13's `failedCount`. The count
    /// is the only thing that leaves the loader, never a per-file reason.
    pub fn failed_count(&self) -> u32 {
        self.failed
    }

    pub fn get(&self, id: &str) -> Option<&WorkoutTemplate> {
        self.templates
            .iter()
            .find(|template| template.id.as_str() == id)
    }

    /// The fallback pre-selection of PLT-15 when nothing is planned today and
    /// no ride has been ridden yet: the first template in the library.
    pub fn preselect_default(&self) -> Option<&WorkoutTemplate> {
        self.templates.first()
    }

    /// Group the library for the chooser (WKT-27).
    pub fn list(&self) -> LibraryListing {
        let mut your_workouts = Vec::new();
        let mut grouped: [Vec<WorkoutRow>; 4] = std::array::from_fn(|_| Vec::new());

        for template in &self.templates {
            let row = row_for(template);
            if template.starter {
                let slot = template
                    .slot_minutes
                    .unwrap_or_else(|| nearest_slot(row.duration_s));
                let index = SLOT_MINUTES
                    .iter()
                    .position(|candidate| *candidate == slot)
                    .unwrap_or_else(|| nearest_slot_index(row.duration_s));
                grouped[index].push(row);
            } else {
                your_workouts.push(row);
            }
        }

        let slots = SLOT_MINUTES
            .iter()
            .zip(grouped)
            .map(|(slot_minutes, workouts)| LibrarySlot {
                slot_minutes: *slot_minutes,
                workouts,
            })
            .collect();

        LibraryListing {
            your_workouts,
            slots,
        }
    }
}

/// The slot a template belongs to (closest slot by its own duration; ties go
/// to the shorter slot, and the row keeps its real duration).
pub fn nearest_slot(duration_s: u32) -> u16 {
    SLOT_MINUTES[nearest_slot_index(duration_s)]
}

fn nearest_slot_index(duration_s: u32) -> usize {
    let minutes = duration_s / 60;
    let mut best = 0usize;
    let mut best_distance = u32::MAX;
    for (index, slot) in SLOT_MINUTES.iter().enumerate() {
        let distance = minutes.abs_diff(u32::from(*slot));
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best
}

fn row_for(template: &WorkoutTemplate) -> WorkoutRow {
    let plan = build_plan(template, None).expect("a validated template builds its default plan");
    WorkoutRow {
        id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        starter: template.starter,
        slot_minutes: template.slot_minutes,
        duration_s: plan.total_duration_s,
        block_count: plan.blocks.len(),
        repeat: template
            .repeat_group()
            .map(|group| RepeatControl::new(group.repeats)),
    }
}
