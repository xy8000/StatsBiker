-- Migration 3 (BE-03 follow-up): widen ride_interventions.step_count to the
-- range of the ride's own step count `d = n - n0` (WKT-19, §8.9 Record).
--
-- A ScaleStep intervention records `d`, not the scale offset `n`: both `n`
-- and the stored start scale `n0` lie in SCALE_MIN_N..=SCALE_MAX_N
-- (-50..=100), so `d` ranges -150..=150. Migration 2 carried the `n` range on
-- the column, which rejected a legitimate step from a non-default stored start
-- scale across the far bound (n0 = 50 down to 50 % gives d = -100). The ride
-- header's step_count stays -50..=100: it records the scale offset at start,
-- where d = 0.
--
-- SQLite cannot alter a CHECK constraint, so the table is rebuilt: create the
-- widened table, copy every row (ids preserved, so the insert order of
-- `ORDER BY id` is unchanged), drop the old table (its index and triggers go
-- with it), rename the new one and recreate the index and the insert-only
-- triggers of ADR-0004.

CREATE TABLE ride_interventions_new (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    ride_id         TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    at_ms           INTEGER NOT NULL CHECK (at_ms >= 0),
    block_index     INTEGER NOT NULL CHECK (block_index >= 0),
    kind            TEXT    NOT NULL CHECK (kind IN (
                        'pause', 'resume', 'next_block',
                        'mode_switch', 'scale_step', 'ended_by'
                    )),
    lead_in_ms      INTEGER CHECK (lead_in_ms IS NULL OR lead_in_ms >= 0),
    to_mode         TEXT    CHECK (to_mode IS NULL OR to_mode IN ('erg', 'sim')),
    step_count      INTEGER CHECK (step_count IS NULL OR step_count BETWEEN -150 AND 150),
    effective_ftp_w INTEGER CHECK (effective_ftp_w IS NULL OR effective_ftp_w BETWEEN 0 AND 2500),
    ended_by        TEXT    CHECK (ended_by IS NULL OR ended_by IN (
                        'workout_complete', 'athlete', 'guarded_leave'
                    )),
    CHECK (
        (kind = 'pause'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL)
        OR (kind = 'resume'
            AND lead_in_ms IS NOT NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL)
        OR (kind = 'next_block'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL)
        OR (kind = 'mode_switch'
            AND lead_in_ms IS NULL AND to_mode IS NOT NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NULL)
        OR (kind = 'scale_step'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NOT NULL
            AND effective_ftp_w IS NOT NULL AND ended_by IS NULL)
        OR (kind = 'ended_by'
            AND lead_in_ms IS NULL AND to_mode IS NULL AND step_count IS NULL
            AND effective_ftp_w IS NULL AND ended_by IS NOT NULL)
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
