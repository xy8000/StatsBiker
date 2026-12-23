-- Migration 25 (BE-65 follow-up, SYNC-05): the remote-check cadence stamp of a
-- destination.
--
-- BE-65's remote check runs for `synced` rides when the core's cadence is due
-- (`remote_check_due`, `REMOTE_CHECK_INTERVAL_MS` = 1 h). The instant of the
-- last pass is per destination, stored here as one typed row: the destination
-- is the contract's lower-case literal (`intervals`) and the instant is the
-- epoch-millisecond instant the pass ran at.
--
-- A missing row reads as "no pass yet" (`None`), so the first run checks
-- (BE-65's `remote_check_due(None, now)` rule) — never an invented pass. The
-- table is a settings row like `sync_switches` (migration 20), not a ride
-- table (ADR-0023): it names no ride, holds no credential and is never read by
-- a ride screen.

CREATE TABLE sync_remote_checks (
    destination        TEXT    PRIMARY KEY CHECK (destination IN ('intervals')),
    last_checked_at_ms INTEGER NOT NULL
) STRICT;
