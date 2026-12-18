-- Migration 8 (BE-20): the per-ride connection log (DEV-10, ERG-04).
--
-- One row per logged event: device state moves (connect, disconnect, lost,
-- reconnecting, closed), every setpoint write attempt with its error code,
-- every fault decision (control timeouts appear as `fault=write_timeout`),
-- every notice transition and every reconnect attempt, each with its
-- ride-relative timestamp (`at_ms`).
--
-- `fields` is the canonical tab-separated `key=value` encoding of the domain
-- `ConnectionLogEntry::fields` list — the same fields the JSON and plain-text
-- exports read, so the stored row and both exports cannot drift apart.
--
-- Insert-only like every ride table (ADR-0004): the triggers at the bottom
-- abort any UPDATE or DELETE, a correction would be a new row.

CREATE TABLE ride_connection_log (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    at_ms   INTEGER NOT NULL CHECK (at_ms >= 0),
    kind    TEXT    NOT NULL
            CHECK (kind IN ('device', 'setpoint', 'fault', 'notice', 'reconnect')),
    fields  TEXT    NOT NULL CHECK (length(fields) > 0)
) STRICT;

CREATE INDEX ride_connection_log_by_ride ON ride_connection_log (ride_id, id);

CREATE TRIGGER ride_connection_log_no_update BEFORE UPDATE ON ride_connection_log
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_connection_log_no_delete BEFORE DELETE ON ride_connection_log
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
