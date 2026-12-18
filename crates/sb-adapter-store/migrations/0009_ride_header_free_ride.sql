-- Migration 9 (BE-22, WKT-26): a ride header records whether the ride is a
-- free ride — no plan, SIM with manual resistance and no target.
--
-- The flag lives on the immutable header row, so a summary recomputed from
-- the stored record (BE-05, BE-27 recovery) knows the ride had no plan without
-- the caller passing one: its summary carries no zone distribution, no Sweet
-- Spot line and no interval rows. Existing rows are planned rides (default 0);
-- an insert-only trigger still refuses every later UPDATE or DELETE.

ALTER TABLE ride_headers ADD COLUMN free_ride INTEGER NOT NULL DEFAULT 0
    CHECK (free_ride IN (0, 1));
