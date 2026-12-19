-- Migration 18 (BE-42, DATA-09, NFR-15, Q29 = a, Q30 = a): the retention
-- policy setting, the `ride_deletions` tombstone and the one deletion path
-- through the insert-only ride tables.
--
--   * `settings.retention_policy` stores the athlete's policy word —
--     `keepForever` (the default: nothing is ever deleted, NFR-15), `months12`
--     or `months6`. It is a setting, not an action: writing it deletes
--     nothing. The existing row reads back `keepForever`.
--   * `ride_deletions` is the insert-only tombstone of a deleted ride: the
--     ride id, the deletion instant (`deleted_at_ms`), why (`athlete` or
--     `retention`) and the content hash over the stored record values (the
--     same `fnv1a64:` hash the finalisation index row carries, BE-41). The
--     tombstone outlives the rows it describes — the future sync/cluster
--     knows a ride existed and was deleted.
--   * ADR-0004 is amended to "immutable while it exists; deletion only
--     through the explicit confirmed path". Every ride table's `no_delete`
--     trigger of migrations 2–17 is replaced by the same trigger with one
--     condition: a DELETE is refused unless the ride already carries a
--     `ride_deletions` tombstone (`WHEN NOT EXISTS (...)`). The one path that
--     inserts that tombstone is `RetentionPort::delete_ride(ride, confirmed:
--     true, ...)`, which writes it and deletes the ride's rows across every
--     ride table in **one** transaction: either all rows are gone and the
--     tombstone stays, or nothing changed. An UPDATE still aborts
--     unconditionally on every ride table and on `ride_deletions`, and a
--     tombstone is never deleted.
--   * A deleted ride id is never reused: an insert of a header whose id
--     carries a tombstone aborts.
--
-- The trigger names (`*_no_delete`) stay as they were so the schema's trigger
-- catalogue and the existing tests keep their names; "no delete" now means
-- "no delete without the confirmed path's tombstone".

ALTER TABLE settings ADD COLUMN retention_policy TEXT NOT NULL DEFAULT 'keepForever'
    CHECK (retention_policy IN ('keepForever', 'months12', 'months6'));

CREATE TABLE ride_deletions (
    ride_id       TEXT    PRIMARY KEY CHECK (length(trim(ride_id)) > 0),
    deleted_at_ms INTEGER NOT NULL CHECK (deleted_at_ms >= 0),
    reason        TEXT    NOT NULL CHECK (reason IN ('athlete', 'retention')),
    content_hash  TEXT    NOT NULL CHECK (length(trim(content_hash)) > 0)
) STRICT;

CREATE INDEX ride_deletions_by_deleted_at ON ride_deletions (deleted_at_ms, ride_id);

CREATE TRIGGER ride_deletions_no_update BEFORE UPDATE ON ride_deletions
BEGIN
    SELECT RAISE(ABORT, 'ride deletions are insert-only (ADR-0004, DATA-09)');
END;

CREATE TRIGGER ride_deletions_no_delete BEFORE DELETE ON ride_deletions
BEGIN
    SELECT RAISE(ABORT, 'ride deletions are insert-only (ADR-0004, DATA-09)');
END;

CREATE TRIGGER ride_headers_not_deleted_insert BEFORE INSERT ON ride_headers
WHEN EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = NEW.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'a deleted ride id is never reused (ADR-0004, DATA-09)');
END;

-- The ride table delete triggers: unchanged in name and message, now aborting
-- only while the ride carries no tombstone (ADR-0004 as amended, Q30 = a).
DROP TRIGGER IF EXISTS ride_headers_no_delete;
CREATE TRIGGER ride_headers_no_delete BEFORE DELETE ON ride_headers
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_devices_no_delete;
CREATE TRIGGER ride_devices_no_delete BEFORE DELETE ON ride_devices
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_device_roles_no_delete;
CREATE TRIGGER ride_device_roles_no_delete BEFORE DELETE ON ride_device_roles
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_interventions_no_delete;
CREATE TRIGGER ride_interventions_no_delete BEFORE DELETE ON ride_interventions
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_samples_no_delete;
CREATE TRIGGER ride_samples_no_delete BEFORE DELETE ON ride_samples
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_gaps_no_delete;
CREATE TRIGGER ride_gaps_no_delete BEFORE DELETE ON ride_gaps
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_connection_log_no_delete;
CREATE TRIGGER ride_connection_log_no_delete BEFORE DELETE ON ride_connection_log
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_finalisations_no_delete;
CREATE TRIGGER ride_finalisations_no_delete BEFORE DELETE ON ride_finalisations
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_plans_no_delete;
CREATE TRIGGER ride_plans_no_delete BEFORE DELETE ON ride_plans
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_plan_blocks_no_delete;
CREATE TRIGGER ride_plan_blocks_no_delete BEFORE DELETE ON ride_plan_blocks
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_hr_zone_times_no_delete;
CREATE TRIGGER ride_hr_zone_times_no_delete BEFORE DELETE ON ride_hr_zone_times
WHEN NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;

DROP TRIGGER IF EXISTS ride_merges_no_delete;
CREATE TRIGGER ride_merges_no_delete BEFORE DELETE ON ride_merges
WHEN NOT EXISTS (
    SELECT 1 FROM ride_deletions d WHERE d.ride_id = OLD.ride_id OR d.ride_id = OLD.merged_into
)
BEGIN
    SELECT RAISE(ABORT, 'ride records are immutable while they exist (ADR-0004): delete only through the confirmed delete_ride path');
END;
