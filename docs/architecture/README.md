# StatsBiker — architecture documentation (arc42)

**Status:** architecture baseline, restructured in the twelve arc42 chapters · **Reviewed against `origin/main`:** 2026-12-29 (merge `9b81fa3`)

**Source of truth for behaviour:** [`../requirements.md`](../requirements.md). This document never restates a requirement; it says where the requirement lives and how the structure is kept. Requirement IDs (`PLT-…`, `DATA-…`, `CLU-…`, `NFR-…`) and ADR numbers are links into the requirement set and the decision record.

**Companion documents**

- [`adr/`](adr/) — the architecture decision records, ADR-0001 … ADR-0023 (§9).
- [`full-store-export.md`](full-store-export.md) — the contract of the full-store document, format 3 (§6.6, §8.7).
- [`migrations.md`](migrations.md) — schema version, pre-migration backup and rollback (§6.5, §8.6).
- [`components.md`](components.md) — the per-crate detail that used to sit inside the crate table (§5).
- [`../style-guide.md`](../style-guide.md), [`../design-system/tokens.json`](../design-system/tokens.json), [`../design-system/component-contract.md`](../design-system/component-contract.md) — the UI contract (PLT-14).
- [`../roadmap.md`](../roadmap.md) and [`../planning/`](../planning/) — release plan and per-slice plans.
- The crate table of §5 is parsed by [`scripts/arch-rules.py`](../../scripts/arch-rules.py) (`--check-docs`) and must stay identical to its `TABLE`; see §10.2.

---

## 1. Introduction and goals

StatsBiker is a single-athlete, local-first home-trainer application (requirements §1). It records a ride from a smart trainer and sensors as an append-only time series, executes folder-based workouts, shows the ride as a graph over time, and keeps a complete local replica of the athlete's data on every device — the laptop, the Android phone and any paired cluster peer — with no server anywhere (PLT-06, Q1).

**Goals that shape the architecture** (the authoritative text is in the requirement set):

| Goal | Where the requirement stands | Architectural answer |
|---|---|---|
| Robust device connection and one device port | DEV-01 … DEV-13, PLT-18, NFR-56 | one `TrainerPort` and one host-probe port; all radios behind adapters (§5, §8.2) |
| The ride as canonical, append-only record | DATA-01, DATA-02, DATA-11 | insert-only SQLite ride tables; every other format is an export (§8.3, §8.6) |
| Workouts, planning and execution in the domain | CAP-03, WKT-01 … WKT-29 | plan model, setpoint machine and pause policy live in `sb-domain` (§8.1, §8.4) |
| The same data on every client | PLT-03, DATA-10, CLU-20 | one `sb-ipc` DTO surface, one shared shell library, complete local replicas (§4, §5) |
| Convergence without a server | PLT-06, CLU-20 … CLU-23, NFR-61 | peer-to-peer replication over the LAN trust channel, HLC last-writer-wins, tombstones (§6.4, §8.9) |
| A binding design system on both clients | PLT-14, NFR-23, NFR-30 | tokens and component contract in `docs/design-system/`, token lint and component gates in CI (§8.10) |
| Test automation as a merge gate | NFR-64 | pure domain tests, use cases over `sb-testkit`, port-contract suites, simulator e2e, 80 % line gate (§8.12, §10.2) |

The operator has settled the stack (Rust core, Tauri v2 shell, web UI — §15, ADR-0001), the hexagon enforced in CI (PLT-18, NFR-56, ADR-0002), one port for all devices (PLT-18, Q7, ADR-0003), the append-only native record (DATA-11, ADR-0004), SQLite as the local store (Q20, ADR-0007) and the removal of the server in favour of direct convergence between paired devices (PLT-06, Q1, CLU-20 … CLU-23).

## 2. Constraints

**Technical constraints**

- **One Cargo workspace, one version source:** `[workspace.package] version` in [`Cargo.toml`](../../Cargo.toml) (the release workflow bumps it; no version number is repeated in these docs), Rust edition 2024, `rust-version` 1.88.
- **Clients:** Tauri v2 shell over a shared Rust shell library (`sb-shell-core`) plus a web UI (`ui/`, TypeScript/Vite, no Cargo manifest). The laptop app (`sb-shell-laptop`) and the Android app (`sb-shell-phone`) are the two shipped app roots; `ui/dist` is the single web bundle, embedded through Tauri's `custom-protocol` feature.
- **Platform order:** Linux → Android → Windows → Google TV → iOS (NFR-18, PLT-01, PLT-02). Linux and Android ship in v0.1; Windows is checked in CI and follows; macOS is not a target while no Mac exists; iOS is deferred (PLT-01); the TV client is `could` (CAP-09, TV-10).
- **No server, no login, one athlete:** peer-to-peer product, local store per device, no accounts or tenancy (Q6, Q8, Q1; requirements §10).
- **Local store:** one SQLite database per data directory (`rusqlite` in `sb-adapter-store` only), schema versioned by `PRAGMA user_version`, numbered migrations 1–37 (ADR-0007, PLT-09, §6.5).
- **Radio:** BLE FTMS through `btleplug` in `sb-adapter-ble` (plus the Android JNI entry under the `ble` feature); a deterministic simulator `sb-adapter-sim` behind the same port (NFR-26); no ANT+ adapter in the tree (DEV-03 is `could`, §11).
- **Network:** blocking `ureq` + rustls for sync uploads in `sb-adapter-sync`, TCP + mutual TLS in `sb-cluster`; no async runtime outside the two adapters that own one privately (`sb-adapter-ble`, and `sb-cluster`'s session lane behind its `session` feature) (ADR-0005, §8.5, Q63 = a).
- **Secrets:** only in the OS keystore behind `SecretPort` (`keyring` / Android native keystore), never in the store or in the full-store document (Q41, SYNC-09, §8.8).

**Organisational and process constraints**

- Everything lands through a pull request on a protected `main` with signed commits and conventional commit messages ([`../../README.md`](../../README.md#contributing)).
- The hexagonal layer rules are enforced in CI (`scripts/check-architecture.sh`, ADR-0002) and are not a review convention.
- The 80 % line coverage gate, the token lint, the component-contract gate, the IPC-type regeneration gate, the licences check and the SonarQube Cloud scan run per pull request (§10.2).
- Design values live in one place: `docs/design-system/tokens.json` (the penpot catalogue is offline since 2026-12-20, so the chart tokens are hand-maintained until it is back — a documented exception); the style guide is binding (PLT-14).

**Conventions adopted**

- Rust formatting and lints: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Documentation is English, requirement IDs are cited instead of restated; requirement text is German-operator-driven English in `docs/requirements.md`.
- Release numbering is 0.x minors only, patch increments on every release by the release workflow (no 1.0; requirements §1, [`../../README.md`](../../README.md#releases-and-versioning)).

## 3. Context and scope

StatsBiker is used by one athlete on his own devices; all external systems are optional or local.

```
           athlete
              │
   ┌──────────▼───────────┐          BLE (FTMS, HR)          ┌──────────────────────┐
   │  StatsBiker laptop   │◀────────────────────────────────▶│ trainer, HR strap,   │
   │  sb-shell-laptop     │                                  │ power pedals         │
   │  (Linux / Windows)   │                                  └──────────────────────┘
   └──────┬───────┬───────┘
          │       │  home WLAN: mDNS / NSD discovery, TCP + mTLS trust channel
          │       │  protocol version 4, replication REP_VERSION 1, session sub-version 1
          │       ▼
          │   ┌──────────────────────┐
          │   │ StatsBiker Android   │──── BLE (FTMS, HR) ────▶ trainer, sensors
          │   │ sb-shell-phone       │
          │   └──────────────────────┘
          │
          │  HTTPS (only for destinations the athlete switches on)
          ▼
   Intervals.icu · Strava · Garmin Connect

   local filesystem: <data-dir>/statsbiker.db, workouts/*.json, backups/*.db
   OS keystore: sync credentials, cluster identity key
```

| External element | Direction | Interface / contract | Requirement |
|---|---|---|---|
| Smart trainer, heart-rate strap, power meter | in / out | BLE over `TrainerPort` (`sb-adapter-ble`, FTMS) | DEV-01 … DEV-13, PLT-18 |
| Paired StatsBiker device (laptop ↔ phone ↔ further peers) | in / out | LAN cluster: discovery, pairing, trust channel, replication (`sb-cluster`, `sb_ports::cluster`, `sb_ports::cluster_replication`) | CLU-01, CLU-20 … CLU-23, PLT-06 |
| Intervals.icu | out (upload), in (activity read, planned workouts, athlete values) | HTTPS via `sb-adapter-sync` | CAP-06, SYNC-01 … SYNC-16 |
| Strava | out (upload) | HTTPS via `sb-adapter-sync` | SYNC-11 |
| Garmin Connect | in (pull-only activity import) | HTTPS via `sb-adapter-sync` | SYNC-10, SYNC-17 |
| Template folder `<data-dir>/workouts/` | in / out | JSON v1 files, one template per file (ADR-0017) | WKT-01, WKT-02 |
| Local store `<data-dir>/statsbiker.db`, `backups/` | in / out | SQLite schema, migrations, full-store document format 3 | DATA-01, DATA-10, PLT-09 |
| OS keystore | in / out | `SecretPort` | SYNC-09, BE-59 |
| The athlete | — | UI (web bundle) over the Tauri command surface | PLT-14, PLT-15 |

**Out of scope** (requirements §10): maps, routes, virtual worlds and 3D, social features, racing and events, training-plan generation and coaching, multi-sport recording, payments/accounts/multi-tenant hosting. Sync to map-bearing services is in scope; building maps is not.

## 4. Solution strategy

1. **Hexagonal layers, enforced.** Layer 0 `sb-domain` (pure policy and data), layer 1 `sb-ports` (traits over domain types), layer 2 `sb-app` (use cases) and `sb-testkit`, layer 3 adapters and `sb-ipc`, layer 4 `sb-shell-core` (shared shell library, composition root), layer 5 the two app roots (`sb-shell-laptop`, `sb-shell-phone`). Dependencies only point inwards; `scripts/arch-rules.py` fails CI on any edge outside the allowlist (ADR-0002, §10.2).
2. **Synchronous ports, no runtime in the core.** Every port method is synchronous; an adapter that needs an executor owns it privately (ADR-0005). The domain, ports, use cases and tests need no async runtime; `tokio` is an optional dependency of `sb-adapter-ble` and — behind its `session` feature, on by default — of `sb-cluster`'s session lane only (§8.5, Q63 = a).
3. **One device port.** All trainer/sensor access — BLE, simulator, future bridge adapters — goes through `TrainerPort`; no radio stack is named outside `sb-adapter-*` (PLT-18, NFR-56).
4. **Store: SQLite with numbered migrations.** Ride tables are insert-only; settings, sync, import and cluster tables are mutable work/state rows (ADR-0004 as amended by ADR-0023, ADR-0007). Every schema change is a new numbered migration; opening a store runs the pending migrations inside a write transaction after a pre-migration backup (§6.5, §8.6).
5. **Contracts instead of ad-hoc formats.** `sb-ipc` is the only place a ride becomes JSON for the UI (types generated to `ui/src/ipc.generated.ts`); the full-store document (format 3) and the migration/backup contract are written specifications in this directory.
6. **One shared shell library for both clients.** `sb-shell-core` holds the composition root `wire()`, the session owner and its 1 Hz tick thread, the device I/O lanes, the clock adapter and the Tauri command surface (`commands.rs`, `run(context)`); the laptop and phone app roots only hand their Tauri context in and carry the platform project (ADR-0022, BE-88 … BE-90, BE-100, BE-101).
7. **Peer-to-peer cluster, no server.** Device identity, trust list and replication state live in the local store (migrations 35 and 36); paired devices converge directly over the LAN trust channel. Protocol version 3 refuses a peer on any other version (`protocol version`) before any replication frame flows; changes are chunked at 1900 raw bytes (`REP_CHUNK_RAW_BYTES`) and applied with HLC last-writer-wins, rides append-only, deletions as tombstones (§6.4, §8.9). A ride record replicates once, at its finalisation: an unfinished ride has no replication meta row, and migration 41 drops the rows earlier builds left for it.
8. **One design contract for both clients.** `docs/style-guide.md` (PLT-14) plus `docs/design-system/tokens.json` and the component contract; tokens are generated to CSS and linted against literals in the UI (§8.10).

## 5. Building block view

### 5.1 Workspace layout and layers

There are sixteen workspace members in one Cargo workspace — fourteen crates under `crates/` (the shared shell library `sb-shell-core` at layer 4 among them) and the two app roots under `apps/laptop/src-tauri` and `apps/phone/src-tauri` at layer 5 — plus the web-asset package `ui/`. The arrow is the dependency direction and it only ever points inwards. **Layers: 0 domain, 1 ports, 2 application, 3 adapters/ipc, 4 shell library, 5 shell app root** (D-APK-2, BE-88, BE-90).

```
L5  sb-shell-laptop ── apps/laptop/src-tauri ── app root: lib.rs (run()), main.rs, window
L5  sb-shell-phone  ── apps/phone/src-tauri  ── app root: lib.rs (run(), mobile_entry_point), main.rs (desktop preview), tauri.conf.json, gen/android/
      │
      └── L4  sb-shell-core ── crates/sb-shell-core ── composition root, session owner, I/O lanes, SystemClock, command surface (commands.rs, run(context))
                │
                ├── sb-ipc (serde, serde_json, ts-rs) ─────┐
                ├── sb-adapter-ble (btleplug) ─┤
                ├── sb-adapter-sim ────────────┤
                ├── sb-adapter-store (rusqlite)┤
                ├── sb-adapter-sync ───────────┤
                ├── sb-adapter-secret ─────────┤
                ├── sb-adapter-export ─────────┤
                ├── sb-adapter-android ────────┤
                ├── sb-cluster (LAN) ──────────┤
                │                              │
L2              ├── sb-app ────── use cases ───┤
                │     │                        │
L1              │     ├── sb-ports ────────────┤
                │     │      │                 │
L0              │     │      └── sb-domain ◀───┘  (every edge above ends here)
                │     └── sb-domain
                └── sb-testkit  (dev-dependency only, never in a binary)

ui/  ── web assets, no Cargo manifest, speaks only sb-ipc DTOs
```

### 5.2 Crate table (checked against `TABLE` by CI)

Each row is one workspace member or the `ui/` package: its layer, its one-sentence responsibility, the exact set of internal workspace crates it may depend on, its exact third-party dependency set, and a link to the detailed responsibility and baseline record in [`components.md`](components.md). This table is parsed by `scripts/arch-rules.py --check-docs`; the layer and dependency cells must equal `TABLE` in the same commit (Q14 = b, §10.2).

| Crate | Layer | Responsibility | Allowed internal deps | Third-party deps (pinned) | Baseline |
|---|---|---|---|---|---|
| `sb-domain` | 0 | Pure ride domain: values and units (`Watt`, `Target`), the ride record, plan, checksum and content hash, execution/setpoint/fault/reconnect/gap/notice/pause/scaling/zone/template/summary/export rules and the sync vocabulary. No I/O, no clock, no runtime, no serialiser. | **none** | `thiserror` | [component notes](components.md#sb-domain) |
| `sb-ports` | 1 | The ports a use case calls and an adapter implements — trainer, host capabilities, ride log, settings, clock, store export and restore, schema, sync, secrets, files, cluster and replication — expressed over domain types, synchronous, with one `PortError`. | `sb-domain` | `thiserror` | [component notes](components.md#sb-ports) |
| `sb-app` | 2 | Use cases over the ports: pairing and device management, `RideSession` and `SessionHost`/flow, workout library and import, planned list, history and detail, summary, export, duplicates and retention, backup/restore, schema, sync, cluster device management and replication glue. | `sb-domain`, `sb-ports` | `thiserror` | [component notes](components.md#sb-app) |
| `sb-testkit` | 2 | Test doubles and the shared port-contract suites for every port (in-memory log/store/settings, fake trainer and probe, fake Intervals.icu server, fixtures, cluster replication kit). Dev-dependency only, never in a product binary. | `sb-domain`, `sb-ports` | — | [component notes](components.md#sb-testkit) |
| `sb-ipc` | 3 | The serialisable command/event/DTO surface for the web UI: rides, plans, summary, history, export, sync, schema, settings and cluster state. The only crate where a ride becomes JSON; the TypeScript types in `ui/src/ipc.generated.ts` are generated from it. | `sb-domain`, `sb-app` | `serde`, `serde_json`, `ts-rs` | [component notes](components.md#sb-ipc) |
| `sb-adapter-ble` | 3 | `btleplug`/FTMS behind `TrainerPort` (scan, connect, control, target, gear), the host capability probe, `NoRadio` for builds without a radio and the Android JNI entry under the `ble` feature. | `sb-domain`, `sb-ports` | `thiserror`, `btleplug`, `tokio`, `tokio-stream`, `jni` | [component notes](components.md#sb-adapter-ble) |
| `sb-adapter-sim` | 3 | Deterministic fault simulator behind `TrainerPort` (fixed sample profile, scripted connect/drop/delay/malformed faults, SIM gear writes, sim host probe); no radio, no clock, no I/O. | `sb-domain`, `sb-ports` | — | [component notes](components.md#sb-adapter-sim) |
| `sb-adapter-store` | 3 | The local SQLite store behind the ports: settings, remembered devices, planned entries, the insert-only ride record, sync/import/cluster tables, numbered migrations 1–37 (schema version 37), the full-store export and the restore. | `sb-domain`, `sb-ports` | `rusqlite`, `serde`, `serde_json` | [component notes](components.md#sb-adapter-store) |
| `sb-adapter-sync` | 3 | Destination policy and the HTTP clients behind the sync ports: Intervals.icu upload and reads, Strava upload, Garmin Connect pull-only import (blocking `ureq` + rustls, `fitparser`, `flate2`). | `sb-domain`, `sb-ports` | `ureq`, `fitparser`, `flate2` | [component notes](components.md#sb-adapter-sync) |
| `sb-adapter-secret` | 3 | The OS keystore behind `SecretPort` (`keyring` on the desktop, the Android native keystore behind the Android target) and `NoKeystore` for builds without one; no plain-text fallback. | `sb-ports` | `keyring`, `keyring-core`, `android-native-keyring-store`, `jni` | [component notes](components.md#sb-adapter-secret) |
| `sb-adapter-android` | 3 | Android host probes and bridges behind the ports: permission/state probe (`HostCapabilitiesPort`), recording foreground service, screen-awake window flag, app exit, and the JNI cluster/NSD and radio bridges. | `sb-ports` | `jni` (0.22, Android target only) | [component notes](components.md#sb-adapter-android) |
| `sb-adapter-export` | 3 | Ride exports behind the export ports: CSV, TCX, FIT, connection-log JSON/text, sync-audit and error-report exports, atomic file writes, backup files and the diagnostics read. | `sb-domain`, `sb-ports` | `rustyfit`, `embedded-io` | [component notes](components.md#sb-adapter-export) |
| `sb-cluster` | 3 | LAN cluster adapter behind `sb_ports::cluster` and the replication traits: mDNS/NSD discovery, TCP with mutual TLS and pinned self-signed certificates, six-digit SPAKE2 pairing, trust handshake/keepalive, and the replication engine (protocol version 3: inventory/digest, chunked change transfer, ack, HLC last-writer-wins, tombstones, protocol-version refusal; protocol 4 adds the two session frames `SessHello` / `SessMsg` with their session sub-version refusal). Its `session` feature (on by default) carries the Cluster-Session lane's dependencies — `openraft` 0.10, `loro` 1.21 and a private current-thread `tokio` runtime; `session.rs` is the lane with its openraft node and `session/raft.rs` the in-memory log store, state machine, JSON RPC envelope and `RaftNetworkV2` over the trust link (CS-04; Q62 = a, Q63 = a). | `sb-domain`, `sb-ports` | `mdns-sd`, `rcgen`, `rustls`, `serde`, `serde_json`, `spake2`, `sha2`, `hkdf`, `getrandom`, `openraft`, `openraft-rt-tokio`, `loro`, `tokio`, `futures-util`, `socket2` | [component notes](components.md#sb-cluster) |
| `sb-shell-core` | 4 | The shared shell library (layer 4): composition root `wire()`, the session owner and its 1 Hz tick thread, the device I/O lanes, `SystemClock`, the Tauri command surface (`commands.rs`, 103 `#[tauri::command]` forwarders behind `run_blocking`) and the one `run(context)` every app shell starts. | `sb-domain`, `sb-ports`, `sb-app`, `sb-ipc`, `sb-adapter-store`, `sb-adapter-export`, `sb-adapter-sync`, `sb-adapter-secret`, `sb-adapter-ble`, `sb-adapter-sim`, `sb-adapter-android`, `sb-cluster` | `chrono` (local calendar date, WKT-20, BE-24), `rustix` (free-space read of the diagnostics storage facts, BE-78), `tauri` (the window builder and the command forwarders, optional under the shell feature, BE-89), `tauri-plugin-dialog` (native OS save/open dialog, optional under the shell feature — Q32 = c, BE-38, UI-44), `zbus` (the session-bus D-Bus client of the laptop's screen-awake inhibition, optional under the shell feature, Linux target only, issue 659) | [component notes](components.md#sb-shell-core) |
| `sb-shell-laptop` | 5 | Laptop app root: `lib.rs` hands this crate's `tauri::generate_context!()` to `sb_shell_core::run`, `main.rs` is the desktop entry and `--version`; features `shell`, `ble`, `sim`, `custom-protocol`. | `sb-shell-core`, `sb-domain`, `sb-ports`, `sb-app`, `sb-ipc`, `sb-adapter-store`, `sb-adapter-export`, `sb-adapter-sync`, `sb-adapter-sim` | `tauri`, `tauri-build` (build script only), `chrono` (the FIT start-stamp parse in tests/history_export.rs, BE-44) | [component notes](components.md#sb-shell-laptop) |
| `sb-shell-phone` | 5 | Phone (Android) app root: `run()` with `mobile_entry_point`, desktop preview `main.rs`, `tauri.conf.json` (no `version`; identifier `de.xy8000.statsbiker`, `minSdkVersion 24`) and the committed `gen/android/` project. | `sb-shell-core` | `tauri`, `tauri-plugin-dialog` (direct dependency, Android gradle bridge), `tauri-build` (build script only) | [component notes](components.md#sb-shell-phone) |
| `ui/` | — | Web assets (TypeScript/HTML) served by Tauri. **Not a crate**: no Cargo manifest and no vocabulary from the core except `sb-ipc` DTOs over Tauri commands. 48 screen modules in `ui/src/screens/` and 43 component modules in `ui/src/components/` (2026-12-27); tokens and component contract in `docs/design-system/`, rules in `docs/style-guide.md`. | — | npm toolchain | [component notes](components.md#ui) |

**Adding a crate** is a checklist, not a judgement call:

1. pick the layer it belongs to — an adapter if it touches a device, a file, the network or a clock;
2. add it to the `TABLE` in [`scripts/arch-rules.py`](../../scripts/arch-rules.py) with its `internal` and `external` allowlists;
3. add a row to the table above in the same commit (CI checks the table against `TABLE`, Q14 = b);
4. `scripts/check-architecture.sh` must pass, or the commit is not ready.

**Crates named by the requirement set but not in the tree** (keep the table honest): `sb-adapter-bridge` (PLT-18's laptop bridge adapter — its row enters the table when the crate enters the tree), `sb-shell-tv` in `apps/tv/` (TV client, v0.6, CAP-09) and `sb-shell-node` in `apps/node/` (reserved for v0.5+, Q11 = b). Both `apps/tv/` and `apps/node/` hold a README only ([`../../apps/README.md`](../../apps/README.md)).

**The `ui/` package** is not a crate: it has no Cargo manifest and no core vocabulary except `sb-ipc` DTOs over Tauri commands. On 2026-12-27 it holds 48 screen modules under [`../../ui/src/screens/`](../../ui/src/screens/) and 43 component modules under [`../../ui/src/components/`](../../ui/src/components/); the design contract is [`../style-guide.md`](../style-guide.md) with [`../design-system/component-contract.md`](../design-system/component-contract.md) (PLT-14, §8.10).

## 6. Runtime view

### 6.1 First slice: pair, one setpoint, append samples

Proven on real code (the W1 slice; the port and use-case names have not changed):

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
| the tests | `sb-app/tests/slice.rs` — no device, no runtime, no sleep |
| the real store | `sb-adapter-store` + `tests/ride_log.rs` + `tests/settings_sqlite.rs` + `tests/remembered_sqlite.rs` — reopen, recover, finalise, the port contracts |
| the real radio | `sb-adapter-ble` — FTMS parser unit-tested; the adapter's logic passes the port contracts over the in-memory fake radio (`--features ble,fake-radio`, BE-45); transport type-checked against `btleplug` 0.13 |

### 6.2 One tick and one transaction

The shell ticks at 1 Hz. One tick is one `RideSession::pump` → one `RideLogPort::append` → one SQLite transaction that returns after commit. That is how NFR-02's "at most one second lost" is a structural property. A ride is finalised by a separate, idempotent transaction (`finalise`); a read (`read(ride)`) returns committed samples only (§8.3).

### 6.3 Command path at the shell edge

Every Tauri command in `crates/sb-shell-core/src/commands.rs` is `async`, forwards through `run_blocking` (`spawn_blocking`) and takes `startup.shell(2 500 ms)?` on its blocking thread (ADR-0022). `Shell` holds no state mutex: one session-owner thread owns `ShellInner` and works a FIFO inbox (`Msg::Command`, `Msg::Tick`); the poller thread fills a newest-per-source `PollCache`; target writes and reconnect attempts run on the stateless I/O lanes (`sb-setpoint` 1-deep latest-wins, `sb-device` FIFO). Start-up runs `Startup::open_bounded` (at most 500 ms wait, then `Ready`, `Opening` or a readable `Failed(ErrorDto)`). `scripts/check-command-registry.py` (run in the `workspace tests` job of `.github/workflows/architecture.yml`) fails if a `#[tauri::command]` function is not in the one `generate_handler!` of `sb_shell_core::run(context)` or if an app root carries a second command list.

### 6.4 Cluster pairing, trust and replication

`sb-cluster` implements the LAN cluster behind `sb_ports::cluster` and `sb_ports::cluster_replication`:

- **Discovery:** mDNS (`mdns-sd`) on the desktop, Android NSD through the bridge in `sb-adapter-android`.
- **Pairing:** six-digit SPAKE2 code with a 120 s window rolling every 30 s; ten wrong codes invalidate the session; the exchange pins the self-signed device certificate (SHA-256 fingerprint).
- **Trust channel:** TCP + mutual TLS (`rustls` 0.23, `aws-lc-rs`, `rcgen` certificates), keepalive and the pinned certificate per paired peer. Identity (`cluster_self`) and the trust list (`cluster_peers`) are device-local rows (migration 35), excluded from the full-store document. One loop thread per installed link polls its reads (`LINK_READ_TICK`) and writes from a bounded outbound queue in slices (`OUTBOUND_PUMP_BYTES`, at most `LINK_WRITE_TIMEOUT` blocked on a full window), with the session outbox and the 1 s `Ping` ahead of a replication batch; the loop ends a channel silent for the 5 s lost-silence window itself and the reconnect driver dials only a peer without an installed link (`sb_domain::cluster_link::link_redial_due`, issue 669).
- **Protocol:** `CLUSTER_PROTOCOL_VERSION` = 3 (version 2 added the five `Rep*` frames; version 3 adds the joiner's `PairAck`, CLU-02, issue 544); a peer announcing any other version is refused with `protocol version` (`Refuse { reason: "protocol version" }`) before any replication frame flows. Replication frames (`Rep*`) carry the replication sub-version `REP_VERSION` = 2 (version 2 adds the `link` and `upload` kinds to the digest set); `REP_CHUNK_RAW_BYTES` = 1900.
- **Replication engine** (`sb-cluster/src/replication.rs`): inventory and digest exchange, change transfer in chunks, acknowledgement, per-peer cursor. A first-contact catch-up goes out in bounded batches of `PUSH_BATCH_FRAMES` frames per step, the next step continuing from the cursor (issue 669; plan §4.4 step 3 lets a `Ping` stand between two entries). Replicated entity kinds are `ride`, `setting`, `template`, `planned`, `link` and `upload` (the link record of one destination and the converged per-ride upload state, `docs/planning/cluster-sync-plan.md` §10). Ordering is a hybrid logical clock; equal instants break ties deterministically. Rides are append-only; the same `ride_id` with different content keeps the local ride and records a conflict note with a SHA-256 digest. A deletion travels as a tombstone (`cluster_replication_tombstones`) — final for ride, setting and upload; a template or planned entry may return with a strictly newer HLC; the two link-state kinds travel upsert-only. A link record that stops naming this device releases the credential: the store drops the credential and queue rows in the same transaction and the service deletes the keystore entry before it continues. Replaced values are recorded in `cluster_replication_replaced`. Unpairing removes the peer and its cursor (`ON DELETE CASCADE`) and stops replication immediately (CLU-22). Live session roles (election, mirroring, lease — CLU-01 … CLU-19) are still open (§11).
- **Cluster log (PLT-20, CLU-01, issues 639, 670 and 738):** the service keeps an in-memory ring of `CLUSTER_LOG_LIMIT` = 256 named events (`sb_ports::cluster::ClusterLogKind`: `linkRestored`, `linkLost`, `paired`, `pairingRefused`, `unpaired`, `syncState`, `dialFailed`, `sessionFormed`, `sessionAdopted`, `leaderChanged`, `joinRefused`, `sessionFault`, `pairingStarted`, `pairingCodeRejected`, `sessionQuorum`, `sessionMember`, `sessionPermit`), read newest first through `DiagnosticsDto.clusterLog` (newest 50 and the total). Every link and session transition carries its cause in `reason` (issue 670): the link-lost cause from the link loop's exit (`peer closed`, `read error`, `frame error`, `write error`, `keepalive silence`, `refused: <refusal word>`, `disconnect`, `replaced`; the debounced silence of an installed link reads `keepalive silence`; a link installed over a live link records `linkLost` with reason `replaced`), the link-restored origin (`paired`, `dial`, `inbound`), the dial failure word (`not nearby`, `unreachable`, `tls error`, `hello failed`, `no reply`, `unexpected frame`, `refused: <refusal word>`), the leader-change basis (`weight_election`, `owner_loss_fallback`) and the join refusal word (`protocol version`, recorded as `joinRefused` when a peer's `SessHello` carries another session sub-version). Issue 730: the `syncState` entry names the cause of the new CLU-23 word — `pending <count>` for `syncing` (the unconfirmed change count), `no link` for `degraded`, `blocked` for `error`; `synced` carries no reason. Issue 738: the reason carries a detail tail after `, ` — a `linkLost` appends `last seen <age> ago` (milliseconds under 1 s, floored seconds from there, `age_phrase`), a `dialFailed` appends `attempt <n>` (the redial backoff's failed attempts plus one, read under the state lock; cleared on a successful install), a `pairingRefused` names `code expired` or `code cancelled` (`cancel_pairing` records it for this device's own name), `pairingStarted` records the opened window for this device, `pairingCodeRejected` names `wrong code, <n> attempts left`, and a `syncState` names `no link` | `blocked` | `pending <n>` | `not converged` followed by `pending <n>` (when non-zero and not already the head) and `converged <age> ago` or `never converged` from `last_converged_at_ms`; the first observation of a peer is logged too. The session lane reports its lifecycle events (`sessionFormed`, `sessionAdopted`, `leaderChanged`, plus issue 738's `sessionQuorum` on the held/lost transition and first observation with `members <n> of <q>`, `sessionMember` on the join/leave of the live membership set with `role <role word>`, and `sessionPermit` on every permit answer except `Unchanged`: `granted`/`renewed` `fence <n>`, `refused` `no quorum` | `not permitted` | `no permit`, `failed` `no quorum` | `not committed`, `released`; `GrantRefusal::word()` lives in `sb-domain`) in a queue on its handle, carrying an optional state word; the service drains it into the ring and stamps the entries with the injected clock. A consecutive repeat of the identical event (same kind, device, state and reason) collapses into the newest one and keeps its instant, so a repeating transition cycle cannot bury the newest cause; the ring stays at 256. No cluster-log line carries a link measurement (NFR-55).
- **Session lane supervision (issue 676, CLU-03, CLU-06):** the lane thread is supervised (`supervise_session_lane` in `session.rs`). Three faults end a run of the lane: a panic of the lane thread (the supervisor's `catch_unwind` boundary — reason word `panic`), the openraft core task stopping under a running lane thread (`Raft::wait` ends with `WaitError::ShuttingDown`; a panic inside openraft is caught by its tokio task and does not unwind the thread — reason word `core`), and a runtime or node that cannot start (reason word `start`). Each fault publishes the lane's `error`, clears the derived session state (session block, role, quorum, fence holder, write gates, link levels, proxied readings — it reads unavailable, never the stale block of the dead lane), records one `sessionFault` entry in the cluster log and starts the lane again after a backoff of `SESSION_LANE_RESTART_MIN_MS` = 500 ms doubling up to `SESSION_LANE_RESTART_MAX_MS` = 8 s, without an app restart. The in-memory log store, the state machine, the session document and the shadow log live on the handle's shared side (`LaneShare`), so the restarted lane resumes its openraft node (vote, log, applied state) instead of starting empty, and it remembers the peers it already said hello to. The rejoin path: `session/raft.rs` sets `Config::allow_log_reversion = Some(true)` — the openraft 0.10 FAQ setting for bringing a pristine node into a running cluster — because the session log is in memory only, so a reopened member returns with an empty log while the survivor still tracks it at the last matched index (the `debug_assert!` of `progress/entry/update.rs`: `follower log reversion is not allowed without allow_log_reversion`); the leader resets that follower's progress and replicates from the start. No session data outlives the process (plan §4.5), so the reversion cannot lose a committed entry; the one-shot `Trigger::allow_next_revert` was rejected (a rejoin gives the leader no reliable restart signal apart from the link flaps). `tests/session_lane.rs` proves both halves on the two-node loopback rig.
- **State surface:** the UI reads paired-peer replication state from `ClusterStateDto.paired[].replication` over the existing `cluster_state` command — no separate command was added.
- **Session lane (CS-01, CS-04, CS-05, Cluster-Session plan §4.4, Q63 = a):** the `session` feature (default) adds `openraft` 0.10 (the maintained Raft implementation, §13.1), `loro` 1.21 (the CRDT that carries the replicated session state, §13.2, Q62 = a) and the lane's own private current-thread `tokio` runtime inside this crate — the async ban is lifted here only, the ports stay synchronous, and the `sim` graph never enables `sb-cluster` so it stays runtime-free. `session.rs` drives the openraft node of `session/raft.rs` (`SessHello` / `SessMsg` of protocol 4, the in-memory log store and state machine, the JSON RPC envelope over the peer's trust link); `session/membership.rs` is the replicated **membership table** (member rows with role, presence, kind and reach points, peripheral rows with owner and active permit, the clean leaves, the one ride id) and `session.rs` derives from it what `ClusterSnapshot.session` publishes: the **session fence** is the log index of the committed leader-change entry, the **quorum per N** is the §8.7.2 table (N = 2 is the pair rule — one voter, the Main, and the Mirror as a non-voting learner; from N = 3 every member is a voter), `no quorum` is derived from the 500 ms heartbeat (three missed beats = lost) and recovers without a click, and a clean leave reconfigures N. The **on-demand write permit** (CS-06, CLU-07) rides on the same log: `PermitRequest` (the owner asks when it has something to write), `PermitGrant` (the leader grants it at the next fence — the grant entry's log index — valid for 3 s), `PermitRenew` (only while values change: the fence stays, the expiry moves), `PermitRelease` and `PermitExpire`, one permit per peripheral, the active-permit column of the inventory row as the permit table of the snapshot. The owner's door is `write_verdict` over the committed row (only the owner, only at the current fence — a stale fence is refused — only while valid and with a quorum), and the lane publishes one **write gate** per owned or claimed peripheral that closes within 200 ms on a failed renewal, quorum loss, expiry, release or a lost ownership claim. The remaining session cards (CS-11..CS-14) land on top of it. `session/state.rs` is the replicated session document (CS-09, CLU-08/CLU-09): one `loro` document per session — the session words the Main writes, the adjusted plan object, the last-writer-wins settings / athlete / desired values (PLT-17), the event list keyed by unique id with the Main's applied marks, the owner-published inventory rows, scores and 1 Hz metric series (120 s window). The lane gossips increments as `SessMsg { kind: "crdt" }`, ticks the document at 1 Hz (sequence, tick count, metric window) and applies the pending events on the Main; the drop rule of Q19/Q20 is applied to the view (`reconnecting cluster`, the Main dropping a stale secondary value); a late joiner asks the Main for one atomic snapshot over `SessMsg { kind: "sync" }`, shows `joining` until it applied, and discards a truncated snapshot and asks again. CS-07 adds the link measurement: the domain's `LinkMeter` / `ReachMeter` windows (10 s window, 5 min reconnect window, 2 s recompute), `sb-app/src/cluster_measure.rs` as the per-peripheral assembly of the §8.7.1 input table, and in the lane one `SessionRpc::Probe` per linked peer on the beat (its round trip or its loss is the member's own reach), the `Reach` publication into the table and the self-clearing `no eligible Main` warning of §8.7.1 rule 9. CS-08 adds the peripheral inventory and the read-only `KNOWN` section: the shell publishes the device registry's live-linked peripherals from every state publish and the cluster lane refreshes them every pass (≥ 1 Hz), `sb-app/src/cluster_inventory.rs` assembles the `PublishedPeripheral` and `KnownDevice` rows (capability word, kind, protocol, score and measurements), the domain's `record_only` rule raises the `record_only` notice when the ride starts with no controllable trainer and clears it on a late trainer, and `SessionRequest::Known` replicates each member's remembered device list (names, roles, priority only — no control, no score) into `ClusterSessionState.known`. The **actions and the acknowledgement rule** (CS-10, CLU-10, PLT-03) close the slice: a control pressed on any member is one event with a fresh unique id (`sb-domain::cluster_session::action_event_id`) and `SessionLaneHandle::submit_action` answers `ActionOutcome::Applied` once the Main's applied mark reaches this member — nothing is applied locally before it — or `ActionOutcome::NotApplied` after `ACTION_ACK_TIMEOUT_MS` (≈ 5 s) with one quiet `not_applied` notice in the session block and the screen unchanged. Every member records a **shadow log** of the replicated stream (the applied events and the 1 Hz metric samples it saw, under the session's one ride id and for the whole ride); the Main finalises a finished ride **once** from its own log (the ride id, the log digest and row count in the document), and `SessionLaneHandle::finalise_ride` compares a member's shadow log once — `Agreed`, `AlreadyFinalised`, or `Conflict` with the record for the one `ride_connection_log` `notice` row `shadow_log_conflict` (never merged, §7 point 8). CS-11 adds the foreign peripheral use (CLU-16): the owner streams live readings as `SessMsg { kind: "reading" }` with its receipt timestamp and the `via <device>` owner, accepted only from the table's owner of that peripheral and held per (peripheral, metric) with the local receipt instant — `proxied_readings()` answers fresh readings only, and the lease row carries `viaDeviceId` / `viaDeviceName` / `receivedAgeMs` and reads `stale` after `PROXY_STALE_MS` (2 s, LIVE-06) until the first fresh reading clears it. Issue 695 adds the ride mirroring: the starting shell is the ride host and publishes the ride id, the adjusted plan (`PlanDto` JSON), the desired values, the 1 Hz position words (`SessionLaneHandle::position` -> `LaneEvent::Position`, any joined member) and the 1 Hz metric samples into the document through the `ClusterServicePort` forwards; every member reads the document through `session_document()` (`ClusterRideRead` -> `ClusterStateView.session_ride` -> `ClusterSessionDto.ride`), and a mirrored member forwards its existing ride commands as session events/desired values without writing its own trainer. A command from a controller that does not own the peripheral is routed as `SessMsg { kind: "command" }` to the owner, answered at the owner's door (CLU-07: owner, valid permit at the current fence, quorum held) and acknowledged back as `SessMsg { kind: "ack" }` with the command id, verdict word, fence and owner instant (`command_acks()`, bounded ring). At the shell boundary this device's own live readings go out with the owner receipt timestamp (`now - age`), a target write for a control trainer another member owns is routed through `send_command` and its ack completes the ticket, and the proxied streams it consumes record their path in the ride's connection log as a `device` row with `event=proxy via=<device id>` at attach and on every path change; `tests/session_proxy.rs` measures NFR-46 and NFR-47 on the loopback rig and the 2 s stale/resume rule, `crates/sb-shell-core/tests/cluster_proxy.rs` proves the shell wiring and the proxy connection-log rows.

Plan and question history: [`../planning/cluster-mvp-plan.md`](../planning/cluster-mvp-plan.md), [`../planning/cluster-sync-plan.md`](../planning/cluster-sync-plan.md).

### 6.5 Opening the store: backup, migration, journal

Opening a store reads `PRAGMA user_version` inside a `BEGIN IMMEDIATE` transaction, applies the pending migrations 1–37 in their own transactions and records the run in `schema_history`. A **non-fresh** store gets a byte copy first (SQLite online backup into `<data-dir>/backups/`, temp + fsync + rename). A schema version newer than the build knows is refused loudly. `SchemaPort::rollback_pre_migration` puts the newest backup back and reopens the old schema; without a backup it refuses loudly. The full procedure, the manual steps and the failure table are [`migrations.md`](migrations.md).

### 6.6 Full-store export and restore

`StoreExportPort::export_store()` (implemented by `FullStoreExport` in `sb-adapter-store`) runs in one deferred read transaction and emits one deterministic JSON document: every stored table and every raw template file, with `format_version` = 3 (`FULL_STORE_FORMAT_VERSION`). Format 3 adds the `cluster_replication` section (meta rows and tombstones); the operational rows, the device-local cluster identity/trust rows, the device-local cursors and replaced values, and the OS keystore are excluded by rule, and no key material ever appears. The reader accepts versions 1, 2 and 3 and refuses a newer version. Every section, field and order is specified in [`full-store-export.md`](full-store-export.md).

### 6.7 Sync, import and error reporting

- **Sync** (`sb-adapter-sync`, `sb-app/src/sync_*.rs`): Intervals.icu upload and reads (`ureq` 3.6 blocking, rustls), Strava upload, Garmin Connect pull-only import (JSON/FIT via `fitparser`), per-destination switches (all off by default, SYNC-16), field mapping, athlete-value sync, conflict and repair paths; credentials through `SecretPort`.
- **Error reporting** (`sb-shell-core/src/error_hook.rs`, `error_store.rs`; `sb-app/src/error_reports.rs`; `sb-adapter-export/src/error_reports.rs`): the last launch failure is captured without a terminal and shown on the Error reports screen (requirements §8.13).

## 7. Deployment view

**Build and package units**

| Unit | Built from | Artifact | Platform |
|---|---|---|---|
| Laptop app | `sb-shell-laptop` (`apps/laptop/src-tauri`), UI bundle `ui/dist` embedded (`--features shell,ble,custom-protocol`) | `statsbiker-<v>-linux-x86_64.tar.gz` (+ `.sha256`) and `statsbiker-<v>-linux-x86_64.AppImage` (+ `.sha256`) | Linux x86_64 (first target, PLT-02) |
| Android app | `sb-shell-phone` (`apps/phone/src-tauri`), `--features shell,ble`, committed `gen/android/` project | `statsbiker-<v>-android-arm64-v8a.apk` (+ `.sha256`), signed, `minSdkVersion 24` | Android arm64-v8a, sideload only (PLT-01) |
| Windows | `sb-shell-laptop` | check only in the `platforms` workflow | Windows (next target, PLT-02) |
| TV client (reserved) | `sb-shell-tv` when it exists | — | v0.6, `could` (CAP-09, TV-10) |

A red `build` or `android` job blocks the GitHub Release (`.github/workflows/release.yml`, NFR-64); the APK launch gate checks 16 KB page alignment, JNI symbols, the embedded frontend and the signature before upload.

**Runtime topology**

- Every device is an autonomous node: own SQLite store at `<data-dir>/statsbiker.db`, own template folder `<data-dir>/workouts/`, own `backups/`. The laptop's data directory is `~/.local/share/de.lpeters3.statsbiker` (`$XDG_DATA_HOME` honoured); the Android package identifier is `de.xy8000.statsbiker`.
- Paired devices talk directly on the home WLAN (no server, no cloud routing). Each device keeps its own device identity and trust list; a restore into a fresh instance creates a fresh identity and starts replication cursors at 0.
- Outbound internet access happens only for sync destinations the athlete enables; the keystore is the OS one on each device.

**CI topology** (runners, not product nodes): `.github/workflows/ci.yml` (`design and generated-contract gates`, `ui`, `browser` Playwright six-width gate, `e2e` three-tap over sim, `coverage` with the 80 % line gate and Coveralls upload), `.github/workflows/architecture.yml` (`hexagon gate`, `workspace tests`, `ble adapter`, `shell sim`, `tauri shell` matrix over both app roots), `.github/workflows/platforms.yml` (`linux (check)`, `windows (check)`, `android (check, aarch64-linux-android)`, `android (apk, aarch64)`), `.github/workflows/licences.yml`, `.github/workflows/sonar.yml` (OIDC, scan-only), `.github/workflows/release.yml` (`version` → `build` + `android` → `release`).

## 8. Cross-cutting concepts

### 8.1 Domain purity

`sb-domain` and `sb-ports` may not use `serde`, an async runtime, `std::fs`/`std::net`/`std::env`/`std::process`, a clock, `btleplug`, `tauri`, `ureq` or `keyring` (ADR-0002, ADR-0004, ADR-0005; enforced by R3 and R5). The one dependency of `sb-domain` is `thiserror`; `sb-ports` adds nothing beyond it. Wire and storage shapes are adapter-local.

### 8.2 Ports and errors

A port is a trait plus the domain types it speaks — no adapter type, no `String` path, no `serde_json::Value` in a signature. Methods are synchronous, streaming is pull (`poll_sample(wait)`), and one error type crosses the boundary: `PortError` with `is_permanent()` as the retry decision (ERG-01). `DomainError` covers violated invariants, `AppError` composes both and answers `is_retryable()` for the UI. `sb-ipc` is not a port. No crate logs except at the edges; the connection log is a domain record written through a port.

### 8.3 Transactions and unit of work

One `RideLogPort::append` call is one transaction (batch in, commit after `sync_data`, no open begin/commit for a caller). The use case decides the batch size (`RideSession::pump(max)`). Finalising is a separate, idempotent transaction. Reads return committed rows only. In SQLite the ride tables are insert-only; the confirmed `RetentionPort::delete_ride` path (BE-42) writes the `ride_deletions` tombstone and deletes the ride's rows and working sync rows in the same transaction (ADR-0004 as amended, ADR-0023); a ride that was never finalised is discarded through `RideLogPort::discard_ride` (SYNC-18, migration 37) — its rows go in one transaction with **no** tombstone. A settings write is its own transaction. Several instances on one data directory are a supported state (#282, ADR-0022 §9): 3 s `busy_timeout`, `BEGIN IMMEDIATE` with a re-read of `user_version`; BLE contention is an ordinary `lost`/`degraded` device state.

### 8.4 Pause policy in the domain

LIVE-12 / WKT-12 / ACT-02 are one policy, in `sb-domain/src/pause.rs`: the target steps down to 20 % of the current target (truncating, no floor), the workout clock and remaining times freeze, prompts are suppressed while paused and through the lead-in, resume restores the full target at once and starts the 5 s lead-in (`RESUME_LEAD_IN`, ended only by `tick()`). Nothing in the UI computes 20 % or 5 s.

### 8.5 Threading and where the runtime lives

Two adapters own an async runtime privately (ADR-0005 §2): `sb-adapter-ble` (one worker thread + one current-thread `tokio`, optional under the `ble` feature) and `sb-cluster`'s session lane (a current-thread `tokio` runtime for openraft, behind the `session` feature, Q63 = a — its trust and replication path stays blocking on `std::net`). `sb-adapter-sync` uses blocking `ureq`. The shell edge uses `run_blocking` per command and the session-owner/lane threading described in §6.3 (ADR-0022).

### 8.6 Store, schema version and migrations

One SQLite database per data directory; schema changes are numbered SQL files in `crates/sb-adapter-store/migrations/` embedded with `include_str!`; `PRAGMA user_version` is the version (no version table); a shipped migration is never edited. Pre-migration backup, `schema_history`, rollback and failure cases: [`migrations.md`](migrations.md).

### 8.7 Serialisation contracts

- **UI contract:** `sb-ipc` DTOs; TypeScript types in `ui/src/ipc.generated.ts` are regenerated by the `design and generated-contract gates` job and must produce no diff.
- **Full-store contract:** [`full-store-export.md`](full-store-export.md), format 3.
- **Template contract:** JSON v1 files in `<data-dir>/workouts/`, one template per file, unknown fields rejected (ADR-0017).
- **Cluster wire:** protocol version 4 (the two session frames `SessHello` / `SessMsg` on an accepted channel, session sub-version 1) with explicit version refusal; replication sub-version 1 (§6.4).
- **Version contract:** one version source in the root `Cargo.toml`, exported to `ui/src/version.generated.ts`.

### 8.8 Secrets

`SecretPort` is implemented by `sb-adapter-secret`: `keyring` on the desktop and the Android native keystore on the Android target; `NoKeystore` for builds without one. A missing entry reads `None`; an unavailable keystore is the permanent `PortError::SecretUnavailable`; no plain-text fallback and no keyring error value is forwarded. The full-store document carries the credential reference and the key's last four characters only, never the key.

### 8.9 Sync and cluster data

Per-destination switches, queue, per-ride sync state, conflicts, audit log, credentials reference, field mapping, athlete values and import provenance are typed SQLite tables (migrations 20–34). Cluster identity/trust (migration 35) and replication metadata/cursors/tombstones (migration 36; the replaced-value table was dropped by migration 39) are local tables; only meta and tombstones travel in the format-3 document. The HLC never moves backwards, so replication stays correct across clock skew up to 60 s (NFR-61).

### 8.10 UI contract: tokens, style guide, component contract

- [`../style-guide.md`](../style-guide.md) is binding on both clients (PLT-14).
- Token values live in [`../design-system/tokens.json`](../design-system/tokens.json) (115 tokens: core, zone, theme.dark, theme.light) and are generated to `ui/src/theme/tokens.generated.css`; `ui/src/theme/semantic.css` is the hand-written semantic layer. `scripts/check-token-usage.py` rejects literal hex/rgb colours, font sizes, radii and shadows outside the theme files and keeps every `var(--…)` resolvable.
- The component-to-code map is [`../design-system/component-contract.md`](../design-system/component-contract.md) (machine-readable twin `component-contract.json`); `scripts/check-component-coverage.py` guards the baseline.
- The typography, density, notice, chart and motion rules are in the style guide and are not restated here.

### 8.11 Observability and diagnostics

The last launch failure is captured by `sb-shell-core/src/error_hook.rs` and stored in `error_store.rs`, reported on the Error reports screen (`sb-app/src/error_reports.rs`, export in `sb-adapter-export`). Diagnostics (storage facts, logs, sync audit) read through `sb-adapter-export/src/diagnostics.rs` and `sb-ports/src/report.rs`. No telemetry leaves the device.

### 8.12 Testing

Test layers follow the hexagon (NFR-64): pure domain tests with no I/O, clock or runtime; use-case tests over `sb-testkit` doubles; the identical port-contract suite per adapter; two-node loopback replication tests in `sb-cluster/tests/two_nodes.rs`; simulator end-to-end (`--features sim`) and the three-tap path. `scripts/check-coverage.py` gates ≥ 80.0 % total line coverage over the Rust and UI LCOV reports in CI; generated files are the only exclusions.

## 9. Architecture decisions

The decision records stay in [`adr/`](adr/); this table is the index. An ADR is amended in a new ADR, never rewritten in place.

| ADR | Decision | Primary references |
|---|---|---|
| [0001](adr/0001-stack-rust-core-tauri-webui.md) | Rust core, Tauri v2 shell, web UI; Slint and Dioxus considered and rejected | §15, §13.1 |
| [0002](adr/0002-hexagonal-and-enforced.md) | Hexagonal architecture, enforced by a CI dependency gate. **Note (BE-88, D-APK-2):** the shell is two layers — the shared shell library `sb-shell-core` at layer 4 (composition root, session owner, I/O lanes, clock, startup) and the thin app roots above it at layer 5 (`sb-shell-laptop` today, `sb-shell-phone` with PLT-01); R1–R7 are unchanged, only the layer numbers and the crate table moved — no new ADR. **Note (BE-89, D-APK-2/D-APK-3):** the Tauri command surface (`commands.rs`) and the one `run<R: tauri::Runtime>(context)` builder moved into `sb-shell-core` as well; each app root keeps its own `tauri::generate_context!()`, its `run()` and `main.rs`. **Note (BE-90):** the phone app root `sb-shell-phone` (`apps/phone/src-tauri`, PLT-01) joins `sb-shell-laptop` at layer 5 — both thin roots over the same layer-4 library | PLT-18, NFR-56, D-APK-2 |
| [0003](adr/0003-one-device-port.md) | One port for every device; radios only in adapters | PLT-18, Q7, NFR-56 |
| [0004](adr/0004-append-only-native-log.md) | Append-only native log is canonical; every other format is an export. **Amended 2026-12-19 (Q30 = a, BE-42):** immutable while it exists; deletion only through the explicit confirmed path (`ride_deletions` tombstone + rows deleted in one transaction) | DATA-01, DATA-09, DATA-11, DATA-12 |
| [0005](adr/0005-synchronous-ports.md) | Ports are synchronous; the async runtime is an adapter detail | derived from 0002, 0003 |
| [0006](adr/0006-pause-rule-in-domain.md) | The 20 %/5 s pause rule is domain policy, not UI logic | LIVE-12, WKT-12, ACT-02 |
| [0007](adr/0007-local-store-sqlite.md) | The local store is SQLite — a database with schema and migrations, not JSON documents | §15, PLT-17, Q20 |
| [0008](adr/0008-watts-axis-in-profile.md) | The full profile carries a watts axis beside `% FTP`; `WorkoutProfileDto` carries the base FTP the heights were computed against | §8.3, WKT-04, WKT-16 |
| [0009](adr/0009-speed-recorded-raw.md) | A speed reading is recorded raw in the ride record (`Sample.speed_kmh`, migration 4) and surfaced on no v0.1 screen, summary or DTO | DEV-02, DEV-04, DATA-01, LIVE-01 |
| [0010](adr/0010-source-priority-and-failover-marker.md) | Per-metric source priority resolves the displayed source (`<device>:<metric>`); the ERG loop regulates on the control device's own power (`ergRegulatesOn`, no Power Match); a mid-ride change writes one `SourceSwitch` marker (migration 5) | DEV-04, DATA-05, ERG-01 |
| [0011](adr/0011-remembered-devices.md) | Remembered devices are typed rows in the settings database (migration 6) behind `RememberedDevicesPort`; the shell reconnects them by id at app start without a scan, restoring the last successful role assignment and listing a missing device as named `lost` | DEV-11, PLT-15, NFR-31 |
| [0012](adr/0012-reconnect-backoff.md) | A lost control link reconnects on the domain `ReconnectLadder` (1, 2, 4, 8 s then the 15 s cap on the monotonic clock), re-requests FTMS control, re-applies the last target through the ERG-01/ERG-03 path, keeps one ride running with the device shown `reconnecting`, and records every attempt in the ride's reconnect log for BE-20 | DEV-07, DEV-05, ERG-01, ERG-03 |
| [0013](adr/0013-gap-records.md) | A sample gap is declared after twice the expected period, recorded with start, end, cause (`no_sample`, `link_lost`, `os_suspended`) and the named missed samples in the insert-only `ride_gaps` table (migration 7), stored beside the samples and never interpolated; `SessionHost::gaps` exposes it, a suspended stack is `os_suspended` | DEV-06, NFR-06, DATA-01, DATA-14, PLT-22 |
| [0014](adr/0014-connection-log.md) | The per-ride connection log is a typed `ConnectionLogEntry` projection of the state machines' own event lists (device moves, setpoint attempts, fault decisions, notice transitions, reconnect attempts) in the insert-only `ride_connection_log` table (migration 8); both exports (JSON and plain text, canonical tab-separated line format) render the same entry list in `sb-adapter-export`, and `Shell::export_connection_log` reads the stored record; BE-51 adds `connection_log_preview` and `export_connection_log` (atomically writing the log to a chosen path) with the core-built suggested name `YYYY-MM-DD_HHMM_connection-log.<json or txt>` (no screen entry until UI-35) | DEV-10, ERG-04 |
| [0015](adr/0015-control-mode-memory-and-switch.md) | The mode memory is `settings.control_mode` written once at Start and carried into the next ride, never rewritten by a switch or fallback; the ride header keeps the immutable start mode and source; SIM → ERG resolves the momentary plan target (ramp position kept, 20 % hold while paused) and runs the ordinary §9.4 retry ladder when refused; one `ModeSwitch` intervention per effective switch; a trainer without simulation control refuses SIM with the reason and stays in ERG | WKT-17, WKT-18, DEV-08, NFR-58, §8.8 |
| [0016](adr/0016-free-ride-sim-resistance.md) | A free ride is a `free_ride` flag on the immutable ride header (migration 9): `start_free_ride` opens a SIM session with no plan and no target (one release, no setpoint write, mode memory untouched), amended 2026-12-23: `set_gear` writes `GearLevel` 0…=9 through `TrainerPort::set_gear` (FTMS `0x04`, UINT8 0.1), the ERG → SIM switch restores the remembered gear or picks the learned gear ≤ the ERG target (unknown → gear 2), the app learns watts per gear per trainer into `trainer_gear_watts` (migration 26), the live readout is the free-ride shape (`freeRide`, `gearLevel`, no overview/graph/remaining/progress) and the summary carries `freeRide: true` with empty zones and intervals and no Sweet Spot line; a workout after a free ride is a new ride — amended 2026-12-24 (#346): the same SIM gear control governs a **planned ride** too (ERG → SIM against the momentary plan target, start in SIM against the first block's target, the notice `Sim` slot, learning in any SIM phase, `set_gear` accepted-and-shown with no write on a record-only ride, refused in ERG as `GearUnavailableInErg`) and a planned ride's SIM stepper is the gear stepper (the ScaleStepper stays in ERG) | WKT-26, LIVE-11, WKT-23, DATA-01, DATA-02 |
| [0017](adr/0017-workout-template-files.md) | The library is the folder `<data-dir>/workouts/`: one JSON v1 file per template behind `LibrarySourcePort` in `sb-adapter-store` (the only crate that gains `serde`/`serde_json`), `version` required and unknown fields denied, the file stem is the template id, validity is the domain's `WorkoutTemplate::validate` and failed files are **counted only**; the five starter sessions of §8.12 are embedded seeds written once per starter identity — the ledger `library_seed_starters` (migration 27) records each seeded identity, backfilling the four pre-#285 identities for a store carrying migration 10's `library_seed` row — so a later-added starter is written once on upgrade and a deleted starter stays deleted; `WorkoutLibraryDto` carries `loadedCount`/`failedCount` | WKT-01, WKT-02, WKT-13, WKT-24, Q21, Q22 |
| [0018](adr/0018-planned-list.md) | The planned list's local half: `planned_entries` and the one-row `last_ridden` in SQLite (migration 11) behind `PlannedEntryPort`; the list is every entry dated today or later ordered by date, an entry whose template is gone stays listed with `available: false` and is not choosable; `preselect_workout` applies §8.6 — today's first available entry, else the last workout ridden (written at ride start), else the first template; "today" is the shell's local calendar date via `chrono` (`local_date`), passed to the clock-free use cases | WKT-20, §8.6, §8.10, PLT-15 |
| [0019](adr/0019-plan-checksum.md) | The adjusted plan carries a deterministic `PlanChecksum` (FNV-1a 64-bit over block order, durations, targets, cadence and repeat count; the FTP scale is excluded so WKT-19 never changes it), exposed as `PlanDto.checksum`; the flow remembers the previewed value, `GO` refuses a mismatching plan (`DomainError::PlanChecksumMismatch`, a bug guard) and executes the previewed plan object, and the ride header records the checksum in `ride_headers.plan_checksum` (migration 12) | WKT-10, WKT-07, WKT-08, BE-03, NFR-59 |
| [0020](adr/0020-ftp-change-next-boundary.md) | A confirmed FTP edit is stored at once (`Settings::set_ftp`, one transaction) and reaches the session through `SessionHost::set_ftp`: a `Selected` plan is re-priced at once, a running ride is re-priced **at once** (amended 2026-12-27) with the repriced target sent through the setpoint ladder and `n = n0 + d` carried over (20 % hold stands while paused, resume restores the repriced target), a free ride follows at once and the ride header stays immutable; `Shell::set_ftp` / Tauri command `set_ftp` are the confirmed write, `save_settings` stays the pre-ride stepper | WKT-16, NFR-33, WKT-09, WKT-19, DATA-13, PLT-17 |
| [0021](adr/0021-unfinished-ride-recovery.md) | An unfinished ride is the newest stored ride without a `ride_finalisations` row (migration 13; `finalise` writes it once, idempotent; pre-migration rides count as finalised). At app start recovery reads the ride to its last committed batch and records one `app_restart` gap per source from its last committed sample to the restart time (wall clock since the header start, never before the last sample) — no synthetic sample, no second gap on a second start; the ride is offered as `HomeDto.unfinishedRideId` (`Resume` / `Start fresh`), `go` and `start_free_ride` are refused while it waits, `Resume` continues the same ride id (recovered samples, ride clock at the restart time) and rebuilds a planned ride's executor from the stored executed plan (`ride_plans` / `ride_plan_blocks`, migration 14, insert-only, written with the header in one transaction by `open_planned_ride`) and the interventions up to the restart (`Next`, `ScaleStep`, `ModeSwitch`, `EndedBy`) — restoring block, target, mode, scale and remaining time and writing the ERG setpoint at resume, while a plan-less pre-migration record and a free ride resume with no plan — and `Start fresh` appends `EndedBy(athlete)` at the restart moment and finalises it | DATA-01, DATA-02, NFR-02, PLT-15 §8.6 |
| [0022](adr/0022-shell-threading.md) | Threading at the shell edge (review #280): every `#[tauri::command]` is `async` behind `run_blocking` (`spawn_blocking`, gated by `check-command-registry.py`); one session-owner thread (`sb-session`) owns `ShellInner` (no state mutex) and works its FIFO inbox; the 1 Hz tick is a timer posting `Msg::Tick`; the lane performs no blocking device I/O — a 100 ms poller fills a newest-per-source `PollCache`, target writes run on the 1-deep latest-wins `sb-setpoint` lane and reconnect attempts on the FIFO `sb-device` lane, while user-initiated transitions call the port on the command's blocking thread; `sb-app` adds synchronous two-phase `prepare_*`/`complete_*` APIs (target ticket, reconnect job) and keeps the ERG retry ladder; ride commands answer before the BLE ack (`targetW` intent, `writtenTargetW` last acknowledged) and a refused write keeps the intent and arms the ladder (§8.9 C4); BLE control writes have 1 s / RequestControl 2 s deadlines; the UI keeps a ride-intent FIFO (one `step_scale(±1)` per tap, never dropped) with an optimistic scale overlay and a refusal shown in the reserved notice box without unmounting the ride. ADR-0005 stays untouched | #280, WKT-19, WKT-29, WKT-11, WKT-12, NFR-09, ERG-01, §8.9 |
| [0023](adr/0023-sync-tables-not-ride-tables.md) | The sync tables are not ride tables (amends ADR-0004): the `sync_queue`, `ride_sync_state` and conflict rows are mutable work/state rows (conflict field rows insert-only), `sync_audit_log` is append-only with abort triggers, and `sync_switches` / `sync_credentials` are settings rows; ADR-0004's rule stays the rule for the ride tables (insert-only; `DELETE` only through the confirmed `ride_deletions` tombstone path), sync never writes the ride record, and BE-67's confirmed delete clears the ride's working sync rows in the same transaction | DATA-11, SYNC-02, SYNC-05, SYNC-07, SYNC-13, D-V4-11, §6 item 9 |

Notes on the record:

- ADR-0002 is qualified by BE-88 and D-APK-2 (shell = shared `sb-shell-core` at layer 4 plus the app roots at layer 5).
- ADR-0004 is amended 2026-12-19 (Q30 = a, BE-42) and by [ADR-0023](adr/0023-sync-tables-not-ride-tables.md): the sync, import and cluster working tables are not ride tables.
- The cluster replication core (protocol 2, migration 36, format 3) is documented in §6.4, [`../planning/cluster-sync-plan.md`](../planning/cluster-sync-plan.md) and [`full-store-export.md`](full-store-export.md); it has no ADR of its own yet (§11).

## 10. Quality requirements

### 10.1 Quality goals

The quality requirements are the NFR table of [`../requirements.md` §6](../requirements.md) (NFR-01 … NFR-64); this document does not restate them. The architecture addresses them as follows:

| Quality area | Requirement pointers | Architectural mechanism |
|---|---|---|
| Robustness, no data loss | NFR-02, DATA-01, DATA-02 | 1 Hz tick = one transaction; insert-only ride tables; idempotent finalise (§6.2, §8.3) |
| Offline / local-first | PLT-06, PLT-17, CLU-20 | complete local replica on every device; no server dependency |
| Data parity and determinism | PLT-03, NFR-61 | shared `sb-ipc` DTOs and shared shell; HLC never moves backwards; deterministic checksum and content hash |
| Accessibility and design consistency | NFR-23, NFR-27, NFR-30, PLT-14 | style guide, tokens, token lint, component contract (§8.10) |
| Testability and coverage | NFR-64, NFR-56 | hexagonal test layers, port-contract suites, simulator, 80 % line gate (§8.12) |
| Upgrade safety | PLT-09, NFR-24 | schema version, pre-migration backup, rollback, refusal of newer versions (§6.5) |
| Secrets | SYNC-09, Q41 | OS keystore only, reference-only in the full-store document (§8.8) |
| Device-port boundary | PLT-18, NFR-56, PLT-11 | R6 and R5 token bans, one port, every device path an adapter (§10.2) |

### 10.2 Enforcement — what CI checks and what it cannot

`scripts/check-architecture.sh` runs `cargo metadata --format-version 1 --no-deps` and hands the result to `scripts/arch-rules.py`. No network, no build, ~0.1 s.

| Rule | Fails when | Catches in practice |
|---|---|---|
| **R1** exact allowlist | a crate depends on a workspace crate that is not in its `internal` set | `sb-app` importing `sb-adapter-store` |
| **R2** layer order | an inner crate depends on an outer one (or a peer) | `sb-domain` → `sb-ports`, `sb-ipc` → shell |
| **R3** dependency set | a third-party dependency is not in the crate's `external` set | `sb-domain`'s set growing beyond `{thiserror}` |
| **R4** dev edges | a dev-dependency points anywhere but `sb-testkit` | an adapter sneaking into a use-case test |
| **R5** source tokens | a banned token appears in code (doc comments excluded) | `serde` in the domain, `async` in a port, `std::fs` in `sb-app` |
| **R6** NFR-56 | any crate outside `sb-adapter-*` names a radio stack, as a normal or dev edge | `btleplug` imported above the port |
| **R7** completeness | a workspace member is missing from the table | a new crate that bypasses the layer design |

Exit code 0 prints `PASS — N crates, M dependency edges, 7 rules`; anything else prints one line per violation. `--check-docs docs/architecture/README.md` additionally proves that the crate table in §5.2 equals `TABLE` (Q14 = b). `--self-test` plants violations in memory (14 planted checks on 2026-12-30) and audits the token ban table (including the two D-V4-15 socket exceptions, `sb-adapter-sync` and `sb-cluster`, the test-only `sb-testkit` socket, and the async ban lifted for `sb-cluster` alone by Q63 = a — a planted `tokio` session lane there must pass). The `hexagon gate` job of [`.github/workflows/architecture.yml`](../../.github/workflows/architecture.yml) runs the gate, the self-test, the docs check and planted violations on the real tree (a `serde` dependency in `sb-domain`, a dev-dependency in `sb-domain`, and `std::net`/`ureq` imports in `sb-app` and `sb-shell-core`), so a refactor cannot quietly neuter the check.

**What the gate does not catch:**

- a port whose *behaviour* leaks a technology (a `String` that is really a file path, a `u64` that is really a socket timeout) — allowed by the type system, caught by review;
- a domain function that is pure but wrong — that is what `sb-domain`'s unit tests are for;
- a new module placed in the wrong crate when both crates are already allowed to hold it — the layer rule bounds the damage, it does not name the file.

**Other gates on every pull request:** formatting, clippy with `-D warnings`, `cargo test --workspace`, the command-registry check, the BLE adapter jobs, the sim and shell jobs, the UI type check/DOM tests/build, the Playwright six-width layout gate, the simulator e2e, the 80 % coverage gate with Coveralls upload, the licences check, the Android check and APK build, and the scan-only SonarQube Cloud analysis. The details and the required-check list are in [`../../README.md`](../../README.md#coverage) and [`../../.github/workflows/`](../../.github/workflows/).

## 11. Risks and technical debt

- **BLE adapter acceptance on real hardware.** `sb-adapter-ble` passes the port contracts over the fake radio and is type-checked against `btleplug` 0.13, but scan/connect/set-target against a trainer are hardware acceptance, not a CI property. The port contract does not change if the transport needs a fix.
- **Laptop bridge adapter does not exist.** PLT-18's bridge adapter (`sb-adapter-bridge`) is not in the tree; the reserved layer-3 row enters the table when it does.
- **Cluster discovery on Android still drops adverts silently.** The desktop adapter records a dropped advert with its `AdvertIgnoreReason` and the diagnostics report carries it (`cluster_advert`, issue 514); `ClusterDiscovery.kt` `store()` still returns on a missing or unparsable TXT key or a zero port without a reason and the JNI bridge carries no ignore list (`apps/phone/.../ClusterDiscovery.kt`, `crates/sb-adapter-android/src/cluster.rs`).
- **Cluster discovery dials IPv4 only.** `peer_from_resolved` reads `get_addresses_v4()`; an advert that carries only IPv6 link-local addresses is dropped with the visible `no address` reason instead of dialling a scoped IPv6 address (`crates/sb-cluster/src/discovery/linux.rs`, `service.rs` `dial_peer`).
- **Cluster live session roles are partly landed.** `sb-cluster` carries identity, discovery, pairing/trust, trust channel and the replication core (protocol 4, migration 40); the session transport and Raft plumbing (CS-04), the replicated membership table with the quorum per N, the N = 2 pair rule, the session fence, the `no quorum` state, the clean leave and the owner-loss fallback (CS-05, `session/membership.rs`, `ClusterSnapshot.session`) and the on-demand write permit with its fence, the owner's door and the write gates (CS-06), the link measurement with the score, reach and eligibility publication (CS-07), the replicated session document with the late-joiner snapshot (CS-09, `session/state.rs`), the peripheral inventory with the read-only `KNOWN` section (CS-08) and the one-shot actions with the acknowledgement rule, the shadow log and the one finalisation of a ride (CS-10) are in place; the proxied readings and routed commands (CS-11), the surfaces (CS-12/CS-13) and the browser proof (CS-14) follow in their own cards.
- **The document's last-writer-wins log grows without compaction.** Each `desired` / `settings` / `athlete` write appends one record to the document's `writes` list and the winner is derived per key (that is what makes concurrent writes converge on the PLT-17 rule without a proposal path); a long ride writes a handful of desired values per interval, so the list is small, but nothing trims it yet. The event list, the metrics (120 s window) and the published rows are bounded or overwritten in place (`crates/sb-cluster/src/session/state.rs`).
- **The document is not read by the shell or the UI yet.** CS-09 publishes the document view on `SessionLaneHandle::document_view` (session words, plan, desired values, events, kept inventory rows and metric series, `joined`, `reconnecting`) and the role (`joining` until the snapshot applied) and `reconnecting` in `ClusterSessionState`; the steady 1 Hz metrics come from `publish_metric` and the DTO/screen fields land with CS-11/CS-12/CS-13 (`crates/sb-cluster/src/session.rs`, `crates/sb-cluster/src/session/state.rs`).
- **A joint membership change is stuck if the single voter of a pair dies mid-change.** Growing the N = 2 pair to three members goes through an openraft joint configuration (`{Main}` and `{Main, Mirror, third}`); a Raft group elects nobody in a joint configuration, so a Main that dies before the final entry commits leaves the survivors unable to elect until it returns. `SessionLaneStatus.joint` exposes the state (the loopback rigs wait for it to clear before dropping a Main); the same is true of every openraft joint step, so CS-07/CS-14 tune the election and lease timers against it (`crates/sb-cluster/src/session.rs`).
- **NFR-34 is not met yet on the loopback rig: a Main loss heals in ≈ 3–4 s.** CLU-11's preferred-candidate ladder fires `trigger().elect(true)` (pre-vote first) at 0 / 500 / 1000 ms after the leader's heartbeat missed three beats (`LEADER_LOST_MS` = 1.5 s) and retries every 250 ms, but openraft's leader lease (`election_timeout_max`, set to three beats here) and the vote round push the new Main onto the fence to ≈ 3–4 s after the last heartbeat — the rig asserts only the 6 s bound and the ≤ 1.5 s `lost` presence. The ≤ 1 s p95 of NFR-34 over 20 runs waits for CS-07's measured reach (the trigger is gated on eligibility once a reach is published) and a timer tune in CS-14 (`crates/sb-cluster/src/session.rs`, `session/raft.rs`).
- **A joining device is admitted by the creator only.** `SessHello` rows and the voter reconciliation are proposed by the smallest device id of the group; when that member is gone the survivors cannot admit a third device (a quorum of the current set is needed to change N at all, §8.7.2 rule 2), and a non-creator forwards its entries to the leader only when it has a link to it (`crates/sb-cluster/src/session.rs`).
- **The write permit ends at the owner's door; the routed path follows in CS-11.** `submit_command` answers the owner's verdict (only the owner, only at the current fence, only while valid and with a quorum) and the write gates say whether a write may go out; the controller → owner → write → ack routing, the proxied readings and the `not applied` notice belong to CS-11 (the `not applied` notice of a control press is CS-10's, in the session block). A permit request asked while the survivors are still re-electing has no leader to forward to and fails at once: the owner asks again (the lane queues no request across a leader change). A permit that lapsed with a quorum loss is remembered locally (the gate stays closed until a fresh grant takes a new fence), while the replicated row keeps its 3 s window until the expiry entry commits, so another member's lease row can still show `active_permit` for the rest of that window. The 1,000-trial dual-claim and NFR-47 latency loops are CS-17's rigs (`crates/sb-cluster/src/session.rs`, `tests/session_lease.rs`).
- **The finalisation record and the shadow-log conflict row have no shell writer yet.** CS-10 publishes the ride's one finalisation (the Main's shadow-log digest and row count) in the shared state and `SessionLaneHandle::finalise_ride` answers `Agreed` / `Conflict` / `AlreadyFinalised`; the `shadow_log_conflict` row itself (`ConnectionLogEntry::shadow_log_conflict`, §7 point 8 of the session plan) is built by the caller from the conflict outcome and is not yet appended to `ride_connection_log` by the shell, and the spinner plus the quiet `not_applied` notice of the ride surfaces are CS-13. The shadow log keeps the whole ride in memory (the document keeps 120 s of metrics) and records what the document holds at each drive tick: a member that joined the ride mid-way keeps a partial shadow and never records a conflict (`crates/sb-cluster/src/session.rs`, `crates/sb-domain/src/cluster_session.rs`, `tests/session_actions.rs`).
- **Followers hear each other through the session heartbeat, not through Raft.** Raft traffic only flows between the leader and its followers, so the lane sends one `Ping` every 250 ms to every linked peer and the service hands a received `Ping` to the lane (the service keepalive stays at 1 s); a dead peer turns `silent` after one beat and `lost` after three (`crates/sb-cluster/src/session.rs`, `service.rs`).
- **A session lane that dies once never forms a session again until restart.** On a rejoin with a diverged log openraft 0.10.2 panics with `follower log reversion is not allowed without allow_log_reversion enabled` and the session lane thread ends; the link stays connected, so this is not a link flap (issue 669) but leaves `No session yet` between flaps until the app restarts (`crates/sb-cluster/src/session/raft.rs`). Reconcile the log / allow the reversion in a session card.
- **A lost `Accepted` after a completed pairing handshake leaves the admitting side paired alone.** CLU-02 commits both sides from one code entry (`PairConfirm` → `PairAck` → `Accepted`, issue 544): a failure before the ack rolls both rows back, but the last message of a two-party commit cannot be acknowledged again. When `Accepted` is lost after the joiner's `PairAck` reached the admitting device, the admitting device keeps its row and the joiner rolls its own back; the next contact carries the refusal beside the pairing (`not in the trust list`) and a new code pairs again (`crates/sb-cluster/src/service.rs`).
- **Cluster replication has no ADR.** Its decisions are recorded in [`../planning/cluster-sync-plan.md`](../planning/cluster-sync-plan.md), [`full-store-export.md`](full-store-export.md) and §6.4; an ADR is owed.
- **Component contract and UI code are not reconciled.** `docs/design-system/component-contract.md` (67 design components, read 2026-12-16) and `ui/src/components/` (45 modules and 45 colocated tests, 2026-12-29) use proposed `codeName`s; the mapping is open. The three-option `segmented-3` variant has no rule in the style guide.
- **Historical text in `components.md`.** The moved per-crate detail carries baselines from its time (e.g. `sb-adapter-store` "migrations 1–19", `sb-shell-laptop` test lists); the crate source and the migrations folder are current, the text is history, not a statement of today.
- **`sb-adapter-secret` on Android** (`AndroidSecrets`) is tested on the host over a fake store; the real Android keystore is device acceptance (Q57 = b).
- **Several instances on one data directory** are supported by design (#282) and BLE contention between them degrades a device to `lost`/`degraded`; there is no single-instance guard.
- **Penpot is offline since 2026-12-20.** The chart tokens in `docs/design-system/tokens.json` and the series values are maintained by hand; `scripts/check-tokens.py` cannot compare against the live catalogue until it is back. The component contract is a read of 2026-12-16.
- **`sb-adapter-store` baseline text** and other requirement-ID references in old prose may lag the requirement set; requirements IDs are stable, their text is not restated here.
- **Unverified:** no automated consumer checks the relative links in this directory (the link check is manual/scripted during reviews). `sb-adapter-bridge`, `sb-shell-tv` and `sb-shell-node` have no manifests; only their reservation is recorded.
- **Android backup restore still reads the picked document as a filesystem path.** Issue 671 fixed the export side (the save dialog's `content://` destination is written through the provider's `DocumentWritePort`), but the open dialog of the restore flow (`pick_backup_file`) answers a `content://` URI too and `BackupFiles::read_document` reads it with `std::fs::read_to_string`, which cannot open a document URI — `restore_preview` / `restore_backup` fail on the phone until the read side gets the same provider route (`crates/sb-adapter-export/src/backup.rs`).
- **Session lane still does local file I/O for the backup, restore, export and schema-rollback jobs.** The sync, import and credential-probe HTTP passes moved to the sync engine and lane calls are bounded to 15 s with the blocking job named (`crates/sb-shell-core/src/lane_runtime.rs`, `Lane::call`, issue 518), but a large backup/restore copy runs on the session lane and can reach that limit; move it to its own lane if a stall report ever names it.
- **Tauri runtime floor.** `Cargo.toml` pins `tauri 2.13.1` (`wry 0.58.2`, `tao 0.38.0`, `tauri-plugin-dialog 2.9`, workspace MSRV 1.94) for the Android cold-start IPC fixes (wry #1891/#1895, tauri #16169/#16510) and both `tauri.conf.json` files declare `"create": false` so the shell builds its window in `sb_shell_core::run` after `app.manage(commands::AppState)` (issue 563; `crates/sb-shell-core/tests/window_after_state.rs` pins both). Dropping below the floor brings the cold-start first-invoke loss back.

## 12. Glossary

| Term | Meaning |
|---|---|
| **Layer** | The hexagonal level of a crate: 0 domain, 1 ports, 2 application, 3 adapters/ipc, 4 shell library, 5 shell app root (D-APK-2). |
| **Port** | A synchronous trait in `sb-ports` over domain types; an adapter implements it, a use case calls it (ADR-0003, ADR-0005). |
| **Adapter** | A crate in `sb-adapter-*` (or `sb-cluster`) that talks to the world: radio, store, files, network, keystore, Android bridges. |
| **`sb-domain`** | The pure layer: values, ride record, plan, checksum, rules (setpoint, fault, reconnect, gap, notice, pause, scaling, zones, summaries, export model). |
| **`sb-app`** | The use-case layer; every flow the shell or a test drives goes through it. |
| **`sb-ipc`** | The serialised DTO/command surface between the core and the web UI; the only JSON shape a ride takes. |
| **`sb-shell-core`** | The shared shell library: composition root, session owner, I/O lanes, clock adapter, Tauri command surface. |
| **Ride record** | The append-only stored ride: header, device roles, interventions, samples, gaps, connection log, plan, finalisation, HR-zone times (DATA-01, ADR-0004). |
| **Template** | A JSON v1 workout file in `<data-dir>/workouts/`; the file name is its id (WKT-01, ADR-0017). |
| **Planned entry** | A local planned-workout entry in the store (WKT-20, ADR-0018). |
| **Full-store document** | The deterministic JSON document of every stored record and template, format 3 (`FULL_STORE_FORMAT_VERSION`), [`full-store-export.md`](full-store-export.md). |
| **Migration / schema version** | A numbered SQL file in `crates/sb-adapter-store/migrations/`; the schema version is `PRAGMA user_version` (currently 36), [`migrations.md`](migrations.md). |
| **Cluster peer** | Another StatsBiker device paired over the LAN trust channel; its state is `paired` or `refused`. |
| **HLC** | Hybrid logical clock used to order replicated changes; never moves backwards (NFR-61). |
| **Tombstone** | A deletion record that replicates instead of the row; `ride_deletions` for the store, `cluster_replication_tombstones` for replication. |
| **LWW / tie-break** | Last-writer-wins per value on the HLC with a deterministic tie-break. |
| **`REP_VERSION` / `CLUSTER_PROTOCOL_VERSION`** | Replication sub-version (1) and cluster wire protocol version (4); a mismatching peer is refused before data flows. |
| **Style guide / token** | Binding UI rules and named values in `docs/style-guide.md` and `docs/design-system/tokens.json` (PLT-14). |
| **Component contract** | The component-to-code map read from the Penpot `COMPONENTS` frame (`docs/design-system/component-contract.md`). |
| **Zone** | Training intensity band Z1–Z7 plus Sweet Spot (SS), defined by `% FTP` (requirements §13, ANA-11). |
| **ERG / SIM** | The two control modes: ERG holds a power target, SIM sets resistance or gear (WKT-18, WKT-26). |
| **Pause rule** | Domain policy: 20 % target, frozen clock, 5 s lead-in on resume (LIVE-12, WKT-12, ACT-02). |
| **`sb-testkit`** | Dev-only test doubles and port-contract suites; never in a binary. |
| **Requirement ID** | `CAP-`, `DEV-`, `DATA-`, `WKT-`, `LIVE-`, `ERG-`, `SYNC-`, `CLU-`, `PLT-`, `TV-`, `ANA-`, `NFR-`, `DSN-` — defined in [`../requirements.md`](../requirements.md). |
