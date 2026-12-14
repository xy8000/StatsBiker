# ADR-0004 — The append-only native log is the canonical ride

**Status:** accepted (operator; DATA-11) · **Recorded:** 2026-12-13

## Context

DATA-01 requires every sample at the device's own rate, committed at least once per second, with a restart recovering to the last committed sample. DATA-11 makes the **native append-only log the canonical record** and every other format an export — FIT is an export only, no stored ride is ever read from an export, and no schema, query or backup step depends on FIT. DATA-12 adds that every stored record must stay serialisable into a documented format, and DATA-06 keeps raw samples separate from derived metrics.

## Decision

1. The write path is append-only, in sequence, in non-decreasing time. `sb-domain::RideLog` has no update and no delete; a correction is a new record.
2. The unit of work is one `RideLogPort::append` call = one durable transaction, returning only after `sync_data`. `RideSession::pump` builds one batch per tick, so "at most one second lost" is structural (NFR-02).
3. The on-disk format is **adapter-local**. `serde` derives live in `sb-adapter-store` and nowhere above it; `sb-domain` and `sb-ports` are forbidden the word (rules R3/R5). A stored record can therefore be re-encoded, versioned and exported without touching the model — which is exactly what DATA-12 asks for.
4. Exports (`sb-adapter-export`) are pure functions of committed samples. Nothing reads an export back; a FIT round-trip is never the source of a stored ride.
5. Finalising is idempotent and terminal: a second call returns the same summary, and the log refuses further appends (DATA-02).

## Consequences

* The store engine stays the open stack decision (§15). A file log meets DATA-01 and NFR-02 today; SQLite later changes `sb-adapter-store` and no other crate, because `RideLogPort` is the seam.
* Duplicate detection (DATA-07) and the parity contract (PLT-03) need a content hash; the file adapter computes a stable one over the stored bytes, so the hash is a property of the record rather than of a database row id.
* Because derived metrics are separate (DATA-06), the summary can be recomputed from the raw log after a formula change, and a zone change cannot rewrite history (ANA-10, DATA-13).
* **The local store is the only copy a device has and it has no server to appeal to.** The record store behind `LocalStorePort` (athlete values, settings, templates, planned workouts, trust list, sync queue) holds the complete replica of PLT-06 / CLU-20; replication between paired devices (CLU-21) compares records, never a server copy, and a tie is resolved by the hybrid-logical-clock ordering with the device-ID tie-break. Retention (DATA-09) is a whole-ride purge on `LocalStorePort`, never an edit or delete of the append-only log.
* Backup and restore (DATA-10) and schema migration (PLT-09) are store-administration calls on `LocalStorePort`, with the schema-version refusal at restore.

## References

DATA-01, DATA-02, DATA-06, DATA-07, DATA-09, DATA-10, DATA-11, DATA-12, DATA-13, ANA-10, NFR-02, NFR-24; PLT-06, PLT-09, PLT-17, CLU-20, CLU-21; `README.md` §2.3, §2.6.
