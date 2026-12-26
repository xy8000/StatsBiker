-- Migration 32 (BE-82, SYNC-10, DATA-11, ANA-10): the provenance of an
-- imported ride on its immutable header.
--
-- SYNC-10 imports Garmin Connect activities (JSON or FIT) and converts each
-- one once into the native ride record (DATA-11). The converted header says
-- where it came from: the source (`garmin`), the source's activity id — the
-- DATA-07 de-duplication key a second import asks for — and the format the
-- activity arrived in (`json` / `fit`, BE-83).
--
-- Three typed columns, no JSON blob (ADR-0007): all three are set on an
-- imported ride and all three stay NULL on a ride this app recorded itself.
-- The insert-only triggers on `ride_headers` (migration 2) refuse every later
-- UPDATE and DELETE, so the provenance is as immutable as the rest of the
-- header; the trigger below refuses an insert that sets only some of them.
-- Every existing header was recorded by this app and reads back with NULL —
-- no provenance is invented for a ride that was not imported.

ALTER TABLE ride_headers ADD COLUMN import_source TEXT
    CHECK (import_source IS NULL OR import_source IN ('garmin'));

ALTER TABLE ride_headers ADD COLUMN import_activity_id TEXT
    CHECK (
        import_activity_id IS NULL
        OR (length(trim(import_activity_id)) > 0 AND length(import_activity_id) <= 128)
    );

ALTER TABLE ride_headers ADD COLUMN import_format TEXT
    CHECK (import_format IS NULL OR import_format IN ('json', 'fit'));

CREATE TRIGGER ride_headers_import_provenance_insert BEFORE INSERT ON ride_headers
WHEN (NEW.import_source IS NULL) <> (NEW.import_activity_id IS NULL)
  OR (NEW.import_source IS NULL) <> (NEW.import_format IS NULL)
BEGIN
    SELECT RAISE(ABORT, 'the import provenance is set as a whole or not at all (BE-82)');
END;
