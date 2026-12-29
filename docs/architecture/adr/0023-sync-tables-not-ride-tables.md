# ADR-0023 — The sync tables are not ride tables

**Status:** accepted (v0.4 plan D-V4-11, §6 item 9) · **Recorded:** 2026-12-22 · **Amends:** ADR-0004

## Context

ADR-0004 as amended (2026-12-19, Q30 = a, BE-42) makes the native ride record the
canonical copy: the ride tables are insert-only, an `UPDATE` aborts on every ride table
and on `ride_deletions`, and the one `DELETE` is `RetentionPort::delete_ride(confirmed:
true, …)`, which writes the `ride_deletions` tombstone and deletes the ride's rows in
one transaction. The schema triggers make that rule structural, not a convention.

The v0.4 sync core adds state that describes what is being *done with* a ride after it
is finished: a queue of work, a per-ride sync state, an audit log and conflict rows.
These rows exist to change. A queue row is retried and eventually dropped, a sync state
moves from `queued` to `uploading` to `synced`/`failed`/`conflict`, and a conflict is
recorded and later resolved. Applying ADR-0004's insert-only rule to them would either
forbid the runner from tracking work or force every attempt into an append-only event
stream the screens do not read. They are not part of the ride record: the canonical
ride stays the insert-only tables, and an upload is a derived export of the stored ride.

The first sync migration has landed: **0020** (`sync_switches`, BE-53). The sync core's
following migrations carry the tables this note classifies — **0021** (`sync_queue`,
`ride_sync_state`, `sync_audit_log`, BE-58), **0022** (`sync_credentials`, BE-61) and
**0023** (`ride_sync_conflicts`, `ride_sync_conflict_fields`, BE-65). **0024** (BE-67)
conditions the insert-only field table's `no_delete` trigger on an existing tombstone, as
migration 0018 did for the ride tables, so the confirmed delete can remove the ride's
working sync rows in the tombstone's transaction. **0025** (the BE-65 follow-up) adds
`sync_remote_checks`, one instant per destination — the last remote-check pass; it is a
mutable settings row like `sync_switches`, not a ride row.

## Decision

1. **ADR-0004 stays the rule for the ride tables.** Every ride table remains insert-only:
   no `UPDATE`, and `DELETE` only through the confirmed `RetentionPort::delete_ride`
   path that writes the `ride_deletions` tombstone in the same transaction. A tombstone
   is never updated or removed. No sync card adds an `UPDATE` to a ride table.
   **Amended 2026-12-29 (SYNC-18):** a ride that was never finalised is discarded
   through `RideLogPort::discard_ride` (migration 37) — its ride rows and working sync
   rows go in one transaction with no tombstone, and no sync audit row exists for it.

2. **The sync queue, the per-ride sync state and the conflict rows are mutable
   work/state rows.**
   * `sync_queue` (migration 0021, BE-58) — one row per (ride, destination); inserted
     when a finalised ride is queued, updated as attempts run (`attempts`,
     `next_attempt_at_ms`, `state`), and removed once the upload succeeds or is
     suppressed. The runner owns these updates.
   * `ride_sync_state` (migration 0021, BE-58) — one row per (ride, destination),
     updated in place with the state word, remote id, upload time, HTTP status and error
     text. The remote id and upload time are written once and not overwritten by a
     retry; the row itself stays mutable so the state and the resolution can move.
   * `ride_sync_conflicts` (migration 0023, BE-65) — the conflict row is mutable: it
     records detection and reason (`remoteEdited` / `remoteMissing`) and is updated with
     `resolved_at_ms` and `resolution` when the athlete closes it. Its differing fields,
     `ride_sync_conflict_fields`, are **insert-only**: written once per detection and
     never duplicated or edited by a later check.

3. **`sync_audit_log` is append-only** (migration 0021, BE-58). An audit row records an
   act that has happened — a queue, an attempt, an outcome, a manual repair, a conflict
   resolution — and is never updated or deleted. The store refuses an `UPDATE` and a
   `DELETE` on it with triggers, the same insert-only guard the ride tables use. A
   correction is a new audit row, not an edit.

4. **The settings rows of sync are settings, not ride rows.** `sync_switches`
   (migration 0020, BE-53) is one row per destination, mutable like the settings table,
   all off at first run; `sync_credentials` (migration 0022, BE-61) holds only the
   keystore reference and the last four characters and is updated on save, rotation and
   rejection; `sync_remote_checks` (migration 0025, BE-65 follow-up) holds one instant per
   destination — the last remote-check pass, replaced by each pass the cadence runs.
   None of them belongs to the ride record.

5. **Sync never writes the ride record.** Upload, repair, the remote check and conflict
   resolution read the stored ride through the existing ports — the FIT bytes are
   derived from the record, never from a cached file — and write only sync rows. In
   particular `keepRemoteMetadata` records the remote's differing metadata on the
   ride's sync state; it does not rewrite the ride header (ADR-0004). Sync state is
   evidence *about* the ride, beside the canonical record, not part of it.

6. **Deleting a ride is still ADR-0004's path, and only that path.** BE-67 extends the
   same confirmed delete transaction so that it also removes the ride's `sync_queue`
   and `ride_sync_state`/conflict rows in one transaction with the tombstone; a failure
   halfway rolls both back together. The insert-only conflict-field evidence is removed
   under the same tombstone-conditioned rule migration 0018 gave the ride tables
   (migration 0024). The ride's `sync_audit_log` rows remain — the audit is the history
   of what happened to that ride's sync. Every upload path (queue, due run, repair)
   refuses a tombstoned ride, so a deleted ride is never uploaded or replayed.

7. **The trigger scope is per table.** The ride tables' abort triggers cover the ride
   tables and `ride_deletions` only. The sync tables carry their own rules described
   above — a mutable work/state row's ordinary `UPDATE` is not a relaxation of
   ADR-0004, because no sync row is part of a ride's stored record.

## Consequences

* ADR-0004's guarantee for the ride record is unchanged and remains enforced by the
  schema triggers and its tests; the sync tables live beside it and cannot weaken it.
* The sync runner can do its work with ordinary updates on `sync_queue` and
  `ride_sync_state`, while the audit trail stays a truthful, immutable record of what
  was attempted and what the athlete chose.
* The full-store export (format 2, BE-71, D-V4-13) carries the sync sections
  (`sync_switches`, `sync_queue`, `ride_sync_state`, conflict rows, `sync_audit_log`,
  `sync_credentials` with reference and last four only — never the key), so a backup
  preserves both the canonical rides and the state that describes them.
* A local delete leaves no working sync rows and keeps the audit rows; a deleted ride's
  tombstone still names that the ride existed, as ADR-0004 requires.
* Two sync states remain distinct (D-V4-9): the destination state and the ride's own
  word are different fields with their own vocabularies, both stored in the mutable
  `ride_sync_state`/queue rows — not in the ride record.

## References

ADR-0004 (as amended), ADR-0007; v0.4 implementation plan §2.4 D-V4-11, D-V4-9, D-V4-13
and §6 item 9; DATA-11, SYNC-02, SYNC-05, SYNC-07, SYNC-13; BE-53, BE-58, BE-61, BE-65,
BE-67, BE-71. Design record wording: `docs/penpot/dsn-07-sync.md` (conflict sheet,
repair from the local copy, audit log, disconnect leaves the data on the device).
