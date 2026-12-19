-- Migration 11 (BE-24, WKT-20, §8.6, §8.10): the planned list's local half —
-- the planned-entries table and the one-row last-ridden value.
--
-- A planned entry names a template of the folder library by id and a local
-- calendar date (`YYYY-MM-DD`); the template itself stays an ordinary file in
-- `<data-dir>/workouts/` (WKT-01), so deleting the file removes the workout
-- from the library while the entry stays listed as unavailable (WKT-20). The
-- list is a schedule the athlete edits, not an append-only ride record: there
-- are no insert-only triggers here. `planned_on` is checked for its shape; the
-- real calendar date is validated by the adapter on read, so `2026-02-30` is a
-- loud corrupt-row error rather than a silently mis-sorted entry (PLT-09).
--
-- `last_ridden` holds the one workout the §8.6 pre-selection falls back to
-- when nothing is planned for today. It is overwritten at every ride start and
-- never by a free ride, which has no workout id.

CREATE TABLE planned_entries (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    workout_id TEXT    NOT NULL CHECK (length(trim(workout_id)) > 0),
    planned_on TEXT    NOT NULL
               CHECK (planned_on GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
) STRICT;

-- The list is always read as "from this date forward, ordered by date"; the
-- row id inside the index is the stable order for entries on the same date.
CREATE INDEX planned_entries_by_date ON planned_entries (planned_on, id);

CREATE TABLE last_ridden (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    workout_id TEXT    NOT NULL CHECK (length(trim(workout_id)) > 0)
) STRICT;
