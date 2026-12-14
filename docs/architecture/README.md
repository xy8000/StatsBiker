# StatsBiker — architecture pinned from the requirements

**Status:** baseline for v0.1, reconciled with the requirements revision of **2026-12-14 (third pass)** · **Date:** 2026-12-15
**Source of truth for behaviour:** [`../requirements.md`](../requirements.md). This document never restates a requirement; it says **where the requirement lives** and how the structure is kept. Every ID below is a row of that document.
**Requirement → owner matrix:** [`requirements-ownership.md`](requirements-ownership.md) — one row per requirement ID, the crate and the port that own it, and the list of requirements with no owner.
**Decisions on record:** the ADRs in [`adr/`](adr/) — §6.

**This revision reconciles the baseline with the requirements as they now stand.** The crate graph and the enforced dependency gate are unchanged in shape; what changed is what the requirements now say: **a local cluster over the home WLAN with no server** (CAP-08, PLT-06…PLT-08, CLU-20…CLU-23, NFR-21/NFR-25), the **pause policy** including the 5 s resume lead-in outside the workout clock (LIVE-12, WKT-12, ACT-02), **LIVE-05 withdrawn** — `Next` only, more whole-block repeats (WKT-12, WKT-06…WKT-08), the **scale stepper adjustable at any time** (WKT-19, WKT-29, NFR-59), the **test-automation requirement** (NFR-64), and the **platform targets with Linux first** (PLT-01, PLT-02, NFR-18).

**What is decided, and by whom.** The operator has settled these and this document does not reopen them: the **stack** (Rust core, Tauri v2 shell, web UI — §15), the **hexagon** (PLT-18, NFR-56, and *"not documented and hoped for — enforced"*), **one port for all devices** (PLT-18, Q7 closed), the **append-only native log** as the canonical record (DATA-11), **no server of any kind** (Q1 closed: every device holds a complete replica and paired devices converge directly — PLT-06…PLT-08, CLU-20…CLU-23), the **pause and scale rules as domain policy** (LIVE-12, WKT-19, WKT-29), and **test automation as part of the product** (NFR-64). ADR-0001…ADR-0004 record the first four; ADR-0005 and ADR-0006 record the synchronous ports and the pause policy; ADR-0007 records the no-server peer-to-peer cluster; ADR-0008 records the test-automation layering; ADR-0009 records the scale rule.

**There is no server in this architecture.** There is no server crate, no server process, no listening service and no central store; none is designed here and none may be added. The only network edges are `sb-adapter-sync` (outbound to a destination the operator configured, off by default — PLT-11) and `sb-cluster` (LAN peer replication and the local session between the operator's paired devices — CLU-01, CLU-20…CLU-22). Access control is device pairing (PLT-07, PLT-08); there is no login to build (Q8).

---

## 1. Workspace layout

Ten crates in one Cargo workspace, one adapter declared ahead of its release (`sb-cluster`, v0.5), and one web-asset package. The arrow is the dependency direction and it only ever points inwards.

```
L4  sb-shell-tauri ──── composition root, commands, SystemClock, PlatformPort
      │
      ├── sb-ipc (serde) ────────────────┐
      ├── sb-adapter-ble (btleplug) ─────┤
      ├── sb-adapter-store (serde) ──────┤
      ├── sb-adapter-sync (v0.4) ────────┤
      ├── sb-adapter-export ─────────────┤
      ├── sb-cluster (v0.5) ─────────────┤
      │                                  │
L2    ├── sb-app ─────── use cases ──────┤
      │     │                            │
L1    │     ├── sb-ports ────────────────┤
      │     │      │                     │
L0    │     │      └── sb-domain ◀───────┘  (every edge above ends here)
      │     └── sb-domain
      └── sb-testkit  (dev-dependency only, never in a binary; port-contract suite)

ui/  ── web assets for every client (laptop, phone, TV), no Cargo manifest, speaks only sb-ipc DTOs
```

| Crate | Layer | Responsibility (requirements it owns) | Allowed internal deps | Third-party deps (pinned) | State |
|---|---|---|---|---|---|
| `sb-domain` | 0 | Pure model and policy: ride time series and log invariants (DATA-01, DATA-02, DATA-06, DATA-11); plan and template model, preview/adjust/bound rules (WKT-02, WKT-06…WKT-10, WKT-24, WKT-27); ERG setpoint machine, detection and fault classification (ERG-01, ERG-02, §9.2–§9.4); pause rule (LIVE-12, WKT-12, ACT-02); scale rule (WKT-19, WKT-29, NFR-59); notice model and actionability (NTC-01…NTC-04, ACT-02); zone models (ANA-11, ANA-12); sync conflict/value rules (SYNC-05, SYNC-15); cluster policy — roles, link score, election weight, quorum table, lease TTL/fence, HLC/LWW/tombstone (CLU-03…CLU-07, CLU-20…CLU-22, NFR-61); pairing/trust policy (PLT-07, PLT-08, CLU-02). No I/O, no clock, no runtime, no serde. | **none** | `thiserror` | complete for the first slice; pure modules land with each release |
| `sb-ports` | 1 | The traits an adapter implements and a use case calls: `TrainerPort`, `RideLogPort`, `ClockPort`, `LocalStorePort`, `LibraryPort`, `ExportPort`, `SyncPort`, `SecretStorePort`, `PlatformPort`, `DiscoveryPort`, `TrustPort`, `ReplicationPort`, `SessionAgreementPort`, `SessionStatePort` (§2.2), plus `PortError`. Ports speak domain types only. | `sb-domain` | `thiserror` | 3 ports implemented (device, ride log, clock); the rest declared with their adapters |
| `sb-app` | 2 | Use cases: `pair()` (PLT-15); `RideSession` (open, target, pause, resume, `Next`, scale step, pump, finish — LIVE-12, WKT-11, WKT-12, WKT-18, WKT-19, WKT-29, ACT-02); plan/preview adjustment and Start path; library and planned list; history, summary, export; sync queue and convergence; cluster session; backup/restore. Owns the unit-of-work decisions and the clock consequences. | `sb-domain`, `sb-ports` | `thiserror` | pair + ride session slice complete; the rest by release (§4) |
| `sb-testkit` | 2 | `FakeTrainer`, `InMemoryLog`, `ManualClock` (and one double per port as ports land), fixtures for NFR-26, and the **parameterised port-contract suite** every adapter runs (NFR-56, NFR-64). A dev-dependency **only**; never in a product binary. | `sb-domain`, `sb-ports` | — | complete for the first slice |
| `sb-ipc` | 3 | The serialisable command/event surface for the web UI: DTOs for the live view, library, history, summary, sync, diagnostics, settings, and the cluster (membership, inventory, lease, replication state — never the internal election weight, NFR-55). The only crate where a ride becomes JSON. | `sb-domain`, `sb-app` | `serde` | first read-path DTOs |
| `sb-adapter-ble` | 3 | `btleplug`/FTMS behind `TrainerPort`: scan, connect, request control, target, release, notify; transport half of the DEV-05 state machine; reconnect/backoff (DEV-07); control-permission handling; link-quality measurements for the cluster (CLU-04); `NoRadio` for builds without a radio. Linux (BlueZ over D-Bus) first, Android and Windows through btleplug's backends. | `sb-domain`, `sb-ports` | `thiserror`, `btleplug`, `tokio`, `tokio-stream` (behind the `ble` feature) | type-checked against btleplug; FTMS parser unit-tested; v0.1 acceptance against a device pending |
| `sb-adapter-store` | 3 | The local store: `RideLogPort` — append-only native log, one file per ride, one line per sample, one `sync_data` per batch, checksums, recovery, idempotent finalise (DATA-01, DATA-02, DATA-11, NFR-24); `LocalStorePort` — athlete values, settings, modes, templates, planned workouts, trust list, sync queue and audit log, complete replica, backup/restore, schema version and migration (PLT-06, PLT-09, PLT-17, DATA-09, DATA-10, DATA-12, SYNC-02, CLU-20); `LibraryPort` — the configured template folder (WKT-01); `SecretStorePort` — credentials encrypted at rest (SYNC-09). Owns the on-disk format; `serde` lives here and only here. | `sb-domain`, `sb-ports` | `thiserror`, `serde`, `serde_json` | ride file log complete; record store, migrations, backup by release |
| `sb-adapter-sync` | 3 | Outbound sync destinations behind `SyncPort`, **off by default** (PLT-11): Intervals.icu first (v0.4) — upload with the stable `external_id` (SYNC-01, SYNC-03), the retry ladder and 429 handling (SYNC-06), conflict fetch (SYNC-05), field mapping (SYNC-12), planned-workout and structured-workout reads (WKT-20, SYNC-17); then the rows at `should` (SYNC-10, SYNC-11, SYNC-13). Credential rotation through `SecretStorePort` (SYNC-09). | `sb-domain`, `sb-ports` | — at baseline; the HTTP/TLS stack is pinned here when the transport lands (v0.4) | destination policy only (`external_id`, ladder, outcome); transport in v0.4 |
| `sb-adapter-export` | 3 | `ExportPort`: CSV today; FIT and TCX in v0.2 (DATA-05). Reads committed samples, writes bytes, nothing reads back (DATA-11). Also the diagnostics bundle (PLT-10). | `sb-domain`, `sb-ports` | — (format/checksum crates pinned if needed) | CSV implemented; FIT/TCX return `Unavailable` |
| `sb-cluster` | 3 | **v0.5 — the local cluster adapter, no server.** Implements `DiscoveryPort` (mDNS/DNS-SD: `mdns-sd` on desktop, platform DNS-SD on Android — CLU-01), `TrustPort` (pairing transport, key pinning, protocol-version handshake — PLT-07, PLT-08, PLT-13, CLU-02, CLU-22, NFR-25), `ReplicationPort` (store changes between paired peers over the home WLAN — CLU-20…CLU-23), `SessionAgreementPort` (one Raft group per session via `openraft` — membership table, session fence, per-peripheral lease — CLU-03…CLU-07, CLU-11), `SessionStatePort` (replicated session state via `Loro` — CLU-08…CLU-10, CLU-15, CLU-16). The only crate that may name `openraft`, `Loro`/`Automerge`, `mdns-sd` or a peer protocol (PLT-20); `tokio` is optional behind the `cluster` feature. | `sb-domain`, `sb-ports` | `thiserror`, `openraft`, `loro`, `mdns-sd`, `tokio`, `tokio-stream` (behind the `cluster` feature) | **declared for v0.5, not in the graph yet** |
| `sb-shell-tauri` | 4 | Composition root (`wire()`), Tauri commands, `SystemClock` (the runtime adapter for time), `PlatformPort` implementations (capability report PLT-12, permission requests PLT-21, notifications, background/foreground execution and keep-awake PLT-22). The **only** crate that may name `tauri`, and the only place that chooses an adapter (device, store, sync, export, cluster). | baseline: `sb-domain`, `sb-ports`, `sb-app`, `sb-ipc`, `sb-adapter-store`, `sb-adapter-ble`; additions arrive with the adapter in the same commit (`sb-adapter-sim` behind `sim` for the NFR-64 e2e, `sb-adapter-export` v0.2, `sb-adapter-sync` v0.4, `sb-cluster` v0.5) | `tauri`, `tauri-build` (build script only) | composition tested; window behind `--features shell` |
| `ui/` | — | Web assets (TypeScript/HTML) for every client surface: live gauge and graph, library, history, summary, ride detail, sync, settings/setup, diagnostics, cluster mirror; the laptop, phone and TV layouts from the same assets and tokens (NFR-63). **Not a crate**: no Cargo manifest, and no vocabulary from the core except `sb-ipc` DTOs over Tauri commands. | — | npm toolchain | placeholder |

**Declared crates and slots that are not in the graph yet.** They are listed here with the allowlist they will need, so adding one is a table change and not a design decision:

| Crate / slot | Layer | Arrives | Responsibility | Allowed internal deps | Third-party (pinned) |
|---|---|---|---|---|---|
| `sb-adapter-sim` | 3 | v0.1 (NFR-26, NFR-64) | A simulated FTMS source with fault modes (connect, drop, delay, malformed, permission loss) behind `TrainerPort`; the contract suite and the three-tap e2e run against it in CI. | `sb-domain`, `sb-ports` | `thiserror` |
| `sb-adapter-bridge` | 3 | declared slot; not built on the Linux-first Tauri path | A local bridge behind `TrainerPort` for a UI that is not co-located with the core (PLT-18's browser path). With the Tauri v2 shell the core is in-process, so the Linux laptop uses `sb-adapter-ble` directly; the bridge is the same port's alternative implementation if a browser-hosted client is ever built. | `sb-domain`, `sb-ports` | `thiserror`, `tokio` (if built) |
| `sb-cluster` | 3 | v0.5 | The cluster adapter — its full row is in the crate table above. | `sb-domain`, `sb-ports` | see above |
| `sb-adapter-ant` (slot) | 3 | Backlog — DEV-03 is `could` | ANT+ FE-C trainers and sensors behind `TrainerPort`; no UI or use-case change when it lands (PLT-18). | `sb-domain`, `sb-ports` | pinned ANT+ crate |
| vendor adapter (slot) | 3 | Backlog — DEV-12 is `could` | Vendor-specific trainer services behind `TrainerPort`. | `sb-domain`, `sb-ports` | — |

**Adding a crate** is a checklist, not a judgement call:

1. pick the layer it belongs to — an adapter if it touches a device, a file, the network or a clock;
2. add it to the `TABLE` in `scripts/arch-rules.py` with its `internal`, `external`, `dev_external` and `banned` entries;
3. add a row to the crate table above in the same commit;
4. `scripts/check-architecture.sh` must pass, or the commit is not ready.

---

## 2. Rules

### 2.1 What the domain may not do

| Forbidden in `sb-domain` | Why | Caught by |
|---|---|---|
| any dependency beyond `thiserror` | a domain crate that pulls a runtime pulls its callers' architecture with it | R3 (exact allowlist) |
| any test-only dependency not listed in the crate's `dev_external` entry | the domain's allowlist is not widened by a test; a test dependency is a rules-table change with a reason (NFR-64) | R4 |
| `serde` / `Serialize` / `Deserialize` | wire and storage shapes are adapter-local; a serde derive in the domain is how a storage schema becomes a domain type (ADR-0004) | R3 + R5 |
| `async`, `tokio`, `futures` | the domain is a state machine, not a task (ADR-0005) | R5 |
| `std::fs`, `std::net`, `std::env`, `std::process`, `std::thread` | no I/O; anything that needs the world outside is a port call made by a use case | R5 |
| `SystemTime`, `Instant`, `chrono` | no clock reads; ride-relative time is derived by the use case from `ClockPort` | R5 |
| `btleplug`, `tauri` | PLT-18: no radio, no UI type below the edge | R5 + R6 |

The same table applies to `sb-ports` except that a port may take `&mut self` and return `Result` — it still may not open a file, spawn a task or derive `Serialize`. **R5 scans the domain's `#[cfg(test)]` code too**, so a domain test is I/O-free and clock-free by construction, not by convention (NFR-64, §2.8).

### 2.2 Ports

* **A port is a trait plus the domain types it speaks.** `TrainerPort::set_target(&mut self, target: Watt) -> Result<Ack, PortError>` — no `btleplug::Characteristic`, no `String` path, no `serde_json::Value` in a signature.
* **Every port method is synchronous** (ADR-0005). An adapter that needs an executor owns one privately (see `sb-adapter-ble`: one worker thread + one current-thread runtime). The consequence is that the domain and the use cases need no runtime at all, and their tests need no `#[tokio::test]`.
* **One error type crosses the boundary:** `PortError`, with `is_permanent()` as the retry decision (ERG-01). An adapter's native error is mapped at the edge and never surfaces.
* **Streaming is pull, not callback:** `poll_sample(wait) -> Result<Option<SampleTick>, PortError>`, where `Ok(None)` means "nothing arrived" and the gap decision belongs to DEV-06, not to the adapter. The cluster's metric and event streams follow the same pull shape (ADR-0005).
* **`sb-ipc` is not a port.** It is the UI's serialised view and it may depend on `sb-app`; a port may not depend on it.
* **One device port covers every peripheral** (PLT-18, Q7): `TrainerPort` is the trait; a sensor connects with `control == false` rather than through a second trait, and a future ANT+ or vendor adapter is another implementation of the same trait. Link-quality readings for the cluster (CLU-04) are domain-typed readings on the same port.

| Port (`sb-ports`) | Owns (requirement families) | Implemented by |
|---|---|---|
| `TrainerPort` — the device port | CAP-01 (DEV-01…DEV-08, DEV-11, DEV-13), the transport half of ERG-01/ERG-02, PLT-12 (device capability), PLT-18, NFR-05, NFR-56, link metrics for CLU-04/CLU-15…CLU-18 | `sb-adapter-ble`; `sb-adapter-bridge` (declared slot); `sb-adapter-sim`; `sb-adapter-ant` (Backlog); `NoRadio` |
| `ClockPort` | monotonic + epoch time for the edge: ride timing (NFR-08), retries, heartbeat, the resume lead-in (§2.4), test clocks | `sb-shell-tauri` `SystemClock`; `sb-testkit` `ManualClock` |
| `RideLogPort` | DATA-01, DATA-02, DATA-05 (read), DATA-06, DATA-11, NFR-02, NFR-17, NFR-24 — the canonical append-only ride record | `sb-adapter-store` |
| `LocalStorePort` | PLT-06, PLT-09, PLT-17, WKT-16, WKT-20, DATA-09, DATA-10, DATA-12, SYNC-02, SYNC-07, CLU-20, NFR-32, NFR-33 — records (athlete values, settings, modes, templates, planned workouts), trust list, sync queue/audit, plus store-wide backup/restore/migration/whole-ride purge | `sb-adapter-store` |
| `LibraryPort` | WKT-01, WKT-13, WKT-24, WKT-25, WKT-27 — the configured template folder and starter templates | `sb-adapter-store` |
| `ExportPort` | DATA-05 (FIT/TCX/CSV), DEV-10 export (JSON/plain text), PLT-10 diagnostics bundle; export only, never read back | `sb-adapter-export` |
| `SyncPort` | CAP-06 (SYNC-01…SYNC-17), NFR-14, NFR-20, NFR-45 — outbound destinations; no request when the switch is off (SYNC-16, PLT-11) | `sb-adapter-sync` |
| `SecretStorePort` | SYNC-09, NFR-20 — credentials encrypted at rest, never logged | `sb-adapter-store` |
| `PlatformPort` | PLT-12, PLT-21, PLT-22, NFR-62, NFR-18 — per-platform capability report, OS permission requests, notifications, background/foreground execution, keep-awake | `sb-shell-tauri` (one implementation per platform) |
| `DiscoveryPort` | CLU-01, TV-01 — mDNS/DNS-SD advertising, browsing and resolution on the home WLAN; no server, no internet | `sb-cluster` (`mdns-sd` on Linux/Windows; platform DNS-SD on Android) |
| `TrustPort` | PLT-07, PLT-08, PLT-13, CLU-02, CLU-22, NFR-25 — pairing exchange, key pinning, the versioned peer handshake, refuse-before-a-record | `sb-cluster` |
| `ReplicationPort` | PLT-06, CLU-20, CLU-21, CLU-23, NFR-61 — store replication and pending changes between paired devices; no master | `sb-cluster` |
| `SessionAgreementPort` | CLU-03, CLU-04, CLU-05, CLU-06, CLU-07, CLU-11, CLU-17, CLU-18, NFR-21, NFR-34, NFR-37…NFR-41, NFR-48, NFR-49, NFR-54 — membership table, session fence, per-peripheral lease, election, quorum, all through the Raft group | `sb-cluster` (`openraft`) |
| `SessionStatePort` | CLU-08, CLU-09, CLU-10, CLU-12, CLU-13, CLU-15, CLU-16, CLU-19, NFR-35, NFR-36, NFR-42, NFR-43, NFR-46, NFR-47, NFR-50…NFR-53, NFR-55 — the CRDT-replicated session state: plan, position, live metrics, inventory, snapshot | `sb-cluster` (`Loro`) |

### 2.3 Transaction and unit-of-work boundaries

* **One call to `RideLogPort::append` is one transaction.** It takes a batch, appends in order, and returns only after `sync_data`. There is no `begin`/`commit` pair for a caller to leave open, so a device call can never sit inside a transaction.
* **The use case decides the batch size.** `RideSession::pump(max)` drains the trainer into a batch and commits it once. The shell ticks at 1 Hz, so one tick is one transaction — that is how NFR-02's "at most one second lost" is a structural property rather than a hope.
* **Finalising is a separate, idempotent transaction** (`finalise`): a second call returns the same summary and the log refuses further appends (DATA-02).
* **Reads have no transaction.** `read(ride)` returns committed samples only; a partially written line is a corrupt-line error, not a half-visible ride.
* **The record store writes one record per transaction.** A confirmed athlete value (WKT-16) is durable through `LocalStorePort` within the NFR-33 second, survives restart, and is the value the next replication compares; a pending edit is not.
* **Retention deletes a whole ride, never edits one.** `RideLog` has no update and no delete (ADR-0004); DATA-09's purge is a store-administration call on `LocalStorePort`, gated by the retention policy and an explicit confirmation. Backup/restore and schema migration are store-administration calls on the same port.
* **Replication applies one change atomically.** A scalar resolves to one winner per key under CLU-21; a ride is append-only and never merged; a tombstone deletes and stays deleted. A partially applied change is not visible.

### 2.4 Pause, resume and the block model (LIVE-12, WKT-12, ACT-02; LIVE-05 withdrawn)

LIVE-12 / WKT-12 / ACT-02 describe one pause policy and the ride's block actions, so the policy exists once, in `sb-domain/src/pause.rs`, and never in the UI:

| Rule | Expressed as |
|---|---|
| step the target to 20 % of the current target, hard, no floor | `stepped_down(Watt) -> Watt` — truncating, so the paused value is never above 20 %; a 60 W target becomes 12 W; a 5 W target becomes 1 W |
| pause freezes the workout clock and every remaining time | `RideSession::pause()` freezes `ride_time()` and every remaining time; the ride record marks the intervention |
| prompts suppressed while paused | `Pause::suppresses_prompts()` — true while paused **and** through the lead-in |
| `Continue` restores the full target immediately, no ramp | `Pause::on_resume` returns the full target; the use case writes it in one command |
| 5 s lead-in that no tap cancels | `RESUME_LEAD_IN = 5 000 ms`, exposed as `Resume { target, lead_in_ends }`, ended only by `tick()` |
| **the lead-in is not workout time** (LIVE-12, 2026-12-13) | `Continue` records the resume and starts the countdown on the **monotonic clock**; `ride_time()`, every remaining time and the plan's timeline stay frozen until `tick()` reports `LeadInComplete` at `lead_in_ends`. Only then does the use case shift the monotonic origin by the paused span (pause start → lead-in clear). The lead-in is written as part of the paused span; samples start at the clear, no block boundary moves, and the resumed interval keeps the time the pause froze. `tick()` advances on the monotonic clock, never on ride time — ride time is frozen |

The lead-in ends the `Continue` sequence, not the pause: `Pause::on_resume(now)` takes the monotonic reading, `Pause::tick(now)` compares against it, and `RideSession` holds the frozen origin until the `LeadInComplete` event. The same rule covers the `resume()`/`tick()` pair a test drives with `ManualClock`.

**One block action: `Next` — forward only (WKT-12).** `sb-domain`'s plan position and `RideSession` expose exactly one block action, `Next` (`skip the current block, record the intervention`). There is no `Previous`, no step back and no re-entry; the execution requirements, the phone bar and the laptop bar all carry the one action. **`LIVE-05` is withdrawn (2026-12-14):** an athlete can never split a block — no manual interval boundary, no split action, no separate "lap" concept in the app, the data or the export. Interval boundaries are the plan's own, and the interval averages reset only where the plan starts an interval. **The only plan change before Start is the repeat count** (WKT-06…WKT-08): whole blocks, `1..=99`, through an integer control whose bounds are disabled buttons; the duration is derived from the count and displayed as a value (WKT-07), never as a control (WKT-28 withdrawn). A scaling change during the ride is not a block split — it moves the watts, not the intervals (WKT-29, §2.5).

Nothing in the UI computes 20 %, 5 s or a block boundary. The shell forwards `pause()`/`resume()`/`next()` and renders what the domain returns, which is what keeps LIVE-12's numbers from drifting between the phone and the laptop (PLT-03).

### 2.5 The scale stepper (WKT-19, WKT-29, NFR-59)

The workout is a percentage plan; scaling moves **the FTP it is ridden at**, never the percentages. One policy, one crate (`sb-domain`), one session owner (`sb-app`), one persisted value (`LocalStorePort`):

| Piece | Where it lives |
|---|---|
| Arithmetic: `effectiveFTP = baseFTP × (1 + n/100)` with `n = n₀ + d`; one press is **1 % of the start FTP**, additive and never compounding; range `n` from −50 to +100 (50–200 %); `% FTP` targets and ramp endpoints are `percentage × effectiveFTP`, absolute-watt targets untouched | `sb-domain` — a pure scale policy beside `Target::resolve` (`sb-domain/src/workout.rs`); bounds refused with the nearest valid value (the WKT-08 shape) |
| The **stored start scale `n₀`** — default 100 % (`n₀ = 0`), bounded 50–200 %, written by the laptop `L02` steppers and read-only on the phone `03` (PLT-15), surviving restart and read by the next Start — is an **athlete value** | `LocalStorePort` athlete record (PLT-17); read through `sb-app` at Start; a write is durable within 1 s (NFR-33) |
| The **in-ride stepper** (WKT-29) — bounded `−` / value / `+`, label `SCALE`, integer percent, the recomputed target in watts beside it and live `effective FTP` in the target cell; usable **at any time during a workout** (mid-block, at a boundary, while the ride runs), reachable but inert while paused under the pause sheet, hidden on free rides, `+` disabled at 200 % and `−` at 50 % with no error text — changes **`d` only** | `ui/` renders the control and the states; the event goes through `sb-ipc` to a `RideSession::scale_step` use case in `sb-app`; the arithmetic and bounds are `sb-domain` |
| `d` is **per-ride and never written back** to `n₀`; `n₀` is read once at Start and stays fixed for the ride | `RideSession` holds `{ base_ftp, n₀, d }`; the stepper path has no `LocalStorePort` write |
| Every `% FTP` target follows at once, **the block currently running included**; in ERG the setpoint follows at the next setpoint write (≤ 1 s) and a ramp is re-based from its current position, never jumped to its end; in SIM only the display changes; the plan, preview and checksum do not change; the gauge and the graph keep their geometry | `sb-app` re-resolves through `sb-domain` and writes through `TrainerPort`; `ui/` redraws values only |
| The ride stores `baseFTP`, `n₀`, the step count/effective FTP at every change with a ride-relative timestamp, and the watts actually ridden; each interval keeps the watts it was ridden at | `RideLogPort` record (DATA-13 snapshot); a completed interval is immutable |
| A confirmed FTP edit (WKT-16) changes `baseFTP` from the next segment boundary and `n` carries over; the remembered start mode (WKT-17) is unaffected | `sb-domain` + `sb-app`; two rules, never fighting over one target |

### 2.6 Local cluster over the home WLAN — no server (CAP-08, PLT-03, PLT-06…PLT-08, PLT-20, NFR-21, NFR-25)

The cluster is **peer-to-peer on the operator's home WLAN, between paired devices only**, and it has no server component of any kind (Q1 closed; PLT-06…PLT-08; CLU-20…CLU-22). Every device holds a complete local replica; convergence happens directly between paired devices; the live session adds a replicated role table and a per-peripheral write lease on top of that replication. There is no central store, no coordinator process and nothing to deploy, authenticate or back up. `CLU-14` (a session across networks through a relay) is withdrawn and no relay exists.

**Three roles, kept apart** (CAP-08, CLU-03, §8.7):

| Role | Cardinality | Decides | Owns a radio? |
|---|---|---|---|
| **Session authority — Main** (the leader) | exactly one per session | the plan, interval, start / pause / `Next`, the session clock | no — a wired TV or mini-PC can lead |
| **Peripheral owner** | exactly one per peripheral | nothing; it holds the physical link and publishes the peripheral into the mesh | yes, by definition |
| **Peripheral controller** | exactly one per peripheral | the writes to that peripheral (setpoints, resistance), through the owner | no — it reaches the owner over the mesh |

A device may hold all three, two, one or none. **Mirrored** is the absence of authority, not a fourth role. **One leader and one controller per peripheral** are the two cardinality rules the requirements make measurable: NFR-21 (exactly one client holds trainer control, handover ≤ 2 s), NFR-39 and NFR-48 (0 intervals with two writers; the losing claimant stops ≤ 200 ms), NFR-40 (quorum and writer count at N = 2…5), NFR-54 (one controller through 100 forced re-elections).

**Who owns what in the crate graph:**

| Requirement family | Domain policy (`sb-domain`) | Use case (`sb-app`) | Port → adapter (`sb-ports` → `sb-cluster`) |
|---|---|---|---|
| Discovery and session advertisement (CLU-01, TV-01) | device/session descriptors | join/list projection; `sb-ipc` DTOs; `ui/` list | `DiscoveryPort` — `mdns-sd` on desktop, platform DNS-SD on Android; 3 s presence and removal |
| Pairing, trust, versioned peer protocol (PLT-07, PLT-08, PLT-13, CLU-02, CLU-22, NFR-25) | six-digit code, 120 s, five attempts, pinned keys, refusal rules | pairing use case; trust list via `LocalStorePort`; `ui/` QR and code entry | `TrustPort` — code exchange, key pinning, protocol version in every handshake, incompatible peer refused with 0 partial writes; unpaired peer refused before a record moves; unpair stops replication and keeps the copy |
| Store replication and convergence (PLT-06, CLU-20, CLU-21, CLU-23, NFR-61) | append-only rides never merged; scalar LWW on a hybrid logical clock with a deterministic device-ID tie-break; deletions as tombstones; HLC never moves backwards, 60 s skew tolerance | `Converge` use case; replica read/writes through `LocalStorePort` / `RideLogPort`; `ui/` replication strip and the "replaced local value" statement; no conflict dialogue | `ReplicationPort` — peer exchange over the WLAN, pending changes, last convergence per peer |
| Membership, authority, quorum (CLU-03, CLU-04, CLU-05, CLU-06, CLU-11, NFR-34, NFR-37, NFR-38, NFR-40, NFR-41, NFR-53) | membership table; peripheral link score 1–3; internal election weight (reach 0–6 + highest owned peripheral score 0–3; never shown, NFR-55); quorum table — majority `floor(N/2)+1` from N ≥ 3, and at N = 2 the pair **Main + Mirror** with only the Main participating; fence rules; trigger/hysteresis/30 s cooldown | `ClusterSession` drives heartbeat (500 ms, lost after 3 misses ≈ 1.5 s) and election triggers with `ClockPort`; notices through the notice model | `SessionAgreementPort` — **one Raft group per session** (`openraft`): membership entries, session fence, the N = 2 group as one voter (the Main) with the Mirror consuming the log without voting, not a two-voter group; quorum loss stops writes, never recording |
| Per-peripheral write lease (CLU-07, CLU-17, CLU-18, NFR-21, NFR-39, NFR-48, NFR-49, NFR-54) | lease fields per peripheral: controller device ID, monotonic fence, TTL 3 s, renewal every 1 s against a quorum acknowledgement; owner is the default controller; owner accepts a write only with the current fence | command routing: controller → owner → radio → acknowledgement → controller → cluster; claim resolution; connection log via `LocalStorePort` | `SessionAgreementPort` (replicated lease entries) + `ReplicationPort`/`SessionStatePort` routing; `TrainerPort` on the owner is the only radio writer |
| Replicated session state and late join (CLU-08, CLU-09, CLU-10, CLU-15, CLU-16, CLU-17, CLU-18, NFR-35, NFR-36, NFR-42, NFR-43, NFR-46, NFR-47) | replicated plan, position, interval events, inventory with owner/controller/link score; atomic snapshot; proxy provenance | snapshot apply; mirror actions; shadow log via `RideLogPort`; one ride ID finalised once from the Main's log, disagreement is a conflict for review | `SessionStatePort` — `Loro` CRDT: live metrics at 1 Hz, interval transitions and inventory as events, proxy `via <device>` and owner receipt timestamp; late-join snapshot before rendering |
| Notices and status (CLU-12, CLU-19, NFR-44, NFR-50) | notice model with severity and no action slots; link score classification is pure | raises from cluster events; `sb-ipc` membership/inventory DTOs (never the weight) | `ui/` — reserved rail and status strip, 0 px shift, no modal |

**What the cluster never does.** It does not add a second system of record (every device keeps its complete store — PLT-17, CLU-20). It does not carry a session across networks (CLU-14 withdrawn). It does not hand-write consensus, replication or discovery: quorum, election and fencing come from `openraft`, replicated session state from `Loro`, and discovery from `mdns-sd` on desktop and the platform's DNS-SD on Android — each pinned with its licence and release in the lockfile (PLT-20, §13, NFR-60; enforced by the dependency allowlist and the CI inventory in §3). It does not require the cloud or the internet (NFR-22): discovery and replication run inside the home WLAN; a ride never needs a peer present (PLT-05).

**Where the code goes.** Domain policy is `sb-domain` (a `cluster` module family; no I/O, no clock, no runtime). Use cases are `sb-app` (`Converge`, `ClusterSession`). The traits are `sb-ports` (the five cluster ports above, synchronous like every other port; the streams are pull-shaped, ADR-0005). The single adapter is **`sb-cluster` at layer 3**, the only crate that may depend on `openraft`, `Loro`/`Automerge`, `mdns-sd` or a peer protocol, with `tokio` optional behind the `cluster` feature so the default workspace build and its tests need no runtime. `sb-ipc` carries the cluster DTOs; `ui/` renders the membership table, the strip and the read-only mirror. `sb-shell-tauri` wires the adapter in one place (`wire()`). The TV client (v0.6) is a display-only participant of the same ports: no BLE, no lease, no local store beyond the last session identifier (TV-04, TV-05, TV-09, CLU-13).

### 2.7 Platform targets — Linux first (NFR-18, PLT-01, PLT-02, PLT-18)

One Rust core and one Tauri v2 shell serve every target; the platform difference lives only behind ports and in build packaging, never in the engine or the use cases.

| Target | Priority (NFR-18) | How it is built | Device path | Notes |
|---|---|---|---|---|
| **Linux** (Linux Mint, x86-64) | **1 — built and tested first** | `sb-shell-tauri` desktop build (webkit2gtk 4.1 in the CI runner); the dev and first test machine (PLT-02) | `sb-adapter-ble` over BlueZ/D-Bus (`libdbus-1-dev` is a runner/system library, not a design dependency); `sb-cluster` via `mdns-sd` | the v0.1 release is this target; `ble-adapter` and `shell` CI jobs prove the system libraries are a runner concern |
| **Android 12+** | 2 — first mobile target (PLT-01) | the same `sb-shell-tauri` via Tauri v2's mobile shell (`gen/android` is source: manifest, signing, permissions); `ui/` assets unchanged | `sb-adapter-ble` Android backend (btleplug); `DiscoveryPort` through the platform's DNS-SD (Android NSD) — a per-platform discovery adapter behind the port (§13.3) | permissions and the foreground service for PLT-22 come from `PlatformPort`; the setup screen (PLT-21) states each permission before the OS dialog |
| **Windows 10+** | 3 | same desktop shell build; `sb-adapter-ble` WinRT backend; `mdns-sd` | — | built with the beta-install work in v0.4 (roadmap; PLT-02), after Linux |
| **Google TV** | 4 — v0.6 TV client | display-only `ui/` layout at 10-foot density; no BLE, no local store; joins as CLU-13 | none — consumes the mirrored session | `TV-10` (store-installable build) is `could` in Backlog; TV-01…TV-09 and TV-11 stay v0.6 |
| **iOS 17+** | 5 — deferred (PLT-01) | kept portable, not a v1 delivery: signing needs macOS and Xcode, which the operator does not have; on iOS the core must be a linked library, not a helper process (§15) | — | nothing in v1 may depend on it; the same core and UI remain an additive step |
| **macOS** | not a target while no Mac exists (PLT-02, NFR-18) | — | — | `btleplug` covers it if a Mac appears; no requirement depends on it |

**Build order** is Linux first, then Android, then Windows: the roadmap's desktop-first note (§15) and NFR-18's priority order agree, and the first release (v0.1) is the Linux laptop build alone. **No platform fork above a port.** A platform-specific difference is an adapter behind one of the §2.2 ports — the BLE backend in `sb-adapter-ble`, discovery in `sb-cluster`, permissions/lifecycle/notifications in `sb-shell-tauri`'s `PlatformPort` — so the domain, ports and use cases compile unchanged on every target. Rules R3, R5 and R6 keep the platform APIs (`CoreBluetooth`, Android Bluetooth, BlueZ/WinRT) out of every crate above the adapters.

### 2.8 Test automation (NFR-64)

Test automation is part of the product, not an optional extra: **every feature ships with automated tests and the CI `test` job is a merge gate — a failing test blocks the merge and the release.** The layers of the hexagon are the layers of the test strategy, and each layer may only use what its layer is allowed to depend on (ADR-0008):

| Layer | Where the tests live | What they may use | What they must never do | Owns |
|---|---|---|---|---|
| **Domain — pure unit tests** | `crates/sb-domain/src/**` `#[cfg(test)]` (and `tests/`) | `std` assertions; the pure functions and state machines (`pause.rs`, `setpoint.rs`, `workout.rs`, the scale rule, the cluster policy); a test-only dependency only when its crate's `dev_external` entry in the rules table lists it — empty today | no I/O, no file, no socket, no clock read, no runtime, no `#[tokio::test]`; **R5 scans test code too** | every number a policy owns: the 20 % step, the 5 s lead-in and its clock rule, `n = n₀ + d` and its bounds, detection windows, quorum/weight/lease arithmetic |
| **Use cases — behind the ports** | `crates/sb-app/tests/*.rs` (the first slice is `slice.rs`) | `sb-testkit` doubles only (`FakeTrainer`, `InMemoryLog`, `ManualClock`, and one double per port as it lands); `#[test]`, no runtime, no sleep | no adapter import — R4 allows dev edges only to `sb-testkit`, R1/R2 refuse an adapter edge | the orchestration: one `append` per pump tick, pause/resume clock and lead-in, `Next`, scale steps, interference, failure paths |
| **Adapters — the port-contract suite** | the suite lives in `sb-testkit` (parameterised over a port factory); each adapter's own tests are in its crate (`crates/sb-adapter-*/tests/`, e.g. `file_log.rs`) | the adapter's own crate and dependencies; `sb-testkit` as the dev-dependency; a real port's contract only through its trait | no adapter is ever imported by an inner crate; an adapter's test never widens an inner crate's allowlist | the identical contract once per adapter: `sb-adapter-ble` (FTMS parser and transport type-check), `sb-adapter-sim` (the simulated source, NFR-26), `sb-adapter-store` (reopen, recover, finalise, migration), `sb-adapter-sync`, `sb-adapter-export`, `sb-cluster` — NFR-56's "3 adapters pass the identical port-contract suite" |
| **End to end — the primary three-tap path (PLT-15)** | `crates/sb-shell-tauri/tests/` with the `sim` feature, driving the composition root over `sb-adapter-sim` (FTMS semantics and fault modes, NFR-26) and the file store in a temporary data directory | the shell's own deps: `sb-app`, `sb-ipc` DTOs (the same surface the webview consumes), `sb-adapter-sim` (allowed in the shell's table behind the `sim` feature), `sb-testkit` | no radio, no real trainer, no network, no sleep, no browser | cold start → `Start workout` → `Choose` → `GO`: the remembered trainer receives the first acknowledged target and the ride is written, within the three-tap path of §8.6 |
| **Coverage floor** | the CI `test` job | the floor is part of NFR-64: **≥ 80 % line coverage on `sb-domain`, `sb-ports` and `sb-app`**, reported by the coverage tool the test job pins; each adapter passes its contract suite in full | a drop under the floor fails the job and blocks the merge | the inner crates are where the rules live, so they are where the floor is measured; adapters are judged by the contract suite, not by a line count |

**The rules-table guard is already enforced.** A test-only dependency is **not** a way to widen a crate's dependency set: `scripts/arch-rules.py` has a per-crate `dev_external` allowlist in its `TABLE`, empty for every crate today (including `sb-domain`). R4 fails the build on any dev-dependency not listed there, or on an internal dev-dependency other than `sb-testkit`; adding one — say `proptest` to the domain — is one table entry in `scripts/arch-rules.py` **and** a row in the crate table above in the same commit, with its reason. The self-test and the CI planted-violation step both prove R4 bites (§3).

### 2.9 Errors, panics, logging

* `DomainError` for a violated invariant (a programming error at the call site); `PortError` for the world; `AppError` composes both and answers `is_retryable()` for the UI.
* A port never panics on a device condition; it returns `Unsupported`/`Rejected`/`Disconnected`. Panics are reserved for "this cannot happen" in the composition root.
* No crate logs except at the edges; the connection log (DEV-10) and the setpoint log (ERG-04) are domain records written through a port, not a `println!`.
* String text is English (PLT-19, NFR-57): port errors and exported logs are copy, not debug output.

### 2.10 Where the async runtime lives

Only inside adapters. `sb-adapter-ble` gates `tokio` behind the `ble` feature; `sb-cluster` gates it behind the `cluster` feature; `sb-adapter-sync`'s transport will carry its own when it lands. A default `cargo test --workspace` builds no runtime and needs no radio, no webview and no network. This is the single largest simplification in the baseline: it removes async colouring from the domain, the ports, the use cases and every test double (ADR-0005).

---

## 3. Enforcement

`scripts/check-architecture.sh` runs `cargo metadata --format-version 1 --no-deps` and hands the result to `scripts/arch-rules.py`. No network, no build, ~0.1 s.

| Rule | Fails when | Catches in practice |
|---|---|---|
| **R1** exact allowlist | a crate depends on a workspace crate that is not in its `internal` set | `sb-app` importing `sb-adapter-store` |
| **R2** layer order | an inner crate depends on an outer one (or a peer) | `sb-domain` → `sb-ports`, `sb-ipc` → shell |
| **R3** dependency set | a third-party dependency is not in the crate's `external` set | **`sb-domain`'s set growing beyond `{thiserror}`** — the allowlist test the brief asks for |
| **R4** dev edges | a dev-dependency points anywhere internally but `sb-testkit`, or a third-party dev-dependency is not in the crate's `dev_external` entry in the rules table | an adapter sneaking into a use-case test; **a test-only dependency added to the domain without a table entry (NFR-64)** |
| **R5** source tokens | a banned token appears in code (doc comments excluded; test code included) | `serde` in the domain, `async` in a port, `std::fs` in `sb-app`, a clock read in a domain test |
| **R6** NFR-56 | any crate outside `sb-adapter-*` names a radio stack, as a normal **or dev** edge | `btleplug` imported above the port |
| **R7** completeness | a workspace member is missing from the table | a new crate that bypasses the layer design |

Exit code 0 prints `PASS — N crates, M dependency edges, 7 rules`; anything else prints one line per violation with the rule, the edge and the reason the rule exists.

**The checker is itself tested** — NFR-56 asks for a run that proves the gate bites, and NFR-64 adds the test-only dependency to the proof:

```console
$ scripts/check-architecture.sh --self-test
  caught: inner depends on outer (R2)
  caught: sb-domain gains serde (R3)
  caught: sb-app depends on an adapter (R1)
  caught: radio named above the port (R5)
  caught: sb-domain gains a test-only dependency (R4)
architecture self-test: 5/5 planted violations caught
```

and CI repeats the demonstration on the **real tree**: it appends `serde` to `sb-domain`'s normal dependencies and fails the job if the gate passes, and — for NFR-64 — it plants `serde` as a **dev-dependency** of `sb-domain` without a `dev_external` entry and fails the job if the gate passes either.

**CI job:** [`.github/workflows/architecture.yml`](../../.github/workflows/architecture.yml) —

| Job | What it proves |
|---|---|
| `architecture` (hexagon gate) | the gate, its self-test (5/5), and two planted violations in the real tree: a normal dependency (`serde` in `sb-domain`, R3) and a test-only dependency (`serde` as a dev-dependency of `sb-domain`, R4) |
| `test` (workspace tests) | `fmt`, `clippy -D warnings`, `cargo test --workspace` — **the NFR-64 merge gate**: a failing test blocks the merge; the coverage floor (§2.8) and the three-tap e2e over `sb-adapter-sim` join this job with the test-automation work, and the contract suite runs once per adapter |
| `ble-adapter` | `cargo check -p sb-adapter-ble --features ble` with `libdbus-1-dev` — the Linux radio adapter and its system library |
| `shell` | `cargo check -p sb-shell-tauri --features shell` with `webkit2gtk` — the Tauri shell and its system library |

The last two exist to prove that system libraries are a runner problem and never a design one.

**What the gate does not catch** — say it plainly:

* a port whose *behaviour* leaks a technology (a `String` that is really a file path, a `u64` that is really a socket timeout) — allowed by the type system, caught by review;
* a domain function that is pure but wrong — that is what `sb-domain`'s unit tests are for;
* a test that asserts nothing, or a feature with no test at all — caught by the coverage floor and review, not by R1–R7;
* a new module placed in the wrong crate when both crates are already allowed to hold it — the layer rule bounds the damage, it does not name the file.

---

## 4. Releases and crate touches

The first baseline labelled work in waves W1–W7. The requirements number the product in 0.x minors only (v0.1…v0.6, plus `Backlog`), so the releases are used here; **W1 is the v0.1 first slice** described in §4.1.

| Release | Scope | Crates touched | New crate | Ports used or added |
|---|---|---|---|---|
| **v0.1 — Ride** (Linux laptop, one trainer, no network) | CAP-01, CAP-02, CAP-03, CAP-04 (storage half) and the PLT-02/14/16…PLT-19 slice — 66 features | `sb-domain` (plan, setpoint, detection, pause, scale, notices), `sb-ports`, `sb-app`, `sb-testkit`, `sb-ipc`, `sb-adapter-ble`, `sb-adapter-store`, `sb-shell-tauri`, `ui/` | **`sb-adapter-sim`** (NFR-26, NFR-64) | `TrainerPort`, `ClockPort`, `RideLogPort`, `LocalStorePort`, `LibraryPort`, `PlatformPort` (desktop capability) |
| **v0.2 — History & Export** | history list, ride detail, summary, FIT/TCX/CSV export, duplicate merge, retention, stored-snapshot rules (DATA-03…DATA-05, DATA-07…DATA-09, DATA-12, ANA-10, ANA-12; PLT-04 stays a withdrawn row) | `sb-adapter-export` (FIT/TCX), `sb-app`, `sb-adapter-store`, `sb-ipc`, `ui/` | — | `ExportPort` |
| **v0.3 — Every trainer** | one peripheral over several transports (DEV-13) | `sb-domain`, `sb-adapter-ble`, `sb-app`, `sb-ipc`, `ui/` | — | `TrainerPort` (transport list) |
| **v0.4 — Connect** | CAP-06 (Intervals.icu first, queue, conflicts, credentials, switches, import), Android build, Windows build, three-tap start, setup permissions, background recording, migrations, diagnostics, no-telemetry, backup/restore, the library's restore-starters action (PLT-01, PLT-02, PLT-05, PLT-09…PLT-12, PLT-15, PLT-21, PLT-22, WKT-25, DATA-10) | `sb-adapter-sync` (transport), `sb-shell-tauri` (Android + `PlatformPort` permissions/background), `sb-adapter-store` (migrations, `SecretStorePort`, backup), `sb-app`, `sb-ipc`, `ui/` | — | `SyncPort`, `SecretStorePort`, `PlatformPort` (full) |
| **v0.5 — Local cluster** | CAP-08 (CLU-01…CLU-23), the cluster prerequisites PLT-03, PLT-06…PLT-08, PLT-13, PLT-20 | `sb-cluster` (new), `sb-domain` (cluster policy), `sb-app` (`Converge`, `ClusterSession`), `sb-ipc`, `sb-adapter-store` (replica records), `ui/` | **`sb-cluster`** | `DiscoveryPort`, `TrustPort`, `ReplicationPort`, `SessionAgreementPort`, `SessionStatePort` |
| **v0.6 — TV client** | CAP-09: TV-01…TV-09, TV-11 | `ui/` only — no core change (CAP-09: no protocol logic, no local state) | — | the cluster ports as a display-only member (CLU-13) |
| **`Backlog`** (`could`) | DEV-03 (ANT+), DEV-12 (vendor services), TV-10 (store-installable Google TV build) | — none committed | `sb-adapter-ant` and a vendor adapter are declared slots behind `TrainerPort`; TV-10 is `ui/` + the Android TV build | — |

The cluster is the only release that adds a layer-3 crate with a runtime; it arrives behind ports exactly as the radio did, which is why v0.5 does not move anything in `sb-app` beyond its own use cases. `SYNC-17` (structured-workout import) lands in v0.4 as a `could` row behind SYNC-16's template switch.

### 4.1 First slice (v0.1): pair, one setpoint, append samples

Proven on real code, not sketched:

```
pair(&mut dyn TrainerPort, 4 s)
  └─ scan → prefer controllable → connect → request_control        DEV-01, DEV-05, PLT-15

RideSession::open(trainer, log, clock, RideId)
  ├─ apply_target(PercentFtp(88), 200 W) → 176 W → TrainerPort::set_target   WKT-19
  ├─ pump(64)  → drain poll_sample → one RideLogPort::append (one fsync)     DATA-01, NFR-02
  ├─ pause()   → 40 W, clock frozen                        LIVE-12
  └─ resume()  → full target at once, 5 s lead-in          LIVE-12
```

| Piece | Where |
|---|---|
| the traits | `sb-ports/src/{trainer,ride_log,clock}.rs` |
| the use cases | `sb-app/src/{pairing,session}.rs` |
| the doubles | `sb-testkit/src/lib.rs` (`FakeTrainer`, `InMemoryLog`, `ManualClock`) |
| the tests | `sb-app/tests/slice.rs` — no device, no runtime, no sleep |
| the real store | `sb-adapter-store` + `tests/file_log.rs` — reopen, recover, finalise |
| the real radio | `sb-adapter-ble` — FTMS parser unit-tested; transport type-checked against `btleplug` 0.13 |

What the tests assert, in requirement terms: a controllable trainer pairs and reaches `Ready`; a read-only trainer pairs with `control == false` and still records (DEV-01); nothing found is `NoTrainer`, not a panic; a 88 % target resolves to 176 W of 200 W and is written once (WKT-19); five samples produce **one** durable append (NFR-02); pause writes 40 W for a 200 W target and freezes the clock, resume writes the full target and opens the 5 s lead-in (LIVE-12); a timeout is retryable and a permanent rejection is not (ERG-01); finishing twice returns the same summary and refuses further samples (DATA-02).

Deliberately not in the first slice: the settling window and the D1/D2 detection loop (§9.3 — later in v0.1), notices, the full plan/preview model, history and export. Their homes are already fixed by the crate table: the detection rules belong in `sb-domain` next to `SetpointMachine`; notices in `sb-domain` + `sb-ipc`; the plan in `sb-domain`; history and export in `sb-app` + `sb-adapter-store` + `sb-adapter-export`.

---

## 5. Requirement ownership

[`requirements-ownership.md`](requirements-ownership.md) maps **every requirement ID** to its owning crate and port, in the order the requirement tables carry them:

* 152 feature rows — 141 active, 11 withdrawn — from CAP-01, CAP-02, CAP-03, CAP-04, CAP-06, CAP-07, CAP-08 and CAP-09 (CAP-05 is closed and carries no rows);
* the ten design features `DSN-01…DSN-10`;
* NFR-01…NFR-63 and the new **NFR-64** (test automation, §2.8).

**Requirements with no owner**

* **No active runtime requirement is unowned.** Every active feature row and every NFR has a crate, a port or `ui/` owner in the matrix.
* **No crate or port owner — design track only:** `DSN-01…DSN-10` and `TV-11` (Penpot frames; `ui/` implements after sign-off).
* **Owned by `ui/` (not a crate by design):** the presentation requirements — rendering, layout, copy, tone playout, accessibility and the responsive rules (`PLT-14`, `NFR-23`, `NFR-27`, `NFR-63`, and the `ui/`-led rows).
* **Withdrawn — no owner:** `DEV-09`, `LIVE-05`, `LIVE-07`, `LIVE-08`, `LIVE-09`, `WKT-28`, `DATA-08`, `SYNC-14`, `PLT-04`, `PLT-24`, `CLU-14`.
* **`could` rows in `Backlog` — declared slot, not built:** `DEV-03`, `DEV-12`, `TV-10`, `SYNC-17`.

---

## 6. Decisions on record

| ADR | Decision | Primary references |
|---|---|---|
| [0001](adr/0001-stack-rust-core-tauri-webui.md) | Rust core, Tauri v2 shell, web UI; Linux first; Slint and Dioxus considered and rejected | §15, §13.1, PLT-01, PLT-02, NFR-18 |
| [0002](adr/0002-hexagonal-and-enforced.md) | Hexagonal architecture, enforced by a CI dependency gate | PLT-18, NFR-56, NFR-64 |
| [0003](adr/0003-one-device-port.md) | One port for every device; radios only in adapters | PLT-18, Q7, NFR-56 |
| [0004](adr/0004-append-only-native-log.md) | Append-only native log is canonical; every other format is an export | DATA-01, DATA-11, DATA-12 |
| [0005](adr/0005-synchronous-ports.md) | Ports are synchronous; the async runtime is an adapter detail | derived from 0002, 0003 |
| [0006](adr/0006-pause-rule-in-domain.md) | The 20 % / 5 s pause rule is domain policy; the lead-in is not workout time | LIVE-12, WKT-12, ACT-02 |
| [0007](adr/0007-cluster-peer-to-peer-no-server.md) | Local cluster is peer-to-peer over the home WLAN; one leader, one controller per peripheral; no server | Q1, PLT-06…PLT-08, CLU-20…CLU-23, NFR-21, NFR-25, PLT-20 |
| [0008](adr/0008-test-automation-layering.md) | Test automation follows the hexagon: pure domain tests, use cases behind ports, a contract suite per adapter, e2e via the simulator; CI merge gate and a per-crate dev allowlist | NFR-64, NFR-26, NFR-56, PLT-15 |
| [0009](adr/0009-scale-rule-in-domain.md) | The scale rule lives in the domain; the stored start scale is an athlete value; the in-ride stepper changes only the per-ride step count | WKT-19, WKT-29, NFR-59, PLT-15, PLT-17 |

---

## 7. Known limits and divergences at this baseline

* **The pause lead-in clock rule is newer than the slice code.** LIVE-12 (2026-12-13) puts the 5 s lead-in outside the workout clock: the clock and every remaining time stay frozen until `LeadInComplete` at 5 000 ms. `crates/sb-app/src/session.rs` currently shifts the monotonic origin at `Continue`, and `sb-app/tests/slice.rs` asserts that older behaviour. The architecture fixes the owner and the target behaviour (§2.4); the code fix is tracked as card `t_c6b55a8f` so it is not silently assumed.
* **NFR-64's coverage floor and three-tap e2e are gates to wire with the test-automation work.** The merge gate that exists today is the `test` job (fmt, clippy, workspace tests) plus the architecture gate and its R4 planted-violation step. The coverage floor, the `sb-adapter-sim` contract run and the three-tap e2e over the `sim` feature are the acceptance of NFR-64 and land with it.
* **One device for the BLE adapter.** `sb-adapter-ble` is type-checked against `btleplug` 0.13 and its FTMS parser is unit-tested, but scan/connect/set-target have not run against a trainer. That is v0.1 acceptance, not an architecture gap; the port contract does not change if the transport turns out to need a fix.
* **The laptop bridge is a declared slot, not a build on the Linux-first path.** With the Tauri v2 shell the core is in-process, so `sb-adapter-ble` is the laptop's device path; `sb-adapter-bridge` stays the same port's adapter for a browser-hosted client (PLT-18) and `sb-shell-tauri`'s `select_trainer()` is the one line that would choose it.
* **The store is a file log**, chosen to meet DATA-01 and NFR-02 with the smallest thing that works. §15 leaves the engine open; `RideLogPort`, `LocalStorePort`, `LibraryPort` and `SecretStorePort` are the seams, and `sb-adapter-store` is the only crate that would change.
* **`ui/` is a placeholder.** The web UI has no architecture of its own yet beyond "it speaks `sb-ipc` over Tauri commands and never sees a domain type".
* **The cluster (v0.5) is declared, not built.** `sb-cluster` is not a workspace member yet; its crate row and allowlist are fixed here and in the crate table so the v0.5 build starts from requirements, not from a hand-written protocol (PLT-20, §13).
