-- Migration 24 (BE-67, SYNC-13, D-V4-11, ADR-0023): the tombstone makes the
-- confirmed ride delete able to remove a ride's insert-only conflict field
-- rows.
--
-- `ride_sync_conflict_fields` (migration 23, BE-65) is insert-only: its
-- UPDATE and DELETE triggers abort while the ride exists. BE-67 extends
-- `RetentionPort::delete_ride` to clear the ride's working sync rows — queue,
-- per-ride state, conflict row and its differing-field evidence — in the
-- same transaction as the `ride_deletions` tombstone. The tombstone is what
-- makes that DELETE legal, exactly as migration 18 conditions the ride
-- tables' `no_delete` triggers on an existing tombstone (ADR-0004 as amended,
-- Q30 = a): an UPDATE still aborts unconditionally and a DELETE without a
-- tombstone still aborts.
--
-- The trigger keeps its name so the schema's trigger catalogue and the BE-65
-- tests stay readable; "insert-only" now means "no delete without the
-- confirmed delete path's tombstone".

DROP TRIGGER IF EXISTS ride_sync_conflict_fields_no_delete;
CREATE TRIGGER ride_sync_conflict_fields_no_delete BEFORE DELETE ON ride_sync_conflict_fields
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride_sync_conflict_fields is insert-only (D-V4-11): delete only through the confirmed delete_ride path');
END;
