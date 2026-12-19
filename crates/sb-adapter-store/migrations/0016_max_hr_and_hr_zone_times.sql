-- Migration 16 (BE-39, ANA-12, DATA-13, Q35 = b): the athlete's max HR with
-- its source, the ride header's max-HR source and the per-ride time in each
-- of the five heart-rate zones.
--
--   * `settings` gains `max_hr_bpm` (1…=255 bpm) and `max_hr_source`
--     (`measured` / `estimated`) as a pair: both NULL (max HR unset — there is
--     no default, ANA-12) or both set. A table-level CHECK keeps the pair
--     consistent, so the table is rebuilt (copy the one row, drop, rename);
--     no row has a max HR before this migration and none is invented.
--   * `ride_headers` gains `max_hr_source`, the source of the max HR the ride
--     was ridden at (nullable: existing rows stay NULL). The insert-only
--     trigger refuses a half-set pair on new headers (a source without a
--     value or a value without a source); the domain validates the same rule.
--   * `ride_hr_zone_times` stores, per finalised ride, how long the resolved
--     heart-rate series spent in each of the five bands (zone_index 1…=5,
--     duration_ms >= 0), written once by `RideLogPort::finalise` in the same
--     transaction as the finalisation index row and never updated or deleted
--     (insert-only like every ride table, ADR-0004). The Rust backfill in the
--     same migration transaction (`backfill_hr_zone_times` in `ride.rs`)
--     computes the rows for rides already finalised whose header carries a
--     `max_hr_bpm`; a ride without a max HR gets no rows.

CREATE TABLE settings_new (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    ftp_w             INTEGER NOT NULL CHECK (ftp_w BETWEEN 0 AND 2500),
    ftp_is_default    INTEGER NOT NULL CHECK (ftp_is_default IN (0, 1)),
    start_scale_n     INTEGER NOT NULL CHECK (start_scale_n BETWEEN -50 AND 100),
    control_mode      TEXT    NOT NULL CHECK (control_mode IN ('erg', 'sim')),
    audio_countdown   INTEGER NOT NULL CHECK (audio_countdown IN (0, 1)),
    audio_workout_end INTEGER NOT NULL CHECK (audio_workout_end IN (0, 1)),
    audio_notice      INTEGER NOT NULL CHECK (audio_notice IN (0, 1)),
    max_hr_bpm        INTEGER CHECK (max_hr_bpm IS NULL OR max_hr_bpm BETWEEN 1 AND 255),
    max_hr_source     TEXT    CHECK (max_hr_source IS NULL OR max_hr_source IN ('measured', 'estimated')),
    CHECK ((max_hr_bpm IS NULL) = (max_hr_source IS NULL))
) STRICT;

INSERT INTO settings_new (
    id, ftp_w, ftp_is_default, start_scale_n, control_mode,
    audio_countdown, audio_workout_end, audio_notice
)
SELECT
    id, ftp_w, ftp_is_default, start_scale_n, control_mode,
    audio_countdown, audio_workout_end, audio_notice
FROM settings;

DROP TABLE settings;

ALTER TABLE settings_new RENAME TO settings;

ALTER TABLE ride_headers ADD COLUMN max_hr_source TEXT
    CHECK (max_hr_source IS NULL OR max_hr_source IN ('measured', 'estimated'));

CREATE TRIGGER ride_headers_max_hr_pair_insert BEFORE INSERT ON ride_headers
WHEN (NEW.max_hr_bpm IS NULL) <> (NEW.max_hr_source IS NULL)
BEGIN
    SELECT RAISE(ABORT, 'max_hr_bpm and max_hr_source must be set together');
END;

CREATE TABLE ride_hr_zone_times (
    ride_id     TEXT    NOT NULL REFERENCES ride_headers (ride_id),
    zone_index  INTEGER NOT NULL CHECK (zone_index BETWEEN 1 AND 5),
    duration_ms INTEGER NOT NULL CHECK (duration_ms >= 0),
    PRIMARY KEY (ride_id, zone_index)
) STRICT;

CREATE TRIGGER ride_hr_zone_times_no_update BEFORE UPDATE ON ride_hr_zone_times
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;

CREATE TRIGGER ride_hr_zone_times_no_delete BEFORE DELETE ON ride_hr_zone_times
BEGIN
    SELECT RAISE(ABORT, 'ride records are insert-only (ADR-0004)');
END;
