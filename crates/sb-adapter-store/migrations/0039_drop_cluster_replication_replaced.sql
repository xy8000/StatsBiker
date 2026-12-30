-- Migration 39 — drop the replaced-value table (2026-12-29 operator
-- decision; `docs/planning/cluster-sync-plan.md` §10.12).
--
-- A newer scalar simply applies: there is no replaced-local-value message, so
-- `cluster_replication_replaced` (migration 36) has no writer and no reader
-- left. The table was device-local and never part of the full-store document
-- (`docs/architecture/full-store-export.md` §9.2), so dropping it takes no
-- backup-format change: `format_version` stays 3 and the `cluster_replication`
-- section keeps its two arrays (`meta`, `tombstones`).
--
-- `cluster_replication_meta`, `cluster_replication_tombstones`,
-- `cluster_replication_cursors` and `cluster_link_state` are unchanged.

DROP TABLE cluster_replication_replaced;
