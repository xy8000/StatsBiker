-- Migration 40 — the cluster session restart cache (Cluster-Session plan
-- §4.5, CS-03; CLU-03, CLU-06, CLU-07, CLU-15, Q64 = a).
--
-- A session lives in memory: it does not survive the restart of its last
-- member. These three tables are the device-local restart cache only — the
-- one meta row (`session_id`, `ride_id`, this device's role, the session
-- fence and the phase), the last known roster (for the `joining` row and the
-- resume) and the last known owner + active permit rows (the on-demand
-- permit of CLU-07, no standing lease).
--
-- All three tables are operational, device-local rows: they join the
-- exclusion rule of `docs/architecture/full-store-export.md` §9.2 in the
-- same commit. `format_version` stays 3 — no section is added and no field
-- changes.

CREATE TABLE cluster_session_meta (            -- one row, id = 1
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    session_id    TEXT    NOT NULL,            -- 32 hex, created when the session forms
    ride_id       TEXT,                        -- NULL before Start, then the one ride id of the session
    self_role     TEXT    NOT NULL CHECK (self_role IN ('main','mirrored','joining','lost')),
    session_fence INTEGER NOT NULL DEFAULT 0 CHECK (session_fence >= 0),
    state         TEXT    NOT NULL CHECK (state IN ('pre','running','paused','finished')),
    started_at_ms INTEGER NOT NULL CHECK (started_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= 0)
) STRICT;

CREATE TABLE cluster_session_members (         -- last known roster, for the `joining` row and resume
    session_id    TEXT    NOT NULL,
    device_id     TEXT    NOT NULL,
    name          TEXT    NOT NULL,
    platform      TEXT    NOT NULL,
    role          TEXT    NOT NULL CHECK (role IN ('main','mirrored','joining','lost','display_only')),
    presence      TEXT    NOT NULL CHECK (presence IN ('current','silent','lost')),
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (session_id, device_id)
) STRICT;

CREATE TABLE cluster_session_permits (         -- last known permit rows (owner + active permit; on-demand)
    session_id       TEXT    NOT NULL,
    peripheral_id    TEXT    NOT NULL,
    holder_device_id TEXT    NOT NULL,         -- the owner (only writer)
    fence            INTEGER NOT NULL CHECK (fence >= 0),
    expires_at_ms    INTEGER NOT NULL,
    PRIMARY KEY (session_id, peripheral_id)
) STRICT;
