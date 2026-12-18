# ADR-0019 — The plan checksum: preview equals execution, recorded in the ride header

**Status:** accepted (implements BE-25; WKT-10, WKT-07, WKT-08; BE-03) · **Recorded:** 2026-12-18

## Context

WKT-10 makes what the pre-ride check shows **exactly** what executes: after
every pre-start adjustment the full profile and the duration/work estimates
re-render (UI-09), and the executed plan's checksum equals the previewed
plan's checksum. The check and Start both run in `sb-app`, and `GO` already
moves the selected `Plan` object into the running ride — the plan is never
re-parsed from the template. What was missing was a value that names the
adjusted plan, travels to the UI with the preview and is written into the
ride record (BE-03), so a divergence between "what was shown" and "what runs"
is caught structurally instead of by inspection.

The open points were: what the checksum covers and how it is computed (the
domain crate may depend on nothing but `thiserror`), where the Start-time
comparison lives so it stays a bug guard and not a user-facing error path,
and how the immutable ride header carries the value behind the insert-only
SQLite tables.

## Decision

1. **A deterministic domain digest over the adjusted plan.**
   `sb_domain::PlanChecksum` is an FNV-1a 64-bit digest (`fnv1a64:` + 16
   lower-case hex digits, the same textual convention as the ride record's
   content hash) over a canonical, fixed-width byte encoding of the plan:
   the domain tag `sb-plan-v1\0`, the workout id, the repeat count, the block
   count and then, in block order, every block's index, kind, duration,
   target (power or ramp; each endpoint absolute watts or `% FTP`) and
   optional cadence. Integers are little-endian and every variant has a tag
   byte, so no two different plans share an encoding. Labels and the display
   name are not hashed — they never change what executes. The FTP scale is
   absent by construction: WKT-19 keeps the plan, its percentages and its
   checksum unchanged while the ride's scale steps (NFR-59). Because it is a
   dependency-free pure function on `Plan`, `sb-domain` still depends only on
   `thiserror`.

2. **The preview carries it; the flow keeps the previewed value.**
   `PlanDto.checksum` (`PreRideDto.plan.checksum`, and the session-state plan
   DTO) is filled from `plan.checksum()` in `sb-ipc::plan_dto`. In `sb-app`,
   `SelectedWorkout` remembers the checksum the preview was built with;
   `choose` and `set_repeats` set it, `pre_ride()` derives the same value
   from the selected plan. `go_with_mode` recomputes the checksum of the
   plan object it is about to execute and compares it with that recorded
   preview value before any port is touched. A difference is
   `DomainError::PlanChecksumMismatch { expected, got }` — a bug guard, never
   an athlete-facing message — and the selection is kept so a retry remains
   possible. The executed plan object stays the previewed one: `GO` moves the
   selected `Plan` into `RunningWorkout`, never rebuilding it from the
   template.

3. **The ride header records it (BE-03, migration 11).**
   `RideHeader.plan_checksum: Option<PlanChecksum>` is written at Start by
   `go_with_mode` (`with_plan_checksum`, from the same value the guard
   checked) and stored in the new nullable `ride_headers.plan_checksum` TEXT
   column. The migration's CHECK accepts `NULL` or `fnv1a64:` followed by 16
   characters; a malformed stored value is a loud `PortError::Store` on read.
   The column is nullable because a free ride has no plan (WKT-26) and
   records written before migration 11 keep `NULL` rather than an invented
   value; `RideHeader::validate_snapshot` requires a checksum on every newly
   written planned header and refuses one on a free ride. The insert-only
   triggers of ADR-0004 are unchanged, and the record content hash covers the
   new header field so the checksum is part of the record's own identity.

## Consequences

* A stale or mutated plan cannot start unnoticed: the check is in the
  clock-free use case, before the first setpoint write or header row.
* `PreRideDto.plan.checksum` is an opaque string for the UI; no screen
  renders it, and it changes only when the adjusted plan changes (a repeat
  step), never when the FTP or the start scale changes.
* The store's schema version moves to 11; the schema test and the migrated
  ride record pin the new column and the version.
* BE-24 (order 49) also introduces a numbered migration (planned entries) on
  its own branch. Whichever of the two merges second renumbers its migration
  and its `MIGRATIONS` entry (BE-25's file is
  `0011_ride_header_plan_checksum.sql` on top of migration 10).
