-- Migration 34 (BE-84, SYNC-15, NFR-45): the athlete-value sync — the
-- per-destination direction, the athlete record and the proposal on the table.
--
-- SYNC-15: the direction is `off` (the fresh-store default), `download`
-- (`intervals → local`, the default when the operator enables the path) or
-- `twoWay`. It lives in a typed column of its own table — no JSON blob — and a
-- missing row reads as `off`, never an invented on. Turning the direction off
-- deletes nothing: the record and the proposal stay.
--
-- `sync_athlete_values` holds, per destination, the direction and **the
-- athlete record** — the FTP the app holds, the source it came from (`local`
-- when the athlete confirmed it, `intervals` when the athlete accepted a
-- proposal) and the instant the value names. A destination with no record row
-- holds the 200 W default of WKT-16 and names no source or time. The
-- `pushed_*` pair records the last value a `twoWay` push sent; a push only
-- ever carries a locally confirmed FTP — the adapter refuses a push of an
-- accepted `intervals` value — and the pair is written both or neither.
--
-- `sync_athlete_value_proposals` holds the proposal on the table: the remote
-- value with its source (`intervals`), the instant it was fetched, the local
-- value it was compared against (`current_local_w`, the SYNC-15 read model's
-- `current_local`), the destination's own `updated` instant (the identity a
-- decline is recorded against) and the `declined` flag. A proposal is never a
-- write: nothing in this table is the stored FTP.
--
-- No column of either table can hold a credential: the key lives only in the
-- OS keystore (D-V4-12), never in a row.

CREATE TABLE sync_athlete_values (
    destination  TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava', 'garmin')),
    direction    TEXT    NOT NULL DEFAULT 'off' CHECK (direction IN ('off', 'download', 'twoWay')),
    ftp_w        INTEGER CHECK (ftp_w IS NULL OR (ftp_w BETWEEN 1 AND 2500)),
    source       TEXT    CHECK (source IS NULL OR source IN ('local', 'intervals')),
    at_ms        INTEGER,
    pushed_ftp_w INTEGER CHECK (pushed_ftp_w IS NULL OR (pushed_ftp_w BETWEEN 1 AND 2500)),
    pushed_at_ms INTEGER,
    CHECK ((ftp_w IS NULL) = (source IS NULL)),
    CHECK ((ftp_w IS NULL) = (at_ms IS NULL)),
    CHECK ((pushed_ftp_w IS NULL) = (pushed_at_ms IS NULL))
) STRICT;

CREATE TABLE sync_athlete_value_proposals (
    destination          TEXT    PRIMARY KEY CHECK (destination IN ('intervals', 'strava', 'garmin')),
    ftp_w                INTEGER NOT NULL CHECK (ftp_w BETWEEN 1 AND 2500),
    source               TEXT    NOT NULL CHECK (source = 'intervals'),
    fetched_at_ms        INTEGER NOT NULL,
    current_local_w      INTEGER NOT NULL CHECK (current_local_w BETWEEN 1 AND 2500),
    remote_updated_at_ms INTEGER,
    declined             INTEGER NOT NULL DEFAULT 0 CHECK (declined IN (0, 1))
) STRICT;
