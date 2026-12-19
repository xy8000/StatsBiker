//! BE-24 — the planned list and its today-first pre-selection (WKT-20, §8.6,
//! §8.10) through the testkit double only: the list window and order, entries
//! whose template is missing staying listed, the three-step preselect rule and
//! the last-ridden write.

use sb_app::{PlannedRow, WorkoutLibrary, planned_from, preselect_workout, record_last_ridden};
use sb_domain::{CalendarDate, WorkoutId};
use sb_ports::{PlannedEntry, PlannedEntryPort};
use sb_testkit::InMemoryPlanned;

fn id(value: &str) -> WorkoutId {
    WorkoutId::new(value).unwrap()
}

fn date(value: &str) -> CalendarDate {
    CalendarDate::parse(value).unwrap()
}

fn plan(port: &mut InMemoryPlanned, workout: &str, day: &str) {
    port.add_planned_entry(&PlannedEntry::new(id(workout), date(day)))
        .unwrap();
}

fn ids(rows: &[PlannedRow]) -> Vec<&str> {
    rows.iter().map(|row| row.workout_id.as_str()).collect()
}

const TODAY: &str = "2026-12-16";

#[test]
fn preselect_picks_todays_first_entry() {
    let library = WorkoutLibrary::starter();
    let mut port = InMemoryPlanned::new();
    plan(&mut port, "starter-sweet-spot-3x20", "2026-12-15"); // past
    plan(&mut port, "starter-the-long-ride", TODAY);
    plan(&mut port, "starter-over-under-3x12", TODAY);
    plan(&mut port, "starter-vo2max-30-15", "2026-12-17");
    // A last-ridden value loses against today's first entry.
    port.set_last_ridden(&id("starter-vo2max-30-15")).unwrap();

    let preselected = preselect_workout(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-the-long-ride"),
        "§8.6/§8.10: the first entry dated today pre-selects (stable order inside the day)"
    );
}

#[test]
fn an_entry_dated_later_never_pre_selects() {
    let library = WorkoutLibrary::starter();
    let mut port = InMemoryPlanned::new();
    plan(&mut port, "starter-the-long-ride", "2026-12-17");

    let preselected = preselect_workout(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-vo2max-30-15"),
        "only today's entries pre-select; with nothing today the first template is highlighted"
    );
}

#[test]
fn preselect_falls_back_to_the_last_workout_ridden() {
    let library = WorkoutLibrary::starter();
    let mut port = InMemoryPlanned::new();
    // Planned for another day and ridden before: today has no entry, so the
    // last workout ridden is the pre-selected one (§8.6).
    plan(&mut port, "starter-the-long-ride", "2026-12-17");
    port.set_last_ridden(&id("starter-over-under-3x12"))
        .unwrap();

    let preselected = preselect_workout(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-over-under-3x12")
    );
}

#[test]
fn preselect_falls_back_to_the_first_template_when_nothing_is_planned_or_ridden() {
    let library = WorkoutLibrary::starter();
    let port = InMemoryPlanned::new();

    let preselected = preselect_workout(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-vo2max-30-15"),
        "a fresh install highlights the first template so the three-tap path still works"
    );
}

#[test]
fn preselect_skips_todays_entry_whose_template_was_deleted() {
    let library = WorkoutLibrary::starter();
    let mut port = InMemoryPlanned::new();
    plan(&mut port, "deleted-workout", TODAY);
    plan(&mut port, "starter-the-long-ride", TODAY);

    let preselected = preselect_workout(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-the-long-ride"),
        "an unavailable entry is listed but not choosable, so it cannot pre-select"
    );

    // Only an unavailable entry today: fall through to last ridden / first.
    let mut only_deleted = InMemoryPlanned::new();
    plan(&mut only_deleted, "deleted-workout", TODAY);
    only_deleted
        .set_last_ridden(&id("starter-sweet-spot-3x20"))
        .unwrap();
    let preselected = preselect_workout(&only_deleted, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-sweet-spot-3x20")
    );
}

#[test]
fn a_last_ridden_template_that_was_deleted_falls_back_to_the_first_template() {
    let library = WorkoutLibrary::starter();
    let mut port = InMemoryPlanned::new();
    port.set_last_ridden(&id("deleted-workout")).unwrap();

    let preselected = preselect_workout(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        preselected.as_ref().map(WorkoutId::as_str),
        Some("starter-vo2max-30-15"),
        "the pre-selected workout must be choosable"
    );
}

#[test]
fn the_planned_list_is_ordered_by_date_and_keeps_unavailable_entries() {
    let library = WorkoutLibrary::starter();
    let mut port = InMemoryPlanned::new();
    plan(&mut port, "later", "2026-12-20");
    plan(&mut port, "today-first", TODAY);
    plan(&mut port, "yesterday", "2026-12-15");
    plan(&mut port, "today-second", TODAY);
    plan(&mut port, "starter-the-long-ride", "2026-12-17");
    plan(&mut port, "tomorrow", "2026-12-17");

    let rows = planned_from(&port, &library, &date(TODAY)).unwrap();
    assert_eq!(
        ids(&rows),
        vec![
            "today-first",
            "today-second",
            "starter-the-long-ride",
            "tomorrow",
            "later",
        ],
        "§8.10: today forward, date ascending, stable order inside one date, no past section"
    );
    assert_eq!(
        rows.iter().map(|row| row.available).collect::<Vec<_>>(),
        vec![false, false, true, false, false],
        "an entry whose template is missing is listed, not dropped"
    );
    let available = rows
        .iter()
        .find(|row| row.available)
        .expect("one available row");
    assert!(available.template(&library).is_some());
    let missing = rows
        .iter()
        .find(|row| !row.available)
        .expect("one unavailable row");
    assert!(missing.template(&library).is_none());
    assert_eq!(missing.date, date(TODAY));
}

#[test]
fn the_last_ridden_value_is_written_through_the_port() {
    let mut port = InMemoryPlanned::new();
    assert_eq!(port.last_ridden().unwrap(), None);

    record_last_ridden(&mut port, &id("starter-vo2max-30-15")).unwrap();
    assert_eq!(
        port.last_ridden().unwrap().as_ref().map(WorkoutId::as_str),
        Some("starter-vo2max-30-15")
    );

    record_last_ridden(&mut port, &id("starter-the-long-ride")).unwrap();
    assert_eq!(
        port.last_ridden().unwrap().as_ref().map(WorkoutId::as_str),
        Some("starter-the-long-ride"),
        "the next Start overwrites the last-ridden workout"
    );
}
