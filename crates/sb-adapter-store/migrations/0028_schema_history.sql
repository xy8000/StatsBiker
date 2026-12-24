-- Migration 28 (BE-69, PLT-09, D-V4-13): the journal of the store's migration
-- runs and the pre-migration backup of each.
--
-- One row per migration run that changed the schema at open:
--   * `from_version`   — PRAGMA user_version as the run found it (0: fresh store);
--   * `to_version`     — the version the run ended at (newer than `from_version`);
--   * `migrated_at_ms` — the epoch-millisecond instant the run committed;
--   * `backup_file`    — the file name of the pre-migration byte copy under
--                        `<data-dir>/backups/`, NULL for a run on a fresh store
--                        (which takes none, D-V4-13).
--
-- The row is written in the run's last transaction, the one whose SQL the
-- migration list reaches last: a step that fails rolls its transaction back
-- and leaves no row, while the backup of the run's start version stays where
-- it is for the rollback. These are operational rows about the database file,
-- not records of the athlete: the full-store document excludes this table
-- (`docs/architecture/full-store-export.md` §9.2).

CREATE TABLE schema_history (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    from_version   INTEGER NOT NULL CHECK (from_version >= 0),
    to_version     INTEGER NOT NULL CHECK (to_version > from_version),
    migrated_at_ms INTEGER NOT NULL CHECK (migrated_at_ms >= 0),
    backup_file    TEXT
) STRICT;
