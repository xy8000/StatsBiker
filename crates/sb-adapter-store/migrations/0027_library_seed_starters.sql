-- Migration 27 (#335, WKT-24 amendment 2026-12-24): the starter-seed identity
-- ledger, one row per starter seed that was already handed to the template
-- folder for this store.
--
-- `library_seed` (migration 10) is the legacy "this store was seeded" marker:
-- one row with no data column. It cannot say which starter set a build wrote,
-- so a starter added in a later release (`starter-norwegian-4x4`, #285 in
-- v0.1.14) was never written into a store seeded before it. The ledger names
-- every starter identity (the seed's file stem) already seeded: seeding writes
-- only the seeds whose identity is not recorded here, and a starter the
-- athlete deleted is recorded too, so it stays deleted on the next open.
--
-- Backfill: a store that carries the legacy marker was seeded by a build of
-- v0.1.0 .. v0.1.13 (BE-23), whose set held exactly the four identities below.
-- `starter-norwegian-4x4` came with #285 in v0.1.14 and was never seeded in
-- those stores, so it stays pending and is written once on the first open
-- after the upgrade. A store without the legacy marker is a fresh store: the
-- ledger stays empty and its first open seeds all five.
--
-- `library_seed` stays as the legacy marker (format-1 export section
-- `library_seed`); nothing is dropped or rewritten.

CREATE TABLE library_seed_starters (
    starter_id TEXT NOT NULL PRIMARY KEY CHECK (length(starter_id) > 0)
) STRICT;

INSERT OR IGNORE INTO library_seed_starters (starter_id)
SELECT starter_id FROM (
    SELECT 'starter-vo2max-30-15' AS starter_id
    UNION ALL SELECT 'starter-over-under-3x12'
    UNION ALL SELECT 'starter-sweet-spot-3x20'
    UNION ALL SELECT 'starter-the-long-ride'
)
WHERE EXISTS (SELECT 1 FROM library_seed WHERE id = 1);
