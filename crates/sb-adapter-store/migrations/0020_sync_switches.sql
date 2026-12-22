-- Migration 20 (BE-53, SYNC-16, PLT-11, D-V4-8): the four sync switches of a
-- destination as stored settings, all off at first run.
--
-- One row per destination; the destination is the contract's lower-case literal
-- (`intervals`) and the four switches are typed 0/1 columns — no JSON blob.
-- A missing row reads as all off; a write creates the row with the value
-- written (INSERT OR IGNORE) or updates the one column, so the row is built
-- from the value written rather than from a pre-seeded on. The CHECKs keep an
-- unknown destination or a flag other than 0/1 out of the table.

CREATE TABLE sync_switches (
    destination       TEXT    PRIMARY KEY CHECK (destination IN ('intervals')),
    metadata          INTEGER NOT NULL DEFAULT 0 CHECK (metadata IN (0, 1)),
    planned_workouts  INTEGER NOT NULL DEFAULT 0 CHECK (planned_workouts IN (0, 1)),
    template_library  INTEGER NOT NULL DEFAULT 0 CHECK (template_library IN (0, 1)),
    ride_upload       INTEGER NOT NULL DEFAULT 0 CHECK (ride_upload IN (0, 1))
);
