-- Migration 21 (BE-58, SYNC-02, SYNC-07, D-V4-11, ADR-0023): the sync queue,
-- the per-ride sync state and the append-only sync audit log.
--
--   * `sync_queue` is the work waiting for one ride at one destination: one
--     row per (ride, destination), the instant it was queued (never
--     rewritten: a restart or a retry uploads the ride with its original
--     timestamp, SYNC-02), the attempt count, the core-computed instant of
--     the next attempt (nullable: no automatic attempt scheduled) and the
--     stored destination-level state word of D-V4-9. The row is mutable
--     working state (D-V4-11): the runner inserts, updates and deletes it,
--     and `record_uploaded` drops the row when the ride reached the
--     destination. `content_hash` is the hash the ride was enqueued with
--     (BE-41's hash, kept for BE-63's same-hash duplicate suppression).
--
--   * `ride_sync_state` is what the screens read for one ride per
--     destination: the stored state word (`queued`, `uploading`, `synced`,
--     `conflict` or `failed`), the remote id and the upload instant written
--     once on the first successful upload (D-V4-7), the last HTTP status and
--     the redacted error text, the `remote_missing` flag of a
--     `remoteMissing` conflict (BE-65), the content hash and the instant the
--     row was last written. Mutable state, not a ride table (ADR-0023).
--
--   * `sync_audit_log` is append-only (D-V4-11, ADR-0023): an autoincrement
--     row id, the nullable ride id (a per-ride audit filters on it), the
--     event instant, the destination, the category, event and outcome words,
--     the HTTP status, the redacted error text and the actor (`automatic` or
--     `manual`). The triggers at the bottom refuse every UPDATE and DELETE.
--     The two indexes serve the log's own order by time and one ride's rows.
--
-- No column can hold a credential: every error text is stored after the
-- adapter scrubbed credential material out of it (D-V4-12), and the
-- destination CHECK keeps an unknown destination word out of every table.

CREATE TABLE sync_queue (
    ride_id            TEXT    NOT NULL,
    destination        TEXT    NOT NULL CHECK (destination IN ('intervals')),
    queued_at_ms       INTEGER NOT NULL,
    attempts           INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    next_attempt_at_ms INTEGER,
    state              TEXT    NOT NULL DEFAULT 'queued'
        CHECK (state IN ('queued', 'uploading', 'synced', 'conflict', 'failed')),
    content_hash       TEXT    NOT NULL,
    PRIMARY KEY (ride_id, destination)
) STRICT;

CREATE INDEX sync_queue_by_destination
    ON sync_queue (destination, queued_at_ms, ride_id);

CREATE TABLE ride_sync_state (
    ride_id              TEXT    NOT NULL,
    destination          TEXT    NOT NULL CHECK (destination IN ('intervals')),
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

CREATE INDEX ride_sync_state_by_content_hash
    ON ride_sync_state (destination, content_hash, state);

CREATE TABLE sync_audit_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id     TEXT,
    at_ms       INTEGER NOT NULL,
    destination TEXT    NOT NULL CHECK (destination IN ('intervals')),
    category    TEXT    NOT NULL,
    event       TEXT    NOT NULL,
    outcome     TEXT    NOT NULL,
    http_status INTEGER CHECK (http_status IS NULL OR (http_status BETWEEN 100 AND 599)),
    error_text  TEXT,
    actor       TEXT    NOT NULL CHECK (actor IN ('automatic', 'manual'))
) STRICT;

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
