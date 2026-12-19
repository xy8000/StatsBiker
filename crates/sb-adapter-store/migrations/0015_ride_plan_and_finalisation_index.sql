-- Migration 15 (BE-32, DATA-02, DATA-03, DATA-05, DATA-06, DATA-13): the
-- stored executed plan in its final record shape and the finalisation index.
--
-- BE-27's migration 14 stored the plan object for resume, but without its own
-- checksum column and under `plan_name` / `block_index`. BE-32 finishes the
-- record the v0.2 history query, detail and export read from:
--   * `ride_plans` carries the plan's own `plan_checksum` beside the workout
--     name (`workout_name`, renamed from `plan_name`), the repeat count and the
--     total duration;
--   * `ride_plan_blocks` numbers its blocks `ordinal` (BE-29's
--     `PlanSnapshotBlock::ordinal`) and keeps the target endpoints as typed
--     columns (`from_kind`/`from_value`/`to_kind`/`to_value`), which round-trip
--     absolute watts and `% FTP` — including a ramp whose two endpoints use
--     different units — and the block `kind` the resumed executor needs;
--   * `ride_finalisations` becomes the index the history query reads: the
--     summary's `duration_ms`, `work_kj` and `avg_power_w`, the ending wall
--     clock time, the finalised sample sequence, the content hash and the time
--     the row was written, indexed by that time.
-- All three tables stay insert-only (ADR-0004): the triggers at the bottom
-- refuse every UPDATE and DELETE. The existing plan rows are copied across;
-- the finalisation rows are rebuilt by the Rust backfill that runs in the same
-- migration transaction (`backfill_finalisations` in `ride.rs`), which writes
-- one row for every stored ride carrying an `ended_by` intervention — computed
-- from the stored record — and leaves unfinished rides out.

CREATE TABLE ride_plans_new (
    ride_id          TEXT    PRIMARY KEY REFERENCES ride_headers (ride_id),
    workout_id       TEXT    NOT NULL CHECK (length(trim(workout_id)) > 0),
    workout_name     TEXT    NOT NULL,
    repeat_count     INTEGER CHECK (repeat_count IS NULL OR repeat_count BETWEEN 1 AND 99),
    total_duration_s INTEGER NOT NULL CHECK (total_duration_s >= 0),
    plan_checksum    TEXT    NOT NULL
                     CHECK (plan_checksum GLOB 'fnv1a64:????????????????')
) STRICT;

INSERT INTO ride_plans_new (
    ride_id, workout_id, workout_name, repeat_count, total_duration_s, plan_checksum
)
SELECT
    p.ride_id, p.workout_id, p.plan_name, p.repeat_count, p.total_duration_s,
    h.plan_checksum
FROM ride_plans p
JOIN ride_headers h ON h.ride_id = p.ride_id;

CREATE TABLE ride_plan_blocks_new (
    ride_id     TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    ordinal     INTEGER NOT NULL CHECK (ordinal >= 0),
    label       TEXT    NOT NULL,
    kind        TEXT    NOT NULL
                CHECK (kind IN ('warmup', 'work', 'recovery', 'steady', 'cooldown')),
    duration_s  INTEGER NOT NULL CHECK (duration_s >= 1),
    target_kind TEXT    NOT NULL CHECK (target_kind IN ('power', 'ramp')),
    from_kind   TEXT    NOT NULL CHECK (from_kind IN ('absolute', 'percent_ftp')),
    from_value  INTEGER NOT NULL CHECK (from_value >= 0 AND from_value <= 65535),
    to_kind     TEXT    CHECK (to_kind IS NULL OR to_kind IN ('absolute', 'percent_ftp')),
    to_value    INTEGER CHECK (to_value IS NULL OR (to_value >= 0 AND to_value <= 65535)),
    cadence_rpm INTEGER CHECK (cadence_rpm IS NULL OR cadence_rpm BETWEEN 20 AND 200),
    PRIMARY KEY (ride_id, ordinal),
    CHECK (
        (target_kind = 'ramp' AND to_kind IS NOT NULL AND to_value IS NOT NULL)
        OR (target_kind = 'power' AND to_kind IS NULL AND to_value IS NULL)
    )
) STRICT;

INSERT INTO ride_plan_blocks_new (
    ride_id, ordinal, label, kind, duration_s, target_kind,
    from_kind, from_value, to_kind, to_value, cadence_rpm
)
SELECT
    ride_id, block_index, label, kind, duration_s, target_kind,
    from_kind, from_value, to_kind, to_value, cadence_rpm
FROM ride_plan_blocks;

DROP TABLE ride_plan_blocks;
DROP TABLE ride_plans;

ALTER TABLE ride_plans_new RENAME TO ride_plans;
ALTER TABLE ride_plan_blocks_new RENAME TO ride_plan_blocks;

CREATE TRIGGER ride_plans_no_update BEFORE UPDATE ON ride_plans
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_plans_no_delete BEFORE DELETE ON ride_plans
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_plan_blocks_no_update BEFORE UPDATE ON ride_plan_blocks
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_plan_blocks_no_delete BEFORE DELETE ON ride_plan_blocks
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

-- The old marker (ride_id, last_seq) is replaced by the finalisation index:
-- the backfill in the same migration transaction writes the ended rides'
-- computed rows, so the old rows are not copied.
DROP TABLE ride_finalisations;

CREATE TABLE ride_finalisations (
    ride_id         TEXT    PRIMARY KEY REFERENCES ride_headers (ride_id),
    ended_at_ms     INTEGER NOT NULL CHECK (ended_at_ms >= 0),
    duration_ms     INTEGER NOT NULL CHECK (duration_ms >= 0),
    work_kj         INTEGER CHECK (work_kj IS NULL OR work_kj >= 0),
    avg_power_w     INTEGER CHECK (avg_power_w IS NULL OR avg_power_w BETWEEN 0 AND 2500),
    finalised_seq   INTEGER NOT NULL CHECK (finalised_seq >= 0),
    content_hash    TEXT    NOT NULL CHECK (length(content_hash) > 0),
    finalised_at_ms INTEGER NOT NULL CHECK (finalised_at_ms >= 0)
) STRICT;

CREATE INDEX ride_finalisations_by_finalised_at
    ON ride_finalisations (finalised_at_ms, ride_id);

CREATE TRIGGER ride_finalisations_no_update BEFORE UPDATE ON ride_finalisations
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_finalisations_no_delete BEFORE DELETE ON ride_finalisations
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
