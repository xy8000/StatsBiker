-- 0035_cluster_devices.sql — the device-local cluster identity and trust
-- (Cluster-Sync-MVP, CLU-01, CLU-02, CLU-22, plan §5.4).
--
-- `cluster_self` is the one-row identity of this installation: the 128-bit
-- device id, its short id, name, platform and the self-signed device
-- certificate with its SHA-256 fingerprint. The private key is never here —
-- it lives in the OS keystore behind SecretPort (`cluster-identity-key`).
--
-- `cluster_peers` is the trust list: one row per peer in state `paired` (with
-- the pinned certificate) or `refused` (with the instant and the reason).
-- Both tables are device-local operational rows: the full-store export
-- excludes them by rule (docs/architecture/full-store-export.md §9.2), so a
-- restore into a fresh instance neither clones a device identity nor imports
-- pins.

CREATE TABLE cluster_self (
  id            INTEGER PRIMARY KEY CHECK (id = 1),
  device_id     TEXT    NOT NULL CHECK (length(device_id) > 0),
  short_id      TEXT    NOT NULL CHECK (length(short_id) > 0),
  name          TEXT    NOT NULL CHECK (length(name) > 0),
  platform      TEXT    NOT NULL CHECK (platform IN ('laptop','phone')),
  cert_pem      TEXT    NOT NULL,
  fingerprint   TEXT    NOT NULL,
  created_at_ms INTEGER NOT NULL
);

CREATE TABLE cluster_peers (
  device_id        TEXT    PRIMARY KEY CHECK (length(device_id) > 0),
  short_id         TEXT    NOT NULL CHECK (length(short_id) > 0),
  name             TEXT    NOT NULL CHECK (length(name) > 0),
  platform         TEXT    NOT NULL CHECK (platform IN ('laptop','phone')),
  cert_pem         TEXT,
  cert_fingerprint TEXT,
  state            TEXT    NOT NULL CHECK (state IN ('paired','refused')),
  paired_at_ms     INTEGER,
  asked_at_ms      INTEGER,
  refused_reason   TEXT    CHECK (refused_reason IN
                     ('not in the trust list','protocol version','data version','code expired','code cancelled')),
  CHECK (state = 'paired' OR refused_reason IS NOT NULL),
  CHECK (state = 'refused' OR asked_at_ms IS NULL)
);
