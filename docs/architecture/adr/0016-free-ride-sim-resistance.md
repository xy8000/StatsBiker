# ADR-0016 — A free ride is a header flag, a SIM session with no target and a manual resistance through the port

**Status:** accepted (implements BE-22; WKT-26, LIVE-11, WKT-23, DATA-01, DATA-02) · **Recorded:** 2026-12-18

## Context

WKT-26 makes the free ride a session **with no plan**, started from the Home
entry, running in **SIM mode with manual resistance and no target**: recording
works exactly as in a workout (same append, same finalise), there are no zones
and no zone bar, no plan and no laps, elapsed time and the SIM resistance are
shown as stats, the gauge is greyed out, no graph is drawn during the ride,
and switching into a workout afterwards starts a **new ride** rather than
appending. The summary of a free ride carries **no zone distribution and no
interval table**. RC-02 already put `freeRide` and `resistanceLevel` on the
live readout and UI-13 built the free-ride screen variant; BE-22 delivers the
session, the resistance command and the summary facts behind them.

The open questions were: how the stored record carries the free-ride fact (the
executed plan is not stored, and the summary must recompute from the record
alone), how the manual resistance reaches the trainer, and how the free ride
interacts with the workout mode memory of WKT-17.

## Decision

1. **The free-ride fact is an immutable header flag (migration 9).**
   `RideHeader.free_ride` is written once at start as `ride_headers.free_ride`
   (`INTEGER NOT NULL DEFAULT 0 CHECK (free_ride IN (0, 1))`) — insert-only like
   every ride table. A summary recomputed from the stored record (BE-05, and
   later BE-27 recovery) reads the flag: `free_ride = true` means **empty
   `zones`, `null` `sweetSpot`, empty `intervals`**, whatever `plan` the caller
   passes. A free ride still carries its stats, graph and devices. The header
   also records `start_mode = sim` with source `override` (the free ride chose
   SIM; it is not a workout start), and `RideSummary.free_ride` /
   `SummaryDto.freeRide` carry the fact to the UI.

2. **Starting a free ride is its own use case, not a `go`.** `SessionHost::
   start_free_ride` opens a ride in SIM with **no plan and no target**: one
   `release()` through `TrainerPort` (`RideCore::start_free_sim`) makes the
   trainer follow simulation; the setpoint machine stays `idle`, so
   `target_w` is `None` forever and **no `set_target` is ever written** — not at
   start, not on ticks, not on pause/resume, which freeze/restore the clock with
   no write exactly as SIM does for a planned ride. Recording, gaps, the
   connection log and `finish` are shared with the workout path.

3. **The manual resistance is a domain value and a port method.**
   `ResistancePercent` (0…=100 %, `RESISTANCE_DEFAULT_PERCENT = 0`) is the
   domain type; `TrainerPort::set_resistance(&mut self, percent)` is port
   method 9. The adapters map it onto their own control: `sb-adapter-ble`
   writes FTMS Set Target Resistance Level (`0x04`, tenths of a percent, e.g.
   42 % = `[0x04, 0xA4, 0x01]`), `sb-adapter-sim` records the accepted writes,
   the test double and `NoRadio`/`NoTrainer` refuse for a read-only trainer with
   the labelled reason and for a trainer without the resistance target with
   `TargetResistance`'s reason. At free-ride start the host writes the neutral
   baseline (0 %) through the same path when the trainer accepts resistance
   writes; a trainer without the capability records the free ride with
   `resistanceLevel: null`. `SessionHost::set_resistance` is only accepted on a
   running free ride (`NotAFreeRide` on a planned ride), validates the bounds
   (`DomainError::ResistanceOutOfRange`), writes through the port and updates
   `live.resistanceLevel`; a refused port write leaves the value in force
   unchanged. No new intervention kind and no setpoint attempt are recorded
   (the resistance is not a target), so the schema grows only by the header
   flag.

4. **The free-ride live readout is the RC-02 free shape.** `freeRide: true`,
   `resistanceLevel` = the accepted percent, `targetZone`/`toleranceW` `null`,
   `overview` empty, `graph.samples` empty (WKT-26: no graph during the ride),
   `blockRemainingMs`/`workoutRemainingMs`/`progressPermille` 0, and
   `intervalAvg` = the whole ride's mean (the ride starts at time 0 and has no
   intervals). The snapshot carries `workoutId`/`name`/`description`/`plan`/
   `repeat` `null`, `blockIndex` `null`, `blockCount` 0, `targetW`/
   `writtenTargetW` `null`, `enforcing` false, `controlMode` `sim` and no
   scale step (`canScaleUp`/`canScaleDown` false).

5. **A free ride has no plan to act on.** Switching to ERG, stepping the scale
   and `Next` are refused (`FreeRideHasNoPlan` / `NoNextBlock`); a second free
   ride while one runs is a wrong-state refusal; `choose` is refused while the
   free ride runs. A workout started after the free ride was finalised mints a
   **new ride id** (`ride-{epoch_ms}`) and a new header with `free_ride = false`.
   The WKT-17 mode memory is what a **workout** started in: a free ride neither
   reads nor writes `settings.control_mode` (ADR-0015 holds unchanged).

6. **The shell and the UI wire the Home entry end to end.** `start_free_ride`
   and `set_resistance` are Tauri commands and service methods next to `go`;
   `home_state.can_free_ride` is true whenever no ride runs. The web shell calls
   `start_free_ride` from the Home free-ride action (never a bare route change)
   and seeds the 04 Workout screen with the returned snapshot; the fixture
   transport gains a `free` set (`?route=workout&fixture=free`). The 05 Summary
   screen hides the zone distribution and the interval table when `freeRide` is
   true (BE-22's summary contract: no zone distribution, no interval table).

## Consequences

- No new intervention kind, no setpoint touched: a free ride's record is a
  normal ride record with one extra header column and a normal sample stream.
- `sb-app`'s `RunningWorkout` carries an optional plan; the executor, signal
  tracker and notice phase are inert when the plan is absent, so no parallel
  free-ride code path can drift from the workout path.
- The 05 Summary screen no longer draws an empty zone block for a free ride —
  a small UI change that belongs to the summary contract BE-22 fixes.
- The 04 Workout screen keeps its ERG↔SIM switch visible on a free ride
  (UI-13 test); tapping ERG is refused by the core with `FreeRideHasNoPlan` and
  surfaces the shell's error state. A later UI card can dim the ERG segment on
  a free ride.

## Amendment — 2026-12-23: SIM has ten gears `0..=9`, and the learned watts per gear pick the ERG → SIM gear

The operator decision of 2026-12-23 replaces the percent resistance model of
decision 3 and every later sentence that assumed it; the free-ride facts of
decisions 1, 2, 4, 5 and 6 stand.

1. **Gear levels are the domain type (WKT-26).** `ResistancePercent`,
   `RESISTANCE_*` and `DomainError::ResistanceOutOfRange` are replaced by
   `GearLevel(u8)` (`GEAR_MIN = 0`, `GEAR_MAX = 9`, `GEAR_DEFAULT = 0`,
   `GEAR_SWITCH_FALLBACK = 2`; `GearLevel::new` refuses above 9 with
   `DomainError::GearOutOfRange`). Gear 0 is no resistance; the free ride still
   opens in SIM on the neutral baseline 0. The shared `−`/`+` stepper of the
   free ride shows `RESISTANCE n / 9` with step 1 and no bounds line; a value
   outside `0..=9` is refused by the core before the port.
2. **Port and adapter.** `TrainerPort::set_resistance` becomes
   `TrainerPort::set_gear(GearLevel)` (port method count unchanged). The BLE
   adapter writes FTMS `Target Resistance Level` (`0x04`) as the spec-conform
   **one UINT8** in 0.1 units (`[0x04, level]`, FTMS 1.0.1 §4.16.2.5), mapping
   gear 0 to the minimum and gear 9 to the maximum of the trainer's
   `Supported Resistance Level Range` (`0x2AD6`, read at connect when present;
   spec range `0..=255` otherwise), clamped to the uint8 parameter. The old
   `[0x04, lo, hi]` UINT16 percent encoding is gone; the `0x11` simulation
   parameters are not implemented and no longer promised in §8.8.
3. **ERG → SIM selects the gear (WKT-18, §8.8).** The switch releases ERG,
   then writes the selected gear when the trainer accepts gear writes (it
   additionally needs the resistance target capability, DEV-08). **Amended
   2026-12-24 (#346):** this holds on **both** ride kinds — a planned ride in
   SIM selects the gear against the plan's **momentary target** at the switch
   (falling back to the effective FTP when the ride carries no plan), writes it
   like the free ride, and carries the gear stepper in the band/footer slot
   the ScaleStepper holds in ERG; the earlier "a planned ride keeps
   release-only control" limit is withdrawn. A planned ride started in SIM
   selects its start gear against the first block's target, the notice `Sim`
   slot does the same, and a ride resumed in SIM shows the baseline gear 0
   with no write. The selection is a pure domain
   rule, `GearWattModel::gear_for_watt`: (a) the SIM gear last chosen by the
   athlete — or by this rule — is remembered for the ride across SIM → ERG →
   SIM and written again; the opening baseline 0 is **not** a choice; (b) with
   no remembered gear, the learned gear with the greatest wattage `≤` the
   current ERG target wins (tie → lower gear; all learned values above → gear
   0; the switch never raises the wattage); (c) with no learned values at all
   the answer is gear 2 (`GEAR_SWITCH_FALLBACK`).
4. **Per-trainer learning in the settings store.** The core learns the power
   of the settled SIM gear during a free ride in SIM only — after the 15 s
   settling window (`GEAR_WATT_SETTLE_MS`), from the resolved power source,
   with cadence > 0 and fresh power — merges each ride's mean with
   `round(0.8·old + 0.2·ride_mean)` and hands the updated model to the shell,
   which writes it transactionally through the new `TrainerGearWattsPort`
   (`sb-ports`; SQLite table `trainer_gear_watts` from migration 26, one row
   per `(device_id, gear)`, corrupt rows a loud `PortError::Store`,
   `forget_device` drops the device's rows, the full-store export carries the
   table). The live readout publishes `gearLevel: 0..=9` in SIM and `null` in
   ERG (renamed from `resistanceLevel`); `device_readings` reports the gear as
   the SIM target value.
