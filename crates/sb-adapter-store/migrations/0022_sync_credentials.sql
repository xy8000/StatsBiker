-- Migration 22 (BE-61, SYNC-09, D-V4-12, Q41 = a, Q42 = a): the credential
-- record of the one sync destination — the keystore reference and the key's
-- last four characters, never the key.
--
--   * `sync_credentials` holds one row per destination: the reference into the
--     OS keystore (`secret_ref`, `statsbiker.sync.<destination>`), the last
--     four characters of the saved key the screen prints as `•••• 7f2a`
--     (`CHECK (length(last_four) = 4)`), the instant the record was written
--     and the state word (`saved` or `rejected`). The absence of a row is the
--     contract's `state: none`.
--
--   * **No column can hold the key.** The key itself lives only in the OS
--     keystore under `secret_ref` (Q41 = a: no plain-text fallback); a dump of
--     this table and of the full store carries the reference and the last four
--     only.
--
--   * The table is a settings row, not a ride table (ADR-0023): rotation
--     (SYNC-09) replaces the row under the same destination and leaves the
--     queue and every ride untouched; `mark_rejected` turns `state` to
--     `rejected`; `clear_credential_record` deletes the row (the credential
--     half of Q42 = a's `Disconnect`).

CREATE TABLE sync_credentials (
    destination TEXT    NOT NULL PRIMARY KEY CHECK (destination IN ('intervals')),
    secret_ref  TEXT    NOT NULL CHECK (length(secret_ref) > 0),
    last_four   TEXT    NOT NULL CHECK (length(last_four) = 4),
    saved_at_ms INTEGER NOT NULL,
    state       TEXT    NOT NULL DEFAULT 'saved'
        CHECK (state IN ('saved', 'rejected'))
) STRICT;
