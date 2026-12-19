# ADR-0021 — An unfinished ride is recovered on restart, offered as Resume / Start fresh, never doubled

**Status:** accepted (implements BE-27; DATA-01, DATA-02, NFR-02, PLT-15 §8.6) · **Recorded:** 2026-12-18

## Context

DATA-01's tail asks for restart recovery: after a crash, a kill or a power cut
an unfinished ride is recovered to its last committed sample (SQLite rolls the
uncommitted transaction back), the gap between the last sample and the restart
is recorded with cause, the summary is recomputed from the raw log, **no second
ride is created**, and the recovered ride is offered on Home (`Resume` /
`Start fresh`). §8.6 makes that offer part of the cold-start picture. DATA-02
keeps finalising exactly once, and NFR-02 budgets at most one second of ride
data lost.

The pieces already on `main`: the SQLite store rolls an interrupted writer back
to the last committed batch (BE-03), `RideLogPort::last_committed` exists for
recovery, the gap record with start/end/cause is stored beside the samples
(BE-19, ADR-0013) and the summary is recomputed from the raw record (BE-05).
What was missing: nothing in the database said whether a stored ride had been
**finished** (finalise was computed on demand), there was no gap cause for "the
app was not running", nothing offered or continued an unfinished ride, and the
ride clock restarted at zero for any new process.

## Decision

1. **A finalisation is a durable, insert-only marker.** Migration 13 adds
   `ride_finalisations (ride_id PRIMARY KEY → ride_headers, last_seq)` with the
   no-update/no-delete triggers of ADR-0004. `RideLogPort::finalise` inserts
   the row in its own transaction on the first call and keeps it on every later
   call — so a second finalise returns the same `Finalised` (DATA-02) and a
   finalised ride cannot return to the unfinished set. The migration's backfill
   marks every ride stored before it as finalised: previous builds never wrote
   the marker, so an older finished ride cannot be told from a crashed one, and
   a spurious `Resume` banner for old rides would be worse than not recovering
   what no older build could have recovered.
   `RideLogPort::unfinished_ride` is the newest header without a row there
   (ordered by `started_at_ms`, then id).

2. **The crash cause is `app_restart`.** A crash, a kill or a power cut is
   none of `no_sample`, `link_lost` or `os_suspended` — the app was not
   running. Migration 13 rebuilds `ride_gaps` the way migration 5 rebuilt
   `ride_interventions` (rows, id, index and triggers preserved) to widen the
   cause CHECK. `sb_domain::GapCause::AppRestart` is the fourth vocabulary word
   and ADR-0013's rule that a gap names at least one missed sample still holds.

3. **Recovery is a pure derivation plus one gap write.** `sb_domain::restart_gaps`
   derives, from the stored samples and the existing gap marks, one `app_restart`
   gap **per source**: from that source's last committed sample to `restart_at`,
   the ride-relative time the app came back — wall clock since the header start
   (`clock.epoch_millis() − header.started_at_epoch_ms`), never earlier than the
   last committed sample. A silence that missed no expected tick (the restart
   within twice the period) yields no gap; a silence already on record as an
   `app_restart` gap from the same last sample yields nothing, so opening the
   same unfinished ride twice writes no second gap. No synthetic sample is
   appended and no stored row is rewritten. `sb_app::recover_unfinished_ride`
   runs that derivation at app start and appends the gaps through
   `RideLogPort::append_gap`; the shell calls it once in `Shell::from_runtime`,
   after the remembered devices reconnected and before the first frame.

4. **`SessionHost` owns the offer and the two resolutions.**
   `SessionHost::recover` keeps the `RecoveredRide` (ride id, restart time, last
   seq, the header's free-ride flag) and `home_state.unfinishedRideId` reports
   it; `canFreeRide` is false while it waits, because a new ride would be
   refused anyway. While the ride waits, `go` and `start_free_ride` refuse with
   `AppError::UnfinishedRide` — **no second ride is ever opened beside it**.
   * `resume_unfinished_ride` (`Resume`) continues the **same ride id**: the
     recovered samples rebuild the ride log (`RideLog::restore`, sequence and
     non-decreasing time validated), `RideCore::continue_after` starts the ride
     clock at the restart time (a `time_base` added to the monotonic origin,
     not a second clock), and the gaps already on record are the ride's gap
     list. A planned ride whose record carries its executed plan (decision 5)
     also has its plan executor rebuilt at the restart time: the running block,
     the ride time it began, the target in force and the remaining interval and
     block times follow from the stored plan, the recovered samples and the
     interventions, and the ERG setpoint is written at resume as the live path
     writes it at a boundary. A record stored before the plan was persisted
     (or a free ride) has no plan to restore: that continuation records on
     without re-executing intervals, `pause` / `resume` still freeze the clock
     and run the lead-in, and nothing is re-planned. A free ride re-arms its
     SIM session with one `release`, exactly like its first start. The shell's
     `resume_unfinished_ride(ride_id)` / Tauri command of the same name
     validates the id against the offer, publishes the running snapshot and
     starts the 1 Hz tick thread like `go`.
   * `start_fresh` (`Start fresh`) finalises the recovered ride **before** the
     next ride can be minted: when the record carries no `EndedBy` mark it
     appends one `EndedBy(athlete)` at the restart moment (so the restart gap
     lies inside the ride and the summary's duration ends where the app came
     back), then `finalise` writes the marker once. The shell's `start_fresh`
     answers with the summary recomputed from the raw record (DATA-06). A
     second call is `AppError::NoUnfinishedRide`; a repeat `finalise` at the
     store returns the same `Finalised`.
   The Shell rebuilds its host after a settings write or a finish; the offer
   survives the rebuild (`SessionHost::with_unfinished_ride`).

5. **The executed plan travels in the ride record.** Migration 14 adds the
   insert-only tables `ride_plans` (`ride_id` PRIMARY KEY → `ride_headers`,
   `workout_id`, `plan_name`, `repeat_count`, `total_duration_s`) and
   `ride_plan_blocks` (`ride_id`, `block_index`, `label`, `kind`, `duration_s`,
   target endpoints as typed columns, `cadence_rpm`), with the no-update and
   no-delete triggers of ADR-0004. One row set holds the plan object the
   preview showed and the session executed, with the `PlanChecksum` that
   migration 12's `ride_headers.plan_checksum` already names.
   `RideLogPort::open_planned_ride` writes the header and the plan in **one
   transaction** (`GO` uses it; a free ride keeps `open_ride` and stores no
   plan, WKT-26); a plan whose checksum does not match the header is refused
   before any row is written, and `read_record` reads the plan back only with
   a matching checksum. A ride stored before migration 14 has no plan row and
   reads `plan: None` as before.

   `sb_domain::resume_execution` derives the executor's state at the restart
   from that plan and the interventions up to `restart_at`: natural block
   boundaries advance on the ride clock without replaying the crossed
   boundaries, a `NextBlock` row moves to its destination block and starts it
   at the intervention time, a `ScaleStep` restores the ride's step count `d`,
   a `ModeSwitch` restores the mode in force, and an `EndedBy` mark stops
   execution at its own ride time (the displayed target and remaining time
   stay there and no setpoint is written). `resume_unfinished_ride` resolves
   the target of the restored block against the restored scale, writes it
   once in ERG at resume (never in SIM, never on a read-only trainer, never
   after `EndedBy`) and records it as the last executed/written target so the
   next tick does not write it twice. `RideRecord.plan` also feeds the
   finished summary, so `Start fresh` on a recovered ride still has its plan.

6. **The UI keeps its screen contracts.** `HomeDto.unfinishedRideId` was
   already in the contract and UI-07 already renders `Resume` / `Start fresh`.
   The two new Tauri commands (`resume_unfinished_ride { rideId }`,
   `start_fresh`) are registered in `generate_handler!`, wrapped in
   `ui/src/ipc.ts` and wired in `app.ts`: `Resume` calls the command and enters
   the workout route with its snapshot, `Start fresh` calls the command and
   then opens the chooser. The pause-`resume` action of the ride screen carries
   no `rideId` and is never intercepted. No DTO field changes.

## Consequences

- Restart after a crash offers the ride on Home with the silence marked as
  `app_restart`; the recovered ride finalises once and can never be offered
  again; `Start fresh` finalises before a new id is minted; two starts over the
  same data dir write no duplicate gap and no duplicate ride.
- `Resume` of a crashed planned ride continues its intervals: the stored plan
  restores the workout id, name, interval queue, running block, target and
  remaining block/workout time, the interventions (`Next`, `ScaleStep`,
  `ModeSwitch`, `EndedBy`) are honoured, and the first ERG setpoint write
  matches where the plan stands at the restart. A free ride resumes with no
  plan as before, and a ride stored before migration 14 (no plan row) resumes
  as BE-27 shipped it: recording only, no target write.
- Pre-migration rides count as finalised; a ride a pre-BE-27 build left
  unfinished is not offered. The migration records this explicitly.

## Amendment — BE-32 (migration 15)

BE-32 finishes the record shape and supersedes the "every pre-migration ride
counts as finalised" backfill: migration 15 rebuilds `ride_finalisations` into
the finalisation index (`ended_at_ms`, `duration_ms`, `work_kj`, `avg_power_w`,
`finalised_seq`, `content_hash`, `finalised_at_ms`, indexed by the finalisation
time) and fills it in the same transaction with `summarize_ride` for exactly
the stored rides that carry an `ended_by` intervention; a stored ride without
one is unfinished and stays offered for `Resume`. `finalise` writes the row
once and returns the stored row on every repeat call. `ride_plans` gains its
own `plan_checksum` and `workout_name` (renamed from `plan_name`),
`ride_plan_blocks` numbers its blocks `ordinal` (renamed from `block_index`,
BE-29's snapshot ordinal) and keeps its typed target endpoints; all three
tables stay insert-only.

## References

DATA-01, DATA-02, NFR-02, PLT-15 §8.6, WKT-10, WKT-22, WKT-26; ADR-0004,
ADR-0007, ADR-0013, ADR-0016, ADR-0019; BE-03, BE-05, BE-19, BE-22, BE-25,
BE-27.
