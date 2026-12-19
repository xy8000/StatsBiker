//! The planned-entry port (WKT-20, §8.10, BE-24).
//!
//! The local half of WKT-20: planned workouts are rows of the client's local
//! store, each naming a template of the folder library and a local calendar
//! date, plus the **last workout ridden** that the §8.6 pre-selection falls
//! back to when nothing is planned for today. The store keeps both behind this
//! port; the use case decides which entry pre-selects and what happens when a
//! template is missing from the library.
//!
//! Nothing here reads a clock: "today" is a [`CalendarDate`] supplied by the
//! caller, so every rule is testable without waiting for midnight.

use sb_domain::{CalendarDate, WorkoutId};

use crate::error::PortError;

/// One planned workout entry (WKT-20, §8.10): a template scheduled on a local
/// calendar date. The template lives in the folder library, so the entry names
/// it by id and never copies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedEntry {
    pub workout_id: WorkoutId,
    /// The local calendar date of the planned session (`YYYY-MM-DD`).
    pub date: CalendarDate,
}

impl PlannedEntry {
    pub fn new(workout_id: WorkoutId, date: CalendarDate) -> Self {
        Self { workout_id, date }
    }
}

/// The planned list and the last-ridden value the §8.6 pre-selection reads
/// (WKT-20, §8.10).
///
/// One write call is one durable transaction (ADR-0007): it returns only after
/// commit, and a refused write changes nothing. A corrupt stored row — an
/// impossible date, an empty template id — is a loud [`PortError::Store`],
/// never a silently skipped entry (PLT-09).
pub trait PlannedEntryPort {
    /// Add one planned entry in one transaction and return only after commit.
    fn add_planned_entry(&mut self, entry: &PlannedEntry) -> Result<(), PortError>;

    /// Every planned entry dated `from` or later, **ordered by date ascending**
    /// (§8.10's today-forward window: there is no past section). Entries on
    /// the same date keep a stable order, so a refresh never reshuffles them.
    fn planned_entries_from(&self, from: &CalendarDate) -> Result<Vec<PlannedEntry>, PortError>;

    /// The last workout ridden (PLT-15's fallback when no entry is dated
    /// today), or `None` on a fresh store.
    fn last_ridden(&self) -> Result<Option<WorkoutId>, PortError>;

    /// Record the workout that just started; written when a ride starts and
    /// never by a free ride (WKT-20, §8.6).
    fn set_last_ridden(&mut self, workout: &WorkoutId) -> Result<(), PortError>;
}
