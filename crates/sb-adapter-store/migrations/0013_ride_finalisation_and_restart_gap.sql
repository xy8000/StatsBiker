-- Migration 13 (BE-27): the persisted finalisation marker and the restart gap
-- cause of DATA-01.
--
-- A ride's finalisation used to be a value computed on demand (BE-03): nothing
-- in the database said whether a stored ride had been finished. That left no
-- way to tell a finished ride from one a crash, a kill or a power cut left
-- unfinished. `ride_finalisations` is that marker: one row per finalised ride,
-- written by the first `RideLogPort::finalise` and never removed — insert-only
-- like every ride table (ADR-0004), so a finalised ride cannot return to the
-- unfinished set. `unfinished_ride()` is the newest header without a row here.
CREATE TABLE ride_finalisations (
    ride_id  TEXT    PRIMARY KEY REFERENCES ride_headers (ride_id),
    last_seq INTEGER NOT NULL CHECK (last_seq >= 0)
) STRICT;

-- Rides stored before this migration carry no marker and the previous builds
-- never wrote one: an upgrade treats every existing ride as finalised (a ride
-- that was really left unfinished by an older build cannot be told from a
-- finished one and is not offered as a spurious `Resume` banner).
INSERT INTO ride_finalisations (ride_id, last_seq)
SELECT h.ride_id,
       COALESCE((SELECT MAX(s.seq) FROM ride_samples s WHERE s.ride_id = h.ride_id), 0)
FROM ride_headers h;

CREATE TRIGGER ride_finalisations_no_update BEFORE UPDATE ON ride_finalisations
BEGIN
    SELECT RAISE(ABORT, 'ride finalisations are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_finalisations_no_delete BEFORE DELETE ON ride_finalisations
BEGIN
    SELECT RAISE(ABORT, 'ride finalisations are insert-only (ADR-0004)');
END;

-- The crash gap: `ride_gaps` admitted no_sample, link_lost and os_suspended
-- (migration 7). A crash, a kill or a power cut is none of those — the app was
-- not running — so the cause vocabulary gains `app_restart` and the table is
-- rebuilt the way migration 5 rebuilt ride_interventions: copy every row with
-- its id preserved, drop the old table (its index and triggers go with it),
-- rename the new table and recreate the index and the insert-only triggers.
CREATE TABLE ride_gaps_new (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id            TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    source_device_id   TEXT    NOT NULL CHECK (length(trim(source_device_id)) > 0),
    source_metric      TEXT    NOT NULL
                       CHECK (source_metric IN ('power', 'cadence', 'heart_rate', 'speed')),
    start_ms           INTEGER NOT NULL CHECK (start_ms >= 0),
    end_ms             INTEGER NOT NULL CHECK (end_ms > start_ms),
    cause              TEXT    NOT NULL
                       CHECK (cause IN ('no_sample', 'link_lost', 'os_suspended', 'app_restart')),
    expected_period_ms INTEGER NOT NULL CHECK (expected_period_ms >= 1),
    CHECK (start_ms + expected_period_ms < end_ms)
) STRICT;

INSERT INTO ride_gaps_new (
    id, ride_id, source_device_id, source_metric, start_ms, end_ms, cause, expected_period_ms
)
SELECT
    id, ride_id, source_device_id, source_metric, start_ms, end_ms, cause, expected_period_ms
FROM ride_gaps;

DROP TABLE ride_gaps;

ALTER TABLE ride_gaps_new RENAME TO ride_gaps;

CREATE INDEX ride_gaps_by_ride ON ride_gaps (ride_id, id);

CREATE TRIGGER ride_gaps_no_update BEFORE UPDATE ON ride_gaps
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_gaps_no_delete BEFORE DELETE ON ride_gaps
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
