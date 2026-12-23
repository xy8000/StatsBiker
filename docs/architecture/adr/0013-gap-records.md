# ADR-0013 — Sample gaps are recorded with their cause and never interpolated

**Status:** accepted (implements BE-19; DEV-06, NFR-06, DATA-01, DATA-14, PLT-22) · **Recorded:** 2026-12-18

## Context

DEV-06 asks the app to detect a sample gap — **no data within twice the expected
period** — keep recording everything else, mark the gap with start, end and
cause, name exactly which samples were missed, state an OS-suspended stack
explicitly instead of showing stale values as live, and never fill a gap by
interpolation. NFR-06 fixes the definition (twice the expected period, every
gap stored with cause) and DATA-14 requires the full-resolution stream with
gap marks so an external service can score the ride. The ride record (BE-03)
and its SQLite store, the live read model's stale flags (BE-04, LIVE-06), the
DEV-05/DEV-07 device states and the reconnect ladder (BE-18) already exist.

## Decision

1. **The definition and the record are pure domain code.** `sb_domain::gap`
   owns the expected period (`EXPECTED_SAMPLE_PERIOD_MS` = 1 000 ms, the 1 Hz
   stream of DATA-14), the threshold (`GAP_AFTER_MS` = 2 × period = 2 000 ms,
   the same 2 s boundary at which LIVE-06 marks a source stale), the
   `GapCause` vocabulary, the `RideGap` record and the `GapTracker` state
   machine. No clock, no port: the use case passes the sample timestamps and
   the ride clock reading in.

2. **A gap is declared when the silence exceeds twice the expected period.**
   A source that delivered at `t` and delivers nothing until after `t +
   2·period` is in a gap from `t` on — a sample arriving *within* twice the
   period (at `t + 2·period` or earlier) closes nothing. The `RideGap` carries
   **`start`** (the last sample received before the silence), **`end`** (the
   first sample received after it, or the ride end for a gap still open at
   finish), the **cause** and the **expected period** it was declared against.
   The order is the ride-relative time from the ride clock, so a paused ride
   freezes it with the rest of the clock and cannot invent a gap.

3. **The missed samples are named, not invented.** `RideGap::missed_samples()`
   returns exactly the expected ticks `start + period`, `start + 2·period`, …
   strictly before `end` at the gap's own period; `missed_count()` is their
   number. A span that names no missed sample is not a gap: `RideGap::validate`
   refuses it, the store refuses it before writing and the tracker never
   returns it (a short OS suspension that misses no 1 Hz sample records
   nothing).

4. **Three causes, and a suspension outranks a link loss.** `no_sample` — the
   source was silent while its link was up (a delayed or dropped frame, a
   quiet sensor); `link_lost` — the device's link was lost and the reconnect
   ladder of DEV-07 is running (`SessionHost` tells the tracker when it arms
   the ladder for the lost control device; a gap already declared `no_sample`
   is upgraded); `os_suspended` — the OS suspended the app or the BLE stack
   (PLT-22). The shell's platform layer calls `SessionHost::note_os_suspended`
   / `note_os_resumed`; every source that has delivered is then in an
   `os_suspended` gap until a sample closes it, and `stack_suspended()` lets
   the UI layer state the suspended stack instead of showing stale values as
   live. Stale flags on the live read model (BE-04) stay the v0.1 way a
   value is shown as not live; no DTO field is added here.

5. **Sources gap independently.** Every `SourceId` (device + metric) has its
   own last sample, open gap and cause: a silent heart-rate strap gaps while
   the trainer's power keeps flowing with no gap of its own.

6. **The use case drives the tracker and the store keeps the marks.**
   `RideCore` holds the tracker: `tick` declares open gaps on the ride clock,
   `pump` observes every pumped sample and, when a sample closes a gap, stores
   the `RideGap` through the new `RideLogPort::append_gap` (one transaction per
   gap, insert-only). `SessionHost::finish` closes a gap still open at the
   ride end before finalising, and a second finalise adds no duplicate (the
   tracker is finished after `close_all`). The ride record (`RideRecord`) gains
   `gaps`; `SessionHost::gaps` / `WorkoutFlow::gaps` / `Shell::gaps` expose the
   list for the tests, the connection log (BE-20) and a later export.

7. **Migration 7 adds the `ride_gaps` table.** Typed STRICT columns (ride id,
   source device + metric, `start_ms`, `end_ms`, cause word,
   `expected_period_ms`), a CHECK that at least one expected tick falls before
   `end_ms`, the `ride_gaps_by_ride` index and the insert-only triggers of
   ADR-0004. `read_record` returns the gap list in stored order and the
   finalise content hash covers it. The header's `schema_version` stays 1: the
   gap list is additive and empty for every ride recorded before migration 7,
   and header rows are insert-only so an existing version could not be
   rewritten anyway.

8. **Never interpolated.** A gap is a mark *beside* the samples. No synthetic
   sample is inserted, no value is carried forward into the sample rows, and
   the sequence numbers of the real samples around a gap stay contiguous
   (DATA-01). The summary still carries no gap list (WKT-23) and the live DTO
   keeps its stale flags; FIT/TCX gap events stay the export card (DATA-05).

## Consequences

- The simulator's `Delay` and `Drop` faults exercise the whole path in CI with
  no radio: a 5 s delayed stream records `start`/`end`/`no_sample` with four
  named missed samples, a 2 s hole does not, and the gap list round-trips
  through a reopened SQLite database.
- With the sim's round-robin sample delivery each source is sampled every 2 s
  when two devices are connected; the strict threshold means a 2 s cadence is
  not a gap, so a two-device simulated ride records no spurious gaps.
- A single dropped 1 Hz tick (samples exactly 2 s apart) is within twice the
  expected period and records no gap; the source is stale from 2 s on
  (LIVE-06). From a sample 2 s + 1 ms apart on, the gap is recorded and names
  the ticks that did not arrive.
- Every device's link loss is reported as `link_lost` when a ladder drives it
  (DEV-07, amended for #325): the control link's loss and a sensor link that
  dropped (the sensor's own background reconnect runs). A silent sensor whose
  link is still up — it notifies nothing while `linked_devices()` keeps it —
  reads `no_sample`, which is the honest cause; its ladder re-subscribes it
  without calling that a link loss.
- `schema_version` 1 stays; a future reader must treat an absent `ride_gaps`
  row as "no gap recorded".
- The OS-suspension seam is the use-case and shell API
  (`SessionHost::note_os_suspended` / `note_os_resumed` /
  `stack_suspended`, forwarded by `Shell`); the v0.1 laptop shell has no
  platform event that reports a suspended radio yet, so nothing in the window
  lifecycle calls it until the platform layer that owns that event is wired
  (PLT-22).
