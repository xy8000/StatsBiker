-- Migration 6 (BE-17): remembered devices and their last successful role
-- assignment (DEV-11).
--
-- One typed row per paired device in the settings database (Q20, ADR-0007):
-- no JSON blob. `position` (AUTOINCREMENT) preserves the first-remembered
-- order, so the control device reconnects first and source resolution keeps
-- its registration order; `role` uses the DEV-04 storage words and `name` is
-- the display name shown when the remembered device is missing.
CREATE TABLE remembered_devices (
    position  INTEGER PRIMARY KEY AUTOINCREMENT,
    device_id TEXT    NOT NULL UNIQUE CHECK (length(trim(device_id)) > 0),
    name      TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    role      TEXT    NOT NULL CHECK (role IN ('control', 'power', 'cadence', 'heart_rate', 'speed'))
) STRICT;
