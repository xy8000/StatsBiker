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
     list. The stored record holds **no plan and no template id**, so the
     resumed planned ride records without re-executing its intervals: no target
     is written, nothing is re-planned, `pause` / `resume` still freeze the
     clock and run the lead-in with nothing to step down. A free ride re-arms
     its SIM session with one `release`, exactly like its first start. The
     shell's `resume_unfinished_ride(ride_id)` / Tauri command of the same name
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

5. **The UI keeps its screen contracts.** `HomeDto.unfinishedRideId` was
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
- **Known limit — a resumed planned ride has no plan.** The ride record stores
  the header, samples, interventions, gaps and connection log, not the executed
  plan (or the template id), and the summary likewise takes the plan from the
  shell. `Resume` therefore continues the ride's recording on the same ride id
  without interval targets: the workout screen shows the ride, the elapsed time
  and the live readings, but no target or interval queue. Persisting the plan
  in the record is a follow-up (see the card's PR), not something a store card
  may invent. A follow-up card covers persisting the executed plan.
- Pre-migration rides count as finalised; a ride a pre-BE-27 build left
  unfinished is not offered. The migration records this explicitly.

## References

DATA-01, DATA-02, NFR-02, PLT-15 §8.6, WKT-22, WKT-26; ADR-0004, ADR-0007,
ADR-0013, ADR-0016; BE-03, BE-05, BE-19, BE-22, BE-27.
