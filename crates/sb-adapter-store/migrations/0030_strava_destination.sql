-- Migration 30 (BE-80, SYNC-11): the `strava` destination word enters the
-- sync tables.
--
-- BE-80 adds the second outbound upload destination (Strava). Every sync
-- table of migrations 20–25 carries the destination CHECK
-- `destination IN ('intervals')`; a `strava` row would be refused by it. SQLite
-- cannot alter a CHECK constraint in place, so each table is rebuilt with the
-- widened CHECK `destination IN ('intervals', 'strava')`, its rows copied
-- unchanged, its indexes and triggers recreated: every column, default, CHECK,
-- STRICT qualifier, primary key, index and trigger of the table stays exactly
-- as it was — only the destination word list grows.
--
-- What stays the rule:
--   * `sync_audit_log` is append-only (D-V4-11, ADR-0023): both triggers
--     are recreated on the rebuilt table.
--   * `ride_sync_conflict_fields` is insert-only (migration 23) with the
--     tombstone-conditioned DELETE trigger of migration 24 recreated as its
--     final form — the confirmed delete path still clears a deleted ride's
--     evidence in the tombstone's transaction, nothing else deletes or updates
--     a row.
--   * No column can hold a credential and no ride table is touched: the sync
--     tables are mutable working state / append-only facts, not ride tables
--     (ADR-0023).

-- --- 20: sync_switches ------------------------------------------------------
CREATE TABLE sync_switches_new (
    destination       TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava')),
    metadata          INTEGER NOT NULL DEFAULT 0 CHECK (metadata IN (0, 1)),
    planned_workouts  INTEGER NOT NULL DEFAULT 0 CHECK (planned_workouts IN (0, 1)),
    template_library  INTEGER NOT NULL DEFAULT 0 CHECK (template_library IN (0, 1)),
    ride_upload       INTEGER NOT NULL DEFAULT 0 CHECK (ride_upload IN (0, 1))
);
INSERT INTO sync_switches_new (destination, metadata, planned_workouts, template_library, ride_upload)
    SELECT destination, metadata, planned_workouts, template_library, ride_upload FROM sync_switches;
DROP TABLE sync_switches;
ALTER TABLE sync_switches_new RENAME TO sync_switches;

-- --- 21: sync_queue ---------------------------------------------------------
CREATE TABLE sync_queue_new (
    ride_id            TEXT    NOT NULL,
    destination        TEXT    NOT NULL CHECK (destination IN ('intervals', 'strava')),
    queued_at_ms       INTEGER NOT NULL,
    attempts           INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    next_attempt_at_ms INTEGER,
    state              TEXT    NOT NULL DEFAULT 'queued'
        CHECK (state IN ('queued', 'uploading', 'synced', 'conflict', 'failed')),
    content_hash       TEXT    NOT NULL,
    PRIMARY KEY (ride_id, destination)
) STRICT;
INSERT INTO sync_queue_new (ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, state, content_hash)
    SELECT ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, state, content_hash FROM sync_queue;
DROP TABLE sync_queue;
ALTER TABLE sync_queue_new RENAME TO sync_queue;
CREATE INDEX sync_queue_by_destination
    ON sync_queue (destination, queued_at_ms, ride_id);

-- --- 21: ride_sync_state ----------------------------------------------------
CREATE TABLE ride_sync_state_new (
    ride_id              TEXT    NOT NULL,
    destination          TEXT    NOT NULL CHECK (destination IN ('intervals', 'strava')),
    state                TEXT    NOT NULL
        CHECK (state IN ('queued', 'uploading', 'synced', 'conflict', 'failed')),
    remote_id            TEXT,
    uploaded_at_epoch_ms INTEGER,
    content_hash         TEXT,
    http_status          INTEGER CHECK (http_status IS NULL OR (http_status BETWEEN 100 AND 599)),
    error_text           TEXT,
    remote_missing       INTEGER NOT NULL DEFAULT 0 CHECK (remote_missing IN (0, 1)),
    updated_at_ms        INTEGER NOT NULL,
    PRIMARY KEY (ride_id, destination)
) STRICT;
INSERT INTO ride_sync_state_new (ride_id, destination, state, remote_id, uploaded_at_epoch_ms, content_hash, http_status, error_text, remote_missing, updated_at_ms)
    SELECT ride_id, destination, state, remote_id, uploaded_at_epoch_ms, content_hash, http_status, error_text, remote_missing, updated_at_ms FROM ride_sync_state;
DROP TABLE ride_sync_state;
ALTER TABLE ride_sync_state_new RENAME TO ride_sync_state;
CREATE INDEX ride_sync_state_by_content_hash
    ON ride_sync_state (destination, content_hash, state);

-- --- 21: sync_audit_log (append-only) --------------------------------------
CREATE TABLE sync_audit_log_new (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id     TEXT,
    at_ms       INTEGER NOT NULL,
    destination TEXT    NOT NULL CHECK (destination IN ('intervals', 'strava')),
    category    TEXT    NOT NULL,
    event       TEXT    NOT NULL,
    outcome     TEXT    NOT NULL,
    http_status INTEGER CHECK (http_status IS NULL OR (http_status BETWEEN 100 AND 599)),
    error_text  TEXT,
    actor       TEXT    NOT NULL CHECK (actor IN ('automatic', 'manual'))
) STRICT;
INSERT INTO sync_audit_log_new (id, ride_id, at_ms, destination, category, event, outcome, http_status, error_text, actor)
    SELECT id, ride_id, at_ms, destination, category, event, outcome, http_status, error_text, actor FROM sync_audit_log;
DROP TABLE sync_audit_log;
ALTER TABLE sync_audit_log_new RENAME TO sync_audit_log;
CREATE INDEX sync_audit_log_by_at
    ON sync_audit_log (at_ms);
CREATE INDEX sync_audit_log_by_ride_and_at
    ON sync_audit_log (ride_id, at_ms);
CREATE TRIGGER sync_audit_log_no_update BEFORE UPDATE ON sync_audit_log
BEGIN
    SELECT RAISE(ABORT, 'sync_audit_log is append-only (ADR-0023)');
END;
CREATE TRIGGER sync_audit_log_no_delete BEFORE DELETE ON sync_audit_log
BEGIN
    SELECT RAISE(ABORT, 'sync_audit_log is append-only (ADR-0023)');
END;

-- --- 22: sync_credentials ---------------------------------------------------
CREATE TABLE sync_credentials_new (
    destination TEXT    NOT NULL PRIMARY KEY CHECK (destination IN ('intervals', 'strava')),
    secret_ref  TEXT    NOT NULL CHECK (length(secret_ref) > 0),
    last_four   TEXT    NOT NULL CHECK (length(last_four) = 4),
    saved_at_ms INTEGER NOT NULL,
    state       TEXT    NOT NULL DEFAULT 'saved'
        CHECK (state IN ('saved', 'rejected'))
) STRICT;
INSERT INTO sync_credentials_new (destination, secret_ref, last_four, saved_at_ms, state)
    SELECT destination, secret_ref, last_four, saved_at_ms, state FROM sync_credentials;
DROP TABLE sync_credentials;
ALTER TABLE sync_credentials_new RENAME TO sync_credentials;

-- --- 23: ride_sync_conflicts ------------------------------------------------
CREATE TABLE ride_sync_conflicts_new (
    ride_id        TEXT    NOT NULL,
    destination    TEXT    NOT NULL CHECK (destination IN ('intervals', 'strava')),
    reason         TEXT    NOT NULL CHECK (reason IN ('remoteEdited', 'remoteMissing')),
    detected_at_ms INTEGER NOT NULL,
    resolved_at_ms INTEGER,
    resolution     TEXT    CHECK (resolution IS NULL
        OR resolution IN ('keepLocal', 'keepRemoteMetadata', 'detach')),
    PRIMARY KEY (ride_id, destination),
    CHECK ((resolved_at_ms IS NULL AND resolution IS NULL)
        OR (resolved_at_ms IS NOT NULL AND resolution IS NOT NULL))
) STRICT;
INSERT INTO ride_sync_conflicts_new (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution)
    SELECT ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution FROM ride_sync_conflicts;
DROP TABLE ride_sync_conflicts;
ALTER TABLE ride_sync_conflicts_new RENAME TO ride_sync_conflicts;
CREATE INDEX ride_sync_conflicts_by_destination
    ON ride_sync_conflicts (destination, resolved_at_ms);

-- --- 23 + 24: ride_sync_conflict_fields (insert-only; tombstone-conditioned delete)
CREATE TABLE ride_sync_conflict_fields_new (
    ride_id      TEXT NOT NULL,
    destination  TEXT NOT NULL CHECK (destination IN ('intervals', 'strava')),
    field        TEXT NOT NULL CHECK (length(field) > 0),
    local_value  TEXT NOT NULL,
    remote_value TEXT NOT NULL,
    PRIMARY KEY (ride_id, destination, field)
) STRICT;
INSERT INTO ride_sync_conflict_fields_new (ride_id, destination, field, local_value, remote_value)
    SELECT ride_id, destination, field, local_value, remote_value FROM ride_sync_conflict_fields;
DROP TABLE ride_sync_conflict_fields;
ALTER TABLE ride_sync_conflict_fields_new RENAME TO ride_sync_conflict_fields;
CREATE TRIGGER ride_sync_conflict_fields_no_update BEFORE UPDATE ON ride_sync_conflict_fields
BEGIN
    SELECT RAISE(ABORT, 'ride_sync_conflict_fields is insert-only (D-V4-11)');
END;
CREATE TRIGGER ride_sync_conflict_fields_no_delete BEFORE DELETE ON ride_sync_conflict_fields
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride_sync_conflict_fields is insert-only (D-V4-11): delete only through the confirmed delete_ride path');
END;

-- --- 25: sync_remote_checks -------------------------------------------------
CREATE TABLE sync_remote_checks_new (
    destination        TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava')),
    last_checked_at_ms INTEGER NOT NULL
) STRICT;
INSERT INTO sync_remote_checks_new (destination, last_checked_at_ms)
    SELECT destination, last_checked_at_ms FROM sync_remote_checks;
DROP TABLE sync_remote_checks;
ALTER TABLE sync_remote_checks_new RENAME TO sync_remote_checks;
