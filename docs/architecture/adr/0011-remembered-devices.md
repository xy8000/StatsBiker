# ADR-0011 — Remembered devices reconnect at app start from typed store rows

**Status:** accepted (implements BE-17; DEV-11, PLT-15, NFR-31) · **Recorded:** 2026-12-18

## Context

DEV-11 requires the app to remember paired devices and their last successful
role assignment and to reconnect them at ride start **before the first tap**,
so they are `ready` rather than `scanning` — the precondition for the
three-tap path (§8.6, PLT-15). A device that is not found must still be named
(§8.6 "3 + 1 = 4 taps"), and the home/pre-ride DTOs must carry each device's
state. The local store is the one SQLite database behind ports (Q20,
ADR-0007); the device registry of BE-15 already owns every per-device state,
and BE-16 owns the per-metric source priority and role rules.

## Decision

1. **Remembered devices are typed rows in the settings database.** Migration
   6 adds `remembered_devices(position, device_id UNIQUE, name, role)` — no
   JSON blob (Q20). `position` (AUTOINCREMENT) keeps first-paired order; an
   existing id updates its name and role in place and keeps its position. The
   role is stored in the DEV-04 storage words (`control`, `power`, `cadence`,
   `heart_rate`, `speed`). Reading a corrupt row is a loud `PortError::Store`,
   never a default (PLT-09).
2. **A separate port, not a settings field.** `sb_ports::RememberedDevicesPort`
   (`load_remembered_devices`, `remember_device`) speaks domain types
   (`DeviceId`, `DeviceRole`); `SqliteStore` implements it beside
   `SettingsPort` and `RideLogPort`, and `sb-testkit::InMemoryRememberedDevices`
   is held to the same shared port contract.
3. **The app remembers only successful assignments.** The shell writes a
   remembered row after a successful `pair_trainer`, a successful
   `connect_device` and an accepted `set_device_role` — never after a refused
   role assignment. The stored role is therefore the last successful one.
4. **Reconnect is a use case, not a scan.** `sb_app::DeviceMemory` loads the
   list; `sb_app::reconnect_order` puts the remembered `control` device first
   (a measurement device must not claim control while the trainer is back);
   `SessionHost::reconnect_remembered` connects each remembered device by id
   through `TrainerPort::connect` without a scan. A device that answers is
   `ready` with its remembered role restored (falling back to the derived
   measurement role only when the device no longer reports that capability);
   a remembered control trainer sets the host's control capabilities and
   re-requests FTMS control again. A device that does not answer stays in the
   registry with its remembered name and role as `lost`, so the home and
   pre-ride lines name it and `missingMetrics` states the §8.6 one-more-step
   condition — GO still starts the ride.
5. **The BLE adapter resolves a remembered id without an app scan.** Because
   `btleplug`'s discovery cache is empty in a fresh process, `BleTrainer`'s
   connect path runs one short bounded scan for a remembered id that is not
   yet known; the app still issues a `connect`, never a scan flow or a
   `scanning` state.
6. **Startup is the composition root's job.** `Shell::from_runtime` (both
   `Shell::open` and the tests) loads the remembered list and reconnects it
   before the first snapshot and before any command can be called, so
   `HomeDto.devices` and `PreRideDto.devices` carry the states from the very
   first read.

## Consequences

- A fresh store has no remembered device and the shell starts with an empty
  registry, as before (DEV-05 record-only path unchanged).
- A missing remembered device is visible and named on both the home screen and
  the pre-ride check, and costs the stated extra tap instead of failing the
  start.
- One short scan window (3 s maximum) is hidden inside `BleTrainer::connect`
  for a remembered peripheral that the process has not discovered yet; a
  device that is present reconnects without any user-visible scan state.
- Reconnect failures never abort app start; they are device states
  (`lost`/`degraded`) that the DTOs report.
