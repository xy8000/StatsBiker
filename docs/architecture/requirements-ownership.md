# Requirement ownership — every requirement, its crate and its port

**Reconciled with:** [`../requirements.md`](../requirements.md), revision **2026-12-14 (third pass)** — 152 feature rows (141 active, 11 withdrawn), 10 design features (`DSN-01…DSN-10`) and 63 NFRs, plus **`NFR-64`**, the new test-automation requirement added in the same pass.
**Architecture:** [`README.md`](README.md) — the crate table (§1), the port table (§2.2) and the layering rules (§2, §3).

This is the answer to *"say for each requirement which crate/port owns it; list any requirement with no owner."* It is generated from the requirement rows, one row per ID, in the order the requirement tables carry them.

## How to read a row

* **Owner** — the crate(s) or participant that own the rule. The first name is the primary owner; a later name is a collaborator that must not be skipped (for example `sb-ports` for a port trait, `ui/` for a rendered surface).
* **Port / where** — the port from README §2.2 the requirement crosses, and the module or collaborator that completes it. Where no port is named the work stays inside one layer.
* `ui/` is the web-asset client (laptop, phone and TV from one asset tree). It is **not a crate** and has no Cargo manifest; it speaks only sb-ipc DTOs (README §1).
* `Design track` is Penpot + `docs/penpot/` — a design feature produces no runtime code; `ui/` builds the surface after the operator's sign-off.
* `Backlog` rows (`could`) carry a **declared owner slot** and are not built. `withdrawn` rows have no owner, no code and no design; the ID is kept and never reused.

## Summary

| Bucket | Count | Owner |
|---|---|---|
| Feature rows, active (`must`/`should`/`could`) | 141 | all attributed below |
| Feature rows, withdrawn | 11 | none — no owner, no code (ID kept) |
| Design features (`DSN-01…DSN-10`) | 10 | design track (Penpot); `ui/` implements after sign-off |
| NFRs `NFR-01…NFR-63` | 63 | all attributed below |
| `NFR-64` test automation (same pass) | 1 | all crates + `sb-testkit` + the CI gate |

**Requirements with no owner**

* **No active runtime requirement is unowned** — every active feature row and every NFR has a crate, port or `ui/` owner in the tables below.
* **No crate or port owner — design track only:** `DSN-01…DSN-10` and `TV-11`. These are design deliverables in Penpot (plus `style-guide.md`), not runtime code; the implementation surface they unblock is `ui/`.
* **Owned by `ui/` (no crate by design):** the pure presentation requirements — `PLT-14`, `NFR-23`, `NFR-27`, `NFR-63` and the `ui/`-led rows below (rendering, layout, copy, tone playout). `ui/` is a first-class participant of the architecture (README §1) and is where the style guide is made binding; it is not a Cargo crate.
* **Withdrawn — no owner, by definition:** `DEV-09`, `LIVE-05`, `LIVE-07`, `LIVE-08`, `LIVE-09`, `WKT-28`, `DATA-08`, `SYNC-14`, `PLT-04`, `PLT-24`, `CLU-14`.
* **`could` rows in Backlog — declared slot, not built:** `DEV-03` (`sb-adapter-ant` slot behind `TrainerPort`), `DEV-12` (vendor adapter slot behind `TrainerPort`), `TV-10` (`ui/` + Google TV build, no core change), `SYNC-17` (lands v0.4 in `sb-adapter-sync`).


### CAP-01 — Ride capture and device connectivity (17 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| DEV-01 | must | sb-adapter-ble | `TrainerPort` — FTMS parse, control-capability/read-only label; sb-app pairing; sb-domain device vocabulary |
| DEV-02 | must | sb-adapter-ble | `TrainerPort` (control = false) — sb-domain source/metric vocabulary; sb-app pairing |
| DEV-03 | could | Backlog — `sb-adapter-ant` slot | `TrainerPort`; not built (`could`, Backlog 2026-12-12) |
| DEV-04 | must | sb-domain, sb-app | `TrainerPort` + `RideLogPort`; per-metric source priority in domain; ui/ shows the resolved source |
| DEV-05 | must | sb-domain, sb-adapter-ble | `TrainerPort` — `DeviceState` machine in `sb-domain/src/device.rs`; ride survives with no device in sb-app |
| DEV-06 | must | sb-domain, sb-app | `ClockPort` + `RideLogPort` — gap rule in domain, gap decision in the use case, never interpolation |
| DEV-07 | must | sb-adapter-ble, sb-app | `TrainerPort` — reconnect/backoff/re-request control in the adapter; re-apply target and one ride in `RideSession` |
| DEV-08 | must | sb-domain, sb-app | `TrainerPort` (release, simulation) — switch policy in domain; intervention recorded through `RideLogPort` |
| DEV-09 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| DEV-10 | must | sb-domain, sb-app | `LocalStorePort` (per-ride connection log) + `ExportPort` (JSON and plain-text export) |
| DEV-11 | should | sb-adapter-store, sb-adapter-ble | `LocalStorePort` (remembered devices and roles) + `TrainerPort` (connected before the first tap) |
| DEV-12 | could | Backlog — vendor adapter slot | `TrainerPort`; not built (`could`, Backlog 2026-12-12) |
| DEV-13 | must | sb-domain, sb-app | `TrainerPort` (transports reported per peripheral) + `LocalStorePort` (operator's transport choice); ui/ |
| ERG-01 | must | sb-domain, sb-app | `TrainerPort` + `ClockPort` — setpoint machine and retry ladder in `sb-domain/src/setpoint.rs`; attempts in the connection log |
| ERG-02 | must | sb-domain, sb-app | `TrainerPort` (`poll_sample`, `state`) + `ClockPort` — the two detection rules in `sb-domain/src/setpoint.rs` |
| ERG-03 | must | sb-domain, sb-app | `TrainerPort` + `ClockPort` — restoration evaluated in the session loop; notice resolved automatically |
| ERG-04 | should | sb-app, sb-domain | `LocalStorePort` — setpoint writes, retries, decisions and notice transitions in the per-ride log |

### CAP-02 — Live view and graphs (17 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| LIVE-01 | must | ui/, sb-domain | sb-ipc DTOs; the tolerance band max(10 W, 5 %) is domain policy shared with ERG-02 |
| LIVE-02 | must | ui/, sb-ipc | path `TrainerPort` → sb-app → sb-ipc → ui/; the chart is ui/; latency is NFR-09 |
| LIVE-03 | must | ui/, sb-domain | sb-ipc plan target curve and zone fill from the domain zone model |
| LIVE-04 | must | ui/, sb-domain | sb-ipc interval position; progress bar is LIVE-11 |
| LIVE-05 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| LIVE-06 | must | sb-app, ui/ | `ClockPort` + `TrainerPort` (per-source freshness); sb-ipc DTO; indicator in ui/ |
| LIVE-07 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| LIVE-08 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| LIVE-09 | withdrawn | — | withdrawn: superseded by CLU-10; the cluster mirror replaces the standalone viewer |
| LIVE-10 | must | ui/, sb-ipc | `Sample.cadence_rpm`; freshness from sb-app; number, never a chart |
| LIVE-11 | must | ui/, sb-domain | sb-ipc plan timeline and zone colours; free ride shows the neutral bar |
| LIVE-12 | must | sb-domain, sb-app | `TrainerPort` + `ClockPort` — `sb-domain/src/pause.rs`; the lead-in runs outside the workout clock (README §2.4) |
| NTC-01 | must | sb-domain, sb-app | sb-ipc notice DTOs — announcement, 8 s cooldown, standing state shared by both clients |
| NTC-02 | must | ui/, sb-domain | ui/ dialog (app) and reserved rail (laptop); cooldown fixed at raise in domain; sb-ipc |
| NTC-03 | must | sb-domain, ui/ | domain tone eligibility (warm-up only); sb-ipc event; ui/ plays the tone alongside the visual |
| NTC-04 | must | ui/, sb-domain | actionability in domain; two fixed slots (Pause, Sim) and theme tokens in ui/; sb-ipc |
| ANA-11 | must | sb-domain, ui/ | seven-zone model and fixed boundaries in domain; colour tokens in ui/; ride stores the model (DATA-13) |

### CAP-03 — Workout library and execution (28 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| WKT-01 | must | sb-adapter-store, sb-app | `LibraryPort` — configured folder, no network request; library list in ui/ |
| WKT-02 | must | sb-domain, sb-adapter-store | native template model in domain; the file format is parsed and encoded in the store adapter (serde lives here) |
| WKT-03 | must | ui/, sb-domain | thumbnail profile generated from the parsed model; sb-ipc; budget NFR-11 |
| WKT-04 | must | ui/, sb-domain | detail profile from the parsed model; sb-ipc |
| WKT-05 | must | sb-domain, sb-app | preview computed at runtime from the parsed model; the store never holds profile images |
| WKT-06 | must | sb-domain, sb-app | repeat-count adjustment in the plan builder; integer −/+ control in ui/ |
| WKT-07 | must | sb-domain | duration derived from the template and repeat count; sb-ipc/ui display it as a value only |
| WKT-08 | must | sb-domain, ui/ | 1..=99 bounds and internal refusal in the plan builder; buttons disabled at the bounds, no error text |
| WKT-09 | must | sb-domain, sb-app | duration, kJ and load estimates recomputed in domain; sb-ipc/ui label them as estimates |
| WKT-10 | must | sb-domain, sb-app | plan checksum in domain; ≤ 100 ms budget through sb-ipc to ui/ |
| WKT-11 | must | sb-app, sb-domain | `TrainerPort` + `ClockPort` — segment timeline and ramp in domain; `RideSession` drives the setpoint machine |
| WKT-12 | must | sb-domain, sb-app | `TrainerPort` + `RideLogPort` — `Next` forward only; pause/resume per README §2.4; interventions recorded; one Next control in ui/ |
| WKT-13 | should | sb-domain, sb-app | five validation failures in domain; batch counts through `LibraryPort`; sb-ipc/ui dialog carries the count only |
| WKT-16 | must | sb-app, sb-domain | `LocalStorePort` (durable ≤ 1 s) + next-segment-boundary rule in domain; sb-ipc/ui |
| WKT-17 | must | sb-domain, sb-app | `LocalStorePort` mode memory + `RideLogPort` record; written at Start; one-tap override in ui/ |
| WKT-18 | must | sb-domain, sb-app | `TrainerPort` release/set_target + `ClockPort`; intervention in `RideLogPort`; mode/target labels in ui/ |
| WKT-19 | must | sb-domain, sb-app | `LocalStorePort` (stored `n₀`), `TrainerPort`, `RideLogPort` — scale arithmetic in domain (README §2.5) |
| WKT-20 | must | sb-app, sb-adapter-store | `LocalStorePort` (planned entries) + `SyncPort` (optional Intervals.icu planned-workout read) + sb-ipc/ui |
| WKT-21 | must | sb-domain, ui/ | signal rules and beep counts in domain; sb-ipc event; ui/ plays the tone; categories persisted via `LocalStorePort` |
| WKT-22 | must | sb-app, sb-domain | `RideLogPort::finalise` (idempotent); no trainer release; ui/ opens the summary |
| WKT-23 | must | sb-domain, sb-app | summary from `RideLogPort` + `LocalStorePort` (sync state); sb-ipc DTOs; ui/ renders; Quit is PLT-16 |
| WKT-24 | must | sb-app, sb-adapter-store | `LibraryPort` / `LocalStorePort` — four starter templates shipped as ordinary native files, `% FTP` only |
| WKT-25 | should | sb-app, sb-adapter-store | `LibraryPort` / `LocalStorePort` — restore missing starters by starter identity; settings action in ui/ |
| WKT-26 | must | sb-domain, sb-app | `TrainerPort` (SIM/release) + `RideLogPort` — free-ride session mode and new-ride switch; greyed gauge in ui/ |
| WKT-27 | must | sb-domain, sb-app | slot classification in domain; grouping from `LibraryPort`; same groups in ui/ on both clients |
| WKT-28 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| WKT-29 | must | ui/, sb-domain, sb-app | scale stepper on both ride screens; `d` only through `RideSession`, never writes `n₀`; sb-ipc; gauge and graph unchanged |
| ACT-02 | must | sb-domain, sb-app | `TrainerPort` + `RideLogPort` — Pause (LIVE-12) and Sim (WKT-18); interventions recorded, recording continues |

### CAP-04 — Ride persistence and history (15 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| DATA-01 | must | sb-app, sb-adapter-store | `RideLogPort::append` = one durable transaction per tick; `ClockPort`; append-only invariants in `sb-domain/src/ride.rs` |
| DATA-02 | must | sb-domain, sb-adapter-store | `RideLogPort::finalise` — idempotent immutable summary under a stable `RideId`; sb-app |
| DATA-03 | must | sb-app, sb-adapter-store | history query over `RideLogPort` / `LocalStorePort`; filter/sort index in the store; sb-ipc/ui |
| DATA-04 | must | ui/, sb-domain | min/max decimation over committed samples; sb-ipc; the single export entry sits in the ride detail |
| DATA-05 | must | sb-adapter-export, sb-domain | `ExportPort` — FIT/TCX/CSV from committed samples; resolved series and failover events in domain; sb-app; ui/ entry |
| DATA-06 | must | sb-domain, sb-adapter-store | raw log separate from derived summaries; recompute from raw; `RideLogPort` |
| DATA-07 | should | sb-domain, sb-app | content hash and duplicate rule in domain; merge use case; store keeps both raw logs |
| DATA-08 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| DATA-09 | should | sb-app, sb-adapter-store | retention policy + whole-ride purge through `LocalStorePort`; export in the ride detail first; ui/ confirmation |
| DATA-10 | must | sb-adapter-store, sb-app | `LocalStorePort` backup/restore with newer-schema refusal; settings entry in ui/; schema rules PLT-09 |
| DATA-11 | must | sb-domain, sb-adapter-store | `RideLog` canonical native format; `ExportPort` is export only; an import converts once in sb-app |
| DATA-12 | must | sb-adapter-store | documented, self-describing record format; schema owned by the store adapter; `LocalStorePort` / `RideLogPort` |
| DATA-13 | must | sb-domain, sb-app | ride snapshot (base FTP, `n₀`, step count, zone model, max HR) captured in the ride record; `RideLogPort` |
| DATA-14 | must | sb-domain, sb-adapter-store | full-resolution samples + FTP/max HR in the ride; domain computes no NP, IF or TSS; `ExportPort` |
| ANA-10 | must | sb-domain, sb-app | derived zones, load and power figures from the ride's own stored snapshot; `RideLogPort` read |

### CAP-06 — Interoperability and sync (17 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| SYNC-01 | must | sb-adapter-sync, sb-app | `SyncPort` — Intervals.icu upload with the stable `external_id` within 60 s; queue in sb-app; `LocalStorePort`; ui/ |
| SYNC-02 | must | sb-app, sb-adapter-store | `SyncQueue` persisted in `LocalStorePort`; `SyncPort` retries when reachable; manual retry in ui/ |
| SYNC-03 | must | sb-adapter-sync, sb-app | `external_id` and outcome in `SyncPort` adapter; remote ID in `LocalStorePort` |
| SYNC-04 | must | sb-domain, sb-app | content hash and duplicate rule; already-synced state from `LocalStorePort`; ui/ |
| SYNC-05 | must | sb-domain, sb-app | conflict policy in domain; `SyncPort` reads remote state; `LocalStorePort` holds review state; conflict view in ui/ |
| SYNC-06 | must | sb-adapter-sync, sb-app | `SyncPort` — retry ladder, 429 `Retry-After`, permanent-auth stop; `ClockPort`; attempts in `LocalStorePort`; wait in ui/ |
| SYNC-07 | must | sb-app, sb-adapter-store | per-ride/per-destination sync state machine and audit log in `LocalStorePort`; sb-ipc/ui |
| SYNC-08 | must | sb-app, sb-adapter-sync | manual re-sync and repair use case through `SyncPort`, safe to repeat; ui/ |
| SYNC-09 | must | sb-adapter-store, sb-adapter-sync | `SecretStorePort` (encrypted at rest, never logged) + credential rotation keeping the queue; ui/ without the key |
| SYNC-10 | should | sb-adapter-sync, sb-app | `SyncPort` pull (JSON/FIT); sb-app import; domain converts once into the native log (`RideLogPort`) |
| SYNC-11 | should | sb-adapter-sync, sb-app | `SyncPort` Strava destination within rate limits; upload ID in `LocalStorePort` |
| SYNC-12 | should | sb-adapter-sync | per-destination field mapping and defaults; settings in `LocalStorePort`; ui/ mapping editor |
| SYNC-13 | should | sb-domain, sb-app | tombstone rule (shared with CLU-21); tombstones in `LocalStorePort`; `SyncPort` replay checks |
| SYNC-14 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| SYNC-15 | must | sb-domain, sb-app | proposal and conflict rules in domain; `SyncPort` athlete-value sync; `LocalStorePort` settings and athlete record; ui/ |
| SYNC-16 | must | sb-app, sb-adapter-sync | four switches gated in the use cases, off by default in `LocalStorePort`; `SyncPort` makes no request when off; ui/ |
| SYNC-17 | could | sb-adapter-sync, sb-app | `SyncPort` structured-workout fetch; native model and refusal in domain; `LocalStorePort` / `LibraryPort`; template switch; ui/ |

### CAP-07 — Platform and operations (24 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| PLT-01 | must | sb-shell-tauri, sb-adapter-ble | Android target of the same Tauri shell and ui/ (priority 2); iOS deferred (priority 5); `PlatformPort` for permissions; see README §2.7 |
| PLT-02 | must | sb-shell-tauri, sb-adapter-ble | Linux first (priority 1), Windows next (priority 3); macOS not a target; see README §2.7 |
| PLT-03 | must | sb-domain, sb-ipc | one model, one DTO contract, one ui/ for both clients; lease policy in domain; `SessionAgreementPort` when clustered; parity test NFR-12 |
| PLT-04 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| PLT-05 | must | sb-domain, sb-app | `local only` / `pending` / `silent` / `lost` vocabulary in domain; use cases local-first; `ReplicationPort` conveys `pending`; ui/ labels |
| PLT-06 | must | sb-adapter-store, sb-app | `LocalStorePort` + `RideLogPort` complete replica; `ReplicationPort` converges peers; no central service anywhere |
| PLT-07 | must | sb-domain, sb-app | `TrustPort` (wire, key pinning) in sb-cluster + `LocalStorePort` trust list; QR/six-digit entry in ui/ |
| PLT-08 | must | sb-domain, sb-cluster | `TrustPort` refuses unpaired devices before a record moves; trust list in `LocalStorePort`; there is no login to build |
| PLT-09 | must | sb-adapter-store | schema versioning and forward migration in the store; `LocalStorePort` backup hook; diagnostics entry in ui/ |
| PLT-10 | should | sb-app, sb-ipc | diagnostics use case over store health, `ReplicationPort` state and logs; `ExportPort` bundle; ui/ |
| PLT-11 | must | sb-app, sb-adapter-sync | no telemetry; egress exists only in sb-adapter-sync and sb-cluster (R3/R5); switches default off in `LocalStorePort`; ui/ states destinations |
| PLT-12 | must | sb-shell-tauri, sb-ipc | `PlatformPort` capability report per platform; `CapabilitiesDto`; ui/ setup and diagnostics |
| PLT-13 | should | sb-domain, sb-cluster | `TrustPort` version handshake; version-refusal policy in domain; message in ui/; local store stays usable |
| PLT-14 | must | ui/ | single style-guide token set for both clients; sb-ipc stable DTOs; no crate rule |
| PLT-15 | must | sb-app, ui/ | start-path use case (pre-selection, `n₀` write via `LocalStorePort`, GO through `TrainerPort`); sb-ipc; three-tap e2e over sb-adapter-sim |
| PLT-16 | must | ui/, sb-app | Quit on the summary only after finalise; guarded leaving use case; `RideLogPort` |
| PLT-17 | must | sb-adapter-store, sb-app | `LocalStorePort` + `RideLogPort` local store, schema, migration and survival; value keys in domain; no server copy |
| PLT-18 | must | sb-ports, sb-adapter-ble | `TrainerPort` and adapters behind it; rules R1/R2/R5/R6 plus the CI planted violation; `wire()` in sb-shell-tauri chooses the adapter |
| PLT-19 | must | ui/, sb-domain | one copy catalogue in ui/; English error strings in sb-domain/sb-ports; exported log text; no locale formats |
| PLT-20 | must | sb-cluster | `DiscoveryPort`, `TrustPort`, `ReplicationPort`, `SessionAgreementPort`, `SessionStatePort` over openraft, Loro, mdns-sd/platform DNS-SD; pinned with licence; CI inventory |
| PLT-21 | must | ui/, sb-shell-tauri | setup screen in ui/; `PlatformPort` permission rows and OS routes; `LocalStorePort` athlete values; sb-ipc |
| PLT-22 | must | sb-shell-tauri, sb-app | `PlatformPort` background execution, foreground service, keep-awake, notifications; `RideSession` recovery via `RideLogPort`; sb-adapter-ble suspended state; ui/ |
| PLT-24 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| ANA-12 | must | sb-domain, sb-app | five HR zones and the estimate policy in domain; `LocalStorePort` athlete value; settings/setup in ui/; ride snapshot (DATA-13) |

### CAP-08 — Local multi-device cluster (23 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| CLU-01 | should | sb-cluster, sb-ipc | `DiscoveryPort` — mdns-sd on desktop, platform DNS-SD on Android; list in ui/; 3 s presence and removal |
| CLU-02 | should | sb-domain, sb-cluster | `TrustPort` — six-digit code, 120 s, five attempts, pinned keys; policy in domain; trust list in `LocalStorePort`; ui/ |
| CLU-03 | should | sb-domain, sb-app | `SessionAgreementPort` (openraft) — membership table model and rules in domain; sb-ipc/ui |
| CLU-04 | should | sb-domain, sb-app | link score and election weight pure policy in domain; `TrainerPort` link metrics; `SessionAgreementPort` election call; never shown (NFR-55) |
| CLU-05 | should | sb-domain, sb-app | reach eligibility and `no eligible Main` rules; `SessionAgreementPort`; notice via sb-ipc/ui |
| CLU-06 | should | sb-domain, sb-cluster | `SessionAgreementPort` (openraft) — quorum table and fence rules in domain; sb-app; recording continues; warning notice |
| CLU-07 | should | sb-domain, sb-cluster | `SessionAgreementPort` — per-peripheral lease (TTL 3 s, renewal 1 s, fence); sb-app routes; `TrainerPort` owner writes |
| CLU-08 | should | sb-domain, sb-cluster | `SessionStatePort` (Loro) replicated documents; Main sequencing in domain/app; `LocalStorePort` local record; NFR-35/36 |
| CLU-09 | should | sb-app, sb-cluster | `SessionStatePort` atomic snapshot; apply use case; atomic snapshot model in domain; `joining` state in ui/ |
| CLU-10 | should | sb-app, ui/ | `SessionStatePort` mirroring; shadow log via `RideLogPort`; `SessionAgreementPort` handover; read-only ui/ plus `Take over` |
| CLU-11 | should | sb-domain, sb-cluster | `SessionAgreementPort` (openraft) — heartbeat 500 ms / 1.5 s, triggers, hysteresis in domain; timers in sb-app via `ClockPort`; notice |
| CLU-12 | should | sb-domain, sb-app | notice model in domain raised from cluster events; sb-ipc; reserved rail and status strip in ui/; no modal |
| CLU-13 | should | sb-cluster, ui/ | `SessionAgreementPort` participant without peripherals; display-only mode in sb-app; 10-foot layout in ui/ |
| CLU-14 | withdrawn | — | withdrawn: no code, no design, no owner (ID kept, never reused) |
| CLU-15 | should | sb-domain, sb-app | inventory and link score in domain; `SessionStatePort` publisher; `TrainerPort` discovery and link metrics; sb-ipc/ui |
| CLU-16 | should | sb-app, sb-cluster | proxy routing, owner receipt timestamp and `via` tag; `SessionStatePort` stream; `TrainerPort` owner write; ride provenance through `RideLogPort` |
| CLU-17 | should | sb-domain, sb-app | claim/fence resolution in domain; `SessionAgreementPort`; `TrainerPort` control permission; connection log via `LocalStorePort` |
| CLU-18 | should | sb-domain, sb-app | inventory ownership rules; `SessionStatePort`; `SessionAgreementPort` lease re-grant; `TrainerPort` claim; notice in ui/ |
| CLU-19 | should | ui/, sb-ipc | membership and inventory DTOs from sb-app; status strip yields to a notice without moving; no device-level rating |
| CLU-20 | must | sb-adapter-store, sb-app | `LocalStorePort` + `RideLogPort` complete replica; `ReplicationPort` (sb-cluster) between peers; no master; no server |
| CLU-21 | must | sb-domain, sb-app | HLC, LWW register and tombstone rules in domain; `ReplicationPort` (sb-cluster); `LocalStorePort` / `RideLogPort`; ui/ states the replacement |
| CLU-22 | must | sb-cluster, sb-domain | `TrustPort` refuses an unpaired peer before any record; unpair stops replication; local copy stays; trust list in `LocalStorePort` |
| CLU-23 | should | sb-app, sb-ipc | `ReplicationPort` status (last convergence, pending count); notice model; reserved status region in ui/ |

### CAP-09 — TV client (11 rows)

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| TV-01 | should | ui/, sb-cluster | one `Connect`; `DiscoveryPort` finds the session; `TrustPort` optional code; join use case in sb-app |
| TV-02 | should | ui/, sb-ipc | idle screen from the advertised-session DTO; no other action |
| TV-03 | should | ui/, sb-ipc | 10-foot render driven by mirrored `SessionStatePort` DTOs; no controls of any kind |
| TV-04 | should | ui/, sb-cluster | TV layout carries no write controls; display-only member holds no lease and has no write path (CLU-13) |
| TV-05 | should | sb-cluster, sb-app | `SessionAgreementPort` participant without BLE or peripherals; display-only mode in sb-app; ui/ consumes mirrored state |
| TV-06 | should | ui/, sb-ipc | connection-state DTO from sb-app; status area; no dialogs |
| TV-07 | should | sb-app, sb-cluster | removal from trust/membership via `TrustPort` / `SessionAgreementPort`; TV ends the session and returns to idle; no self-removal in ui/ |
| TV-08 | should | sb-cluster, sb-app | rejoin after Main silent/restart (`DiscoveryPort` + `SessionAgreementPort`); no input, no second session |
| TV-09 | should | ui/, sb-ipc | TV keeps only the last session identifier; no `LocalStorePort` or `RideLogPort` on the TV; clearing returns to first run |
| TV-10 | could | Backlog — ui/ + Google TV build | `could`, Backlog 2026-12-12; 10-foot layout and remote navigation; no core change |
| TV-11 | should | Design track — Penpot | two 1920×1080 TV frames (design gate); no crate; `ui/` builds them later |

### Design features (`DSN-01…DSN-10`)

| ID | Capability | Owner | Surface / note |
|---|---|---|---|
| DSN-01 | CAP-01 | Design track — Penpot | device pairing and roles; `ui/` implements after operator sign-off |
| DSN-02 | CAP-02 | Design track — Penpot | live ride states (stale, gap, reconnect); `ui/` implements after operator sign-off |
| DSN-03 | CAP-02 | Design track — Penpot | notices across both clients; `ui/` implements after operator sign-off |
| DSN-04 | CAP-03 | Design track — Penpot | workout detail and pre-start estimates; `ui/` implements after operator sign-off |
| DSN-05 | CAP-03 | Design track — Penpot | post-ride summary and ride detail; `ui/` implements after operator sign-off |
| DSN-06 | CAP-04 | Design track — Penpot | history list and ride actions; `ui/` implements after operator sign-off |
| DSN-07 | CAP-06 | Design track — Penpot | sync surface; `ui/` implements after operator sign-off |
| DSN-08 | CAP-07 | Design track — Penpot | athlete and settings surfaces; `ui/` implements after operator sign-off |
| DSN-09 | CAP-07 | Design track — Penpot | diagnostics and connection log; `ui/` implements after operator sign-off |
| DSN-10 | CAP-08 | Design track — Penpot | cluster states (quorum, lease, read-only, failover); `ui/` implements after operator sign-off |

## Non-functional requirements

| ID | Pri | Owner | Port / where |
|---|---|---|---|
| NFR-01 | — | sb-adapter-ble, sb-app | `TrainerPort` delivers every notification at the device rate; `RideSession::pump` batches to `RideLogPort` |
| NFR-02 | — | sb-adapter-store, sb-app | `RideLogPort::append` = one fsync'd transaction per 1 Hz tick — structural |
| NFR-03 | — | sb-adapter-ble, sb-app | `TrainerPort` reconnect backoff; `RideSession` re-applies the last target |
| NFR-04 | — | sb-app, ui/ | staleness policy in domain evaluated with `ClockPort`; sb-ipc; indicator in ui/ |
| NFR-05 | — | sb-adapter-ble, sb-domain | `TrainerPort` 2 s timeout contract; retry ladder in `sb-domain/src/setpoint.rs` |
| NFR-06 | — | sb-domain, sb-app | gap rule (no sample within 2× the expected period) in domain; `RideLogPort` records the gap with cause |
| NFR-07 | — | sb-adapter-sim, sb-testkit | soak test over the simulated source; `RideLogPort` persistence; a NFR-64 test |
| NFR-08 | — | sb-ports, sb-shell-tauri | `ClockPort` (epoch + monotonic); `SystemClock` in the shell; the domain never reads a clock |
| NFR-09 | — | ui/, sb-ipc | path `TrainerPort` → sb-app → sb-ipc → ui/; measured end to end |
| NFR-10 | — | ui/, sb-domain | chart render plus min/max decimation from the domain projection; sb-ipc |
| NFR-11 | — | sb-domain, ui/ | profile and thumbnail computed from the model (pure); render budget in ui/ |
| NFR-12 | — | sb-domain, sb-ipc | one model, one DTO contract, one ui/ for both clients; parity fixtures in `sb-testkit` |
| NFR-13 | — | sb-adapter-store, sb-app | `LocalStorePort` / `RideLogPort` are local; `SyncQueue` survives offline; no peer or destination needed |
| NFR-14 | — | sb-app, sb-adapter-sync | `SyncQueue` + `SyncPort` upload; `ClockPort` |
| NFR-15 | — | sb-app, sb-adapter-store | retention policy; whole-ride purge through `LocalStorePort`; default keep raw |
| NFR-16 | — | sb-adapter-store, sb-app | `LocalStorePort` backup/restore; newer-schema refusal; timed restore drill (NFR-64 test) |
| NFR-17 | — | sb-adapter-store | store format, compression and index; no downsampling (domain and `RideLogPort` invariant) |
| NFR-18 | — | sb-shell-tauri, ui/ | target builds and device matrix; Linux first, then Android, Windows, Google TV (v0.6), iOS deferred; see README §2.7 |
| NFR-19 | — | sb-shell-tauri, sb-adapter-store | composition + store open + ui/ asset load; measured cold start |
| NFR-20 | — | sb-cluster, sb-adapter-sync | TLS 1.2+ for outbound sync (pinned in the sync adapter); encrypted credentials via `SecretStorePort`; never logged |
| NFR-21 | — | sb-domain, sb-cluster | single-writer lease policy in domain; `SessionAgreementPort` lease/fence; `TrainerPort` one control link; direct handover PLT-03 |
| NFR-22 | — | arch rules + adapters | no network dependency in any inner crate (R3/R5); egress only in sb-adapter-sync and sb-cluster; PLT-11 switches default off |
| NFR-23 | — | ui/ | tokens, contrast, 200 % scaling and non-colour cues in ui/ and style-guide.md; sb-ipc exposes the labels |
| NFR-24 | — | sb-adapter-store, sb-domain | `RideLogPort` checksums per segment, fsync ≤ 1 s, verify on read; invariants in domain |
| NFR-25 | — | sb-cluster, sb-domain | `TrustPort` version handshake: version in every handshake, incompatible peer refused, 0 partial writes; policy in domain |
| NFR-26 | — | sb-adapter-sim, sb-testkit | simulated FTMS source and fault modes behind `TrainerPort`; port-contract suite in `sb-testkit`; CI runs it |
| NFR-27 | — | ui/ | app dialog over an identical screen; laptop reserved rail; boxes measured in ui/; style-guide layout |
| NFR-28 | — | sb-domain, sb-app | detection and decision in domain; loop timings with `ClockPort`; sb-ipc/ui notice latency |
| NFR-29 | — | ui/, sb-domain | tone paired with visual; tone eligibility (warm-up only) in domain; sb-ipc; ui/ plays the tone |
| NFR-30 | — | ui/, sb-domain | two fixed slots (Pause, Sim) and theme tokens in ui/; actionability in domain; sb-ipc; rail height per NFR-27 |
| NFR-31 | — | sb-app, ui/ | start-path use case and screens/DTOs; `LocalStorePort` + `TrainerPort`; three-tap e2e over sb-adapter-sim |
| NFR-32 | — | sb-adapter-store, sb-app | `LocalStorePort` + `RideLogPort` local-first persistence, migration, survival; test with peers off |
| NFR-33 | — | sb-app, sb-adapter-store | confirmed FTP write durable ≤ 1 s through `LocalStorePort`; next-boundary rule in domain |
| NFR-34 | — | sb-domain, sb-cluster | election policy and weights in domain; `SessionAgreementPort` (openraft); timers in sb-app; 3-device rig test |
| NFR-35 | — | sb-cluster, sb-app | `SessionStatePort` (Loro) live metrics at 1 Hz; sb-app publisher; sb-ipc/ui consumer |
| NFR-36 | — | sb-domain, sb-cluster | interval events in domain; `SessionStatePort`; sb-ipc/ui |
| NFR-37 | — | sb-domain, sb-app | heartbeat 500 ms, 3 missed ≈ 1.5 s, policy in domain; `SessionAgreementPort`; `ClockPort` |
| NFR-38 | — | sb-domain, sb-cluster | lease and role failover rules in domain; `SessionAgreementPort`; `TrainerPort` owner writes; sb-app |
| NFR-39 | — | sb-domain, sb-cluster | lease and fence in domain; `SessionAgreementPort` (Raft fence); `TrainerPort` owner guard; simulator log test |
| NFR-40 | — | sb-domain, sb-cluster | quorum table (floor(N/2)+1 from N≥3; N=2 one-voter Main + non-voting Mirror); `SessionAgreementPort` config; sb-app |
| NFR-41 | — | sb-domain, sb-app | reach and weight policy; mesh probe RTT/loss via sb-cluster and `ClockPort`; wired demotion |
| NFR-42 | — | sb-app, sb-cluster | late-join snapshot via `SessionStatePort`; atomic apply in sb-app/domain; `joining` in ui/ |
| NFR-43 | — | sb-app, sb-cluster | session actions mirrored through `SessionStatePort`; sb-ipc/ui render ≤ 1 s |
| NFR-44 | — | sb-domain, ui/ | cluster notice model and severity in domain; sb-ipc; reserved rail and status strip in ui/; NFR-27 geometry |
| NFR-45 | — | sb-domain, sb-app | proposal and conflict rules in domain; SYNC-15 use case; sb-adapter-sync; `LocalStorePort`; confirmation in ui/ |
| NFR-46 | — | sb-app, sb-cluster | proxy tag and owner receipt timestamp; `SessionStatePort`; sb-adapter-ble owner; sb-ipc/ui |
| NFR-47 | — | sb-app, sb-cluster | command routed controller → owner → trainer ack → controller; `TrainerPort` owner write; fence in domain |
| NFR-48 | — | sb-domain, sb-cluster | per-peripheral lease and fence policy; `SessionAgreementPort`; `TrainerPort` owner write guard; simulator log test |
| NFR-49 | — | sb-domain, sb-app | inventory and claim rules; `SessionAgreementPort` lease; `SessionStatePort`; `TrainerPort` connect; `lost` notice in ui/ |
| NFR-50 | — | ui/, sb-ipc | status strip and inventory DTOs from sb-app; 0 px shift measured in ui/ |
| NFR-51 | — | sb-domain, sb-adapter-ble | adapter link measurements; classification in domain (2 s recompute, 10 s window); publication via `SessionStatePort`; bars in ui/ |
| NFR-52 | — | sb-domain | pure link-score classification function; tested against scripted conditions (adapter supplies the inputs) |
| NFR-53 | — | sb-domain, sb-app | margin, hysteresis and cooldown policy in domain; election trigger loop via `ClockPort`; `SessionAgreementPort` |
| NFR-54 | — | sb-domain, sb-cluster | fence and role rules; `SessionAgreementPort` (openraft) fences; `TrainerPort` writes; fence-log test |
| NFR-55 | — | sb-domain, sb-ipc | weight computed in domain only; excluded from sb-ipc DTOs and ui/; accessibility-tree assertion |
| NFR-56 | — | sb-ports, sb-adapter-ble | `TrainerPort` boundary; only adapters implement it (ble, bridge declared slot, sim); R1/R2/R5/R6 + planted violation; `sb-testkit` contract suite once per adapter |
| NFR-57 | — | ui/, sb-domain | single copy catalogue in ui/; English strings in domain, ports, errors and exports; run en-GB and de-DE |
| NFR-58 | — | sb-domain, sb-app | switch policy in domain (release/request); `TrainerPort`; `ClockPort`; intervention in `RideLogPort`; WKT-18 |
| NFR-59 | — | sb-domain, sb-app | scale arithmetic and bounds in domain; `RideSession` changes `d` only; `TrainerPort` next write; `LocalStorePort` `n₀`; `RideLogPort` record; stepper in ui/ |
| NFR-60 | — | sb-cluster | openraft, Loro, mdns-sd pinned in the workspace/lockfile with licences; architecture table allowlist; CI dependency inventory and import lint |
| NFR-61 | — | sb-domain, sb-cluster | HLC never backwards + LWW and device-ID tie-break in domain; `ReplicationPort`; skew statement in sb-ipc/ui |
| NFR-62 | — | sb-shell-tauri, sb-app | `PlatformPort` background execution, foreground service, keep-awake; `RideSession` recovery via `RideLogPort`; sb-adapter-ble suspended state |
| NFR-63 | — | ui/ | breakpoints, grid and fixed type/row sizes in ui/ and docs/penpot/responsive.md; sb-ipc DTOs carry no layout |
| NFR-64 | — | all crates + sb-testkit | tests per layer — domain pure, use cases via `sb-testkit`, port-contract suite per adapter, three-tap e2e over sb-adapter-sim; CI `test` job is the merge gate; R4 `dev_external` allowlist; README §2.8 |

## Reconciliation notes (not requirement rows)

* **No server anywhere.** No crate, port, table entry or diagram in this document adds a server; `CLU-20…CLU-23` are replication between paired peers and `CAP-06` is outbound sync from a client. The `local only` / `pending` vocabulary (PLT-05) replaces offline/online.
* **Paused and withdrawn rows stay visible.** `LIVE-05` is withdrawn (never split a block), `WKT-28` is withdrawn (no duration control) and `PLT-24` is withdrawn (phone pre-ride stays read-only); the active rows that replaced them are `WKT-12` (`Next` only), `WKT-06…WKT-08` (whole-block repeats, derived duration) and `PLT-15` (laptop `L02` steppers).
* **Scale is two things, both owned.** The stored start scale `n₀` is an athlete value (`LocalStorePort`, `PLT-15`/`PLT-17`); the per-ride step count `d` lives in `RideSession` and is never written back (`WKT-19`, `WKT-29`; README §2.5).

