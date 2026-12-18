//! The planned-entry double and the shared `PlannedEntryPort` contract
//! (WKT-20, §8.10, BE-24).
//!
//! [`planned_entry_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from `tests/planned_sqlite.rs`); the
//! test at the bottom runs the same suite against [`InMemoryPlanned`], so the
//! double and the adapter cannot drift apart without failing a test.

use sb_domain::{CalendarDate, WorkoutId};
use sb_ports::{PlannedEntry, PlannedEntryPort, PortError};

/// In-memory `PlannedEntryPort` double: insertion order is the stable tie
/// breaker for entries on the same date, exactly like the SQLite row id.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPlanned {
    entries: Vec<PlannedEntry>,
    last_ridden: Option<WorkoutId>,
}

impl InMemoryPlanned {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every stored entry in insertion order, past dates included (tests).
    pub fn entries(&self) -> &[PlannedEntry] {
        &self.entries
    }
}

impl PlannedEntryPort for InMemoryPlanned {
    fn add_planned_entry(&mut self, entry: &PlannedEntry) -> Result<(), PortError> {
        self.entries.push(entry.clone());
        Ok(())
    }

    fn planned_entries_from(&self, from: &CalendarDate) -> Result<Vec<PlannedEntry>, PortError> {
        let mut rows: Vec<PlannedEntry> = self
            .entries
            .iter()
            .filter(|entry| entry.date >= *from)
            .cloned()
            .collect();
        // Stable sort by date: entries on the same date keep insertion order.
        rows.sort_by_key(|entry| entry.date);
        Ok(rows)
    }

    fn last_ridden(&self) -> Result<Option<WorkoutId>, PortError> {
        Ok(self.last_ridden.clone())
    }

    fn set_last_ridden(&mut self, workout: &WorkoutId) -> Result<(), PortError> {
        self.last_ridden = Some(workout.clone());
        Ok(())
    }
}

fn id(value: &str) -> WorkoutId {
    WorkoutId::new(value).expect("test workout id")
}

fn date(value: &str) -> CalendarDate {
    CalendarDate::parse(value).expect("test calendar date")
}

/// The `PlannedEntryPort` contract (WKT-20, §8.10, §8.6).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemoryPlanned`]. Every
/// point runs on its own instance so the checks do not depend on order.
pub fn planned_entry_port_contract(mut fresh: impl FnMut() -> Box<dyn PlannedEntryPort>) {
    // 1. A fresh store holds no planned entry and no last-ridden workout.
    {
        let port = fresh();
        assert!(
            port.planned_entries_from(&date("2026-12-16"))
                .expect("a fresh store lists")
                .is_empty(),
            "WKT-20: a fresh store plans nothing"
        );
        assert_eq!(
            port.last_ridden()
                .expect("a fresh store answers last-ridden"),
            None,
            "§8.6: no ride has been ridden yet"
        );
    }

    // 2. Today-forward window: entries before `from` are excluded, entries
    //    from `from` on are ordered by date, and the same date keeps its
    //    insertion order so a refresh never reshuffles the list.
    {
        let mut port = fresh();
        let today = date("2026-12-16");
        let entries = [
            (id("later"), "2026-12-20"),
            (id("today-first"), "2026-12-16"),
            (id("yesterday"), "2026-12-15"),
            (id("today-second"), "2026-12-16"),
            (id("tomorrow"), "2026-12-17"),
        ];
        for (workout, day) in &entries {
            port.add_planned_entry(&PlannedEntry::new(workout.clone(), date(day)))
                .expect("a planned entry is added");
        }
        let listed = port
            .planned_entries_from(&today)
            .expect("the planned list loads");
        let ids: Vec<&str> = listed.iter().map(|e| e.workout_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["today-first", "today-second", "tomorrow", "later"],
            "§8.10: today first, ordered by date, stable within one date, no past section"
        );
        assert!(
            listed
                .iter()
                .all(|entry| entry.date == date(&entry.date.to_string()))
        );
        // Asking for a later day narrows the window without touching the rows.
        let tomorrow_on = port
            .planned_entries_from(&date("2026-12-17"))
            .expect("the window moves");
        let ids: Vec<&str> = tomorrow_on.iter().map(|e| e.workout_id.as_str()).collect();
        assert_eq!(ids, vec!["tomorrow", "later"]);
    }

    // 3. Last-ridden round-trips and is overwritten by the next start.
    {
        let mut port = fresh();
        assert_eq!(port.last_ridden().unwrap(), None);
        port.set_last_ridden(&id("starter-vo2max-30-15"))
            .expect("the last ridden workout is written");
        assert_eq!(
            port.last_ridden().unwrap().as_ref().map(WorkoutId::as_str),
            Some("starter-vo2max-30-15")
        );
        port.set_last_ridden(&id("starter-over-under-3x12"))
            .expect("the next start overwrites last-ridden");
        assert_eq!(
            port.last_ridden().unwrap().as_ref().map(WorkoutId::as_str),
            Some("starter-over-under-3x12")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_passes_the_planned_entry_port_contract() {
        planned_entry_port_contract(|| Box::new(InMemoryPlanned::new()));
    }
}
