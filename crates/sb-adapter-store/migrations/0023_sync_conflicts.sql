-- Migration 23 (BE-65, SYNC-05, D-V4-9, D-V4-11, ADR-0023): the sync conflict
-- record the remote check writes for one (ride, destination).
--
--   * `ride_sync_conflicts` holds one row per (ride, destination): why the
--     remote check flagged the ride (`remoteEdited`: the remote copy differs;
--     `remoteMissing`: the remote activity is gone — 404), when it was detected
--     and how the athlete closed it (`resolution`: `keepLocal`,
--     `keepRemoteMetadata` or `detach`, with its instant). `resolved_at_ms`
--     and `resolution` are written together once (a CHECK keeps one without
--     the other out) and never rewritten: a resolved conflict is a decision,
--     and a later detection replaces the row as a fresh one. The row is
--     working state, not a ride table (ADR-0023): a conflict never touches the
--     ride record.
--
--   * `ride_sync_conflict_fields` is the insert-only evidence of one conflict:
--     the differing field (`name`, `startTime`, `duration`) with the local and
--     remote values as the sheet prints them. The triggers at the bottom abort
--     every UPDATE and DELETE (D-V4-11: the field rows are insert-only); a
--     correction would be a new detection, never an edit of the evidence.
--
-- The `remote_missing` flag of a `remoteMissing` conflict lives on
-- `ride_sync_state` (migration 21, BE-58) and is written in the same
-- transaction as the conflict row. No column can hold a credential: the field
-- values are the activity's name, a UTC stamp and a duration.
--
-- (The card's table name was `ride_sync_conflict_fields`; the conflict row it
-- accompanies is `ride_sync_conflicts` — one row per (ride, destination).)

CREATE TABLE ride_sync_conflicts (
    ride_id        TEXT    NOT NULL,
    destination    TEXT    NOT NULL CHECK (destination IN ('intervals')),
    reason         TEXT    NOT NULL CHECK (reason IN ('remoteEdited', 'remoteMissing')),
    detected_at_ms INTEGER NOT NULL,
    resolved_at_ms INTEGER,
    resolution     TEXT    CHECK (resolution IS NULL
        OR resolution IN ('keepLocal', 'keepRemoteMetadata', 'detach')),
    PRIMARY KEY (ride_id, destination),
    CHECK ((resolved_at_ms IS NULL AND resolution IS NULL)
        OR (resolved_at_ms IS NOT NULL AND resolution IS NOT NULL))
) STRICT;

CREATE INDEX ride_sync_conflicts_by_destination
    ON ride_sync_conflicts (destination, resolved_at_ms);

CREATE TABLE ride_sync_conflict_fields (
    ride_id      TEXT NOT NULL,
    destination  TEXT NOT NULL CHECK (destination IN ('intervals')),
    field        TEXT NOT NULL CHECK (length(field) > 0),
    local_value  TEXT NOT NULL,
    remote_value TEXT NOT NULL,
    PRIMARY KEY (ride_id, destination, field)
) STRICT;

CREATE TRIGGER ride_sync_conflict_fields_no_update BEFORE UPDATE ON ride_sync_conflict_fields
BEGIN
    SELECT RAISE(ABORT, 'ride_sync_conflict_fields is insert-only (D-V4-11)');
END;

CREATE TRIGGER ride_sync_conflict_fields_no_delete BEFORE DELETE ON ride_sync_conflict_fields
BEGIN
    SELECT RAISE(ABORT, 'ride_sync_conflict_fields is insert-only (D-V4-11)');
END;
