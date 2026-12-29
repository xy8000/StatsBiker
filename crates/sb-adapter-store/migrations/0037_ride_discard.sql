-- Migration 37 (SYNC-18, operator decision 2026-12-29): the ride tables'
-- `no_delete` triggers also let a ride that was **never finalised** go
-- without a tombstone.
--
-- SYNC-18's `Discard` drops a ride under five minutes of wall clock at once
-- and leaves no trace: no finalisation row, no `ride_deletions` tombstone, no
-- history entry, no sync queue or audit row. The rows the ride wrote while
-- it recorded (header, devices, roles, samples, gaps, connection log,
-- interventions, plan copy) are removed through `RideLogPort::discard_ride`
-- in one transaction.
--
-- Migration 18 conditioned every ride table's DELETE trigger on an existing
-- `ride_deletions` tombstone, which only the confirmed
-- `RetentionPort::delete_ride` of a finalised ride writes. This migration
-- adds the second sanctioned case: a row of a ride with **no finalisation
-- row** may be deleted without a tombstone. A finalised ride keeps the old
-- rule: its `ride_finalisations` row makes `EXISTS (SELECT 1 FROM
-- ride_finalisations ...)` true, so a DELETE on its tables (the finalisation
-- row itself included) still aborts unless the tombstone exists. The
-- confirmed delete path therefore stays the only way to remove a finalised
-- ride; an UPDATE still aborts unconditionally on every ride table and on
-- `ride_deletions`, and a tombstone is never deleted.
--
-- The trigger names (`*_no_delete`) and messages stay as they were so the
-- schema's trigger catalogue and the existing tests keep their names; the
-- one group that changes its condition is the `no_delete` set of migrations
-- 18 and 24/30.

DROP TRIGGER IF EXISTS ride_headers_no_delete;
CREATE TRIGGER ride_headers_no_delete BEFORE DELETE ON ride_headers
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_devices_no_delete;
CREATE TRIGGER ride_devices_no_delete BEFORE DELETE ON ride_devices
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_device_roles_no_delete;
CREATE TRIGGER ride_device_roles_no_delete BEFORE DELETE ON ride_device_roles
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_interventions_no_delete;
CREATE TRIGGER ride_interventions_no_delete BEFORE DELETE ON ride_interventions
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_samples_no_delete;
CREATE TRIGGER ride_samples_no_delete BEFORE DELETE ON ride_samples
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_gaps_no_delete;
CREATE TRIGGER ride_gaps_no_delete BEFORE DELETE ON ride_gaps
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_connection_log_no_delete;
CREATE TRIGGER ride_connection_log_no_delete BEFORE DELETE ON ride_connection_log
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_finalisations_no_delete;
CREATE TRIGGER ride_finalisations_no_delete BEFORE DELETE ON ride_finalisations
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_plans_no_delete;
CREATE TRIGGER ride_plans_no_delete BEFORE DELETE ON ride_plans
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_plan_blocks_no_delete;
CREATE TRIGGER ride_plan_blocks_no_delete BEFORE DELETE ON ride_plan_blocks
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_hr_zone_times_no_delete;
CREATE TRIGGER ride_hr_zone_times_no_delete BEFORE DELETE ON ride_hr_zone_times
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_merges_no_delete;
CREATE TRIGGER ride_merges_no_delete BEFORE DELETE ON ride_merges
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id OR d.ride_id = OLD.merged_into)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id OR f.ride_id = OLD.merged_into)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_sync_conflict_fields_no_delete;
CREATE TRIGGER ride_sync_conflict_fields_no_delete BEFORE DELETE ON ride_sync_conflict_fields
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
 AND EXISTS (SELECT 1 FROM ride_finalisations f WHERE f.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride_sync_conflict_fields is insert-only (D-V4-11): delete only through the confirmed delete_ride path');
END;
