-- Migration 5 (BE-16): per-metric source priority and the source-switch
-- marker of DEV-04 / DATA-05.
--
-- `source_priority` is the operator's ordered device list per metric
-- (power, cadence, heart rate, speed), highest priority first. The list is a
-- variable-length ordering, so it lives in its own typed table of the same
-- settings database rather than in a JSON blob (Q20, ADR-0007); `rank` is the
-- 0-based position, unique per metric, and a fresh store has no rows (the
-- default resolution is registration order).
CREATE TABLE source_priority (
    metric    TEXT    NOT NULL CHECK (metric IN ('power', 'cadence', 'heart_rate', 'speed')),
    device_id TEXT    NOT NULL CHECK (length(trim(device_id)) > 0),
    rank      INTEGER NOT NULL CHECK (rank >= 0),
    PRIMARY KEY (metric, device_id),
    UNIQUE (metric, rank)
) STRICT;

-- `ride_interventions` gains the `source_switch` kind: the failover/source
-- record DEV-04 writes when the resolved source of a metric changes mid-ride,
-- and DATA-05's export event names old and new source. SQLite cannot alter a
-- CHECK constraint, so the table is rebuilt the same way migration 3 did:
-- copy every row with its id preserved, drop the old table (its index and
-- triggers go with it), rename the new table and recreate the index and the
-- insert-only triggers of ADR-0004.
CREATE TABLE ride_interventions_new (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id         TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    at_ms           INTEGER NOT NULL CHECK (at_ms >= 0),
    block_index     INTEGER NOT NULL CHECK (block_index >= 0),
    kind            TEXT    NOT NULL CHECK (kind IN (
                        'pause', 'resume', 'next_block',
                        'mode_switch', 'scale_step', 'ended_by',
                        'source_switch'
                    )),
    lead_in_ms      INTEGER CHECK (lead_in_ms IS NULL OR lead_in_ms >= 0),
    to_mode         TEXT    CHECK (to_mode IS NULL OR to_mode IN ('erg', 'sim')),
    step_count      INTEGER CHECK (step_count IS NULL OR step_count BETWEEN -150 AND 150),
    effective_ftp_w INTEGER CHECK (effective_ftp_w IS NULL OR effective_ftp_w BETWEEN 0 AND 2500),
    ended_by        TEXT    CHECK (ended_by IS NULL OR ended_by IN (
                        'workout_complete', 'athlete', 'guarded_leave'
                    )),
    source_metric   TEXT    CHECK (source_metric IS NULL OR source_metric IN (
                        'power', 'cadence', 'heart_rate', 'speed'
                    )),
    from_device_id  TEXT    CHECK (from_device_id IS NULL OR length(trim(from_device_id)) > 0),
    to_device_id    TEXT    CHECK (to_device_id IS NULL OR length(trim(to_device_id)) > 0),
    CHECK (
        (kind = 'pause'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL
            AND source_metric IS NULL AND from_device_id IS NULL AND to_device_id IS NULL)
        OR (kind = 'resume'
            AND lead_in_ms IS NOT NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL
            AND source_metric IS NULL AND from_device_id IS NULL AND to_device_id IS NULL)
        OR (kind = 'next_block'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL
            AND source_metric IS NULL AND from_device_id IS NULL AND to_device_id IS NULL)
        OR (kind = 'mode_switch'
            AND lead_in_ms IS NULL AND to_mode IS NOT NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL
            AND source_metric IS NULL AND from_device_id IS NULL AND to_device_id IS NULL)
        OR (kind = 'scale_step'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NOT NULL
            AND effective_ftp_w IS NOT NULL AND ended_by IS NULL
            AND source_metric IS NULL AND from_device_id IS NULL AND to_device_id IS NULL)
        OR (kind = 'ended_by'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NOT NULL
            AND source_metric IS NULL AND from_device_id IS NULL AND to_device_id IS NULL)
        OR (kind = 'source_switch'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL
            AND source_metric IS NOT NULL
            AND (from_device_id IS NOT NULL OR to_device_id IS NOT NULL))
    )
) STRICT;

INSERT INTO ride_interventions_new (
    id, ride_id, at_ms, block_index, kind, lead_in_ms, to_mode, step_count,
    effective_ftp_w, ended_by
)
SELECT
    id, ride_id, at_ms, block_index, kind, lead_in_ms, to_mode, step_count,
    effective_ftp_w, ended_by
FROM ride_interventions;

DROP TABLE ride_interventions;

ALTER TABLE ride_interventions_new RENAME TO ride_interventions;

CREATE INDEX ride_interventions_by_ride ON ride_interventions (ride_id, id);

CREATE TRIGGER ride_interventions_no_update BEFORE UPDATE ON ride_interventions
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_interventions_no_delete BEFORE DELETE ON ride_interventions
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
