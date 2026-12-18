# ADR-0010 — Per-metric source priority resolves display; the ERG loop regulates on the control trainer

**Status:** accepted (implements BE-16; DEV-04, DATA-05 data half) · **Recorded:** 2026-12-18

## Context

DEV-04 asks three things that pull in different directions unless one place
decides them:

1. every connected device holds a role (control, power, cadence, heart rate,
   speed) and each metric is resolved from an explicit **per-metric priority**
   the operator sets, stored in the settings store (BE-01);
2. two trainers may be connected at once — one holds control, the other only
   measures — and a priority change mid-ride switches displayed and recorded
   power within 2 s without reconnecting and is written to the ride as a
   failover record;
3. Power Match is out of scope: the trainer regulates on its **own** power and
   an external meter is a display and recording source, never the control
   input.

The port (`TrainerPort`) carries one control link: `set_target` has no device
argument and writes to the trainer link the adapter holds. The ride log already
stores every source's samples under `SourceId(device, metric)` (DATA-14), and
the live readout historically showed whichever sample arrived last per metric.

## Decision

1. **Priority is a typed settings value, one ordering per metric.**
   `sb_domain::SourcePriority` holds four ordered `DeviceId` lists and
   validates distinct, non-empty ids (`DomainError::InvalidSourcePriority`).
   It is persisted normalized in the settings database
   (`source_priority(metric, device_id, rank)`, migration 5) behind two
   `SettingsPort` methods — `load_source_priority` and
   `save_metric_priority` (one transaction per metric, NFR-33). A fresh store
   has no rows; an empty list clears that metric's custom order. No JSON blob.
2. **Resolution is pure domain policy over ready sources.**
   `sb_domain::resolve_source(metric, priority, ready_sources)` picks the
   highest-priority listed device that is ready, else the first ready source
   in registration order. `sb_app::ResolvedSources` builds the ready list from
   the registry (`DeviceEntry::supplies`; a `degraded` link still counts — a
   refused control write is not a lost link) and resolves all four metrics. A
   metric with no ready source is unresolved; the live readout then falls back
   to the newest recorded sample so a ride whose registry was never populated
   (the one-scope tests) still reads its log, and no ready source leaves the
   last value aging toward stale (LIVE-06).
3. **Roles: one control device, every second device measures.** The first
   connected trainer (control-capable, or a read-only trainer with a named
   missing characteristic) holds `control`; a second trainer (or a sensor)
   takes its measurement role (`power > cadence > heartRate > speed`). The
   operator can assign a metric role the device can measure; the control role
   cannot move to another device and the control device cannot give it up
   (`AppError::RoleRefused`), because the port still drives the control link.
   The ride header records each device with every role it holds
   (`control, power, cadence` for a trainer) at `GO`.
4. **Display follows the resolved source; setpoints never do.** The live
   power, cadence and heart-rate readings take samples only from the resolved
   device (when one is resolved). The DTO names the resolved source as
   `<device>:<metric>` (`SourceId::key()`) and carries `ergRegulatesOn` —
   always the ready control device's own power (`<control>:power`) — so the
   screen can state which power the ERG loop regulates on when the displayed
   power comes from a meter. No setpoint value is derived from any measurement:
   targets stay plan/scale-derived and are written to the control link only
   (no Power Match). Speed is resolved as a metric but keeps no v0.1 value
   surface (ADR-0009).
5. **A mid-ride change is a `SourceSwitch` intervention.** When the resolved
   source of a metric is replaced while a ride runs — by reordering the
   priority, or because the resolved source dropped and a fallback took over —
   the host appends one `InterventionKind::SourceSwitch { metric, from, to }`
   at the ride time and block index (migration 5 adds the kind and the
   `source_metric` / `from_device_id` / `to_device_id` columns by rebuilding
   the insert-only table, as migration 3 did). A source going from unresolved
   to resolved (a second device added beside the first) writes no marker. The
   raw log keeps every source's samples; the marker lets DATA-05's export name
   old and new source for its single resolved series. The switch takes effect
   on the next snapshot (the new source's newest recorded sample), within one
   sample step, with no reconnect and no role change.
6. **The operator surface is the core command; no v0.1 screen renders it.**
   `Shell::set_source_priority` (Tauri command `set_source_priority`) stores
   and applies one metric's order; `Shell::set_device_role` assigns a role.
   No v0.1 UI card asks for the device/priority table (DSN-01 is the later
   design), so the live readout fields are the only UI contract change.

## Consequences

* `LiveReadoutDto.powerSource` / `cadenceSource` / `heartRateSource` change
  from a bare device id to `<device>:<metric>` and gain `ergRegulatesOn`;
  `ipc.generated.ts`, the two goldens and the session-state UI fixtures are
  updated together. UI code that renders the source should show the device
  name from the device list.
* `SettingsPort` gains two methods; `InMemorySettings` and `SqliteStore`
  implement them and the shared contract covers round-trip, per-metric
  replacement, clearing and duplicate refusal.
* Migration 5 rebuilds `ride_interventions`; existing rows, ids, the by-ride
  index and the insert-only triggers are preserved, and old databases read
  back unchanged.
* Fault detection (ERG-02/ERG-03) still reads the pumped samples as before;
  tying it to the resolved power source and the stale flag is the ERG fault
  path's own card, not this one. The ERG loop's feedback remains the control
  trainer's own power measurement.

## References

DEV-04, DEV-05, DATA-05, DATA-14, LIVE-06, ERG-01; ADR-0004, ADR-0007,
ADR-0009; `README.md` §2.3.
