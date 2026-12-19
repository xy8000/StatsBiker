# StatsBiker — architecture baseline

**Status:** baseline for v0.1 (W1–W4) · **Date:** 2026-12-13 · **Branch:** `arch/baseline`
**Source of truth for behaviour:** [`../requirements.md`](../requirements.md) (revision 2026-12-04 and later passes). This document never restates a requirement; it says where the requirement lives and how the structure is kept.

**What is decided, and by whom.** The operator has settled four things and this document does not reopen them: the **stack** (Rust core, Tauri v2 shell, web UI — §15), the **hexagon** (PLT-18, NFR-56, and the operator's "not documented and hoped for — enforced"), **one port for all devices** (PLT-18, Q7 closed), and the **append-only native log** as the canonical record (DATA-11). ADR-0001…ADR-0004 record those four. ADR-0005 and ADR-0006 record the two consequences this baseline had to choose: synchronous ports, and the pause rule as a domain policy. ADR-0008 records the §8.3 preview decision this baseline left open: the full profile's watts axis is required and `WorkoutProfileDto` carries the base FTP it is drawn against. On **2026-12-16** the operator also settled the **local store** — **SQLite**, a database and not JSON documents (Q20, §15, ADR-0007); BE-01 landed the database, migration 1 and the settings adapter, and BE-03 moved the ride record into the same database with migration 2.

---

## 1. Workspace layout

There are eleven crates in one Cargo workspace — ten libraries under `crates/` and the laptop shell under `apps/laptop/src-tauri` — plus one web-asset package. The arrow is the dependency direction and it only ever points inwards.

```
L4  sb-shell-laptop ── apps/laptop/src-tauri ── composition root, commands, SystemClock
      │
      ├── sb-ipc (serde) ────────────┐
      ├── sb-adapter-ble (btleplug) ─┤
      ├── sb-adapter-sim ────────────┤
      ├── sb-adapter-store (rusqlite)┤
      ├── sb-adapter-sync ───────────┤
      ├── sb-adapter-export ─────────┤
      │                              │
L2    ├── sb-app ────── use cases ───┤
      │     │                        │
L1    │     ├── sb-ports ────────────┤
      │     │      │                 │
L0    │     │      └── sb-domain ◀───┘  (every edge above ends here)
      │     └── sb-domain
      └── sb-testkit  (dev-dependency only, never in a binary)

ui/  ── web assets, no Cargo manifest, speaks only sb-ipc DTOs
```

| Crate | Layer | Responsibility | Allowed internal deps | Third-party deps (pinned) | Baseline |
|---|---|---|---|---|---|
| `sb-domain` | 0 | Ride time series, `Watt`/`Target`, the deterministic plan checksum `Plan::checksum` (`PlanChecksum`, WKT-10, BE-25: FNV-1a 64-bit over block order, durations, targets, cadence and repeat count; the FTP scale is absent so WKT-19 never changes it), device vocabulary (`DeviceState`, `Metric`) and its one DEV-05 transition machine (`idle` … `closed`; BE-15), the automatic reconnect backoff ladder 1/2/4/8 s then the 15 s cap and its attempt record (DEV-07, BE-18), the per-metric `SourcePriority` and `resolve_source` (DEV-04, BE-16), the sample-gap definition and record (DEV-06, NFR-06, BE-19: `GapTracker` declaring a gap after twice the expected period, `RideGap` with start, end, cause and the named missed samples, never interpolated), the connection-log entry and its canonical line codec (DEV-10, ERG-04, BE-20: `ConnectionLogEntry`/`ConnectionLogEvent` projected from the state machines' own event lists), ERG setpoint machine (§9.2) with its write-attempt log (ERG-01/ERG-04), pause rule (LIVE-12), block execution policy (BE-09, WKT-11: ramp resolution, cadence window, smoothing), fault detection and automatic resolution (BE-10, ERG-02/ERG-03, §9.3/§9.8: the D1 deviation and D2 no-response rules, hysteresis, restoration), the notice record and lifecycle (BE-11, NTC-01/NTC-04, §9.5–§9.7: announcement, fixed 8 s cooldown, standing state, fixed Pause/Sim slots, escalation, the `cleared automatically` transition log), the post-ride summary computed from the stored ride (BE-05, WKT-23, DATA-06, DATA-13), the manual SIM resistance value and its bounds (WKT-26, BE-22: `ResistancePercent` 0…=100 %) and the free-ride summary rule (a `free_ride` header flag means no zones, no Sweet Spot line and no interval rows), the target-cadence band 20…=200 rpm a template may declare (WKT-02, BE-23), and the pure `CalendarDate` value with its strict `YYYY-MM-DD` rules (WKT-20, BE-24), and the re-base of `FtpScale` on a confirmed FTP edit that carries `n = n0 + d` over to the new base (WKT-16, BE-26: `FtpScale::with_base`), and the pure `restart_gaps` derivation of the `app_restart` gap marks of an unfinished ride (DATA-01, BE-27: one gap per source from its last committed sample to the restart, never a second for the same silence) with `RideLog::restore` continuing a recovered sequence, and the pure `resume_execution` derivation of a resumed planned ride's block, block start, mode, scale step count and `EndedBy` stop from the stored plan and the intervention log (DATA-01, BE-27 follow-up). Pure functions and state; no I/O, no clock, no runtime, no serde. | **none** | `thiserror` | complete for W1 + BE-05 summary + BE-09 execution + BE-10 fault rules + BE-11 notices + BE-15 state machine + BE-16 source priority + BE-18 reconnect ladder + BE-19 gap records + BE-22 free ride + BE-23 template validation + BE-24 calendar date + BE-25 plan checksum + BE-26 FTP re-base + BE-27 restart gap + BE-27 follow-up resume derivation |
| `sb-ports` | 1 | The traits an adapter implements and a use case calls: `TrainerPort`, `RideLogPort` (samples, interventions and the append-only gap marks of BE-19 with `read_record` returning them; `unfinished_ride` names the newest stored ride without a finalisation and `finalise` records the finalisation index row once — duration, work, average power, sequence, content hash and time — with a repeat call answering the stored row — DATA-01, DATA-02, BE-27, BE-32; `open_planned_ride` writes a planned ride's header and its executed plan snapshot — what the use case took at Start — in one transaction and `read_record` returns that snapshot — BE-27 follow-up, BE-32, BE-33), `ClockPort`, `SettingsPort`, `RememberedDevicesPort` (DEV-11, BE-17: the paired devices and their last successful role assignment across restarts), `TrainerPort::set_resistance` (WKT-26, BE-22: the manual SIM resistance in percent, port method 9), `LibrarySourcePort` (WKT-01, WKT-13, BE-23: `load` answers `LibraryLoad` — the valid templates and the count of files that failed to load), `PlannedEntryPort` (WKT-20, §8.10, BE-24: `PlannedEntry` is a template id plus a local `CalendarDate`; `add_planned_entry`, `planned_entries_from(from)` ordered by date, `last_ridden`/`set_last_ridden` for the §8.6 fallback), `HistoryPort` (BE-34, DATA-03, Q31 = a, Q33 = a: `list_rides(RideHistoryQuery)` over the finalisation index with `range` (`Days30` / `All`), the `workout_id` template filter and `sort` (`Newest` / `Oldest`), and `list_workouts()`; the use case passes the `Days30` cutoff as an epoch-ms bound — the adapter does no time arithmetic), `PortError`. Ports speak domain types only. | `sb-domain` | `thiserror` | complete for W1 + settings/source priority + remembered devices + gap marks + manual resistance write + template-library source + planned-entry port + unfinished-ride marker + stored executed plan + history read port |
| `sb-app` | 2 | Use cases: `pair()` (PLT-15), `RideSession` (open, target, pause, resume, pump, finish), `WorkoutLibrary` (starter list, slots; `load` reads a `LibrarySourcePort` and keeps the loaded/failed counts of WKT-13, BE-23), `SessionHost` (list → choose → GO, repeat stepper, scale stepper, Next, and the BE-09 block executor at the 1 Hz tick — boundary/ramp targets and the ERG-01 retry ladder — the owned host a shell holds between commands, taking `SessionPorts` per call; BE-04; BE-33: `go`/`go_with_mode` take the executed plan as `RidePlanSnapshot::from_plan` at Start and write it with the header through `open_planned_record`, a free ride writes no plan, and the stored record's plan is the source for the summary — never shell memory), `WorkoutFlow` (the borrowed wrapper over the same host), `LiveReadout` (BE-04's live read model of RC-02: per-metric freshness, interval averages, remaining times, progress, overview). Fault decisions run on every pumped sample and target write (BE-10: D1/D2, transient/permanent classification, the §9.4 ladder to the 15 s advisory cap and ERG-03 automatic resolution). The notice book is fed by the session host (BE-11: raised when the fault reaches advisory/warned, 8 s cooldown on the ride clock, standing state and reopen, C2 actionability, notice tone signal, `NoticeView` copy); the fixed Pause/Sim notice actions drive the pause rule or a one-release switch to SIM and record their intervention (BE-12, ACT-02). The device registry (`DeviceRegistry`, DEV-05, BE-15) holds one entry per device with its `DeviceState` from the domain's single state machine, its role and its metrics, records every accepted move for the connection log (BE-20), adds a sensor mid-ride without ending the ride and lets a ride start with no device at all (record-only). DEV-04 source resolution (BE-16): `ResolvedSources` resolves each metric from the highest-priority ready source, a second trainer connects as a measurement role only (one control device), `set_metric_priority` / `set_source_priority` switch the resolved source mid-ride and write one `SourceSwitch` marker, and `assign_role` enforces the role rules. DEV-11 remembered devices (BE-17): `DeviceMemory` remembers paired/connected devices with their last successful role assignment, and `SessionHost::reconnect_remembered` reconnects one remembered device by id without a scan, restoring its role (or the derived role when the capability changed) and leaving a missing device listed and named as `lost`. DEV-07 automatic reconnect (BE-18): a link lost during a ride starts the domain `ReconnectLadder` (1, 2, 4, 8 s then the 15 s cap) on the monotonic clock, the control device shows `reconnecting`, each due attempt connects, re-requests FTMS control, re-applies the last target through `RideCore::reapply_after_reconnect` (the 20 % hold while paused), records a `ReconnectAttempt` in the ride's reconnect log for BE-20, and never opens a second ride or segment. DEV-06 sample gaps (BE-19): `RideCore` runs the domain `GapTracker` — the tick declares a source's gap after twice the expected period, the pump observes each sample, closes the gap it ends and stores the `RideGap` through `RideLogPort::append_gap`; the host notes a link loss as `link_lost`, exposes `note_os_suspended` / `note_os_resumed` for a suspended stack (`os_suspended`, `stack_suspended()`), closes a gap still open at finish and exposes `gaps()`; a gap is a mark beside the samples, never an interpolated row (ADR-0013). WKT-17/WKT-18 control mode (BE-21, §8.8): the mode memory is what the workout started in — `go_with_mode` records the start mode and its source in the header and moves the host's carried mode at Start, while a mid-ride switch never rewrites it; `set_control_mode` releases on ERG → SIM and on SIM → ERG writes the momentary plan target against the effective FTP (ramp position kept, 20 % hold while paused) through the ordinary §9.4 retry ladder when the write is refused, records one `ModeSwitch` intervention, and refuses SIM on a trainer without simulation control (§8.8 rule 5) or ERG on a read-only trainer (ADR-0015). WKT-26 free ride (BE-22): `start_free_ride` opens a SIM session with no plan (one `release`, no target, no setpoint write, header `free_ride = true`), `set_resistance` writes the manual resistance through the port, the live readout is the free-ride shape (no overview/graph/remaining/progress, whole-ride interval average, `resistance_level`), ERG/scale/Next are refused and a workout afterwards is a new ride (ADR-0016). WKT-10 plan checksum (BE-25): `SelectedWorkout` remembers the checksum the preview was built with, `set_repeats` updates it with the adjusted plan, and `go_with_mode` refuses a start whose plan checksum differs (`DomainError::PlanChecksumMismatch`, a bug guard) before touching a port; the started ride executes the previewed plan object and writes its checksum into the immutable header (ADR-0019). WKT-20 planned list (BE-24, §8.10, ADR-0018): `planned_from` lists every entry dated today or later ordered by date with `PlannedRow.available` (an entry whose template is gone stays listed), `preselect_workout` applies the §8.6 rule — today's first available entry, else the last workout ridden, else the first template — and `record_last_ridden` writes the starting workout. WKT-16 FTP change at the next boundary (BE-26): `set_ftp` re-prices a `Selected` plan at once (effective FTP, total work kJ) and, while a planned ride runs, parks the new base FTP on the running workout and re-bases its `FtpScale` at the next segment boundary (the executor's boundary cursor or a manual `Next`) — the running block keeps the target it started with, no written setpoint is recomputed and `n = n0 + d` carries over (§8.9); a free ride follows the new base at once and a refused `Next` moves nothing (ADR-0020). DATA-01 unfinished-ride recovery (BE-27): `recover` reads the unfinished ride at app start, records its `app_restart` gap(s) (`recover_unfinished_ride`) and keeps it offered; `resume_unfinished_ride` continues the same ride id — restored samples, the ride clock at the restart time, and for a planned ride the executor rebuilt from the stored plan and the interventions up to the restart (`resume_execution`: block, target, mode, scale, remaining time; the ERG setpoint is written at resume) — while a plan-less record records on with no target — and `start_fresh` appends the `EndedBy(athlete)` mark at the restart moment and finalises it; `go` and `start_free_ride` are refused while it waits (ADR-0021). DATA-03 history (BE-34, Q33 = a): `ride_history` computes the 30-day cutoff from `ClockPort` and asks `HistoryPort` for the matching finalised rides and the distinct templates over them. Owns the unit-of-work decisions. | `sb-domain`, `sb-ports` | `thiserror` | complete for W1 + BE-04 host and live read model + BE-09 executor + BE-10 fault path + BE-11 notices + BE-12 notice actions + BE-15 device registry + BE-16 source priority + BE-17 remembered devices + BE-18 reconnect + BE-19 gaps + BE-21 control mode + BE-22 free ride + BE-24 planned list + BE-25 plan checksum + BE-26 FTP change at the next boundary + BE-27 recovery + BE-27 follow-up plan restore + BE-34 history use case |
| `sb-testkit` | 2 | `FakeTrainer`, `InMemoryLog` (also the `HistoryPort` double), `InMemorySettings`, `InMemoryRememberedDevices`, `InMemoryLibrary`, `InMemoryPlanned`, `ManualClock` and the shared port contracts. A dev-dependency **only**; never in a product binary. | `sb-domain`, `sb-ports` | — | complete for W1 + settings/source-priority and remembered-devices contracts + library-source double + planned-entry double + history double and contract |
| `sb-ipc` | 3 | The serialisable command/event surface for the web UI. The only crate where a ride becomes JSON; also the library, plan, pre-ride check and session-state DTOs of PLT-15, the live readout mapping of RC-02/BE-11 (`notice_view_dto` fills `NoticeDto` from the notice record) and the summary mapping of BE-05 (`summary_dto`). `device_entry_line` turns a registry entry into the `DeviceLineDto` of the home, pre-ride and session-state DTOs (DEV-05, BE-15); `live_readout_dto` names each resolved source as `<device>:<metric>` and carries `ergRegulatesOn` (DEV-04, BE-16). | `sb-domain`, `sb-app` | `serde`, `ts-rs` | complete for W1 read path, the three-tap contract, the summary mapping, the notice mapping and the per-device lines |
| `sb-adapter-ble` | 3 | `btleplug`/FTMS behind `TrainerPort`. Worker thread owns the runtime; the FTMS parser. Also `NoRadio` for builds without a radio. | `sb-domain`, `sb-ports` | `thiserror`, `btleplug`, `tokio`, `tokio-stream` | scan/connect/control/target/release/resistance (`0x04`, BE-22)/notify implemented; needs a device for W1 acceptance |
| `sb-adapter-sim` | 3 | Deterministic fault simulator behind `TrainerPort` (NFR-26): fixed sample profile, power follows the accepted target, scripted connect/drop/delay/malformed/permission-loss faults, including faults queued mid-ride (`script_fault`, BE-10 `tests/fault_sequence.rs`, the BE-18 reconnect tests `tests/reconnect_backoff.rs` and the BE-19 gap tests `tests/gaps.rs`), and records the accepted manual SIM resistance writes (BE-22). No radio, no clock, no I/O. | `sb-domain`, `sb-ports` | — | W2 simulator; the shell wires it behind the `sim` feature |
| `sb-adapter-store` | 3 | The local store: the client's **SQLite database** (`<data-dir>/statsbiker.db`, schema versioned with `PRAGMA user_version`, numbered migrations), the athlete settings, the remembered devices, the planned entries and last-ridden value, and the insert-only ride record (header, device roles, interventions, gap marks, connection-log rows, samples, finalisation markers, executed plan) behind their ports. Owns the on-disk format. | `sb-domain`, `sb-ports` | `rusqlite`, `serde`, `serde_json` | SQLite store with migrations 1–16 (`settings`; ride record; widened intervention step count; sample speed column, ADR-0009; `source_priority` table and `source_switch` intervention, BE-16; `remembered_devices` table, BE-17; `ride_gaps` table, BE-19; `ride_connection_log` table, BE-20; `ride_headers.free_ride` flag, BE-22; `library_seed` marker, BE-23; `planned_entries` table and `last_ridden` row, BE-24; `ride_headers.plan_checksum` column, BE-25; `ride_finalisations` marker with the `app_restart` gap cause, BE-27; `ride_plans` and `ride_plan_blocks` tables for the executed plan, BE-27 follow-up; migration 15 finishes that plan record with `workout_name`, `plan_checksum` and `ordinal` and turns `ride_finalisations` into the finalisation index — `ended_at_ms`, `duration_ms`, `work_kj`, `avg_power_w`, `finalised_seq`, `content_hash`, `finalised_at_ms` — backfilled by `summarize_ride` for the ended rides, BE-32; migration 16 adds the consistent `settings.max_hr_bpm` / `settings.max_hr_source` pair, the nullable `ride_headers.max_hr_source` column and the insert-only `ride_hr_zone_times` table of five band times per finalised ride, backfilled for finalised rides whose header carries a max HR, BE-39) and the settings, remembered-devices, planned-entry and ride-log adapters (BE-01, BE-03, BE-17, BE-19, BE-20, BE-22, BE-24, BE-25, BE-27, BE-27 follow-up, BE-32, BE-39); the ride-history query over the finalisation index (BE-34: `ride_finalisations JOIN ride_headers LEFT JOIN ride_plans`, one query, cutoff/template/sort, plan-less rows `has_plan = false`); the template folder `<data-dir>/workouts/` behind `LibrarySourcePort` (BE-23: JSON v1 parse, the four embedded starter seeds written once, invalid files counted, ADR-0017) |
| `sb-adapter-sync` | 3 | Destination policy: stable `external_id`, retry ladder (SYNC-06), permanent-vs-retryable outcomes. | `sb-domain`, `sb-ports` | — | policy only; transport lands W5 |
| `sb-adapter-export` | 3 | The ride exports over the one domain `ExportModel` (BE-31, DATA-05): CSV and TCX (BE-36 — CSV one resolved row per timestamp with empty cells for missing metrics; TCX `TrainingCenterDatabase` activity with the ride start as `Id`, one `Lap` per plan block and none for a plan-less or free ride, trackpoints with time, HR, cadence and the `ActivityExtension/TPX` Watts (and Speed where carried) element, no `Position`, missing metrics omitted; both writers consume the same model so timestamps and values cannot drift); FIT lands with BE-37; and the connection-log exports of DEV-10 (BE-20: JSON and plain text from the one `ConnectionLogEntry` list, `parse_text` for parity tests). Reads committed values, writes bytes, nothing reads back. | `sb-domain`, `sb-ports` | — | CSV and TCX implemented over the `ExportModel` (BE-36); FIT returns `Unavailable` until BE-37; connection-log JSON/text implemented (BE-20) |
| `sb-shell-laptop` | 4 | Laptop composition root (`wire()`), the flow command service (BE-06: list → choose → repeats → go → pump → pause → resume → next → step_scale → set_control_mode → finish → summary, 1 Hz tick thread, settings read/write; WKT-17/BE-21: `go` writes the start mode to the settings database as the mode memory right after the header, before the first tick, so the next Start carries it across restarts while a mid-workout switch never touches it; WKT-26/BE-22: `start_free_ride` / `set_resistance` and `home_state.canFreeRide` offer the Home free ride — no plan, SIM with manual resistance, a new ride after it; WKT-16/BE-26: `set_ftp` writes the confirmed FTP through `Settings::set_ftp` in one durable transaction before the session half runs (`SessionHost::set_ftp`) and answers with the session snapshot — a running ride applies it from the next segment boundary, `save_settings` stays the pre-ride stepper's rebuilt check; DATA-01/BE-27: at open the shell recovers the ride a crash left unfinished — the `app_restart` gap is recorded, `home_state.unfinishedRideId` offers it (`canFreeRide` pauses meanwhile) and `resume_unfinished_ride(ride_id)` / `start_fresh` are the two resolutions (Tauri commands `resume_unfinished_ride` and `start_fresh`); DEV-11/BE-17: at app start it reconnects the remembered devices before the first tap and remembers each successful pairing, connect and role assignment; WKT-01/BE-23: `wire()` opens `<data-dir>/workouts/`, writes the four starter files once on a fresh store and loads the library from that folder; WKT-20/BE-24: `home_state` fills `plannedToday` from the today-forward planned list, both `home_state` and `workout_library` recompute the §8.6 pre-selection and `go` writes the last-ridden workout at Start; `local_date` is the one place the local calendar date is read, via `chrono`), Tauri command forwarders, `SystemClock` (the runtime adapter for time). Lives at `apps/laptop/src-tauri`; the **only** crate that may name `tauri`, and the only place that chooses an adapter. | `sb-domain`, `sb-ports`, `sb-app`, `sb-ipc`, `sb-adapter-store`, `sb-adapter-export`, `sb-adapter-ble`, `sb-adapter-sim` | `tauri`, `tauri-build` (build script only), `chrono`, `tauri-plugin-dialog` (native OS save dialog, optional under the shell feature — v0.2 export, Q32 = c) | composition tested; flow command surface and tick thread under `--features sim` (`tests/flow_commands.rs`, `tests/remembered_devices.rs`, `tests/connection_log.rs`, `tests/planned_list.rs`, `tests/recovery.rs`, `tests/summary_after_restart.rs`); window behind `--features shell`; `--features sim` wires `sb-adapter-sim` with no `sb-adapter-ble` and no `btleplug`; `--features ble` wires the radio |
| `ui/` | — | Web assets (TypeScript/HTML) served by Tauri. **Not a crate**: it has no Cargo manifest and no vocabulary from the core except `sb-ipc` DTOs over Tauri commands. | — | npm toolchain | five screens (UI-07…UI-21), live shell wiring (UI-22) and the BE-22 free-ride entry and summary variant |

One crate named by the requirement set is declared ahead of its wave and stays out of the graph until then: **`sb-adapter-bridge`** (PLT-18's laptop bridge, W2). Adding it is a two-line change to the table and its dependency set in `scripts/arch-rules.py` — the checker fails until the table is updated, which is the intended friction. **`sb-adapter-sim`** (NFR-26 fault simulator, W2) entered the graph with its crate in `crates/sb-adapter-sim`. The phone (`apps/phone/src-tauri`, `sb-shell-phone`) and TV (`apps/tv/src-tauri`, `sb-shell-tv`, v0.6) shells follow the same rule (Q2 = b): their directories are reserved under `apps/` and their rows enter this table when the crates enter the tree. **`sb-cluster`** (W6) and the optional `apps/node` binary (reserved for v0.5, Q11 = b) are also not in the graph yet.

**Adding a crate** is a checklist, not a judgement call:

1. pick the layer it belongs to — an adapter if it touches a device, a file, the network or a clock;
2. add it to the `TABLE` in `scripts/arch-rules.py` with its `internal` and `external` allowlists;
3. add a row to the table above in the same commit (CI checks the table against `TABLE`, Q14 = b);
4. `scripts/check-architecture.sh` must pass, or the commit is not ready.

---

## 2. Rules

### 2.1 What the domain may not do

| Forbidden in `sb-domain` | Why | Caught by |
|---|---|---|
| any dependency beyond `thiserror` | a domain crate that pulls a runtime pulls its callers' architecture with it | R3 (exact allowlist) |
| `serde` / `Serialize` / `Deserialize` | wire and storage shapes are adapter-local; a serde derive in the domain is how a storage schema becomes a domain type (ADR-0004) | R3 + R5 |
| `async`, `tokio`, `futures` | the domain is a state machine, not a task (ADR-0005) | R5 |
| `std::fs`, `std::net`, `std::env`, `std::process` | no I/O; anything that needs the world outside is a port call made by a use case | R5 |
| `SystemTime`, `Instant`, `chrono` | no clock reads; ride-relative time is derived by the use case from `ClockPort` | R5 |
| `btleplug`, `tauri` | PLT-18: no radio, no UI type below the edge | R5 + R6 |

The same table applies to `sb-ports` except that a port may take `&mut self` and return `Result` — it still may not open a file, spawn a task or derive `Serialize`.

### 2.2 How ports are expressed

* **A port is a trait plus the domain types it speaks.** `TrainerPort::set_target(&mut self, target: Watt) -> Result<Ack, PortError>` — no `btleplug::Characteristic`, no `String` path, no `serde_json::Value` in a signature.
* **Every port method is synchronous** (ADR-0005). An adapter that needs an executor owns one privately (see `sb-adapter-ble`: one worker thread + one current-thread runtime). The consequence is that the domain and the use cases need no runtime at all, and their tests need no `#[tokio::test]`.
* **One error type crosses the boundary:** `PortError`, with `is_permanent()` as the retry decision (ERG-01). An adapter's native error is mapped at the edge and never surfaces.
* **Streaming is pull, not callback:** `poll_sample(wait) -> Result<Option<SampleTick>, PortError>`, where `Ok(None)` means "nothing arrived" and the gap decision belongs to DEV-06, not to the adapter.
* **`sb-ipc` is not a port.** It is the UI's serialised view and it may depend on `sb-app`; a port may not depend on it.

### 2.3 Transaction and unit-of-work boundaries

* **One call to `RideLogPort::append` is one transaction.** It takes a batch, appends in order, and returns only after `sync_data`. There is no `begin`/`commit` pair for a caller to leave open, so a device call can never sit inside a transaction.
* **The use case decides the batch size.** `RideSession::pump(max)` drains the trainer into a batch and commits it once. The shell ticks at 1 Hz, so one tick is one transaction — that is how NFR-02's "at most one second lost" is a structural property rather than a hope.
* **Finalising is a separate, idempotent transaction** (`finalise`): a second call returns the same summary and the log refuses further appends (DATA-02).
* **Reads have no transaction.** `read(ride)` returns committed samples only; a partially written line is a corrupt-line error, not a half-visible ride.
* **The SQLite store keeps the same boundary** (ADR-0007, BE-01/BE-03): one `RideLogPort::append` is one SQLite transaction that returns after commit, the ride tables are insert-only, and a crash leaves the uncommitted transaction rolled back rather than a half-visible ride. A settings write is its own transaction and returns only after commit (NFR-32, NFR-33).

### 2.4 Where the pause rule lives

LIVE-12 / WKT-12 / ACT-02 are three requirements describing one policy, so the policy exists once, in `sb-domain/src/pause.rs`:

| Rule | Expressed as |
|---|---|
| step the target to 20 % of the current target, hard, no floor | `stepped_down(Watt) -> Watt` — truncating, so the paused value is never above 20 %; a 60 W target becomes 12 W; a 5 W target becomes 1 W |
| pause freezes the workout clock and remaining time | `RideSession::ride_time()` returns the frozen value and `resume()` shifts the monotonic origin by the paused interval |
| prompts suppressed while paused | `Pause::suppresses_prompts()` — true while paused **and** through the lead-in |
| resume restores the full target immediately, no ramp | `Pause::on_resume` returns the value to write; the use case writes it in one command |
| 5 s lead-in that no tap cancels | `RESUME_LEAD_IN`, exposed as `Resume { lead_in_ends }` and ended only by `tick()` |

Nothing in the UI computes 20 % or 5 s. The shell forwards `pause()`/`resume()` and renders what the domain returns, which is what keeps LIVE-12's numbers from drifting between the phone and the laptop (PLT-03).

### 2.5 Errors, panics, logging

* `DomainError` for a violated invariant (a programming error at the call site); `PortError` for the world; `AppError` composes both and answers `is_retryable()` for the UI.
* A port never panics on a device condition; it returns `Unsupported`/`Rejected`/`Disconnected`. Panics are reserved for "this cannot happen" in the composition root.
* No crate logs except at the edges; the connection log (DEV-10) is a domain record written through a port, not a `println!`.

### 2.6 Where the async runtime lives

Only inside `sb-adapter-ble` (and, later, the bridge and sync adapters). `tokio` is an **optional** dependency gated by the `ble` feature, so a default `cargo test --workspace` builds no runtime and needs no radio. This is the single largest simplification in the baseline: it removes async colouring from the domain, the ports, the use cases and every test double.

---

## 3. Enforcement

`scripts/check-architecture.sh` runs `cargo metadata --format-version 1 --no-deps` and hands the result to `scripts/arch-rules.py`. No network, no build, ~0.1 s.

| Rule | Fails when | Catches in practice |
|---|---|---|
| **R1** exact allowlist | a crate depends on a workspace crate that is not in its `internal` set | `sb-app` importing `sb-adapter-store` |
| **R2** layer order | an inner crate depends on an outer one (or a peer) | `sb-domain` → `sb-ports`, `sb-ipc` → shell |
| **R3** dependency set | a third-party dependency is not in the crate's `external` set | **`sb-domain`'s set growing beyond `{thiserror}`** — the allowlist test the brief asks for |
| **R4** dev edges | a dev-dependency points anywhere but `sb-testkit` | an adapter sneaking into a use-case test |
| **R5** source tokens | a banned token appears in code (doc comments excluded) | `serde` in the domain, `async` in a port, `std::fs` in `sb-app` |
| **R6** NFR-56 | any crate outside `sb-adapter-*` names a radio stack, as a normal **or dev** edge | `btleplug` imported above the port |
| **R7** completeness | a workspace member is missing from the table | a new crate that bypasses the layer design |

Exit code 0 prints `PASS — N crates, M dependency edges, 7 rules`; anything else prints one line per violation with the rule, the edge and the reason the rule exists.

**The checker is itself tested** — NFR-56 asks for a run that proves the gate bites:

```console
$ scripts/check-architecture.sh --self-test
  caught: inner depends on outer (R2)
  caught: sb-domain gains serde (R3)
  caught: sb-app depends on an adapter (R1)
  caught: radio named above the port (R5)
architecture self-test: 4/4 planted violations caught
```

and CI repeats the demonstration on the **real tree**: it appends `serde` to `sb-domain`, runs the gate and fails the job if the gate *passes*.

**CI jobs:** [`.github/workflows/architecture.yml`](../../.github/workflows/architecture.yml) — `architecture` (gate + self-test + `arch-rules.py --check-docs` + planted `serde` R3 violation + planted dev-dependency R4 violation), `test` (`check-command-registry.py` and its self-test — every `#[tauri::command]` in `commands.rs` is in `generate_handler!`, a source-level gate that needs no webkit2gtk, `fmt`, `clippy -D warnings`, `cargo test --workspace`), `ble-adapter` (`cargo check -p sb-adapter-ble --features ble` and `cargo check -p sb-shell-laptop --features ble`, with `libdbus-1-dev`), `shell` (matrix over `apps/*/src-tauri`: `cargo check -p sb-shell-laptop --features shell` and `--features shell,sim` with `webkit2gtk`), `sim` (`cargo check` and `cargo test -p sb-shell-laptop --features sim` with no system libraries, plus a `cargo tree` assertion that the `sim` graph contains neither `sb-adapter-ble` nor `btleplug`). The `ble-adapter`, `shell` and `sim` jobs exist to prove that system libraries are a runner problem and never a design one, and that the simulator and the radio never share a build. [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) — `design`: IPC types regenerate to no diff (Q5 = b), token CSS regenerate-to-no-diff and token lint (Q6 = b), component-coverage gate and generator self-test (Q8 = a); no live Penpot read (Q7 = a). `e2e`: `cargo test -p sb-shell-laptop --features sim --test three_tap` — the three-tap path (`Start workout` → `Choose` → `GO` → running) over `sb-adapter-sim` with no webview (Q9 = a, NFR-64, PLT-15, NFR-31), on Linux at every PR (Q10 = b). [`.github/workflows/platforms.yml`](../../.github/workflows/platforms.yml) checks Linux, Windows and Android on every PR (Q10 = b); [`.github/workflows/licences.yml`](../../.github/workflows/licences.yml) checks the repository licence files and prints the dependency licence inventory (NFR-60, Q12 = a).

**What the gate does not catch** — say it plainly:

* a port whose *behaviour* leaks a technology (a `String` that is really a file path, a `u64` that is really a socket timeout) — allowed by the type system, caught by review;
* a domain function that is pure but wrong (that is what `sb-domain`'s unit tests are for);
* a new module placed in the wrong crate when both crates are already allowed to hold it — the layer rule bounds the damage, it does not name the file.

---

## 4. First slice (W1): pair, one setpoint, append samples

Proven on real code, not sketched:

```
pair(&mut dyn TrainerPort, 4 s)
  └─ scan → prefer controllable → connect → request_control        DEV-01, DEV-05, PLT-15

RideSession::open(trainer, log, clock, RideId)
  ├─ apply_target(PercentFtp(88), 200 W) → 176 W → TrainerPort::set_target   WKT-19
  ├─ pump(64)  → drain poll_sample → one RideLogPort::append (one fsync)     DATA-01, NFR-02
  ├─ pause()   → 40 W, clock frozen                        LIVE-12
  └─ resume()  → 200 W at once, 5 s lead-in               LIVE-12
```

| Piece | Where |
|---|---|
| the traits | `sb-ports/src/{trainer,ride_log,clock,remembered}.rs` |
| the use cases | `sb-app/src/{pairing,session,memory}.rs` |
| the doubles | `sb-testkit/src/lib.rs` (`FakeTrainer`, `InMemoryLog`, `ManualClock`) and `sb-testkit/src/{settings,remembered}.rs` |
| the tests | `sb-app/tests/slice.rs` — 9 tests, no device, no runtime, no sleep |
| the real store | `sb-adapter-store` + `tests/ride_log.rs` + `tests/settings_sqlite.rs` + `tests/remembered_sqlite.rs` — reopen, recover, finalise, all port contracts |
| the real radio | `sb-adapter-ble` — FTMS parser unit-tested; transport type-checked against `btleplug` 0.13 |

What the tests assert, in requirement terms: a controllable trainer pairs and reaches `Ready`; a read-only trainer pairs with `control == false` and still records (DEV-01); nothing found is `NoTrainer`, not a panic; a 88 % target resolves to 176 W of 200 W and is written once (WKT-19); five samples produce **one** durable append (NFR-02); pause writes 40 W for a 200 W target and freezes the clock, resume writes 200 W and the clock continues (LIVE-12); a timeout is retryable and a permanent rejection is not (ERG-01); finishing twice returns the same summary and refuses further samples (DATA-02).

Deliberately not in the slice: the settling window and the D1/D2 detection rules (§9.3 — they need the detection loop of W2), notices, the workout plan model, history and export. Their homes are already fixed by the table: §9.3's rules belong in `sb-domain` next to `SetpointMachine`; notices in `sb-domain` + `sb-ipc`; the plan in `sb-domain`.

---

## 5. Where each wave lands

| Wave | Scope | Crates touched | New crate |
|---|---|---|---|
| W1 | dev/pairing, setpoint, ride storage | domain, ports, app, adapter-ble, adapter-store, shell | — |
| W2 | live view, ride execution, pause dialog, fault simulator | domain (detection, notices), app, ipc, shell, `ui/` | `sb-adapter-sim` |
| W3 | library and planning | domain (plan, templates), app, adapter-store (templates) | — |
| W4 | summary and export | domain (summary), adapter-export (FIT/TCX) | — |
| W5 | sync | adapter-sync (transport), app | — |
| W6 | cluster | domain (session roles), adapters (`openraft`, `loro`), new `sb-cluster` crate at L3 | `sb-cluster` |
| W7 | TV | `ui/` only, no core change (CAP-09: no protocol logic, no local state) | — |

The cluster is the only wave that adds a layer-3 crate with a runtime; it arrives behind ports exactly as the radio did, which is why W6 does not move anything in `sb-app`.

---

## 6. Decisions on record

| ADR | Decision | Primary references |
|---|---|---|
| [0001](adr/0001-stack-rust-core-tauri-webui.md) | Rust core, Tauri v2 shell, web UI; Slint and Dioxus considered and rejected | §15, §13.1 |
| [0002](adr/0002-hexagonal-and-enforced.md) | Hexagonal architecture, enforced by a CI dependency gate | PLT-18, NFR-56 |
| [0003](adr/0003-one-device-port.md) | One port for every device; radios only in adapters | PLT-18, Q7, NFR-56 |
| [0004](adr/0004-append-only-native-log.md) | Append-only native log is canonical; every other format is an export | DATA-01, DATA-11, DATA-12 |
| [0005](adr/0005-synchronous-ports.md) | Ports are synchronous; the async runtime is an adapter detail | derived from 0002, 0003 |
| [0006](adr/0006-pause-rule-in-domain.md) | The 20 %/5 s pause rule is domain policy, not UI logic | LIVE-12, WKT-12, ACT-02 |
| [0007](adr/0007-local-store-sqlite.md) | The local store is SQLite — a database with schema and migrations, not JSON documents | §15, PLT-17, Q20 |
| [0008](adr/0008-watts-axis-in-profile.md) | The full profile carries a watts axis beside `% FTP`; `WorkoutProfileDto` carries the base FTP the heights were computed against | §8.3, WKT-04, WKT-16 |
| [0009](adr/0009-speed-recorded-raw.md) | A speed reading is recorded raw in the ride record (`Sample.speed_kmh`, migration 4) and surfaced on no v0.1 screen, summary or DTO | DEV-02, DEV-04, DATA-01, LIVE-01 |
| [0010](adr/0010-source-priority-and-failover-marker.md) | Per-metric source priority resolves the displayed source (`<device>:<metric>`); the ERG loop regulates on the control device's own power (`ergRegulatesOn`, no Power Match); a mid-ride change writes one `SourceSwitch` marker (migration 5) | DEV-04, DATA-05, ERG-01 |
| [0011](adr/0011-remembered-devices.md) | Remembered devices are typed rows in the settings database (migration 6) behind `RememberedDevicesPort`; the shell reconnects them by id at app start without a scan, restoring the last successful role assignment and listing a missing device as named `lost` | DEV-11, PLT-15, NFR-31 |
| [0012](adr/0012-reconnect-backoff.md) | A lost control link reconnects on the domain `ReconnectLadder` (1, 2, 4, 8 s then the 15 s cap on the monotonic clock), re-requests FTMS control, re-applies the last target through the ERG-01/ERG-03 path, keeps one ride running with the device shown `reconnecting`, and records every attempt in the ride's reconnect log for BE-20 | DEV-07, DEV-05, ERG-01, ERG-03 |
| [0013](adr/0013-gap-records.md) | A sample gap is declared after twice the expected period, recorded with start, end, cause (`no_sample`, `link_lost`, `os_suspended`) and the named missed samples in the insert-only `ride_gaps` table (migration 7), stored beside the samples and never interpolated; `SessionHost::gaps` exposes it, a suspended stack is `os_suspended` | DEV-06, NFR-06, DATA-01, DATA-14, PLT-22 |
| [0014](adr/0014-connection-log.md) | The per-ride connection log is a typed `ConnectionLogEntry` projection of the state machines' own event lists (device moves, setpoint attempts, fault decisions, notice transitions, reconnect attempts) in the insert-only `ride_connection_log` table (migration 8); both exports (JSON and plain text, canonical tab-separated line format) render the same entry list in `sb-adapter-export`, and `Shell::export_connection_log` reads the stored record (no v0.1 screen entry) | DEV-10, ERG-04 |
| [0015](adr/0015-control-mode-memory-and-switch.md) | The mode memory is `settings.control_mode` written once at Start and carried into the next ride, never rewritten by a switch or fallback; the ride header keeps the immutable start mode and source; SIM → ERG resolves the momentary plan target (ramp position kept, 20 % hold while paused) and runs the ordinary §9.4 retry ladder when refused; one `ModeSwitch` intervention per effective switch; a trainer without simulation control refuses SIM with the reason and stays in ERG | WKT-17, WKT-18, DEV-08, NFR-58, §8.8 |
| [0016](adr/0016-free-ride-sim-resistance.md) | A free ride is a `free_ride` flag on the immutable ride header (migration 9): `start_free_ride` opens a SIM session with no plan and no target (one release, no setpoint write, mode memory untouched), `set_resistance` writes `ResistancePercent` 0…=100 % through `TrainerPort::set_resistance` (FTMS `0x04`), the live readout is the free-ride shape (`freeRide`, `resistanceLevel`, no overview/graph/remaining/progress) and the summary carries `freeRide: true` with empty zones and intervals and no Sweet Spot line; a workout after a free ride is a new ride | WKT-26, LIVE-11, WKT-23, DATA-01, DATA-02 |
| [0017](adr/0017-workout-template-files.md) | The library is the folder `<data-dir>/workouts/`: one JSON v1 file per template behind `LibrarySourcePort` in `sb-adapter-store` (the only crate that gains `serde`/`serde_json`), `version` required and unknown fields denied, the file stem is the template id, validity is the domain's `WorkoutTemplate::validate` and failed files are **counted only**; the four starter sessions of §8.12 are embedded seeds written once on a fresh store (migration 10's `library_seed` row) so a deleted starter stays deleted; `WorkoutLibraryDto` carries `loadedCount`/`failedCount` | WKT-01, WKT-02, WKT-13, WKT-24, Q21, Q22 |
| [0018](adr/0018-planned-list.md) | The planned list's local half: `planned_entries` and the one-row `last_ridden` in SQLite (migration 11) behind `PlannedEntryPort`; the list is every entry dated today or later ordered by date, an entry whose template is gone stays listed with `available: false` and is not choosable; `preselect_workout` applies §8.6 — today's first available entry, else the last workout ridden (written at ride start), else the first template; "today" is the shell's local calendar date via `chrono` (`local_date`), passed to the clock-free use cases | WKT-20, §8.6, §8.10, PLT-15 |
| [0019](adr/0019-plan-checksum.md) | The adjusted plan carries a deterministic `PlanChecksum` (FNV-1a 64-bit over block order, durations, targets, cadence and repeat count; the FTP scale is excluded so WKT-19 never changes it), exposed as `PlanDto.checksum`; the flow remembers the previewed value, `GO` refuses a mismatching plan (`DomainError::PlanChecksumMismatch`, a bug guard) and executes the previewed plan object, and the ride header records the checksum in `ride_headers.plan_checksum` (migration 12) | WKT-10, WKT-07, WKT-08, BE-03, NFR-59 |
| [0020](adr/0020-ftp-change-next-boundary.md) | A confirmed FTP edit is stored at once (`Settings::set_ftp`, one transaction) and reaches the session through `SessionHost::set_ftp`: a `Selected` plan is re-priced at once, a running planned ride parks the new base and re-bases its `FtpScale` at the next segment boundary (executor boundary or `Next`) with the running block's target and every written setpoint untouched and `n = n0 + d` carried over, a free ride follows at once, the running snapshot reports the base in force until the boundary and the ride header stays immutable; `Shell::set_ftp` / Tauri command `set_ftp` are the confirmed write, `save_settings` stays the pre-ride stepper | WKT-16, NFR-33, WKT-09, WKT-19, DATA-13, PLT-17 |
| [0021](adr/0021-unfinished-ride-recovery.md) | An unfinished ride is the newest stored ride without a `ride_finalisations` row (migration 13; `finalise` writes it once, idempotent; pre-migration rides count as finalised). At app start recovery reads the ride to its last committed batch and records one `app_restart` gap per source from its last committed sample to the restart time (wall clock since the header start, never before the last sample) — no synthetic sample, no second gap on a second start; the ride is offered as `HomeDto.unfinishedRideId` (`Resume` / `Start fresh`), `go` and `start_free_ride` are refused while it waits, `Resume` continues the same ride id (recovered samples, ride clock at the restart time) and rebuilds a planned ride's executor from the stored executed plan (`ride_plans` / `ride_plan_blocks`, migration 14, insert-only, written with the header in one transaction by `open_planned_ride`) and the interventions up to the restart (`Next`, `ScaleStep`, `ModeSwitch`, `EndedBy`) — restoring block, target, mode, scale and remaining time and writing the ERG setpoint at resume, while a plan-less pre-migration record and a free ride resume with no plan — and `Start fresh` appends `EndedBy(athlete)` at the restart moment and finalises it | DATA-01, DATA-02, NFR-02, PLT-15 §8.6 |

---

## 7. Known limits of this baseline

* **One device for the BLE adapter.** `sb-adapter-ble` is type-checked against `btleplug` 0.13 and its FTMS parser is unit-tested, but scan/connect/set-target have not run against a trainer. That is W1 acceptance, not an architecture gap; the port contract does not change if the transport turns out to need a fix.
* **The laptop bridge does not exist yet** (W2). It is an adapter behind the same port by design (PLT-18), and `sb-shell-laptop`'s `select_trainer()` is the one line that will choose it.
* **The store is one SQLite database, not a file log.** §15 is decided — **SQLite**, a database and not JSON documents (2026-12-16, Q20, ADR-0007): BE-01 added the database, its schema and numbered migrations and the settings port/adapter; BE-03 moved the ride record into its insert-only tables (header, device roles, interventions, samples) behind `RideLogPort`, replacing the `.jsonl` adapter. `sb-adapter-store` is the only crate that names `rusqlite` (its row above and `TABLE`); `sb-domain` and `sb-app` hold the ride-header and intervention values but still contain no serde, no SQL and no file path (the gate bans `std::fs`/`std::path` in `sb-app`).
* **`ui/` is a placeholder.** The web UI has no architecture of its own yet beyond "it speaks `sb-ipc` over Tauri commands and never sees a domain type".
* **The cluster (W6) is unrepresented** beyond the row above; it is designed at its wave, from openraft and a CRDT crate, never from a hand-written protocol (PLT-20, §13).
