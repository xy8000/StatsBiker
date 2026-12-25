-- Migration 29 (BE-79, PLT-21, §8.11, Q47 = a): the one-row `setup_state`
-- table behind the first-run flag of the setup screen.
--
-- `first_run_done` is the per-installation setting `setup_state {}` reads as
-- `firstRun` (inverted: `false` on a fresh store means `firstRun: true`) and
-- `complete_setup` writes in the same transaction sequence that stores the
-- athlete's FTP and max HR. The row is created with `first_run_done = 0`, so a
-- fresh store opens the setup step until the athlete completes it once; a
-- second start answers `firstRun: false` and the screen stays reachable from
-- Settings.
--
-- The flag is operational state about this installation, not an athlete
-- record: the full-store document excludes `setup_state` by rule
-- (`docs/architecture/full-store-export.md` §9.2), so a restore into a fresh
-- instance starts at the first-run step like any fresh install.

CREATE TABLE setup_state (
    id             INTEGER PRIMARY KEY CHECK (id = 1),
    first_run_done INTEGER NOT NULL DEFAULT 0 CHECK (first_run_done IN (0, 1))
) STRICT;

INSERT INTO setup_state (id, first_run_done) VALUES (1, 0);
