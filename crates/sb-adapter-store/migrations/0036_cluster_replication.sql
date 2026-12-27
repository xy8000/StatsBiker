-- Migration 36 — the cluster replication (CLU-20, CLU-21, CLU-22, PLT-06,
-- replication plan §4.3). Four tables:
--
--   * cluster_replication_meta      one row per replicated record: its HLC,
--                                   the device that wrote it and its position
--                                   in this device's change chain (`local_seq`);
--   * cluster_replication_tombstones one row per deleted record (the deletion
--                                   travels as this row, the local
--                                   `ride_deletions` row stays);
--   * cluster_replication_cursors   the per-peer cursor: what of the peer this
--                                   device has applied, what of this device the
--                                   peer has confirmed, the last convergence
--                                   and the state word. The foreign key is on
--                                   `cluster_peers` with `ON DELETE CASCADE`:
--                                   an unpair removes the cursor and stops the
--                                   replication immediately (CLU-22);
--   * cluster_replication_replaced  the local values a foreign value replaced
--                                   (the later UI message names them).
--
-- `local_seq` is one chain across meta and tombstones (the next value is
-- MAX(local_seq) + 1 in the same transaction); the pending set for a peer is
-- everything above its `peer_acked_local_seq`, so there is no separate outbox.
-- A new table is added to the full-store document (or its exclusion rule) in
-- the same change (`docs/architecture/full-store-export.md` §9.2): meta and
-- tombstones travel with the device copy (format 3), cursors and replaced
-- values stay device-local.

CREATE TABLE cluster_replication_meta (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN ('ride','setting','template','planned')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
CREATE UNIQUE INDEX cluster_replication_meta_by_seq ON cluster_replication_meta (local_seq);

CREATE TABLE cluster_replication_tombstones (
    entity_kind      TEXT    NOT NULL CHECK (entity_kind IN ('ride','setting','template','planned')),
    entity_id        TEXT    NOT NULL CHECK (length(trim(entity_id)) > 0),
    hlc_phys_ms      INTEGER NOT NULL CHECK (hlc_phys_ms >= 0),
    hlc_logical      INTEGER NOT NULL CHECK (hlc_logical >= 0),
    origin_device_id TEXT    NOT NULL,
    local_seq        INTEGER NOT NULL CHECK (local_seq >= 1),
    deleted_at_ms    INTEGER NOT NULL CHECK (deleted_at_ms >= 0),
    reason           TEXT    NOT NULL CHECK (reason IN ('athlete','retention')),
    PRIMARY KEY (entity_kind, entity_id)
) STRICT;
CREATE UNIQUE INDEX cluster_replication_tombstones_by_seq ON cluster_replication_tombstones (local_seq);

CREATE TABLE cluster_replication_cursors (
    device_id            TEXT    PRIMARY KEY REFERENCES cluster_peers (device_id) ON DELETE CASCADE,
    peer_applied_seq     INTEGER NOT NULL DEFAULT 0 CHECK (peer_applied_seq >= 0),
    peer_acked_local_seq INTEGER NOT NULL DEFAULT 0 CHECK (peer_acked_local_seq >= 0),
    last_converged_at_ms INTEGER,
    state                TEXT    NOT NULL DEFAULT 'pending'
                                 CHECK (state IN ('current','pending','stale','blocked'))
) STRICT;

CREATE TABLE cluster_replication_replaced (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_kind    TEXT    NOT NULL CHECK (entity_kind IN ('setting','template','planned')),
    entity_id      TEXT    NOT NULL,
    value_key      TEXT    NOT NULL,
    old_value      TEXT    NOT NULL,
    new_value      TEXT    NOT NULL,
    from_device_id TEXT    NOT NULL,
    at_ms          INTEGER NOT NULL
) STRICT;
