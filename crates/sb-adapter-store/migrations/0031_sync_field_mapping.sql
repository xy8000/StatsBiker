-- Migration 31 (BE-81, SYNC-12): the per-destination field mapping.
--
-- One row per outbound destination (the contract's lower-case literals
-- `intervals` and `strava`); a pull-only source has no field mapping. The
-- four fields of the DSN-07 frame — name, description, privacy and sport
-- type — are typed columns: each field's source value and its opt-out flag,
-- no JSON blob. A missing row reads as the drawn defaults of the frame
-- (Name `Ride title` on, Description `Ride notes` off, Privacy `Private` on,
-- Sport type `Ride` on); a write creates the row from the value written or
-- updates the one column, so the row is built from the write rather than from
-- a pre-seeded on. The CHECKs keep an unknown destination, an empty source
-- value and a flag other than 0/1 out of the table.

CREATE TABLE sync_field_mapping (
    destination       TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava')),
    name_source       TEXT    NOT NULL CHECK (length(name_source) > 0),
    name_enabled      INTEGER NOT NULL CHECK (name_enabled IN (0, 1)),
    description_source TEXT   NOT NULL CHECK (length(description_source) > 0),
    description_enabled INTEGER NOT NULL CHECK (description_enabled IN (0, 1)),
    privacy_source    TEXT    NOT NULL CHECK (length(privacy_source) > 0),
    privacy_enabled   INTEGER NOT NULL CHECK (privacy_enabled IN (0, 1)),
    sport_type_source TEXT    NOT NULL CHECK (length(sport_type_source) > 0),
    sport_type_enabled INTEGER NOT NULL CHECK (sport_type_enabled IN (0, 1))
) STRICT;
