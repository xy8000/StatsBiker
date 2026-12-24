# ADR-0015 — Mode memory is written at Start; the mid-ride switch is a per-ride event

**Status:** accepted (implements BE-21; WKT-17, WKT-18, DEV-08, NFR-58) · **Recorded:** 2026-12-18

## Context

WKT-17 makes the remembered control mode exactly one of ERG or SIM — **what the
workout started in** — written when the workout starts, never at its end: a
failure, a fallback to Sim, a mid-workout switch (WKT-18) or a change of the
ride's FTP scale does not change it. WKT-18 / DEV-08 make the switch available
at any point of the ride in both directions, with the clock and the record
untouched (NFR-58), recorded as an intervention with timestamp and block
index. §8.8 fixes the mechanics: ERG → SIM sends one release and stops
enforcing; SIM → ERG takes the plan's target at that moment against the
effective FTP and holds it, through the ordinary §9.4 retry policy when the
write is not taken — the switch itself is never retried as a mode change; a
trainer without simulation control refuses SIM with the reason and stays in
ERG, while a record-only ride (no device or a read-only trainer) enters ERG as
a mode change with its target visible and nothing written (amended 2026-12-24,
WKT-18, §8.8).

The BE-06 follow-up delivered the command surface (`set_control_mode`,
`ControlMode` on the DTO, `RideCore` mode handling, the shell's capability
check). What was still open: writing and carrying the mode memory through
settings, the ramp-position target on SIM → ERG, the refusal retry path and the
full NFR-58 matrix.

## Decision

1. **The memory is the settings row, written once at Start.** The typed
   `settings.control_mode` column (BE-01) holds the memory; there is no new
   migration and no second record. `Shell::go` (the tap that starts the ride)
   writes the ride's start mode through `Settings::set_control_mode`
   immediately after the header is written and before `ride_active` is set —
   durable before the first 1 Hz tick and never touched by a switch, a
   fallback or `finish_ride`. A refused GO (unknown word, refused first
   write) writes nothing; the pre-start view shows `settings.control_mode` and
   the override is the `control_mode` argument of `go` (`None` or equal to the
   carried mode → source `carried`; a different mode → source `override`).

2. **The ride header keeps the start mode immutably.** `SessionHost` stores
   `(start_mode, start_mode_source)` on the running workout and exposes
   `start_mode()`. `RideHeader::at_start` records both once; no switch touches
   them. A rebuild of the host for the next ride reads the memory back from the
   persisted settings.

3. **SIM → ERG resolves the momentary plan target, not the block start.** The
   host computes the block's target at the frozen/current ride time with the
   same `momentary_target` resolution the executor uses (`scale` applied), so a
   switch inside a ramp writes the ramp's current wattage and never resets its
   elapsed position (§8.8 rule 1). While paused the write is the 20 % hold
   (LIVE-12) and the full target returns on resume.

4. **A refused SIM → ERG write keeps the switch and runs the §9.4 ladder.**
   `RideCore::enter_erg` commits the mode, the setpoint's `requested` state
   and the command before the attempt, then writes through the same `attempt()`
   path as every other target: a transient refusal records the attempt and
   schedules the identical retry on `retry_due`; a permanent refusal leaves the
   machine `warned` and the §9.7 notice follows. `last_executed` moves to the
   target either way (`last_written` only on acknowledgement), so the next tick
   does not treat the switch as an un-asked-for target change and no second
   `ModeSwitch` row is written. An ERG → SIM `release()` that is refused
   leaves the ride in ERG, the setpoint untouched and records nothing.

5. **The capability check is in the use case, not only the shell.**
   `SessionHost` mirrors `capabilities.simulation` on every connect and
   reconnect (`set_trainer_capabilities`, `drive_reconnect`), and
   `set_control_mode` / the notice `Sim` action return
   `PortError::Unsupported(SIM_UNSUPPORTED_REASON)` for a trainer without
   simulation control — same error shape as any other control refusal — with
   the ride, its mode, its setpoint and the intervention log untouched. A
   record-only SIM → ERG switch (no device or read-only trainer, amended
   2026-12-24) is committed as a mode change with no write and the same
   untouched state. `SIM_UNSUPPORTED_REASON` is the one copy of the message
   the shell and host share.

6. **One `ModeSwitch` intervention per effective switch.** Appended only after
   the release or the entry into ERG took effect, with the ride time and block
   index. A no-op request (already in that mode) and a refused one write
   nothing. Nothing else changes: the plan, its checksum, the segment list,
   the interval boundaries, the notice book and the recorded samples are the
   same with or without switches.

## Consequences

- The mode memory round-trips through SQLite across restarts without a new
  table: `SessionSettings` is loaded from the settings row at shell start and
  a ride that started in SIM finishes in ERG and still remembers SIM.
- NFR-58 is a diff test (`crates/sb-app/tests/nfr58_switch_matrix.rs`): an
  uninterrupted control ride and a ride with 10 switches per direction at
  seeded random points (inside a steady block, inside a ramp, while paused,
  while a notice is open) on the same plan produce identical sample logs,
  per-step clocks, interval boundaries and pause interventions; only the 20
  `ModeSwitch` rows differ.
- A shell test (`the_start_mode_memory_round_trips_through_settings_across_restarts`)
  drives the real store across two restarts: an override at Start is durable
  mid-ride, a switch never rewrites it, and the next Start carries it.
