-- Migration 26 (WKT-26, operator decision 2026-12-23): learned watts per SIM
-- gear, per trainer.
--
-- The application learns, for each trainer, how many watts a SIM gear (0..=9)
-- produces and keeps that map in the settings store — not in config.yaml, not
-- in the single-row `settings` table. One row per (device, gear):
--   * `device_id` is the trainer's DeviceId (BLE = btleplug PeripheralId);
--   * `gear` is the SIM gear step 0..=9 (0 = no resistance);
--   * `watts` is the learned ride mean in whole watts;
--   * `updated_at_ms` is the epoch-millisecond instant of the last merge.
--
-- A row the domain cannot accept (gear outside 0..=9, watts <= 0) is a loud
-- PortError::Store on read (PLT-09). Forgetting a device (BE-49) deletes its
-- rows with the remembered-device row.

CREATE TABLE trainer_gear_watts (
    device_id     TEXT    NOT NULL,
    gear          INTEGER NOT NULL CHECK (gear BETWEEN 0 AND 9),
    watts         INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (device_id, gear)
) STRICT;
