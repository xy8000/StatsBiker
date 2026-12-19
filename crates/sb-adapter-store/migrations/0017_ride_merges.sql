-- Migration 17 (BE-41, DATA-07, Q36 = b): the insert-only `ride_merges` row
-- that folds a duplicate ride under a primary without discarding either raw
-- log.
--
-- A merge is one row keyed by the duplicate's ride id: `ride_id` is the
-- duplicate hidden from default history, `merged_into` the primary that stays
-- listed and names the duplicate in its history `mergedFrom`, `merged_at_ms`
-- the merge instant the use case computed from `ClockPort`. No ride row is
-- deleted, copied or resampled (ADR-0004): both records stay readable,
-- addressable and exportable byte for byte, and the duplicate's raw samples
-- remain in `ride_samples` untouched.
--
-- The table is insert-only like every ride table (ADR-0004): the triggers at
-- the bottom refuse every UPDATE and DELETE. A second merge of the same
-- duplicate is refused by the primary key and by the adapter's loud check.
-- BE-42's explicit confirmed delete path is the one later migration that may
-- remove merge rows naming a ride it deletes.
--
-- The index serves the history query (list the duplicates merged into a
-- primary, in deterministic order) and `duplicate_candidates` (exclude
-- already-merged duplicates).

CREATE TABLE ride_merges (
    ride_id      TEXT    PRIMARY KEY REFERENCES ride_headers (ride_id),
    merged_into  TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    merged_at_ms INTEGER NOT NULL CHECK (merged_at_ms >= 0),
    CHECK (ride_id <> merged_into)
) STRICT;

CREATE INDEX ride_merges_by_merged_into
    ON ride_merges (merged_into, merged_at_ms, ride_id);

CREATE TRIGGER ride_merges_no_update BEFORE UPDATE ON ride_merges
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_merges_no_delete BEFORE DELETE ON ride_merges
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
