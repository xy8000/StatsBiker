# ADR-0020 — A confirmed FTP edit is stored at once and re-bases the ride at the next segment boundary

**Status:** accepted (implements BE-26; WKT-16, NFR-33, WKT-09, WKT-19, DATA-13, PLT-17) · **Recorded:** 2026-12-18

## Context

WKT-16 makes the athlete's FTP the one athlete value a workout depends on:
**persist an FTP change the moment it is confirmed** and **apply it to every
`% FTP` target from the next segment boundary** — the interval already running
keeps the target it started with, no already-written setpoint is recomputed, and
every estimate recomputed after confirmation uses the new value. A pending edit
is discarded by an explicit cancel before confirmation, which leaves the stored
value untouched; confirming writes through and survives a restart (PLT-17).
NFR-33 turns that into a measurable acceptance: *edit FTP mid-interval, kill the
client immediately, relaunch and read the record back; confirm the running
interval kept its watts and the next boundary used the new FTP*.

What existed before BE-26: the settings row and its durable write (BE-01,
`Settings::set_ftp` — one transaction, returns after commit, clears
`ftp_is_default` from the first confirmed value), the pre-ride stepper that
calls it through `save_settings` (UI-19), the block executor that resolves each
block's `% FTP` target against the effective FTP at the boundary (BE-09) and
the immutable ride header that records the base FTP the ride started with
(BE-03, DATA-13). What was missing: the session half. A confirmed edit never
reached a running ride — `save_settings` refuses while a ride runs and the
shell deliberately rebuilt the host only outside `Running` — so an FTP change
during a ride either failed or stayed invisible to the block executor.

The design questions were: where a mid-ride edit is parked, when exactly it
takes over (and what *is* the next segment boundary), what happens to the
scale offset `n = n0 + d`, what the running snapshot reports in between, and
how the ride's own record stays self-contained.

## Decision

1. **The stored value is the confirmation; the pending edit is never stored.**
   Nothing of a pending edit reaches the core: `PreRideCheck`'s pending value
   and its cancel (`cancelEdits()`, `sb-action cancel`) live in the UI (UI-19)
   and a cancelled edit emits no command. The confirmation is one call —
   `Shell::set_ftp(ftp_w)` → `Settings::set_ftp` (one transaction, returns after
   commit, NFR-33 "durable ≤ 1 s") → `SessionHost::set_ftp`. A store error
   leaves the running ride untouched; a value outside `Watt`'s range is
   refused before any write. `ftp_is_default` is cleared by the store from the
   first confirmed value, so `homeState.ftpIsDefault` / `preRide.ftpIsDefault`
   are `false` from then on (BE-01's existing rule, unchanged).

2. **A running planned ride parks the new base and re-bases at the boundary.**
   `RunningWorkout` keeps `pending_base_ftp: Option<Watt>`. While it is set,
   `scale` (the `FtpScale` the executor resolves against) stays on the base the
   running block started with, so the target, the written setpoint and the
   live `effective FTP` do not move inside a block. At the **next segment
   boundary** — the block cursor of `execute` crossing a boundary, or a manual
   `Next`, which starts the next segment right now — the ride re-bases:
   `FtpScale::with_base(new_base)` keeps `n0` and the ride's own steps `d`, so
   `n = n0 + d` carries over and the new block resolves
   `percentage × new base × (1 + n/100)` (§8.9 "Interaction with an FTP
   change"). The re-base is committed at the boundary even when the following
   setpoint write is refused (the segment changed; the ordinary §9.4 ladder
   owns the write), and a manual `Next` commits it only after its write was
   taken, so a refused `Next` moves neither the scale nor the target. A
   confirmation back to the base in force clears the pending edit. A pause,
   the 5 s resume lead-in and a SIM → ERG switch are *not* boundaries: the
   running block keeps its target through them.

3. **A free ride and the pre-ride states apply the edit at once.** A free ride
   has no plan, no target and no boundary: its scale follows the new base
   immediately (the header keeps the FTP the ride started with). In `Idle` the
   host remembers the new base for the next `choose`; in `Selected` the
   selection is re-priced on the spot — `effectiveFtpW`, the block targets and
   the estimates of WKT-09 (derived duration, total work kJ; Q18 = a, there is
   no load figure) recompute on the new base with the stored `n0` unchanged.

4. **The running snapshot keeps the ride's own base until the boundary.** The
   snapshot's `ftpW`, `effectiveFtpW`, `scalePercent`, `targetW` and
   `totalWorkKj` are the values in force for the bike: the base the ride
   started with (DATA-13) until the boundary, the new base from the boundary
   on. Reporting the stored value early would put `effectiveFtpW` out of step
   with the target the trainer is enforcing. The ride's immutable header keeps
   `base_ftp_w` / `effective_ftp_w` at start and is never rewritten; a ride
   started **after** the edit records the new base in its header.

5. **No new record, no migration, no intervention kind.** The edit is a
   settings write; the ride tables stay insert-only and unchanged. A mid-ride
   edit appends no intervention and no setpoint attempt (it writes no
   setpoint), so the summary, the interval table and the recoveries of BE-27
   keep reading the same record. The plan checksum of WKT-10 does not include
   the FTP scale (BE-25 / WKT-19), so a confirmed edit never changes it.

6. **The shell exposes it as `set_ftp`; `save_settings` stays the pre-ride
   stepper.** `SessionHost::set_ftp(ports, ftp)` (and `WorkoutFlow::set_ftp`)
   is the use case; `Shell::set_ftp(ftp_w)` persists and applies it and
   answers with the session snapshot of the state the shell is in; the Tauri
   command `set_ftp` is registered next to `save_settings`, whose contract —
   the rebuilt `PreRideDto` of a selected workout — is unchanged. No UI control
   edits the FTP mid-ride in v0.1 (PLT-15: the laptop check is the one edit
   surface), so `ui/src/ipc.ts` does not wrap the command yet; the DTOs and
   `ipc.generated.ts` do not change.

## Consequences

- A confirmed edit is one durable write and one in-memory decision: the test
  matrix covers the boundary (automatic and `Next`), the scale step after a
  confirmation (`n` carries over), pause / resume / lead-in, SIM, a free ride,
  the selected re-pricing and the header of the next ride.
- NFR-33's kill-after-confirm case is a store-reopen test: the shell is dropped
  right after `set_ftp` with the ride unfinished, a fresh runtime over the same
  data dir reads the new FTP back, the killed ride's header still names the FTP
  it started with, and the next ride's header names the new one.
- A ride that is on its **last** block when the edit is confirmed never sees
  it: there is no next boundary — the edit applies to the next ride, which is
  what "from the next segment boundary" says.
- The FTP stepper on the pre-ride check still writes through `save_settings`;
  both paths end in `Settings::set_ftp` and `SettingsPort`, so there is one
  stored value and one default flag behind both clients (PLT-17).

## Amendment 2026-12-27 — an FTP (and max-HR) change acts on the running ride at once

Operator rule 2026-12-27: *eine FTP- oder max-HR-Änderung während einer
laufenden Fahrt wirkt sofort* — the running target is re-priced against the
new effective FTP and the HR zones re-derive immediately (Settings view and
running ride), not only from the next ride. This supersedes decisions 2, 3 and
4 above for a running ride:

- The parked `pending_base_ftp` is gone. `SessionHost::set_ftp` calls the
  domain's `RunningSettings::apply_patch`: the scale re-bases at once on the
  new base with `n = n0 + d` carried over, the executing block is re-priced
  against the new effective FTP and the repriced target goes out as a target
  intent through the setpoint ladder. While paused the 20 % hold stands on the
  trainer and resume restores the repriced target; SIM shows the repriced
  reference with no write; a read-only trainer writes nothing.
- A max-HR change during a running ride replaces the running ride's max HR and
  source at once (`SessionHost::set_max_hr`, the same domain rule), so the
  running snapshot's five HR bands re-derive from the new value.
- The ride header stays immutable (DATA-13, ANA-10): the finished ride keeps
  the FTP and max HR it recorded at Start.
- The settings rules live in the domain's `settings` module: patch
  normalisation (start-scale clamp 50–200 %, athlete-name trim and rejection),
  the atomic `apply_settings_patch` (a confirmed FTP clears the default flag,
  `None` keeps the stored value, an invalid field refuses the whole patch), the
  read view (`AthleteSettingsView` with effective FTP and the five HR bands)
  and `RunningSettings` (what a settings change does to a running ride). The
  store adapter calls the same normalisation instead of carrying its own copy
  of the rejection rule.

## Amendment 2026-12-27 — `save_settings` writes without a selected workout (issue 461)

`save_settings` (the pre-ride stepper, the Setup screen's FTP field and the
Settings FTP dialog) refused with `no workout is selected` whenever
`host.pre_ride()` was `None` — the normal state on Setup, in the Settings FTP
dialog and on a fresh start. It now writes the FTP in every session state and
answers the rebuilt reads as `SaveSettingsAnswerDto`:

- `settings` is the `athlete_settings` read model (`AthleteSettingsDto`: the
  stored FTP, its default flag, the effective FTP and the seven power zones'
  watt ranges at the new FTP), built from the value the write returned — no
  fallible read after the commit, so a failed answer can never leave the store
  written-but-errored. A patch with no `ftpW` is still refused before the
  write.
- `preRide` is the rebuilt pre-ride check (`PreRideDto`) while a workout is
  selected — a `Selected` plan is re-priced by `rebuild_host` — and `null`
  otherwise (idle Setup/Settings, or a running ride).
- A running ride keeps `set_ftp` as its FTP path: `save_settings` writes the
  store and leaves the running host's base untouched.
- Decision 6 above promised `save_settings`' rebuilt `PreRideDto`; that answer
  shape is superseded by `SaveSettingsAnswerDto` (the pre-ride check travels
  under `preRide`). `ui/src/ipc.generated.ts` and the UI fixtures follow.
