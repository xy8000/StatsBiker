# ADR-0004 — The append-only native log is the canonical ride

**Status:** accepted (operator; DATA-11) · **Recorded:** 2026-12-13 · **Amended:**
2026-12-19 (Q30 = a, BE-42) — *immutable while it exists; deletion only through
the explicit confirmed path*

## Context

DATA-01 requires every sample at the device's own rate, committed at least once per second, with a restart recovering to the last committed sample. DATA-11 makes the **native append-only log the canonical record** and every other format an export — FIT is an export only, no stored ride is ever read from an export, and no schema, query or backup step depends on FIT. DATA-12 adds that every stored record must stay serialisable into a documented format, and DATA-06 keeps raw samples separate from derived metrics.

## Decision

1. The write path is append-only, in sequence, in non-decreasing time. `sb-domain::RideLog` has no update and no delete; a correction is a new record.
2. The unit of work is one `RideLogPort::append` call = one durable transaction, returning only after `sync_data`. `RideSession::pump` builds one batch per tick, so "at most one second lost" is structural (NFR-02).
3. The on-disk format is **adapter-local**. `serde` derives live in `sb-adapter-store` and nowhere above it; `sb-domain` and `sb-ports` are forbidden the word (rules R3/R5). A stored record can therefore be re-encoded, versioned and exported without touching the model — which is exactly what DATA-12 asks for.
4. Exports (`sb-adapter-export`) are pure functions of committed samples. Nothing reads an export back; a FIT round-trip is never the source of a stored ride.
5. Finalising is idempotent and terminal: a second call returns the same summary, and the log refuses further appends (DATA-02).
6. **Amendment (2026-12-19, Q30 = a, DATA-09, BE-42): immutable while it exists; deletion only through the explicit confirmed path.** A stored ride is still never updated, and it is never deleted automatically (NFR-15). The one path that removes a ride is `RetentionPort::delete_ride(ride, confirmed: true, reason, deleted_at_ms)`: in **one** transaction it writes the insert-only `ride_deletions` tombstone row (ride id, deletion instant, reason `athlete` / `retention`, content hash over the stored record values) and deletes the ride's rows across every ride table — header, devices, roles, interventions, samples, gaps, connection log, finalisation index, executed plan and blocks, HR-zone times and every merge row naming the ride on either side. The schema triggers enforce the rule: an `UPDATE` aborts on every ride table and on the tombstone, a `DELETE` aborts unless a `ride_deletions` tombstone already names the ride (so only the confirmed path can perform it), a tombstone is never updated or removed, and a deleted ride id is never opened again. A failure halfway rolls the tombstone back with the rows. History, the ride detail, the export path, duplicate detection and the retention preview exclude tombstoned rides, and the disk space is actually reclaimed (the rows are gone, not hidden). **Amended 2026-12-29 (SYNC-18, operator decision):** a ride that was **never finalised** may be discarded through `RideLogPort::discard_ride` — one transaction removes every row it wrote and writes **no** tombstone (the short-ride `Discard`: the ride never existed). Migration 37 conditions the ride tables' `no_delete` triggers on the ride carrying a `ride_finalisations` row, so the tombstone requirement stays untouched for a finalised ride.

## Consequences

* The store engine **was** the open stack decision (§15). A file log met DATA-01 and NFR-02; **settled 2026-12-16:** the engine is SQLite — a database, not JSON documents (Q20, ADR-0007). The append-only rule above stays: the ride log becomes insert-only tables in that database, one transaction per `append`, and the hash of DATA-07/PLT-03 is computed over the stored record values instead of a file's bytes.
* Duplicate detection (DATA-07) and the parity contract (PLT-03) need a content hash; the file adapter computes a stable one over the stored bytes, so the hash is a property of the record rather than of a database row id. (With the SQLite store of ADR-0007 the same hash is computed over the stored record values.)
* Because derived metrics are separate (DATA-06), the summary can be recomputed from the raw log after a formula change, and a zone change cannot rewrite history (ANA-10, DATA-13).
* **Deletion leaves a tombstone, never a silent gap (amendment).** The v0.5 sync/cluster work reads the tombstone and knows that a ride existed and was deleted, when and why — without the rows it described. The insert-only ride tables keep their guarantee for every write; the only `DELETE` in the system is the confirmed path's, and the schema refuses every other one.

## References

DATA-01, DATA-02, DATA-06, DATA-07, DATA-09, DATA-11, DATA-12, DATA-13, NFR-02, NFR-15, Q29 = a, Q30 = a; `README.md` §2.3.
