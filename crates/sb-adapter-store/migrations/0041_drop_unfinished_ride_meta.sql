-- Migration 41 (issue #801, Card 1): a ride replicates once, at its
-- finalisation. An unfinished ride has no replication meta row.
--
-- Until 40 every ride write (open_ride, open_planned_ride, append,
-- append_intervention, append_gap, append_connection_entry) stamped a fresh
-- local HLC into `cluster_replication_meta`, so a still-recording ride was
-- re-exported on every tick as a new, growing record; the peer kept its older
-- copy (append-only contract) and logged a conflict note per tick.
--
-- The writers are removed in the same change (only `finalise` stamps the
-- ride, `record_for` returns None without a `ride_finalisations` row and
-- `seed_missing_meta` skips it). This migration drops the orphan meta rows
-- earlier builds left for never-finalised rides: they would otherwise keep a
-- newer HLC in `digest('ride')` and skew convergence forever. A tombstone
-- (a deleted ride) is untouched; so is every finalised ride's meta row.
DELETE FROM cluster_replication_meta
WHERE entity_kind = 'ride'
  AND entity_id NOT IN (SELECT ride_id FROM ride_finalisations);
