-- Migration 4 (BE-13 follow-up): a speed reading has a column of its own
-- (DEV-02, DEV-04, DATA-01, DATA-14; ADR-0009, ADR-0004).
--
-- A cycling speed and cadence sensor delivers speed as its own sample:
-- `SourceId(device, Metric::Speed)` with `SampleTick.speed_kmh`. Migration 2
-- admitted the `metric = 'speed'` word in `ride_samples` but had no column for
-- the value, so a speed reading was appended as a row carrying no number at
-- all. DATA-01 asks for every sample the device sends; a speed sample without
-- its value is not that. The value is the whole km/h the adapter delivered
-- (0..=255, the same bound the other integer sample fields carry); power,
-- cadence and heart-rate rows leave the column NULL.
--
-- The column is added in place rather than by rebuilding the table: SQLite
-- alters no CHECK constraint here, the column is nullable with no default and
-- every existing row reads back as NULL (a ride recorded before this
-- migration had no speed reading stored). The insert-only triggers of
-- ADR-0004 stay untouched on the same table.
ALTER TABLE ride_samples ADD COLUMN speed_kmh INTEGER
    CHECK (speed_kmh IS NULL OR speed_kmh BETWEEN 0 AND 255);
