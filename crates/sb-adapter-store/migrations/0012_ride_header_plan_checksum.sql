-- Migration 12 (BE-25, WKT-10): the adjusted plan's checksum travels with the
-- immutable ride header, so a stored ride names the exact plan it executed and
-- a reopened record can be checked against the preview the athlete saw.
--
-- The column is nullable: a free ride has no plan (BE-22), and rows written
-- before this migration keep NULL rather than an invented value. ADR-0004's
-- insert-only triggers on `ride_headers` still refuse every UPDATE/DELETE.

ALTER TABLE ride_headers ADD COLUMN plan_checksum TEXT
    CHECK (plan_checksum IS NULL OR plan_checksum GLOB 'fnv1a64:????????????????');
