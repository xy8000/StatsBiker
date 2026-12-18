-- Migration 2 (BE-03): the ride record in the SQLite database (Q20, ADR-0004,
-- ADR-0007; DATA-01, DATA-02, DATA-12, DATA-13, DATA-14; WKT-12, WKT-17,
-- WKT-18, ACT-02, DEV-04).
--
-- Every ride table is insert-only: the triggers at the bottom abort any UPDATE
-- or DELETE, so the append-only rule of ADR-0004 holds inside the database and
-- not merely by adapter discipline. One `RideLogPort::append` is one
-- transaction; a crash rolls the uncommitted rows back without leaving a
-- half-written ride (NFR-02, NFR-24).

-- The immutable header row: the athlete snapshot the ride was ridden at
-- (DATA-13), the max HR in force (NULL until ANA-12, Q19 = a), the start mode
-- and its source (WKT-17) and the ride record's own schema version (DATA-12).
CREATE TABLE ride_headers (
    ride_id             TEXT    PRIMARY KEY,
    schema_version      INTEGER NOT NULL CHECK (schema_version > 0),
    started_at_ms       INTEGER NOT NULL CHECK (started_at_ms >= 0),
    base_ftp_w          INTEGER NOT NULL CHECK (base_ftp_w BETWEEN 0 AND 2500),
    start_scale_n       INTEGER NOT NULL CHECK (start_scale_n BETWEEN -50 AND 100),
    step_count          INTEGER NOT NULL CHECK (step_count BETWEEN -50 AND 100),
    effective_ftp_w     INTEGER NOT NULL CHECK (effective_ftp_w BETWEEN 0 AND 2500),
    zone_model          TEXT    NOT NULL CHECK (length(trim(zone_model)) > 0),
    max_hr_bpm          INTEGER CHECK (max_hr_bpm IS NULL OR max_hr_bpm BETWEEN 1 AND 255),
    start_mode          TEXT    NOT NULL CHECK (start_mode IN ('erg', 'sim')),
    start_mode_source   TEXT    NOT NULL CHECK (start_mode_source IN ('carried', 'override'))
) STRICT;

-- The device list of the ride, in the order the athlete saw it (DEV-04).
CREATE TABLE ride_devices (
    ride_id     TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    ordinal     INTEGER NOT NULL CHECK (ordinal >= 0),
    device_id   TEXT    NOT NULL CHECK (length(device_id) > 0),
    device_name TEXT    NOT NULL,
    PRIMARY KEY (ride_id, ordinal),
    UNIQUE (ride_id, device_id)
) STRICT;

-- The role assignment of each device: control, power, cadence, heart rate or
-- speed; a trainer may hold more than one role (DEV-04).
CREATE TABLE ride_device_roles (
    ride_id   TEXT    NOT NULL,
    device_id TEXT    NOT NULL,
    ordinal   INTEGER NOT NULL CHECK (ordinal >= 0),
    role      TEXT    NOT NULL
              CHECK (role IN ('control', 'power', 'cadence', 'heart_rate', 'speed')),
    PRIMARY KEY (ride_id, device_id, role),
    UNIQUE (ride_id, device_id, ordinal),
    FOREIGN KEY (ride_id, device_id) REFERENCES ride_devices (ride_id, device_id)
) STRICT;

-- Interventions: pause, resume with its 5 s lead-in span, next block, mode
-- switch, scale step and ended-by — each with ride-relative time and block
-- index (WKT-12, WKT-18, ACT-02, §8.9). The kind decides which payload columns
-- are present; the CHECK makes an inconsistent row impossible.
CREATE TABLE ride_interventions (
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
    step_count      INTEGER CHECK (step_count IS NULL OR step_count BETWEEN -50 AND 100),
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

CREATE INDEX ride_interventions_by_ride ON ride_interventions (ride_id, id);

-- Samples: the content of the W1 ride log, unchanged — seq, ride-relative
-- time, source device and metric, and the optional power/cadence/heart-rate
-- values at the device's own rate (DATA-01, DATA-14).
CREATE TABLE ride_samples (
    ride_id         TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    seq             INTEGER NOT NULL CHECK (seq >= 1),
    at_ms           INTEGER NOT NULL CHECK (at_ms >= 0),
    device_id       TEXT    NOT NULL CHECK (length(device_id) > 0),
    metric          TEXT    NOT NULL
                    CHECK (metric IN ('power', 'cadence', 'heart_rate', 'speed')),
    power_w         INTEGER CHECK (power_w IS NULL OR power_w BETWEEN 0 AND 2500),
    cadence_rpm     INTEGER CHECK (cadence_rpm IS NULL OR cadence_rpm BETWEEN 0 AND 255),
    heart_rate_bpm  INTEGER CHECK (heart_rate_bpm IS NULL OR heart_rate_bpm BETWEEN 0 AND 255),
    PRIMARY KEY (ride_id, seq)
) STRICT;

-- ADR-0004 / ADR-0007: no UPDATE and no DELETE on a recorded ride. A future
-- correction is a new record, never an edit of the original.
CREATE TRIGGER ride_headers_no_update BEFORE UPDATE ON ride_headers
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_headers_no_delete BEFORE DELETE ON ride_headers
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_devices_no_update BEFORE UPDATE ON ride_devices
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_devices_no_delete BEFORE DELETE ON ride_devices
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_device_roles_no_update BEFORE UPDATE ON ride_device_roles
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_device_roles_no_delete BEFORE DELETE ON ride_device_roles
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_interventions_no_update BEFORE UPDATE ON ride_interventions
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_interventions_no_delete BEFORE DELETE ON ride_interventions
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_samples_no_update BEFORE UPDATE ON ride_samples
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_samples_no_delete BEFORE DELETE ON ride_samples
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
