-- Migration 1 (BE-01): the athlete-settings table (PLT-17, WKT-16, WKT-17,
-- WKT-19, WKT-21, ADR-0007). One row (id = 1), typed columns — no JSON blob is
-- the storage format for a setting (Q20). `max_hr_bpm` is deliberately absent
-- in v0.1 (Q19 = a); ANA-12 adds it with a later migration.

CREATE TABLE settings (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    ftp_w             INTEGER NOT NULL CHECK (ftp_w BETWEEN 0 AND 2500),
    ftp_is_default    INTEGER NOT NULL CHECK (ftp_is_default IN (0, 1)),
    start_scale_n     INTEGER NOT NULL CHECK (start_scale_n BETWEEN -50 AND 100),
    control_mode      TEXT    NOT NULL CHECK (control_mode IN ('erg', 'sim')),
    audio_countdown   INTEGER NOT NULL CHECK (audio_countdown IN (0, 1)),
    audio_workout_end INTEGER NOT NULL CHECK (audio_workout_end IN (0, 1)),
    audio_notice      INTEGER NOT NULL CHECK (audio_notice IN (0, 1))
) STRICT;

-- Fresh-store defaults: FTP 200 W flagged as the default (WKT-16), start scale
-- 100 % (n0 = 0, WKT-19), mode ERG (WKT-17), all three audio categories on
-- (WKT-21).
INSERT INTO settings (
    id, ftp_w, ftp_is_default, start_scale_n, control_mode,
    audio_countdown, audio_workout_end, audio_notice
) VALUES (1, 200, 1, 0, 'erg', 1, 1, 1);
