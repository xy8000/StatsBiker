-- Migration 7 (BE-19): the gap marks of a ride (DEV-06, NFR-06, DATA-01,
-- DATA-14).
--
-- A gap is declared when no sample of one source arrives within twice the
-- expected period; it is stored with its source (device + metric), the last
-- sample received before the silence (`start_ms`), the first sample received
-- after it (`end_ms`), the cause and the expected period it was declared
-- against. The expected samples that did not arrive are the ticks strictly
-- between start and end at that period — derived from the row, not stored as
-- synthetic samples: the ride_samples table never gains a row for a gap, and
-- the sequence numbers around a gap stay contiguous.
--
-- Insert-only like every ride table (ADR-0004): the triggers at the bottom
-- abort any UPDATE or DELETE, a correction would be a new row.

CREATE TABLE ride_gaps (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id            TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    source_device_id   TEXT    NOT NULL CHECK (length(trim(source_device_id)) > 0),
    source_metric      TEXT    NOT NULL
                       CHECK (source_metric IN ('power', 'cadence', 'heart_rate', 'speed')),
    start_ms           INTEGER NOT NULL CHECK (start_ms >= 0),
    end_ms             INTEGER NOT NULL CHECK (end_ms > start_ms),
    cause              TEXT    NOT NULL
                       CHECK (cause IN ('no_sample', 'link_lost', 'os_suspended')),
    expected_period_ms INTEGER NOT NULL CHECK (expected_period_ms >= 1),
    -- A span that names no missed sample is not a gap: at least one expected
    -- tick (start + period) must fall strictly before the end.
    CHECK (start_ms + expected_period_ms < end_ms)
) STRICT;

CREATE INDEX ride_gaps_by_ride ON ride_gaps (ride_id, id);

CREATE TRIGGER ride_gaps_no_update BEFORE UPDATE ON ride_gaps
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_gaps_no_delete BEFORE DELETE ON ride_gaps
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
