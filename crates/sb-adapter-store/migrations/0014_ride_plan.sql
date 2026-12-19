-- Migration 14 (BE-27 follow-up, DATA-01, WKT-10, ADR-0021): the executed plan
-- of a planned ride travels in the ride record.
--
-- The header already names the plan by its checksum (`ride_headers.plan_checksum`,
-- migration 12), but a resumed unfinished planned ride could not re-execute its
-- intervals: the record held the header, samples, interventions, gaps and
-- connection log, not the plan itself. `ride_plans` holds the plan object the
-- preview showed and the session executed, `ride_plan_blocks` its expanded
-- block queue (repeat count already applied, percentages as the template wrote
-- them — the FTP scale is never part of the plan, WKT-19). Both are insert-only
-- like every ride table (ADR-0004), written once with the header in the same
-- transaction by `RideLogPort::open_planned_ride`.
--
-- The columns are typed, one per field, no JSON blob: a free ride has no row
-- here (WKT-26), and a ride stored before this migration (or a planned record
-- written without a plan) keeps no plan row and reads back as before.
CREATE TABLE ride_plans (
    ride_id          TEXT    PRIMARY KEY REFERENCES ride_headers (ride_id),
    workout_id       TEXT    NOT NULL CHECK (length(trim(workout_id)) > 0),
    plan_name        TEXT    NOT NULL,
    repeat_count     INTEGER CHECK (repeat_count IS NULL OR repeat_count BETWEEN 1 AND 99),
    total_duration_s INTEGER NOT NULL CHECK (total_duration_s >= 0)
) STRICT;

CREATE TABLE ride_plan_blocks (
    ride_id     TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    block_index INTEGER NOT NULL CHECK (block_index >= 0),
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
    PRIMARY KEY (ride_id, block_index),
    CHECK (
        (target_kind = 'ramp' AND to_kind IS NOT NULL AND to_value IS NOT NULL)
        OR (target_kind = 'power' AND to_kind IS NULL AND to_value IS NULL)
    )
) STRICT;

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
