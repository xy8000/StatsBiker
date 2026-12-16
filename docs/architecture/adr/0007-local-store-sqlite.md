# ADR-0007 — SQLite is the local store

**Status:** accepted (operator; Q20, §15) · **Recorded:** 2026-12-16

## Context

PLT-17 requires athlete values — FTP and zones, the start scale, settings, modes,
templates and rides — in a local store that is readable and writable with no other
device present and survives restart, app update, schema migration and 30 days without
a peer. §15 carried the local store as the last open stack decision (an embedded
database, a file-based log or the platform store). `sb-adapter-store` met DATA-01 and
NFR-02 with an append-only `.jsonl` file per ride behind `RideLogPort` (ADR-0004), and
v0.1 adds the values that file log does not hold: athlete settings (BE-01), planned
entries (BE-24) and a ride header with interventions (BE-03).

Operator answer, 2026-12-16 (Q20): *"SQLite is fine but it must be a database, not
JSON documents."*

## Decision

1. The local store is **one SQLite database** per client, owned by the core and
   reached only through the ports — `RideLogPort`, the settings port, the library
   source, the planned-entry port. `sb-adapter-store` is the only crate that gains
   `rusqlite`; nothing above it names SQLite (§15, PLT-18).
2. The schema is **versioned and migrated**: numbered migrations applied in order,
   each in a transaction at open, tracked with `PRAGMA user_version`. v0.1 ships its
   first migrations (athlete settings, ride log, planned entries); PLT-09's full
   migration surface stays v0.4.
3. **Storage is relational, not JSON documents**: typed tables and columns; no JSON
   blob is the storage format for a setting or for a ride (Q20). A JSON dump is a
   query and an export (DATA-12), never the store.
4. ADR-0004 stands inside the database. The ride log is insert-only tables (header,
   interventions, samples, gaps): one `RideLogPort::append` is one SQLite transaction
   that returns after commit (`synchronous = FULL`), with no UPDATE and no DELETE on
   recorded rows; a finalise is an idempotent transaction (DATA-02); crash recovery is
   SQLite's rollback of the uncommitted transaction at the next open (NFR-02, NFR-24).
5. **Template files stay ordinary files** in the configured folder (WKT-01, WKT-02):
   the folder is the library, not a store table.
6. The content hash of DATA-07 / PLT-03 is computed over the ride's stored record
   values rather than over a file's bytes.

## Consequences

* `scripts/arch-rules.py` TABLE gains `rusqlite` in `sb-adapter-store`'s `external`
  set, and the crate table in `README.md` changes in the same commit (Q14 = b). That
  is the BE-01 card's commit, not this record's.
* The ride record moves from one `.jsonl` per ride to the database tables (BE-03);
  the `.jsonl` adapter and its tests are replaced while `RideLogPort` stays as it is.
* Backup and restore (DATA-10) copy one database file; ride IDs survive unchanged.
* `sb-domain` and `sb-app` are untouched: no serde, no SQL, no file path above the
  adapter.

## References

PLT-17, DATA-01, DATA-02, DATA-07, DATA-11, DATA-12, NFR-02, NFR-24, NFR-32; §15;
ADR-0004, ADR-0005.
