-- Migration 33 (BE-83, SYNC-10, DATA-11, DATA-07): the Garmin Connect import —
-- the `garmin` destination word on the two tables every destination has, the
-- append-only `import_audit` log and the `import_state` watermark.
--
-- BE-83 makes Garmin Connect the pull-only import source: it never uploads a
-- ride, so it has no queue row, no per-ride state, no conflict and no remote
-- check — those tables keep `destination IN ('intervals', 'strava')` and a
-- Garmin row there is refused by their CHECK. What a destination does have is
-- its four-switch row (SYNC-16: Garmin's is its own, all off at first run) and
-- its credential record (the keystore reference and the last four characters,
-- never the key, D-V4-12) — both rebuilt here with the widened CHECK
-- `destination IN ('intervals', 'strava', 'garmin')`, their rows copied
-- unchanged and every column, default, CHECK and STRICT qualifier kept as it
-- was (the same rebuild migration 30 did for `strava`).
--
-- `import_audit` is the import's own append-only log (ADR-0023, D-V4-11): one
-- row per activity a run pulled — its source activity id, its own start, the
-- ride it became (or `NULL`), the event word `activity` and what became of it:
-- `imported`, `duplicate` (the detail names the DATA-07 rule: sameActivityId
-- or sameStartAndDevices), `unparsable` or `failed`. Both triggers refuse
-- every UPDATE and DELETE.
--
-- `import_state` is the watermark: the newest activity start a completed run
-- listed, which is the `since` of the next listing. A run that stopped early
-- stores nothing here.
--
-- No column of either table can hold a credential: the audit row carries the
-- redacted reason line only, never a header, a token or a key.

-- --- 20: sync_switches ------------------------------------------------------
CREATE TABLE sync_switches_new (
    destination       TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava', 'garmin')),
    metadata          INTEGER NOT NULL DEFAULT 0 CHECK (metadata IN (0, 1)),
    planned_workouts  INTEGER NOT NULL DEFAULT 0 CHECK (planned_workouts IN (0, 1)),
    template_library  INTEGER NOT NULL DEFAULT 0 CHECK (template_library IN (0, 1)),
    ride_upload       INTEGER NOT NULL DEFAULT 0 CHECK (ride_upload IN (0, 1))
);
INSERT INTO sync_switches_new (destination, metadata, planned_workouts, template_library, ride_upload)
    SELECT destination, metadata, planned_workouts, template_library, ride_upload FROM sync_switches;
DROP TABLE sync_switches;
ALTER TABLE sync_switches_new RENAME TO sync_switches;

-- --- 22: sync_credentials ---------------------------------------------------
CREATE TABLE sync_credentials_new (
    destination TEXT    NOT NULL PRIMARY KEY CHECK (destination IN ('intervals', 'strava', 'garmin')),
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

-- --- 33: import_audit (append-only) -----------------------------------------
CREATE TABLE import_audit (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms                INTEGER NOT NULL,
    destination          TEXT    NOT NULL CHECK (destination IN ('garmin')),
    activity_id          TEXT    NOT NULL CHECK (length(trim(activity_id)) > 0),
    started_at_epoch_ms  INTEGER,
    ride_id              TEXT,
    event                TEXT    NOT NULL CHECK (event IN ('activity')),
    outcome              TEXT    NOT NULL
        CHECK (outcome IN ('imported', 'duplicate', 'unparsable', 'failed')),
    detail               TEXT,
    actor                TEXT    NOT NULL CHECK (actor IN ('automatic', 'manual')),
    CHECK ((outcome = 'duplicate' AND detail IS NOT NULL AND length(detail) > 0)
        OR outcome <> 'duplicate')
) STRICT;
CREATE INDEX import_audit_by_at
    ON import_audit (at_ms);
CREATE INDEX import_audit_by_activity
    ON import_audit (activity_id, at_ms);
CREATE TRIGGER import_audit_no_update BEFORE UPDATE ON import_audit
BEGIN
    SELECT RAISE(ABORT, 'import_audit is append-only (ADR-0023, BE-83)');
END;
CREATE TRIGGER import_audit_no_delete BEFORE DELETE ON import_audit
BEGIN
    SELECT RAISE(ABORT, 'import_audit is append-only (ADR-0023, BE-83)');
END;

-- --- 33: import_state (the watermark) ---------------------------------------
CREATE TABLE import_state (
    destination                     TEXT    PRIMARY KEY CHECK (destination IN ('garmin')),
    last_activity_started_at_ms     INTEGER NOT NULL,
    last_run_at_ms                  INTEGER NOT NULL
) STRICT;
