//! The planned list and its today-first pre-selection (WKT-20, §8.6, §8.10,
//! BE-24).
//!
//! The list is every planned entry dated today or later, ordered by date
//! ascending with a stable order inside one date (§8.10). The template is
//! resolved against the library: an entry whose template file was deleted
//! **stays listed** with `available == false` — never dropped — and is not
//! choosable (the library's `get` finds nothing to start).
//!
//! The **pre-selection rule** (§8.6/§8.10, PLT-15) is applied here, once:
//!
//! 1. the first planned entry dated **today** whose template is in the library;
//! 2. else the **last workout ridden**, when that template is still there;
//! 3. else the **first template in the library**.
//!
//! Steps 1 and 2 skip an entry whose template is gone: an unavailable entry is
//! shown, but it cannot be pre-selected because pre-selection is the one row
//! tap 2 confirms. An entry dated later than today never pre-selects — the
//! window starts with today and later entries are listed, not scheduled now.

use sb_domain::{CalendarDate, WorkoutId, WorkoutTemplate};
use sb_ports::PlannedEntryPort;

use crate::error::AppError;
use crate::library::WorkoutLibrary;

/// One row of the planned list: the entry plus whether its template is still
/// in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedRow {
    pub workout_id: WorkoutId,
    /// The local calendar date of the planned session.
    pub date: CalendarDate,
    /// `false` when the template is missing from the library: the entry stays
    /// listed (never dropped) and `choose` refuses it.
    pub available: bool,
}

impl PlannedRow {
    /// The template the row previews, when it is available.
    pub fn template<'a>(&self, library: &'a WorkoutLibrary) -> Option<&'a WorkoutTemplate> {
        if !self.available {
            return None;
        }
        library.get(self.workout_id.as_str())
    }
}

/// The planned list from `from` (usually today) forward, ordered by date
/// ascending (§8.10). Entries on the same date keep the order the port
/// returned them in, so a refresh never reshuffles them. An entry whose
/// template is missing is listed with `available == false`.
pub fn planned_from(
    port: &dyn PlannedEntryPort,
    library: &WorkoutLibrary,
    from: &CalendarDate,
) -> Result<Vec<PlannedRow>, AppError> {
    let entries = port.planned_entries_from(from)?;
    let mut rows: Vec<PlannedRow> = entries
        .into_iter()
        .filter(|entry| entry.date >= *from)
        .map(|entry| PlannedRow {
            available: library.get(entry.workout_id.as_str()).is_some(),
            workout_id: entry.workout_id,
            date: entry.date,
        })
        .collect();
    // Stable: equal dates keep the port's order.
    rows.sort_by_key(|row| row.date);
    Ok(rows)
}

/// The §8.6/§8.10 pre-selection rule: today's first available entry, else the
/// last workout ridden (while its template is in the library), else the first
/// template in the library. `None` only for an empty library.
pub fn preselect_workout(
    port: &dyn PlannedEntryPort,
    library: &WorkoutLibrary,
    today: &CalendarDate,
) -> Result<Option<WorkoutId>, AppError> {
    let list = planned_from(port, library, today)?;
    if let Some(first_today) = list.iter().find(|row| row.date == *today && row.available) {
        return Ok(Some(first_today.workout_id.clone()));
    }
    if let Some(last) = port.last_ridden()?
        && library.get(last.as_str()).is_some()
    {
        return Ok(Some(last));
    }
    Ok(library
        .preselect_default()
        .map(|template| template.id.clone()))
}

/// Record the workout that just started as the last workout ridden (WKT-20,
/// §8.6): written once at ride start, so the next chooser falls back to it
/// when nothing is planned for today.
pub fn record_last_ridden(
    port: &mut dyn PlannedEntryPort,
    workout: &WorkoutId,
) -> Result<(), AppError> {
    port.set_last_ridden(workout)?;
    Ok(())
}
