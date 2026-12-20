# PO prioritisation — Bluetooth integration after v0.1.6

**Role:** PO · **Date:** 2026-12-20 · **Next role:** Architect (`t_9564906a`) — architecture, plan and implementation cards.
**Scope of this file:** feature priorities only. No code, no kanban cards, no Penpot writes.
**Inputs read:** `docs/roadmap.md`, `docs/requirements.md` (CAP-01 DEV-01…DEV-13 and ERG-01…ERG-04, CAP-02, CAP-04, CAP-07), `docs/planning/v0.2-implementation-plan.md`, the frozen design record under `docs/penpot/`, `main` at `89a45fc` (v0.1.6) and OpenProject project 135 (full dump 2026-12-20, 408 work packages, md5 `c3db08505d5676bb49d8c084cf4056a4`).

## 1. The target picture — what the operator can do at the end

At the end of the Bluetooth integration the operator rides on the **Linux laptop** with the real **Wahoo Kickr, Garmin HR strap and Favero Assioma pedals over BLE**, without any external tool:

1. The app states whether BLE is available on this device before it calls a radio (PLT-12).
2. A **Pair device** surface scans, lists every nearby trainer and sensor with its kind, and the operator picks what to pair — the trainer first, then heart rate, power, cadence and speed independently (DEV-01, DEV-02).
3. A **Devices** surface shows one row per device with role, state, read-only badge, missing FTMS characteristics and signal; the operator assigns roles, sets the per-metric source priority (power from the Assioma first, the Kickr second), sees the resolved source and forgets a device (DEV-01, DEV-04, DEV-05).
4. A read-only trainer (FTMS without Control Point) is paired and labelled, its ERG and resistance controls are disabled with the reason, and the ride still records (DEV-01).
5. A ride runs over the radio: ERG and SIM control, the setpoint ladder, pause/resume, free ride with manual resistance (ERG-01…ERG-04, DEV-08, WKT-26).
6. A dropped link reconnects on the 1/2/4/8 s ladder capped at 15 s, re-requests control, re-applies the last target and never creates a second ride; gaps are stored with start, end and cause and never interpolated (DEV-06, DEV-07).
7. Remembered devices are **connected before the first tap**: from a cold start the primary path holds in at most three taps (`Start workout` → `Choose` → `GO`); a missing device is named on the check screen and costs one extra tap (DEV-11, PLT-15).
8. The per-ride connection log is exported from the app as JSON and as plain text (DEV-10, PLT-10).
9. Every one of these behaviours is proven in CI **without hardware**: the BLE adapter passes the port-contract suite against a fake radio, not just `cargo check` (PLT-18, NFR-56, NFR-64); a hand-ridden run on the Kickr confirms it, it is not the only test.

## 2. Where `main` stands — merged work and what is missing

### 2.1 Merged and Closed in OpenProject

- **`sb-adapter-ble`** (BE-13, BE-14, follow-up ADR-0009): `btleplug` behind the feature `ble`; FTMS `0x1826` (Feature `0x2ACC`, Indoor Bike Data `0x2AD2`, Control Point `0x2AD9`), sensors `0x180D`, `0x1818`, `0x1816` (heart rate, cycling power, CSC with speed), read-only labelling, target power, manual resistance (`0x04`), notifications multiplexed per `SourceId(device, metric)`. Feature off by default; the release workflow builds `--features shell,ble,custom-protocol`.
- **`sb-ports` / `sb-app`** (BE-15/16/17/18/19/20): one `TrainerPort` (9 methods) carries trainer and sensors; `DeviceRegistry` with the DEV-05 state machine, `DeviceMemory`, roles and persisted per-metric `SourcePriority` with a `SourceSwitch` marker, the reconnect ladder and target re-apply, `GapTracker`, and the connection log with JSON and plain-text renderings.
- **Shell** (`apps/laptop/src-tauri`): `wire()` selects `BleTrainer` under `ble`; `pair_trainer`, `set_source_priority`, `set_device_role`, `capabilities` are Tauri commands; remembered devices reconnect at open. All flow tests run over `sb-adapter-sim` (trainer + optional sensors + scripted faults).
- **Design record** (DSN-01/02/09): phone `10 Pair device`, `DSN-01 · Pair — scanning / failed / nothing found`, `DSN-01 · Devices — roles and states`, `DSN-01 · Device fault — laptop`, `DSN-01 · Source switch — laptop ride`, `L08 Devices` — frozen in `docs/penpot/`. No Penpot work; the record is the design input.

### 2.2 What is missing for a real Bluetooth integration (named, not designed)

| Area | Finding on `main` |
|---|---|
| Testability without hardware | The `ble-adapter` CI job is `cargo check` only (`sb-adapter-ble --features ble`, `sb-shell-laptop --features ble`); no test runs the BLE adapter code, only its parser/encoder unit tests. `sim` and `ble` are mutually exclusive, so the simulator build never touches the radio adapter. No fake BLE central exists. |
| Scan / pairing surfaces | No scan-list command: `pair_trainer` scans and silently connects the first controllable trainer; a sensor id can only reach `connect_device`, which exists on `Shell` but is **not** a registered Tauri command. `pairTrainer` in `ui/src/ipc.ts` is called by no screen. |
| Devices / roles / priority surfaces | No Devices route or screen; the nav item `Devices` is inert. `set_source_priority` and `set_device_role` have no caller in the UI; the resolved source and `ERG regulates on …` exist in DTOs and have no control. `DiscoveredTrainer` carries `id`, `name`, `controllable` only — no kind or role, so a scan list cannot label trainer vs HR vs power vs CSC without extending the port vocabulary. |
| Capability state | `capabilities()` exists and is used once as a boot probe; its `ble` flag is not rendered anywhere. PLT-12 is versioned v0.4. |
| Reconnect DEV-07, gaps DEV-06 | Implemented and tested against the simulator only (BE-18/19). Nothing has exercised the BLE adapter's link-loss path; the radio-level behaviour is asserted, not verified. |
| Connection log DEV-10 | Record and both exports exist (BE-20); `export_connection_log` is on `Shell` but not a Tauri command and has no UI entry. PLT-10 is v0.4. |
| Shell / release | The release builds `shell,ble`, but there is no smoke run of the BLE-enabled build and no packaged-binary check of the radio path. |
| Platform paths | Linux laptop only (PLT-02 S1 Closed). No `apps/phone` (PLT-01 v0.4), no Windows client (PLT-02 S2 story New), iOS deferred. PLT-18 names a laptop bridge adapter; the tree wires direct BLE in the Tauri core and ADR-0003 records that as the laptop adapter. |
| Tracker lag (not this card) | The v0.2 History & Export rows (DATA-03…05, 07…09, ANA-10, ANA-12) are merged and released in app v0.1.3–v0.1.6 but still `New` in OpenProject; this card changes no status. |

## 3. The prioritised order — the Bluetooth release is `v0.3 — Every trainer`

OpenProject version **v0.3 — Every trainer (143)** becomes the Bluetooth integration release. v0.2 (History & Export) is delivered in the tree (BE-32…BE-44, UI-24…UI-31 merged, app v0.1.3–v0.1.6); v0.3 as written holds one live feature (DEV-13) that cannot be built without ANT+. No new work package is created: the rows below are re-targeted.

| Rank | Feature (WP) | Title | Release before → after | Priority before → after | Why |
|---|---|---|---|---|---|
| 1 | PLT-18 (431) | One device port; the identical port-contract suite once per adapter | v0.1 → v0.3 | High → High | The boundary holds, its acceptance clause does not: only the simulator runs the contract suite. A fake radio behind the adapter comes before any surface, or every card below is unverifiable without hardware. |
| 2 | DEV-01 (311) | Discover and pair BLE trainers (FTMS); report missing characteristics; read-only labelling | v0.1 → v0.3 | High → High | Adapter and `pair_trainer` merged, but there is no scan list and no pair screen; the trainer is the first device the operator pairs, and the read-only report has no surface. |
| 3 | DEV-02 (312) | Discover and pair BLE sensors (HR, power, cadence, speed) independently of the trainer | v0.1 → v0.3 | High → High | The adapter connects HR/power/CSC, but `connect_device` is not a command and no screen can list or pick a sensor; without it the Garmin strap and the Assioma pedals never reach the app. |
| 4 | DEV-04 (314) | Roles, per-metric source priority and the resolved source | v0.1 → v0.3 | High → High | Registry and resolution are merged; the operator-facing half ("the operator sets in the app", "show the resolved source", two trainers at once) has no surface. |
| 5 | PLT-12 (425) | Detect and state client capabilities (BLE available on this device) | v0.4 → v0.3 | High → High | The pairing surface must say whether this device has BLE before the first device call; the command exists only as a boot probe whose `ble` flag is unread. |
| 6 | DEV-10 (320) | Per-ride connection log exportable as JSON and plain text | v0.1 → v0.3 | High → High | Record and both renderings are merged (BE-20); the row moves so the feature is complete with its export entry (rank 7) rather than half-shipped. |
| 7 | PLT-10 (423) | Local diagnostics — the connection log's export entry | v0.4 → v0.3 | Normal → High | DEV-10 (must) has no observable export: `export_connection_log` is not a command. On a radio the log is the only evidence; the slice needed here is the log export, not replication state (v0.5). |
| 8 | PLT-15 (428) | Three-tap start from cold start; the 3 + 1 path when a device is missing | v0.4 → v0.3 | High → High | The acceptance of remembered BLE devices is this path: devices `ready` before the first tap, and a missing sensor named on the check with one extra tap to pair it. |
| 9 | DEV-13 (323) | One peripheral reachable over more than one transport | v0.3 → Backlog (145) | High → Low | CAP-01 AC9 needs a BLE **and** ANT+ peripheral; DEV-03 is `Backlog` and the operator has no ANT+ stick. Parked beside DEV-03 and DEV-12; `must` in the requirements stays recorded, this card records the release state. |

## 4. Coverage by already merged work

| Feature (WP) | OpenProject | Merged on `main` | Still open |
|---|---|---|---|
| DEV-05 (315) | Closed, v0.1 | Registry and the DEV-05 state machine; device lines in Home, pre-ride and session DTOs (BE-15) | The Devices surface that shows every state belongs to rank 4. |
| DEV-06 (316) | Closed, v0.1 | `GapTracker`, stored `RideGap` with cause, OS-suspended/resumed notes (BE-19); simulator tests | Radio-level gap behaviour is verified by rank 1. |
| DEV-07 (317) | Closed, v0.1 | Reconnect ladder 1/2/4/8/15 s, control re-request, target re-apply, one ride (BE-18); simulator tests | Radio-level reconnect is verified by rank 1. |
| DEV-08 (318) | Closed, v0.1 | ERG↔SIM switch in both directions, start-mode memory (BE-21) | — |
| DEV-11 (321) | Closed, v0.1 | Remembered devices in the store, reconnect at app start (the adapter runs one short scan for a remembered id), last role restored (BE-17) | The acceptance is rank 8 (PLT-15). |
| ERG-01…ERG-04 (324–327) | Closed, v0.1 | Setpoint state machine and retry ladder, D1/D2 fault rules, automatic resolution, log entries (BE-09/10/11/20) | Radio-level verified by rank 1. |
| DEV-03 (313), DEV-12 (322) | New, Low, Backlog | — | Untouched; not part of this release. |
| DSN-01 (801) | New, v0.1 | Frozen design record in `docs/penpot/`; Penpot is paused | No Penpot work, no version change. |

## 5. Open product questions

**Q-BLE-1. How far does the Bluetooth release reach — which client ships it?**
- **(a) Linux laptop only; the phone is the next release (recommended).** Testable on the Kickr, Assioma and Garmin already on hand; PLT-01, PLT-21 and PLT-22 stay in v0.4.
- (b) Laptop and Android phone in the same release — pulls PLT-01, PLT-21 and PLT-22 into v0.3 and adds the Android build loop and the permission flow to the critical path.
- (c) Laptop and Windows in the same release — pulls PLT-02 S2 and needs a Windows machine nobody has yet.

**Q-BLE-2. How is the BLE path accepted without hardware in CI?**
- **(a) A fake radio inside `sb-adapter-ble`, test-gated, so the real adapter runs the port-contract suite in CI (recommended).** Exercises the radio code, not just compilation; the hand ride on the Kickr confirms it.
- (b) A separate fake adapter crate beside `sb-adapter-sim` — keeps the radio crate untouched, but no line of the real adapter is exercised and it stays compile-checked only.
- (c) No seam: CI keeps `cargo check` for `ble`, acceptance is a by-hand ride — cheapest now, radio regressions stay invisible until a ride fails.

**Q-BLE-3. What shape do the pairing surfaces take?**
- **(a) One `Pair device` screen (scan → nearby list with kind and `Pair`) plus a `Devices` screen for roles, priority and Forget — the frozen DSN-01 / `10` / `L08` record (recommended).** Pre-ride stays a check, not a setup surface; two routes, two jobs.
- (b) Fold scan and pair into the pre-ride check only — no new route, but roles and priority have no home and the check stops being a check.
- (c) One Devices screen with an inline scan — one route, but empty, scanning and listed states share one surface and the first-run pair has no guided path.

**Q-BLE-4. What does a manual scan do when several devices answer?**
- **(a) The operator picks explicitly; nothing is auto-connected on a manual scan, only remembered devices reconnect at start (recommended).** Matches DEV-04 (two trainers, one control) and DEV-11.
- (b) Keep today's auto-pick of the first controllable trainer and pick sensors manually — one tap less for the trainer, but the operator cannot choose between two trainers at the desk.
- (c) Auto-connect every device the scan finds — fastest, but the app would claim a neighbour's trainer and pair a strap the athlete did not mean.

**Q-BLE-5. Where does the connection log get its export entry?**
- **(a) A `Connection log` row in Settings (diagnostics) with `Export JSON` and `Export text` through the native save dialog, like the ride export (recommended).** The log is reachable when a radio misbehaves; PLT-10 is raised to High for this slice.
- (b) Command only, no UI; the diagnostics screen arrives in v0.4 — satisfies the code half and leaves the operator with no way to get the file.
- (c) No export in this release; the log stays in the store for tests — cheapest, but DEV-10's export sentence stays unobservable.

**Q-BLE-6. What happens to ANT+ and DEV-13?**
- **(a) Stay parked in `Backlog` with DEV-03 and DEV-12 until an ANT+ stick exists (recommended).** A BLE-only client has no second transport to choose between.
- (b) Buy an ANT+ USB stick now and pull DEV-03 and DEV-13 into the release after this one.
- (c) Build DEV-13's transport-neutral half now (transport on the device entry, operator choice) and accept CAP-01 AC9 with BLE only — edits the acceptance criterion for hardware nobody owns.

## 6. Explicitly not part of the Bluetooth integration

- **ANT+ FE-C (DEV-03)** and **vendor trainer services (DEV-12)**: both `could` in `Backlog`; the operator has no ANT+ stick.
- **Multi-transport identity (DEV-13)**: parked in `Backlog` (rank 9).
- **Calibration (DEV-09)**: withdrawn; not the product.
- **Android app (PLT-01), setup/permission screen (PLT-21), background recording (PLT-22), Windows client (PLT-02 S2)**: stay v0.4 — BlueZ asks no runtime permission, and a phone is a second client, not part of the laptop's radio path.
- **Device trust pairing between the operator's own devices (PLT-06…PLT-08, DSN-13 QR / six-digit code)**: v0.5. `Pair device` here pairs a BLE peripheral, not a peer; the two "pair" words must not be mixed.
- **Local cluster, lease, election and the TV client**: CAP-08 (v0.5), CAP-09 (v0.6).
- **Sync (CAP-06), backup/restore (DATA-10), schema migrations (PLT-09)**: v0.4.
- **Power Match**: out of scope by DEV-04; the trainer regulates on its own power.
- **Analysis (CAP-05 closed), NP/IF/TSS (DATA-14)**: not computed here.
- **Penpot work**: paused since 2026-12-20; the frozen `docs/penpot/` record and `docs/requirements.md` govern the surfaces.

## 7. What this card wrote to OpenProject (project 135)

Two identical full dumps were taken before the first write (md5 `c3db08505d5676bb49d8c084cf4056a4`, 408 work packages); one writer, every PATCH carried `lockVersion`, every row was read back and the final dump differs in exactly these nine rows and no other.

| WP | Feature | Field | Before → after |
|---|---|---|---|
| 431 | PLT-18 | version | v0.1 — Ride (138) → v0.3 — Every trainer (143) |
| 311 | DEV-01 | version | v0.1 — Ride (138) → v0.3 — Every trainer (143) |
| 312 | DEV-02 | version | v0.1 — Ride (138) → v0.3 — Every trainer (143) |
| 314 | DEV-04 | version | v0.1 — Ride (138) → v0.3 — Every trainer (143) |
| 425 | PLT-12 | version | v0.4 — Connect (140) → v0.3 — Every trainer (143) |
| 320 | DEV-10 | version | v0.1 — Ride (138) → v0.3 — Every trainer (143) |
| 423 | PLT-10 | version, priority | v0.4 — Connect (140) → v0.3 — Every trainer (143); Normal → High |
| 428 | PLT-15 | version | v0.4 — Connect (140) → v0.3 — Every trainer (143) |
| 323 | DEV-13 | version, priority | v0.3 — Every trainer (143) → Backlog (145); High → Low |
