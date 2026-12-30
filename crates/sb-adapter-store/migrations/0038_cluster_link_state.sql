-- Migration 38 — the cluster link state (CLU-20, CLU-21, SYNC-15, SYNC-16;
-- `docs/planning/cluster-sync-plan.md` §10.3, §10.4).
--
-- Two things change:
--
--   * `cluster_replication_meta` and `cluster_replication_tombstones` gain the
--     entity kinds `link` and `upload`: the link record of one destination and
--     the converged per-ride upload state travel through the existing
--     replication chain. SQLite cannot alter a CHECK constraint, so both
--     tables are rebuilt the way migration 3 rebuilds a table — every row is
--     copied unchanged, the primary keys stay, and the two unique indexes
--     (one chain of `local_seq` across meta and tombstones) are recreated
--     under their existing names.
--   * `cluster_link_state` is the one new table: who holds the credential of a
--     destination. `owner_device_id` and `owner_device_name` are both NULL
--     while the link is unowned (a `disconnect` wrote that payload). The row
--     names a device id, so it is device-local like the cursors and joins the
--     full-store export's exclusion rule (`docs/architecture/full-store-export.md`
--     §9.2) in the same commit as this migration — the restored copy starts
--     unowned and inherits no ownership.
--
-- No credential enters the database: the key stays in the OS keystore
-- (D-V4-12); only the ownership record and the reference row exist here.

CREATE TABLE cluster_replication_meta_new (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN
                              ('ride','setting','template','planned','link','upload')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
INSERT INTO cluster_replication_meta_new (entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq)
    SELECT entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq FROM cluster_replication_meta;
DROP TABLE cluster_replication_meta;
ALTER TABLE cluster_replication_meta_new RENAME TO cluster_replication_meta;
CREATE UNIQUE INDEX cluster_replication_meta_by_seq ON cluster_replication_meta (local_seq);

CREATE TABLE cluster_replication_tombstones_new (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN
                              ('ride','setting','template','planned','link','upload')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    deleted_at_ms    INTEGER NOT NULL CHECK (deleted_at_ms >= 0),
    reason           TEXT    NOT NULL CHECK (reason IN ('athlete','retention')),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
INSERT INTO cluster_replication_tombstones_new (entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq, deleted_at_ms, reason)
    SELECT entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq, deleted_at_ms, reason FROM cluster_replication_tombstones;
DROP TABLE cluster_replication_tombstones;
ALTER TABLE cluster_replication_tombstones_new RENAME TO cluster_replication_tombstones;
CREATE UNIQUE INDEX cluster_replication_tombstones_by_seq ON cluster_replication_tombstones (local_seq);

CREATE TABLE cluster_link_state (
    destination       TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava', 'garmin')),
    owner_device_id   TEXT    CHECK (owner_device_id IS NULL OR length(owner_device_id) = 32),
    owner_device_name TEXT    CHECK (owner_device_name IS NULL OR length(trim(owner_device_name)) > 0),
    taken_at_ms       INTEGER NOT NULL CHECK (taken_at_ms >= 0),
    CHECK ((owner_device_id IS NULL) = (owner_device_name IS NULL))
) STRICT;
