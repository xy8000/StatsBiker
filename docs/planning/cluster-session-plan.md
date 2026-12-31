# Cluster-Session — session roles and the shared device inventory (CLU-03…CLU-19, CLU-14 withdrawn)

**Status:** Plan v1, 2026-12-29 — source for the cards **CS-01 … CS-18**. Target **v0.1.28** (the release
after next; v0.1.27 is the next one); **Q67 = a**: the split point is the release gate — v0.1.28 ships the
session core and the surfaces (orders 1–14), failover, owner-loss/claim and the NFR trial loops land in
v0.1.29. The v0.1.28 release card (CS-18) therefore depends on **CS-14 only**; CS-15…CS-17 belong to
v0.1.29. The orchestrator creates the cards after this plan lands and chains
order 1 behind the v0.1.27 release card.
**Base:** `main` at `240c437` (2026-12-29): app version `0.1.26`, protocol `3`, schema `36`, highest
migration `0036_cluster_replication.sql`, `gh pr list --state open` empty at that commit. **`0037` is
taken on `main` since** (`0037_ride_discard.sql`): the migration number is not fixed here — the CS-03
card re-checks the next free number on `main` and in open PRs before pushing.
**Design input:** `docs/penpot/dsn-10-cluster.md` — **DSN-10 was approved by the operator on 2026-12-29**,
all frames including the session frames (MEMBERS / QUORUM / LEASES, read-only, take-over, failover,
no-quorum, restored, no-eligible-Main, record-only, proposal, claim conflict, notice band). Penpot is
off; the written record is the source. `docs/penpot/dsn-13-pairing.md` is read for the pairing record.
**Open questions:** [`cluster-session-questions.md`](cluster-session-questions.md) — **all answered on
2026-12-29:** Q62 = a, Q63 = a, Q64 = a, Q65 = a, Q66 = b, Q67 = a, and the §11 questions **Q15–Q23**,
plus Q58 = a and Q60 = retention-based pruning. The answers of 2026-12-29 changed the contract: write
authority is an **on-demand permit** (CLU-06/CLU-07), one-shot actions are **events of one shape**
(CLU-08/CLU-10), every member has every control with the **acknowledgement rule** (CLU-10, PLT-03), the
cluster **elects and heals itself** — no user-facing `Take over` and no `cluster_take_over` command
(Q16 = c, Q65 = a) — the owner-loss fallback with **no preemption** (Q22 = b), the **drop rule** with
`reconnecting cluster` (Q19/Q20), the lossy-link floor dropped (Q21/Q23 = a) and **ten wrong attempts
per code** in CLU-02 (Q17 = a). Sections amended in place; the frozen design record's superseded frames
are listed in **§9**.
**Not in this plan:** code, Kanban cards, Penpot, changes to `docs/requirements.md`,
`docs/style-guide.md` or `docs/roadmap.md`. Where plan and requirement differ the requirement is
authority and the difference stands in §7 as a plan-cut.

Operator wording (verbatim, binding):

- 2026-12-29: „Mir fehlt noch ein feature, mit dem die devices im cluster synchronisiert und auf allen
  Geräten angezeigt werden."
- 2026-12-29: „Naja. Ich will die devices synchronisieren, nicht die Cluster member"
- 2026-12-29: „Aber nicht nur die infos. Gerät A wird über den Laptop in das Cluster gespeist. Gerät B
  ist mit dem Händy verbunden. Auf beden geräten siehtes so aus, als wäre A und B verfügbar."
- 2026-12-29: „Bitte für das übernächste Release"

---

## 1. State on `main` (`240c437`, 2026-12-29)

| Area | What exists | What is missing (the gap this slice closes) |
|---|---|---|
| `crates/sb-cluster` | Device identity (`identity.rs`: 128-bit device id, short id, self-signed cert + key in the OS keystore), discovery (`mdns-sd` on desktop, Android NSD bridge), TCP + mutual TLS (`rustls` 0.23, `rcgen`), SPAKE2 six-digit pairing, trust handshake, keepalive `Ping` every 1 s, auto-rejoin every 2 s (`service.rs`, `trust.rs`, `transport.rs`), replication engine (`replication.rs`: HLC, delta exchange, chunking, digest) | **No session at all**: no role, no membership table, no quorum, no election, no fence, no lease, no link score, no peripheral inventory, no snapshot, no mirrored action. The frame enum carries trust, pairing and `Rep*` frames and nothing else. |
| Wire protocol | `CLUSTER_PROTOCOL_VERSION = 3` (`sb-ports/src/cluster.rs:36`), one frame = 2-byte length + JSON ≤ `CLUSTER_MAX_FRAME_BYTES = 4096`, `Hello { proto, data, … }`, `Refuse { reason }` (five contract words), chunk raw size `REP_CHUNK_RAW_BYTES = 1900` (hex) | Session frames, chunked session messages, a proto bump (4) and the sub-version handshake |
| Ports / use case | `sb-ports/src/cluster.rs` (5 traits; `ClusterSnapshot` with `replication`, `discovery`), `sb-ports/src/cluster_replication.rs` (`ClusterReplicationStorePort`), `sb-app/src/cluster.rs` (`cluster_state`, pairing, connect, unpair, `build_view`), `sb-app/src/cluster_replication.rs` | No session types, no session port, no session use case, no feed of the live peripherals into the mesh, no proxied reading/command path |
| Store | Migrations 0001–0035 (`cluster_self`, `cluster_peers`), **0036** (`cluster_replication_meta/_tombstones/_cursors/_replaced`); `CURRENT_SCHEMA_VERSION = 36`; backup `format_version = 3` with the `cluster_replication` section and `cluster_self`/`cluster_peers`/cursors/replaced excluded (`docs/architecture/full-store-export.md` §9.2) | No session table (restart of a member mid-session), no `§9.2` exclusion line for one |
| DTO / commands / UI | `ClusterStateDto` (this device, nearby, paired + `replication`, refused, pairing + outcome, `protocolVersion`, `dataVersion`, `discovery`); **8 commands** (`cluster_state`, `cluster_scan`, `cluster_start_pairing`, `cluster_cancel_pairing`, `cluster_pair_with_code`, `cluster_connect`, `cluster_disconnect`, `cluster_unpair`); `ui/src/screens/Cluster.ts` sections THIS DEVICE / NEARBY / PAIRED DEVICES / REFUSED / WHAT TRUST MEANS; Settings entry card; `ui/e2e/cluster.spec.ts` six-width gate | No session block in the DTO, no MEMBERS / QUORUM / LEASES section, no role word on the ride, no cluster notice. **No new command** (the planned `cluster_take_over` is dropped, Q65 = a — the registry stays at 8). The CLU-23 REPLICATION section is the queued card `t_aa6e1120` (todo, not merged) — this plan shares the same DTO and screen file and does not depend on that card otherwise. |
| Architecture gates | `scripts/arch-rules.py`: `sb-cluster` layer 3, externals `mdns-sd, rcgen, rustls, serde, serde_json, spake2, sha2, hkdf, getrandom`, `std::net`/`TcpStream` allowed, **`tokio`, `async`, `futures` banned**; `sb-ports` bans serde/tokio/std::net; `sb-shell-core` `cluster` feature is enabled by `shell` only, `--features sim` never enables it (sim graph stays runtime-free); the README crate table is cross-checked against the table | A Raft library and a CRDT library are not in the tree; the async ban in `sb-cluster` blocks `openraft` (see §4.4 and Q63) |
| Peripherals | Device registry in `sb-app/src/devices.rs` (`DeviceEntry`: id, name, role, state, capabilities, kind, rssi; `DeviceRegistry`), `TrainerPort` with `Ack { at }` on every write, reconnect/backoff state, per-ride connection log (`ride_connection_log`, kinds `device`, `setpoint`, `fault`, `notice`, `reconnect`), `RideRecordingService` foreground service on Android (PLT-22) | No per-link measurement (RTT p50/p95, loss, reconnects over 5 min), no link score, no inventory published to other devices, no proxied reading, no routed command, no provenance in the ride |

**Design input named:** DSN-10 approved 2026-12-29 (session frames drawn: `Cluster — laptop/phone`,
`read-only`, `take over` + confirm, `failover`, `no quorum`, `restored`, `No eligible Main`,
`Record only`, `proposal`, `claim conflict`, the 56 px notice band with 8 kinds, the capability word
`control` / `read`, the per-peripheral three bars, the `STORE —` line).

**Questions that touch this slice — all answered (2026-12-29):** §11's **Q15–Q23** (Q15 = a, Q16 = c,
Q17 = a with ten wrong attempts per code, Q18 = c, Q19 = a with the drop rule, Q20 like Q19, Q21 floor
dropped, Q22 = b, Q23 = a) and Q58 = a, Q60 = retention-based pruning and Q61 are recorded in the
companion file and in `docs/requirements.md` §11; **Q62 = a, Q63 = a, Q64 = a, Q65 = a, Q66 = b,
Q67 = a**. Nothing in this slice is blocked by an open question; the plan is written against these
answers. **Q58 = a**: store replication stays the CLU-21 delta exchange with HLC/LWW and no CRDT
library is added for the store — the session slice is not affected. **Q60** (tombstone pruning under
`settings.retention_policy`) touches the store replication only, not this session slice. **Q61**: the
History reads one cluster-wide upload state; a session ride is recorded locally on every member under
one ride id.

---

## 2. Scope of the slice

**In:** CLU-03, CLU-04, CLU-05, CLU-06, CLU-07, CLU-08, CLU-09, CLU-10, CLU-11, CLU-12, CLU-13 (card
boundary below), CLU-15, CLU-16, CLU-17, CLU-18, CLU-19. CLU-14 is withdrawn and never built.

**First acceptance story — the operator's scenario (headline).** Laptop **L** holds trainer **A** over
BLE, phone **P** holds heart-rate strap **B** over BLE; both are paired and on the same WLAN. On **both**
devices the cluster screen lists the same two peripherals — `Trainer A · ●●● · owner L · permit — ·
control` and `HR strap B · ●●● · owner P · permit — · control` — with the link score as three bars
and the state words (`permit active`, `lost`), and the ride chips show the same two devices. Both
peripherals are **usable from either device**: the laptop displays B's heart rate labelled `via P`
(owner receipt timestamp in the permit row), and a target change issued on P is routed to L, written by
L under L's on-demand permit and acknowledged back (NFR-47) — the control on P spins until the
acknowledgement arrives. Every member shows the same workout screen with every control (pause, `Next`,
scaling, stop, ride end); there is **no read-only mirror and no `Take over`** — when leadership moves,
the cluster heals itself and the ride continues at the same elapsed position under the same ride id
while the athlete does not notice (Q16 = c, Q18 = c, Q65 = a).

**Out:** CAP-09 TV client (TV-05…TV-08, v0.6), storage replication (CLU-20…CLU-23, done), Intervals.icu
/ Strava / Garmin sync, any server (PLT-06), any design-canvas work (Penpot is off), the remembered /
paired device list as a shared **store** list (`remembered_devices` stays device-local in the store
replication — sync-plan cut 4; Q66 = b publishes it on every member only as the read-only `KNOWN`
section of the session state, CS-08 and CS-12), any manual `Make this device Main` or `Take over`
(Q16 = c, Q65 = a — the cluster elects and heals itself). `Pause` and every other control from any
member is **in** this slice (Q18 = c).

**CLU-02 (Q17 = a, 2026-12-29): ten wrong attempts per code.** The six-digit code, the pins and the
120 s validity stay; the tenth wrong attempt invalidates the code and blocks connections for that code
until a new code is shown (blocking as a whole is fine, per code). The pairing rule is an existing
feature; this slice does not redo pairing, it only keeps tests that exercise it aligned.

**CLU-13 boundary — one card boundary, not a half-feature.** This slice owns the **roster entry and the
quorum weight** of a display-only member on laptop and phone: the member row word (`display only`), a
member that owns nothing and holds no permit, that counts toward quorum, and whose weight is reach only
(§8.7.1 rule 4, so it is normally Mirrored). The **TV client itself** — the 10-foot layout, the
`Connect` prompt, session end on removal, silent rejoin — is CAP-09 (TV-03, TV-05…TV-08) in v0.6 and is
carded there. CLU-13 and TV-05 are two faces of one rule; the slice delivers the rule, v0.6 delivers the
screen.

---

## 3. Requirement mapping with acceptance

Every number in this section is the requirement's own (§8.7.1–§8.7.5, §6 NFRs). The requirement stays
authority; the maintained implementations are named where the requirement leaves a mechanism open.

### CLU-03 — one replicated membership table (converges ≤ 1 s)

- Per member: `role` (`main` / `mirrored` / `joining` / `lost`) and `presence` (`current` / `silent` /
  `lost`); per peripheral: `owner` and `controller`. Three separate columns, never inferred from one
  another; the table is the sole authority on who may write (CLU-07); a device may be Main owning nothing.
- Acceptance: a role, ownership or control change is visible on every member within 1 s (loopback
  3-node rig, timestamped at the writer and at each reader); a member with no peripherals is a valid
  Main; the inventory columns are read from the same table the permit grant writes.

### CLU-04 / CLU-05 — peripheral link score, internal weight, eligibility (§8.7.1)

- Score 1–3 per **peripheral**, computed by its owner every 2 s over a 10 s window from transport (cable
  where supported), RSSI, control RTT p50/p95, loss, reconnects in 5 min: **3** cable, or wireless RSSI
  ≥ −60 dBm, p95 ≤ 30 ms, loss ≤ 0.5 %, no reconnect; **2** RSSI ≥ −75 dBm, p95 ≤ 80 ms, loss ≤ 2 %, at
  most one reconnect; **1** anything worse or no full window.
- Weight = reach (6 wired ≥ 100 Mbit/s with p95 ≤ 5 ms and 0 % loss; 4 wireless p95 ≤ 30 ms and loss
  ≤ 0.5 %; 2 wireless p95 ≤ 80 ms; 1 worse; 0 not yet measured) + highest owned score (0–3); **never
  shown** (NFR-55) — no screen, badge, notice, log or accessibility node.
- Ranking: highest weight; ties → more published peripherals → lower peripheral round-trip → smaller
  device id, so the winner is identical on every member.
- Eligibility is reach: reach 1 or 0 → ineligible for Main, still Mirrored, may own and publish; a
  peripheral at score 1 is owned and controlled normally (Q23 as written); no eligible candidate →
  `no eligible Main`, session continues locally, no peripheral write, warning notice, immediate
  election when a member returns to reach 2.
- Acceptance: every row of the §8.7.1 tables is a unit test (the tables are the test vectors); every
  worked example of §8.7.5 is an arithmetic test; NFR-51 and NFR-53 measured on the rig (§5).

### CLU-06 — quorum per N and the N = 2 pair rule (§8.7.2)

- N = 1: quorum 1 (self, Main). N = 2: **pair rule** — only the Main participates in writes; a Mirror
  that sleeps, backgrounds, loses Wi-Fi or leaves never takes quorum away; a Mirror is never a permit
  holder at N = 2; a lost Main at N = 2 → nothing can be granted until it returns or a third device joins,
  the session records without control meanwhile. From **N = 3** majority `floor(N/2)+1` (3 → 2, 4 → 3).
  N is fixed at join and changes only through a clean leave a quorum of the current set accepts.
- **Write authority is an on-demand permit (operator 2026-12-29):** nobody holds write authority while
  nothing is written; the device that owns a peripheral requests a short permit for that peripheral from
  the cluster when it has something to write, the quorum grants it at the next fence, the owner writes
  while it is valid and releases it when it stops; validity is short and renewed only while values change;
  without quorum there is no permit and no write — the session records only. One permit per peripheral.
- One monotonic **fencing token** per election and permit grant from the same quorum; only the higher
  fence may act. On quorum loss every permit lapses and every owner stops writing within 200 ms, the
  session and recording continue locally, the Main keeps the session identity marked `no quorum`, a
  warning notice states `no quorum`; when quorum returns, the next requested permit is granted and the
  notice resolves without a click.
- Maintained implementation (§13.1, PLT-20): one **openraft** group per session. Majority = the group's
  majority; the session fence = the log index of the committed leader-change entry; a permit = a
  replicated entry with peripheral, owner, fence and expiry (written on demand, renewed only while values
  change); **N = 2 is a group with one voter (the Main) and the Mirror as a non-voting learner** — the
  requirement's own mapping, not a two-voter group.
- Acceptance: §8.7.5 rows for quorum loss, pair-Mirror sleeping (control continues, no notice), pair-Main
  lost (records, no write, resumes on return), clean leave (N reconfigures); NFR-39 / NFR-48 counts zero
  double writers; a permit recorded in a scratch grant test and verified to be refused without quorum.

### CLU-11 — leadership is continuous (§8.7.1 rules 5–9, §8.7.5)

- Heartbeat every 500 ms, declared lost after three missed beats (≈ 1.5 s); re-elect also when reach
  degrades, an owned peripheral loses a score step, a controller's link breaks, or a challenger beats
  the incumbent by the margin after the cooldown. Any member may call; the quorum grants one new session
  fence; the new Main continues the **same plan at the same elapsed position under the same ride id**
  (a mid-interval handover never restarts); the demoted device is Mirrored within 200 ms and may not
  call an election for 30 s.
- Margin and hysteresis: a challenger unseats only with weight ≥ **1 point higher**, or equal weight
  and strictly more published peripherals, sustained **15 s across at least five consecutive
  computations**; at most one election per 30 s; the cooldown is waived when the incumbent is ineligible
  or silent (NFR-53: one dropped packet or one RSSI sample changes nothing).
- **Owner-loss fallback and no preemption (Q22 = b, 2026-12-29):** when the Main owns nothing and its
  only owner leaves, authority falls to the best remaining member that owns a peripheral — a second
  election with ownership as criterion 1 (operator reason: "Because TVs have not so much cpu power").
  Authority gained that way is kept while that member is healthy; the weight election decides at session
  start and on failure; a returning owner does not preempt. **No user action** (Q16 = c): the cluster
  elects and heals itself, there is no `Take over` and no `Make this device Main`.
- Mechanism: **openraft** supplies terms, votes, log replication, the commit index and the leader-change
  entry that is the session fence. On top of it the domain rule fixes the **preferred candidate** (the
  same ranking on every member); only the preferred eligible candidate initiates a vote; if it does not
  take the fence within one election window, the next-ranked eligible member initiates (fallback ladder)
  so a dead preference never strands the session. A demoted device carries a 30 s campaign bar. This is a
  leader-preference predicate over the library's election, not a protocol of this product.
- Acceptance: NFR-34 (trigger → every member on the new role table and the new Main on the fence: ≤ 1 s
  p95, ≤ 3 s max), NFR-37 (last heartbeat → `Main lost`: ≤ 1.5 s, p95 ≤ 2 s), NFR-38 (failover to
  control per role outcome), NFR-53 (0 noise elections in the 60-minute soak); every §8.7.5 failover row.

### CLU-07 — one active write permit per peripheral, requested on demand (§8.7.3)

- **Permit, on demand (operator 2026-12-29):** nobody holds write authority while nothing is written.
  The owner requests a short permit for that peripheral from the cluster when it has something to write;
  the quorum grants it at the next fence (`peripheral`, `holder` = the owner, `fence`, `issued_at` /
  `expires_at` from the Main's replicated monotonic clock, TTL **3 s**); the owner writes while valid and
  releases it when it stops. Validity is renewed only while values change. **One permit per peripheral**;
  the LEASES table shows `owner` + the active permit (`permit` row word, fence, TTL state).
- The owner is the only writer. A command from another member is routed to the owner, written by the
  owner and acknowledged back (§8.7.3); on the sending device the control waits for that acknowledgement
  before the action is shown as applied (spinner while pending, no optimistic apply; ~5 s timeout → one
  quiet `not applied` notice, screen unchanged — CLU-10, PLT-03).
- A failed renewal or an expired permit stops writes; a second claimant is refused unless it presents a
  higher fence; two devices that both believe they hold the permit for one peripheral stop writing within
  **200 ms**, the higher fence wins, the loser becomes a reader. The owner refuses any write that does
  not carry the current fence. Without quorum there is no permit — record-only.
- Two invariants, measured separately: one active permit per peripheral (NFR-48) and one radio writer per
  peripheral — the owner (NFR-39).
- Acceptance: permit request / grant / renew-only-while-changing / release / expiry in the Raft log; a
  stale-fence write is rejected at the owner's door; a grant without quorum is refused; NFR-47 (proxied
  control ≤ 400 ms p95, ≤ 800 ms max, ≤ 200 ms p95 above the direct path over 100 setpoint changes);
  §8.7.5 rows for two simultaneous claims.

### CLU-08 — replicated session state (PLT-20 / §13.2; Q58 = a)

- Replicated: settings and athlete values, the adjusted plan, interval boundaries, live metrics at
  **1 Hz**, session state, the **peripheral inventory with its owner and (while held) its active permit
  per peripheral**, and the **event list**. **Two shapes of change (operator 2026-12-29):**
  - **Events:** everything one-shot — stopping, `Next`, interval end, ride end, pause/resume — is an
    event of one shape: a semantic action name (`skip interval`, `Next`, `stop`, `end ride`, `pause`,
    `resume` — never a UI button id), a unique id and a `requested at` timestamp in the shared state. The
    Main orders the event, applies it, advances the state and marks it applied so a re-sync never applies
    it twice; the resulting state lands in the shared state. Each request is its own event and is applied
    exactly once; two devices requesting the same action are two requests.
  - **Desired values:** watts, mode, scale and gear are plain desired values, applied by the device that
    owns the peripheral under a valid permit. The proposal path and Main-as-post-office for values are
    **removed**.
  - **Drop rule (Q19/Q20):** a non-Main drops values it no longer receives from the Main, and the Main
    drops values it received from the secondary device; the overview states `reconnecting cluster`;
    device info including Watt and gear changes resyncs via `loro`; `Skip` is not disabled.
  - A value conflict keeps the PLT-17 rule (last writer wins per key on `updated_at`, the Main's sequence
    ordering an exact tie); one cluster session keeps **one ride id** on every member.
- Maintained implementation: **loro** (MIT, §13.2) — one document per session. The doc holds the session
  state, the plan and settings, the event list with their applied marks, the owner-published keys
  (inventory rows, link scores, the 1 Hz metric series per source and metric) and the desired values.
  Authority-bearing facts (roles, fences, permits) are **never** in the doc — they are Raft log entries
  (§13.2: "a CRDT may carry the plan and the metrics, never the write authority").
- Q58 was answered **(a)** on 2026-12-29 (the cluster-link decisions): store replication stays the
  CLU-21 delta exchange with HLC/LWW and no CRDT library is added for the store; `loro` (Q62 = a) is
  session-only (§7 row 14). The session state is CRDT-carried as written above.
- Acceptance: a control pressed on a non-Main does not show as applied before the Main's acknowledgement;
  an event is applied exactly once and a re-sync never applies it twice; concurrent desired values converge;
  the metric stream ticks at 1 Hz and carries `via <device>` where proxied; the drop rule clears values
  that stop arriving and `reconnecting cluster` is shown; one ride id on every member.
- Issue 695 (BE half): the member that starts a ride is its host and publishes the ride id, the adjusted
  plan (`PlanDto` JSON), the desired values, the 1 Hz position words and the 1 Hz metric samples through
  `SessionLaneHandle`; the Main's applied marks carry `phase`/`last_action`; the host executes each
  applied event and changed desired value once (`ClusterRideRead` on `ClusterServicePort`).

### CLU-09 — the late joiner gets one atomic snapshot (§8.7.4)

- Before it renders anything live: session identity and state, the adjusted plan object being executed,
  current interval and repeat index, elapsed and remaining, the membership table, the peripheral
  inventory with owner and controller, and the **last 120 s of metrics at 1 Hz**. The joiner shows
  `joining` until the snapshot is applied, then consumes increments from the snapshot's sequence number,
  and never renders a partially applied session; a joiner that cannot apply it discards it and asks
  again.
- Acceptance: NFR-42 (join request → live rendering ≤ 2 s p95, ≤ 4 s max; 10 mid-interval joins against
  3 existing members); a corrupted or truncated snapshot is discarded and re-requested; the joiner's
  first live number equals the Main's at the snapshot sequence. Issue 695: the snapshot's ride read is
  `session.ride` — null until applied, then the plan, position, desired values and 120 s of 1 Hz metrics
  with `seq`.

### CLU-10 — every member has every control, the acknowledgement rule, finalise once

- Mirror every session action on every member within 1 s: start, pause, resume, `Next`, target change
  and finish begun on any device appear on all others with the same numbers, including the same
  displayed values when the source is proxied through another device.
- Issue 695 (BE half): the ride starts on any member (the starting shell is its host); every member
  switches to the workout screen automatically and renders the same workout from `session.ride`; the
  host executes pressed controls; a mirrored member forwards its existing ride commands as session
  events/desired values and never writes its own trainer; finish returns mirrored members to Home.
- **Same controls on every member (Q18 = c, operator 2026-12-29):** every member renders the same
  workout screen with every control — pause, `Next`, scaling, stop, ride end. A control pressed on a
  non-Main is forwarded to the Main; it shows a spinning animation while pending and is **not** shown as
  applied until the Main acknowledges (no optimistic apply). Still unacknowledged after a short timeout
  (≈ 5 s), the spinner stops, one quiet notice says the action was not applied, and the screen stays as
  it was. The single writer stays: the action is an event or a desired value, the owner writes under its
  permit (CLU-06/CLU-07).
- **No read-only mirror and no `Take over` (Q16 = c, Q65 = a):** the cluster elects, heals and grants a
  handover itself; the user does not notice. The planned `cluster_take_over` command is dropped.
- Controls stay usable while the cluster reconnects: `Skip` is **not** disabled, the action keeps its
  spinner and follows the acknowledgement rule; the overview states `reconnecting cluster` (Q19/Q20).
- A local shadow log of the replicated stream so a failover loses nothing it saw; a cluster ride
  finalises once under one ride id, from the Main's log; a shadow log that disagrees is a conflict for
  review, not a merge (PLT-17, DATA-02).
- Acceptance: actions mirror within 1 s; a non-Main control shows no applied state before the ack,
  times out at ~5 s to one quiet notice with the screen unchanged; a Mirrored-layout/`Take over` node
  does not exist; the local ride rows written from the replicated stream carry the same ride id and the
  same numbers; finalisation happens once; a disagreement is recorded (§7 point 8) and never merged.

### CLU-15 — the shared peripheral inventory

- Every peripheral a device **currently holds a live link to** — trainer, heart-rate strap, power meter,
  cadence — is published into the inventory with peripheral id, protocol, owner device id, capabilities
  (control or read-only) and its **link score 1–3 with the measurements behind it**, refreshed at least
  every 1 s. A peripheral exists in the inventory only while some member physically holds it; a
  disconnected peripheral leaves the inventory rather than lingering (CLU-18). No trainer in the
  inventory at Start → record-only session (clock and recording run, no setpoint written, the notice
  names the missing trainer); a trainer that appears later is published and controlled mid-ride without
  restarting the ride (DEV-05).
- Acceptance: a peripheral appears on every member within 1 s of its owner's link and leaves within
  1 s of the link's loss; the record-only start and the late trainer are two loopback cases; the
  capability word reaches the DTO as `control` / `read`.

### CLU-16 — using a peripheral you do not own

- Readings stream from the owner to every consumer with the **owner's receipt timestamp** and a
  `via <device>` label; commands from the controller are routed to the owner, written by the owner and
  acknowledged back to the controller; a consumer that loses the owner marks that stream stale within
  **2 s** (LIVE-06) instead of showing the last value as live; **the ride records which device each
  stream was proxied through**.
- Two paths, on purpose: a live reading message as the sample arrives (the latency budget is NFR-46:
  heart rate ≤ 600 ms p95, power ≤ 300 ms p95, ≤ 1 s max) and the 1 Hz replicated metric tick that is
  the recorded state (CLU-08). The provenance is a `ride_connection_log` row of kind `device` with
  `event=proxy via=<device id>` at attach and on every path change — no new ride table, no export
  format change (§4.5).
- Acceptance: NFR-46 and NFR-47 measured on the loopback rig with injected timestamps; a stopped owner
  marks the stream stale within 2 s and clears on resume; the connection log of the ride carries the
  proxy path; the chips read `Heart rate · HRM · read · via Pixel 8`.

### CLU-17 — two claimants for one physical peripheral

- Two devices claiming the same peripheral (both connected to the trainer, a strap paired twice):
  control permission is the arbiter (§7.2); on a competing connection or a control-permission loss both
  claimants stop writing within **200 ms**, the higher permit fence wins, the loser disconnects its
  control link and becomes a reader, the inventory settles on one owner and one controller, and the
  conflict is written to the ride's connection log (DEV-10) — one `ride_connection_log` row of kind
  `notice` with `event=claim_conflict loser=<device id> fence=<n>`.
- Acceptance: NFR-39 / NFR-48 (0 intervals with two controllers or two writers in 1,000 dual-claim
  trials and 20 owner-loss failovers; loser stops ≤ 200 ms); the §8.7.5 row "two devices connect to the
  trainer".

### CLU-18 — the owner leaves

- On a clean leave, a crash or a lost link the owner's peripherals leave the inventory with it; any
  other member that can reach the same physical peripheral may claim ownership and re-publish it within
  **10 s**, a write permit is granted on demand and the session continues. A peripheral no member can
  reach is shown as `lost`, the metrics it carried go stale (LIVE-06), recording continues, and the
  notice names the peripheral.
- Acceptance: NFR-38 ownership-transfer case (≤ 10 s p95, 20 failovers); `lost` row + notice + stale
  metric; re-claim within 10 s re-publishes the row with the new owner and a new fence.

### CLU-19 — presence and per-peripheral state, before and during the ride

- Before Start in the reserved status region: which devices are in the mesh and which one is Main, and
  per peripheral the **link score 1–3 as three bars**, who owns it and who controls it; during the ride
  as a status strip that yields to a notice without moving anything. The scores and the trainer's
  controller are visible before Start, not discovered mid-interval; **no device-level rating anywhere**
  (NFR-55).
- Acceptance: NFR-50 (change of role / owner / controller on the strip and inventory ≤ 1 s p95; **0 px**
  shift in the value row and chart plot area across empty, strip, strip with a queued notice, notice
  only, resolved — at 100 % and 200 % text, portrait, landscape, laptop); the accessibility-tree
  assertion finds no device rating, ranking or weight.

### CLU-12 — notices in the reserved rail

- Role change, a peripheral link-score step, quorum loss and restoration, controller change, a
  peripheral lost, a peripheral conflict, `no eligible Main` and a pending pairing request are announced
  in the existing reserved notice rail (§9.6, style guide §9) at `info` or `warning` severity, **no
  action slots**, never a dialog, toast, sheet or layout change: value row and chart plot area keep
  their bounding boxes (NFR-27), the status strip and the role badge update immediately, and a cluster
  notice queues behind an open ERG setpoint notice instead of replacing it.
- Wording comes from DSN-10 (the 8 drawn kinds); the screen carries the same band at 56 px.
- Acceptance: DOM test per kind, tone and order (a cluster notice behind an open ERG notice), zero
  layout shift, no action slot in any cluster notice.

### CLU-13 — display-only member

- Delivered here: the member kind `display only` in the membership table (no BLE, no trainer, owns
  nothing, holds no permit, counts toward quorum, reach-only weight, elected Main when its weight wins —
  §8.7.1 rule 4). Acceptance: a rig member with no peripherals counts toward quorum at N = 3 and its
  reach-only weight behaves per the table; the permit table never names it as holder. Issue 695: a
  display-only member renders `session.ride` like any member. The
  10-foot rendering and the TV behaviours are TV-03 / TV-05…TV-08 (CAP-09, v0.6).

### Maintained implementations named (§13, PLT-20) — and what stays hand-written

| Concern | Requirement | Library (licence, §13) | What this product writes |
|---|---|---|---|
| Quorum, election, fencing, permits, role changes | CLU-06, CLU-11, §13.1 | **openraft 0.10.2** (MIT OR Apache-2.0, MSRV 1.88 — the workspace MSRV) | Storage / network / state-machine glue over the existing trust connection; the leader-preference predicate (§3 CLU-11) |
| Replicated session state, late-join snapshot | CLU-08, CLU-09, §13.2 | **loro 1.21.x** (MIT) | The document schema, the Main-sequenced proposal path, the snapshot handshake |
| Discovery | CLU-01, §13.3 | `mdns-sd` (desktop), Android NSD | already built, unchanged |

No Raft, CRDT or permit algorithm of this product ships (NFR-60). Q58 is answered **(a)** (2026-12-29):
the session slice is `loro`-carried (Q62 = a), the store stays HLC/LWW — recorded in §1 and in the
companion file.

---

## 4. Technical contract (names fixed — the cards inherit them)

### 4.1 Where the session lives

| Name | Path | Responsibility |
|---|---|---|
| Domain rules | `crates/sb-domain/src/cluster_session.rs` (new) | Link score from measurements, reach, weight, ranking, hysteresis / unseat decision, **owner-loss fallback and no-preemption rule (Q22 = b)**, quorum table per N with the pair rule, **permit / fence ordering (on-demand permit)**, **event shape (semantic action, unique id, `requested at`, applied once)**, roles and presence words, every §8.7.1/§8.7.3 constant. Pure, no I/O |
| Ports | `crates/sb-ports/src/cluster_session.rs` (new) + `cluster.rs` | Types and traits (§4.6). `ClusterSnapshot` gains `session: Option<ClusterSessionState>`; `ClusterServicePort` gains `publish_peripherals`, `publish_reading`, `send_command`, `proxied_readings` (no `take_over` — Q65 = a). No serde, no tokio, no `std::net` |
| Use case | `crates/sb-app/src/cluster_session.rs` (new) | `ClusterSessionView` → DTO-near words, the internal-weight guard (the weight never leaves the domain into a view), notice copy keys |
| Session runtime | `crates/sb-cluster/src/session.rs` (new) + `session/raft.rs`, `session/state.rs` | Session lifecycle and lane, the openraft node (storage, network, state machine), membership / quorum / fence, **permit table (on-demand permits)**, inventory publish, reading and command routing, notices, snapshot. Private current-thread tokio runtime for openraft — nothing async above the port (ADR-0005 §2) |
| Frames | `crates/sb-cluster/src/protocol.rs` | `CLUSTER_PROTOCOL_VERSION = 4`; +2 frames (§4.2) |
| Store | `crates/sb-adapter-store/migrations/<NNNN>_cluster_session.sql` (next free number, CS-03) + `src/cluster_session.rs` (new) | Three device-local tables (§4.5); `CURRENT_SCHEMA_VERSION` = the schema on `main` + 1 (37 → 38 on `main` today) |
| IPC | `crates/sb-ipc/src/cluster.rs` (extended), `ui/src/ipc.generated.ts` (regenerated) | `ClusterSessionDto` and its children; **no new command** — the planned `cluster_take_over` is dropped (Q65 = a), the registry stays at 8 |
| Shell | `crates/sb-shell-core/src/cluster.rs` (+ `commands.rs`, `lib.rs` handler list) | The `sb-cluster` lane feeds `publish_peripherals` from the session owner's device registry each pass; no `cluster_take_over` forwarder. Never the ride lane |
| UI | `ui/src/screens/Cluster.ts`, the ride screen, `ui/src/copy/strings.ts`, `ui/tests/fixtures/cluster-state*.json`, `ui/e2e/cluster.spec.ts` | MEMBERS / QUORUM / LEASES sections (owner + active permit), notice band, role slot, strip/chips, every control on every member with the spinner and the quiet `not applied` notice, `reconnecting cluster` |

No new workspace crate is introduced (CS-01); Q63 = a (2026-12-29) keeps that — the async ban is lifted
inside `sb-cluster` behind the `session` feature, no third crate.

### 4.2 Wire protocol — `CLUSTER_PROTOCOL_VERSION = 4`, `SESSION_VERSION = 1`

`Hello { proto: 4, data: 37, … }`; a peer on another protocol or data version is refused with
`protocol version` / `data version` before anything is read or written (PLT-13); the local store stays
usable. Two new frames, both allowed **only after `Accepted`**:

| Frame | Fields | Meaning |
|---|---|---|
| `SessHello` | `sess: u16`, `session_id: String` | First session frame on a trusted channel. `sess != SESSION_VERSION` → `Refuse { reason: "protocol version" }` and close, nothing written. No new refusal word |
| `SessMsg` | `kind: String`, `index: u32`, `total: u32`, `hex: String` | One chunk of a serialized session message. `kind` ∈ `raft` \| `crdt` \| `reading` \| `command` \| `ack` \| `sync`; a message is reassembled from `index 0…total-1` and capped at `SESSION_MAX_MESSAGE_BYTES = 1 MiB`; every frame stays ≤ `CLUSTER_MAX_FRAME_BYTES = 4096` with `SESSION_CHUNK_RAW_BYTES = 1900` raw bytes → 3800 hex characters, the same arithmetic as `REP_CHUNK_RAW_BYTES` |

Payloads are JSON (`serde_json`, already a dependency): the openraft messages, the CRDT updates, a
reading, a command, an ack and the snapshot. Replies travel as `SessMsg` too — every payload
self-correlates (vote/term, command id), so no separate reply frame is needed. `Ping` (1 s) stays as it
is.

### 4.3 Lanes — the session never blocks the ride (PLT-05)

- One background **`sb-cluster` lane** (already exists) owns the session: openraft timers, the 1 Hz CRDT
  tick, score recomputation every 2 s, permit renewals only while values change, the heartbeat every 500 ms. All of them
  are openraft timers on the lane's own runtime thread; the ride lane never awaits, never locks the
  session.
- The ride lane reads a lock-free snapshot (an `Arc<ClusterSessionState>` published by the lane) and
  writes one command into a bounded channel (proxied reading, write intent). A full channel drops the
  oldest reading — a reading is a value, not an event.
- The session lane is a *different* thread from the connection reader that already serves the trust
  channel; frames are handed over by channel. A slow session step never stalls the keepalive.
- The `sim` build wires the in-process session double (no socket, no runtime, no thread), so the sim
  graph stays runtime-free (§4.4).

### 4.4 Dependencies, arch rules and the async boundary (Q63 = a)

- `Cargo.toml` workspace deps gain `openraft = "0.10"`, `loro = "1.21"`, `tokio = "1"` (already in the
  lockfile through `sb-adapter-ble`) and `openraft-rt-tokio = "0.10"`; `sb-cluster` gains them as
  optional deps behind a `session` feature (default), and `sb-shell-core`'s `cluster` feature enables
  `sb-cluster/session`. openraft 0.10 is runtime-agnostic (`openraft-rt`; its own normal deps carry
  neither tokio nor bincode) — the executor is ours: a current-thread `tokio` runtime plus
  `openraft-rt-tokio`. `loro` is synchronous.
- `scripts/arch-rules.py` **and** `docs/architecture/README.md` (the crate table is cross-checked against
  it) change in the same commit: `sb-cluster` externals gain `openraft`, `loro`, `tokio`, `futures-util`;
  its banned list loses `tokio`, `async`, `futures` and keeps `ureq`, `btleplug`, `tauri`, `reqwest`,
  `rusqlite`, `keyring`, `std::process`; `std::net`/`TcpStream` stay allowed there. The README's
  "no async runtime outside `sb-adapter-ble`" sentence becomes "no async runtime outside the two
  adapters that own one privately (`sb-adapter-ble`, `sb-cluster`'s session lane)" — the port stays
  synchronous (ADR-0005 §2).
- `scripts/check-licences.py` must keep passing: both crates are pinned in `Cargo.lock` with their
  licence recorded next to the dependency (NFR-60).
- `--features sim` never enables `sb-cluster` today and must not start: `cargo tree -p sb-shell-laptop
  --features sim` contains no `tokio` (asserted in CS-01).
- No other crate gains a dependency: `sb-ports` stays serde/tokio/`std::net`-free, `sb-app` stays
  `thiserror`-only, `sb-adapter-store` stays `rusqlite`/`serde`/`serde_json`.

### 4.5 Store and backup impact — migration `<NNNN>_cluster_session.sql` (next free number)

Device-local restart cache only; the session itself is in memory (a session does not survive the
restart of its last member):

```sql
CREATE TABLE cluster_session_meta (            -- one row, id = 1
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    session_id    TEXT    NOT NULL,            -- 32 hex, created when the session forms
    ride_id       TEXT,                        -- NULL before Start, then the one ride id of the session
    self_role     TEXT    NOT NULL CHECK (self_role IN ('main','mirrored','joining','lost')),
    session_fence INTEGER NOT NULL DEFAULT 0 CHECK (session_fence >= 0),
    state         TEXT    NOT NULL CHECK (state IN ('pre','running','paused','finished')),
    started_at_ms INTEGER NOT NULL CHECK (started_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= 0)
) STRICT;
CREATE TABLE cluster_session_members (         -- last known roster, for the `joining` row and resume
    session_id   TEXT    NOT NULL,
    device_id    TEXT    NOT NULL,
    name         TEXT    NOT NULL,
    platform     TEXT    NOT NULL,
    role         TEXT    NOT NULL CHECK (role IN ('main','mirrored','joining','lost','display_only')),
    presence     TEXT    NOT NULL CHECK (presence IN ('current','silent','lost')),
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (session_id, device_id)
) STRICT;
CREATE TABLE cluster_session_permits (         -- last known permit rows (owner + active permit, Q65-era: no standing lease)
    session_id           TEXT    NOT NULL,
    peripheral_id        TEXT    NOT NULL,
    holder_device_id     TEXT    NOT NULL,     -- the owner (only writer)
    fence                INTEGER NOT NULL CHECK (fence >= 0),
    expires_at_ms        INTEGER NOT NULL,
    PRIMARY KEY (session_id, peripheral_id)
) STRICT;
```

- **Backup rule** (`docs/architecture/full-store-export.md` §9.2, same commit): the three tables are
  device-local operational rows and join the exclusion list next to `cluster_self`/`cluster_peers`.
  `format_version` stays **3** — no section is added and no field changes.
- **Ride provenance needs no migration**: the proxy path and the claim conflict are rows in
  `ride_connection_log` (kinds `device` and `notice`, free-form `fields`), so `rides[].connection_log`
  in the export is unchanged. No ride table is altered (ADR-0004 insert-only respected).
- `cluster_session_meta.ride_id` is what makes the resume path work (Q64 = a): a member that restarts reads
  `session_id`, rejoins as `joining` and takes a snapshot (CLU-09).

### 4.6 DTO, commands and generated types

`ClusterStateDto` gains one optional block, present whenever `snapshot.session` is `Some`:

```jsonc
"session": {
  "sessionId": "b41c…",                 // 32 hex; equals rideId only once the ride started
  "rideId": "8f3c2a1b…",                // null before Start
  "role": "main",                       // main | mirrored | joining | lost | displayOnly
  "fence": 7,
  "quorum": { "members": 3, "quorum": 2, "held": true },   // N = 2: "pair": true, quorum = 1 (the Main)
  "members": [{ "deviceId": "…", "name": "Pixel 8", "platform": "phone", "role": "mirrored",
                "presence": "current", "transport": "wifi", "owns": ["trainer"], "displayOnly": false }],
  "leases":  [{ "peripheralId": "…", "name": "Tacx NEO 2T", "kind": "trainer",
                "ownerDeviceId": "…", "ownerDeviceName": "LP-XPS 15",
                "capability": "control",       // control | read
                "score": 3, "rssiDbm": -52, "rttP95Ms": 18, "lossPermille": 2,
                "activePermit": { "holderDeviceId": "…", "fence": 7, "expiresInMs": 2100 },  // null while nothing is written
                "state": "permit",             // permit | lost | halted | stale
                "viaDeviceId": null, "viaDeviceName": null, "receivedAgeMs": null }],
  "reconnecting": false,               // true -> the overview states `reconnecting cluster` (Q19/Q20)
  "notice": { "kind": "role_change", "severity": "info", "atMs": 1798342697000 },  // newest only, or null
  "ride": {                            // issue 695: null while no ride exists or the document is not joined
    "rideId": "8f3c2a1b", "phase": "running",      // running | paused | finished
    "hostDeviceId": "9c1f2a3b…", "hostDeviceName": "LP-XPS 15",
    "workoutId": "test-pre-ride", "name": "Golden pre-ride", "description": null,
    "plan": { /* PlanDto, identical shape to session_state_dto.json */ }, "repeat": null,
    "blockIndex": 1, "blockCount": 2, "repeatIndex": null,
    "elapsedMs": 900000, "remainingMs": 480000, "blockRemainingMs": 151000, "freeRide": false,
    "targetW": 200, "controlMode": "erg", "scalePercent": 100,
    "ftpW": 200, "startScalePercent": 100, "effectiveFtpW": 200,
    "canScaleUp": true, "canScaleDown": true,
    "freeTargetMinW": 25, "freeTargetMaxW": 1500, "freeTargetStepW": 5,
    "gearLevel": null,
    "desired": { "watts": 200, "mode": "erg", "scale": "100", "gear": null },
    "metrics": { "powerW": 210, "powerAgeMs": 900, "heartRateBpm": 142, "heartRateAgeMs": 1100,
                 "cadenceRpm": 88, "cadenceAgeMs": 900, "powerVia": null, "heartRateVia": "Pixel 8" },
    "graph": [ { "tMs": -119000, "powerW": 205, "heartRateBpm": 140 } ],   // 1 Hz doc series, ≤ 120 points
    "seq": 412, "tick": 412, "nowMs": 1798342997000
  }
}
```

- Issue 695 adds `ClusterRideDto`, `ClusterRideMetricsDto`, `ClusterRideSampleDto` and
  `ClusterRideDesiredDto` in `crates/sb-ipc/src/cluster.rs`; **no new command** (§4.6 note stands).
  A mirrored member forwards the existing ride commands as `session_event`/`session_desired`.

- New DTO types in `crates/sb-ipc/src/cluster.rs`: `ClusterSessionDto`, `ClusterSessionMemberDto`,
  `ClusterSessionLeaseDto` (owner + `activePermit`), `ClusterSessionPermitDto`, `ClusterSessionQuorumDto`,
  `ClusterSessionNoticeDto`. **`weight` and `reach` are not DTO fields** — NFR-55 holds by construction
  (the use case never puts them in the view).
- **Commands: none new** — the planned `cluster_take_over` is dropped (Q65 = a: the cluster grants the
  handover itself, the user does not notice). The registry stays at **8**; `scripts/check-command-registry.py`
  stays green; no `cluster_session_*` action command, no `cluster_start_session` (a session forms by
  itself, §4.8), no join command. Everything is read from `cluster_state` (the existing 1 Hz poll).
- **Events and desired values** are not separate DTO actions: a control press writes an event (semantic
  action name, unique id, `requested at`) into the shared state or a desired value; the control on a
  non-Main keeps its spinner until the Main acknowledges it and falls back to one quiet `not applied`
  notice after ~5 s (CLU-10, PLT-03). Whether the DTO carries an applied-event list is left to CS-03;
  nothing in the UI needs a button id (see §9).
- `cargo run -p sb-ipc --example export_ts` regenerates `ui/src/ipc.generated.ts`; the five fixture sets
  `ui/tests/fixtures/cluster-state*.json` gain `session` (data only) and the existing DOM tests stay
  green.

### 4.7 Constants (one source: `sb-domain::cluster_session` / `sb-ports::cluster_session`)

`SESSION_HEARTBEAT_MS = 500` · `SESSION_LOST_AFTER_BEATS = 3` (≈ 1.5 s) · `SCORE_WINDOW_MS = 10_000` ·
`SCORE_RECOMPUTE_MS = 2_000` · `UNSEAT_MARGIN = 1` · `HYSTERESIS_MS = 15_000` · `HYSTERESIS_TICKS = 5` ·
`ELECTION_COOLDOWN_MS = 30_000` · `DEMOTE_MS = 200` · `STOP_WRITES_MS = 200` · `PERMIT_TTL_MS = 3_000`
(renewed only while values change; requested on demand, not a standing lease) · `CLAIM_REPUBLISH_MS = 10_000` · `PROXY_STALE_MS = 2_000` ·
`SNAPSHOT_METRICS_MS = 120_000` · `INVENTORY_REFRESH_MS = 1_000` · `SESSION_PROTO = 1`
(`SESSION_VERSION`) · `SESSION_CHUNK_RAW_BYTES = 1900` · `SESSION_MAX_MESSAGE_BYTES = 1 MiB`.

### 4.8 Session lifecycle (plan decision, no command)

A session forms **by itself** as soon as two paired devices hold an `Accepted` trust channel and both run
this version: the smaller device id creates `session_id`, the other joins as `joining` and takes the
snapshot. One member alone is a valid N = 1 session (itself Main, quorum 1, §8.7.2 clean-leave row). A
member that restarts rejoins the session named in `cluster_session_meta` (Q64 = a). The session ends on
unpair, on a clean leave, or when the last member leaves. `ride_id` is created at Start and is the same
on every member (CLU-08). Nothing in the operator's flow adds a button.

---

## 5. Test and proof strategy

**Principle:** no real radios, no real network in CI. Everything below runs over `127.0.0.1:0` (two and
three `ClusterService` nodes, injected discovery, `StepClock`, as `tests/two_nodes.rs` already does) or
in process with no socket at all.

| Layer | Rig | What it proves |
|---|---|---|
| Domain | `#[test]` in `sb-domain` | Every row of the §8.7.1 score / reach / weight tables, the ranking tie chain, the hysteresis rule, the owner-loss fallback and the no-preemption rule (Q22 = b), the §8.7.2 quorum table incl. the pair rule, permit / fence ordering and the on-demand permit rule, the event shape (semantic action, unique id, `requested at`, applied exactly once), every §8.7.5 worked example's arithmetic |
| Ports / app | `sb-testkit` doubles (`FakeClusterService` gains a session; new `InMemoryClusterSessionStore`) | View building, the weight never reaching a view (NFR-55 by construction), notice copy keys, the drop rule |
| Store | `sb-adapter-store/tests/cluster_session.rs` | Migration `<NNNN>_cluster_session.sql` (next free number) on the store at the highest migration on `main`, `CURRENT_SCHEMA_VERSION` = that schema + 1, three tables CRUD, export round-trip without the tables and with `format_version` 3 |
| Protocol | `sb-cluster` unit tests | `SessHello` version refusal, `SessMsg` chunk bounds (every frame ≤ 4096), reassembly, `SESSION_MAX_MESSAGE_BYTES` cap, proto 3 vs 4 refusal on `Hello` |
| Session core | loopback 2- and 3-node rigs (`crates/sb-cluster/tests/session_nodes.rs`, new) | Formation, membership convergence ≤ 1 s, quorum loss / restoration, permit request / grant / renew-only-while-changing / expire, the pair rule, snapshot join, proxied reading and routed command, owner loss with the ownership-fallback election, two claimants, a non-Main control waiting for the ack and the ~5 s `not applied` notice |
| Session core (loops) | in-process `SessionRig` in `sb-testkit` (no socket, `StepClock`, thousands of ticks per second) | 1,000 dual-claim trials (NFR-39/48), the 60-minute soak with 1 % loss and ±10 ms jitter (NFR-53), the 20-run failover loops |
| UI | DOM tests in `ui/src/screens/Cluster.test.ts` and the ride screen's test | The eight notice kinds and their queue order, every control present on every member with spinner and `not applied` notice, `reconnecting cluster`, the tables per state |
| Browser | `ui/e2e/cluster.spec.ts` + a new session spec | Six-width gate on the cluster screen with session rows; the ride mirror, strip and notice band; the accessibility-tree assertion for NFR-55 |
| Sim shell | `sb-shell-laptop --features sim` test | The shell wires the in-process session double, no socket, no runtime in the graph |

**NFR measurements, named:**

| NFR | Measured by | Where |
|---|---|---|
| NFR-34 (election ≤ 1 s p95, ≤ 3 s max) | Timestamp trigger → role table on every member + fence on the new Main; 20 runs each: kill Main, degrade reach, drop a score step, manual call | 3-node loopback rig |
| NFR-37 (Main lost ≤ 1.5 s, p95 ≤ 2 s) | Cut the Main's link at a random point, 20 runs | 3-node loopback rig |
| NFR-38 (failover to control) | Three role outcomes × 20: permit holder survived / new permit / ownership transfer; trainer-sim write log with timestamps and fences | 3-node loopback rig, fix 3 pt sim |
| NFR-39 / NFR-48 (single writer / one controller) | 1,000 dual-claim trials + 20 failovers; every write logged with device and fence; the loser stops ≤ 200 ms | `SessionRig` + loopback rig |
| NFR-42 (late join ≤ 2 s p95, ≤ 4 s max) | 10 mid-interval joins against 3 existing members | 3-node loopback rig |
| NFR-46 (proxied sample: HR ≤ 600 ms p95, power ≤ 300 ms p95) | Instrumented owner receipt → consumer render, 10-minute loopback ride | loopback rig, sim peripherals |
| NFR-47 (proxied control ≤ 400 ms p95, ≤ 800 ms max) | 100 setpoint changes direct and proxied, FTMS sim timestamping intent, write, ack, display | loopback rig |
| NFR-50 (mesh status ≤ 1 s, 0 px shift) | Box measurements across empty / strip / strip + queued notice / notice only / resolved at 100 % and 200 % text | DOM + Playwright |
| NFR-51 (score every 2 s, agree ≤ 3 s, bars ≤ 1 s) | Scripted delay and loss per peripheral, compare each member's score with the injected condition | loopback rig |
| NFR-53 (0 noise elections) | 60-minute accelerated soak, 1 % loss, ±10 ms jitter; one 3 s stall and one dropped packet change nothing | `SessionRig` |
| NFR-55 (no device rating; weight reproducible) | Accessibility-tree assertion over every screen and the strip; two members compute the same weight and winner from the same table | Playwright + domain test |

**Manual 3-device operator checklist (end of the slice, on the release card):**

1. Laptop + phone on the same WLAN, both paired; no trainer yet. Both open the cluster screen: both
   devices listed, one `Main`, the other `Mirrored`; `Quorum 1 of 2` pair rule shown.
2. Connect trainer A on the laptop. On the phone, within 1 s: `Trainer A · ●●● · owner LP-XPS 15 ·
   controller LP-XPS 15 · control`. On the laptop the same row; no device rating anywhere.
3. Connect HR strap B on the phone. On the laptop, within 1 s: `HR strap B · ●●● · owner Pixel 8 ·
   controller Pixel 8 · control`, and the strap's chip reads `via Pixel 8`.
4. Start a ride on the Main. Within 1 s the other device switches to the workout screen by itself (also
   from another screen and from an idle workout screen) and shows the same interval, elapsed position
   and controls — **not** a read-only mirror: every member has pause, `Next`, scaling, stop and ride end;
   both widths render it, a late joiner renders it after the snapshot, finish returns mirrored members
   to Home.
   Both power and heart rate show on both devices; the laptop's heart rate carries the owner's receipt
   age (`0.4 s`). A press on the non-Main spins until the Main acknowledges it; with the link cut it
   spins while the cluster reconnects and after ~5 s one quiet `not applied` notice appears with the
   screen unchanged.
5. No `Take over`: when the Main's link is cut the survivors re-elect by the weights; the role change is
   in the role badge and a notice, the screen keeps every control, the ride continues at the same
   elapsed position and the athlete does nothing.
6. Change the target on the new controller while the trainer is owned by the other device: the trainer
   follows, and the permit row shows the owner and the active permit.
7. Switch off the phone's Bluetooth (strap gone): the row leaves the inventory within 1 s, a
   `peripheral lost` notice names the strap, the ride records and the laptop's heart-rate stream goes
   stale within 2 s. Re-enable: back within 10 s.
8. Lock the phone mid-ride (Q20): recording continues (PLT-22 foreground service), the inventory
   keeps the row, the laptop's streams stay fresh.
9. Kill the app on the phone at N = 2 and restart it: it rejoins the same session (Q64) as mirror, no
   second session.
10. Open a third device (a tablet/TV-class or a second laptop): `Quorum 2 of 3`, the member list of
    three, the third device counts toward quorum and owns nothing.
11. Unpair one device: it leaves the inventory and the session; both sides keep their stores.

---

## 6. Card breakdown (18 cards, one worker run each)

Estimate: 18 cards; per-card size in model calls at median ~75 per card, total ≈ 1,300–1,600. Cards are
split by capability (domain rules, session core, store/IPC, UI, proof) and never one all-platform card.
Only real edges are listed — no serialisation chains. **The orchestrator chains order 1 behind the
v0.1.27 release card.** Where a card's ids collide with the queued `t_aa6e1120` (CLU-23 UI) they share
`ui/src/screens/Cluster.ts`, `ipc.generated.ts` and the fixtures — that is data plumbing, not a
dependency; both merge in any order.

### Phase 0 — the gate (order 1)

**1 · CS-01 — Dependency gate: openraft 0.10, loro 1.21, tokio behind `sb-cluster/session`**
- Scope: `Cargo.toml` workspace deps; `sb-cluster` optional deps + `session` feature (default);
  `sb-shell-core` `cluster` → `sb-cluster/session`; `scripts/arch-rules.py` `sb-cluster` externals and
  banned list; `docs/architecture/README.md` crate table + the async sentence; `check-licences.py`
  inventory; a compiling `session.rs` skeleton that names one openraft and one loro type.
- Acceptance: `cargo check -p sb-cluster`; `cargo tree -p sb-shell-laptop --features sim | grep -c
  tokio` = 0; `scripts/check-architecture.sh` (+ `--self-test`); `python3 scripts/check-licences.py`;
  both crates pinned in `Cargo.lock` with licence noted.
- Depends on: — · Serves: PLT-20, §13.1/§13.2, NFR-60 · Size: 30–50 calls.

### Phase 1 — contract (order 2–3)

**2 · CS-02 — Domain session rules (§8.7.1–§8.7.3) in `sb-domain`**
- Scope: `crates/sb-domain/src/cluster_session.rs` — score table, reach, weight, ranking, hysteresis /
  unseat decision, **owner-loss fallback with ownership as criterion 1 and the no-preemption rule
  (Q22 = b)**, quorum table per N incl. the pair rule, **on-demand write permit / fence ordering**,
  **event shape** (semantic action name, unique id, `requested at`, applied exactly once), role and
  presence words, the §4.7 constants; unit tests per table row and per §8.7.5 example.
- Acceptance: domain gate 95 % line coverage on the new module; every table row a test; the weight is
  reproducible from the same inputs (NFR-55's domain half).
- Depends on: — · Serves: CLU-04, CLU-05, CLU-06 (rules), CLU-07 (permit), CLU-11 (hysteresis, owner-loss fallback), NFR-51/53/55 ·
  Size: 55–75 calls.

**3 · CS-03 — Session contract: ports, migration (next free number), DTO, fixtures**
- Scope: `sb-ports/src/cluster_session.rs` (types + `ClusterSessionStorePort`), `ClusterSnapshot.session`,
  the four new `ClusterServicePort` methods (`publish_peripherals`, `publish_reading`, `send_command`,
  `proxied_readings`; **no `take_over`**, Q65 = a); `sb-app/src/cluster_session.rs` (view + weight guard);
  `<NNNN>_cluster_session.sql` + `sb-adapter-store/src/cluster_session.rs` (+ `CURRENT_SCHEMA_VERSION` =
  the schema on `main` + 1). **`0037` is taken on `main`** (`0037_ride_discard.sql`, `CURRENT_SCHEMA_VERSION`
  = 37): the card re-checks the next free number on `main` and in open PRs before pushing;
  `full-store-export.md` §9.2 exclusion in the same commit; `sb-ipc` DTO types (owner + `activePermit`,
  `reconnecting`, `ClusterSessionPermitDto`) + `ui/src/ipc.generated.ts`; fixtures; golden JSON.
  **No new command** — the registry stays at **8** (no `cluster_take_over`).
- Acceptance: `cargo test -p sb-ports -p sb-app -p sb-adapter-store -p sb-ipc`; migration on a store at
  the highest migration on `main`; export round-trip with format 3 and the three tables absent;
  `check-command-registry.py` (stays 8); `export_ts` reproduces the generated file; the five fixture
  sets carry `session`.
- Depends on: CS-02 · Serves: CLU-03/06/07/10/15/19 (data), PLT-03, PLT-13, §9.2 · Size: 90–120 calls.

### Phase 2 — session core, headless (order 4–11)

**4 · CS-04 — Session transport and Raft plumbing (proto 4)**
- Scope: `protocol.rs` + `SessHello` / `SessMsg` + `CLUSTER_PROTOCOL_VERSION = 4`; `session.rs` lane
  skeleton with the private current-thread runtime; `session/raft.rs`: openraft in-memory log/store,
  `RaftNetwork` over the existing trust connection, message serialization (JSON), group formation when
  two members hold an `Accepted` channel; `SESSION_VERSION` refusal.
- Acceptance: loopback 2-node: a leader is elected and an entry commits; 3-node: ditto; a proto-3 peer
  is refused with `protocol version`; every `SessMsg` ≤ 4096; chunk reassembly round-trip; no tokio in
  the sim graph; the ride lane test (a blocked session lane never stalls a ride tick).
- Depends on: CS-01, CS-03 · Serves: CLU-06 (machinery), PLT-13, PLT-20 · Size: 100–130 calls.

**5 · CS-05 — Membership table, quorum per N, the pair rule, the session fence**
- Scope: the replicated membership table (roles, presence, owner and **active permit** columns), the
  session fence as the committed leader-change index, the N = 2 one-voter rule and learner Mirror,
  `no quorum` state and recovery, heartbeat 500 ms / lost after 3 beats, clean leave reconfiguring N,
  session_id / ride_id, **the owner-loss fallback election (Q22 = b: authority falls to the best
  remaining owner; no preemption when the owner returns)**.
- Acceptance: role/owner/controller change visible ≤ 1 s on every member; pair rule: Mirror sleeping
  keeps control, Main lost records without control, third device joining re-enables election; clean
  leave row of §8.7.2; `no quorum` within 200 ms of quorum loss and resumes without a click.
- Depends on: CS-04 · Serves: CLU-03, CLU-06, CLU-11 (heartbeat) · Size: 90–120 calls.

**6 · CS-06 — Per-peripheral on-demand permit, fencing and write authority**
- Scope: permit entries in the Raft log (**requested by the owner when it has something to write**,
  granted at the next fence, TTL 3 s, renewed only while values change, released when writing stops;
  one permit per peripheral), the fence carried on every command, the owner as the only writer,
  refusal of a stale fence, stop within 200 ms on a failed renewal or quorum loss, no permit without
  quorum (record-only), permit table into the snapshot (owner + active permit).
- Acceptance: request → grant → renew-while-changing → release → expiry in the log; a grant without
  quorum is refused; two claimants → higher fence wins, loser reader ≤ 200 ms; owner rejects a stale
  fence; a renewal that cannot reach quorum is a failed renewal.
- Depends on: CS-05 · Serves: CLU-07, CLU-06 (permit), NFR-48 · Size: 80–110 calls.

**7 · CS-07 — Link measurement, score, reach and eligibility**
- Scope: per-peripheral measurement assembly in `sb-app` (RTT from `Ack.at`, failed reads/writes, the
  reconnect state, `DeviceEntry.rssi`, transport), the 10 s window and the 2 s recompute, the device's
  own reach from the session RPC round-trip p95 and message loss, eligibility and `no eligible Main`,
  publication of reach and score into the replicated table.
- Acceptance: a scripted delay/loss profile produces the expected score on every member within 3 s
  (NFR-51); `no eligible Main` on all-marginal reach, immediate election at reach 2; a peripheral at
  score 1 stays owned and controlled.
- Depends on: CS-05 · Serves: CLU-04, CLU-05, CLU-15 (score + measurements), NFR-51 ·
  Size: 70–90 calls.

**8 · CS-08 — Peripheral inventory: publish, refresh, leave, record-only, late trainer; the `KNOWN` section**
- Scope: the inventory rows (peripheral id, protocol, kind, owner, capabilities, score, measurements),
  refresh ≥ 1 Hz, removal on disconnect, the record-only session when no trainer is in the inventory at
  Start and the notice, a trainer appearing mid-ride published and controlled without restart; **the
  read-only `KNOWN` section (Q66 = b)**: this member's remembered device list published into the session
  state and shown on every member — names, roles, priority; **no control, no score**; `remembered_devices`
  itself stays device-local in the store.
- Acceptance: appears on every member ≤ 1 s, leaves ≤ 1 s; record-only start (clock and recording run,
  no setpoint); late trainer mid-ride; capability word `control` / `read` in the DTO; the `KNOWN` section
  lists the remembered devices on every member read-only, with no control affordance and no score.
- Depends on: CS-07 · Serves: CLU-15, DEV-05, CLU-19 (data) · Size: 60–80 calls.

**9 · CS-09 — Replicated session state (loro) and the late-joiner snapshot**
- Scope: `session/state.rs` — the loro document (plan, settings, athlete values, session state; **the
  event list: one-shape events with semantic action name, unique id, `requested at`, ordered by the
  Main, applied and marked applied exactly once**; **plain desired values** for watts/mode/scale/gear;
  inventory rows, scores and the 1 Hz metric series as owner-published keys), **the drop rule (a non-Main
  drops values it no longer receives from the Main; the Main drops values received from the secondary
  device; `reconnecting cluster`; resync of device info incl. Watt/gear changes via loro)**, the 1 Hz
  tick, snapshot export/import over `SessMsg{kind:sync}` chunks, the join handshake (`joining` → atomic
  apply → increments from the snapshot sequence), the 120 s metric window, `ride_id` at Start. **No
  proposal path, no Main-as-post-office for values.**
- Acceptance: an event is applied exactly once and a re-sync never applies it twice; two devices
  requesting the same action are two requests; desired values converge; the drop rule clears values that
  stop arriving and `Skip` stays usable; a joiner is live within 2 s p95 (NFR-42) and never renders a
  partial session; a truncated snapshot is discarded and re-requested.
- Depends on: CS-05 · Serves: CLU-08, CLU-09, NFR-42 · Size: 110–140 calls — **the largest card**; if
  the stop-point review wants it smaller, split at the doc/event boundary (CLU-08 | CLU-09).

**10 · CS-10 — Events, the acknowledgement rule, shadow log, finalise once**
- Scope: every one-shot action (stop, `Next`, interval end, ride end, pause, resume) as an event of one
  shape in the shared state, the Main ordering and applying it once and marking it applied; desired
  values applied by the owning device under its permit; **the control on a non-Main spins until the
  Main acknowledges (no optimistic apply) and after ~5 s unacknowledged drops the spinner with one
  quiet `not applied` notice and the screen unchanged**; the shadow log (the ride rows written from
  the replicated stream under the one ride id); finalise once from the Main's log; the shadow-log
  disagreement record (§7 point 8). **No `Take over`, no read-only mirror** (Q16 = c, Q18 = c, Q65 = a):
  the cluster heals itself and every member has every control.
- Acceptance: events mirror ≤ 1 s with the same numbers; an event is applied once under a re-sync;
  a non-Main control shows no applied state before the ack and the ~5 s fallback notice appears with
  the screen unchanged; there is no Mirrored layout and no `cluster_take_over`; finalisation happens
  once; a disagreement is recorded and never merged.
- Depends on: CS-06, CS-09 · Serves: CLU-10, PLT-03 · Size: 85–115 calls.

**11 · CS-11 — Foreign peripheral use: proxied readings, routed commands, provenance**
- Scope: the live reading path (owner → every consumer with the owner's receipt timestamp and
  `via <device>`), the routed command path (intent → owner → write → ack → controller), stale within
  2 s on owner loss (LIVE-06), `publish_reading` / `send_command` / `proxied_readings` wiring in the
  shell, the `ride_connection_log` proxy rows.
- Acceptance: NFR-46 / NFR-47 on the loopback rig; stale ≤ 2 s and clears on resume; the ride's
  connection log carries the proxy path; the chip reads `via <device>`.
- Depends on: CS-06, CS-08, CS-09 · Serves: CLU-16, LIVE-06, NFR-46, NFR-47 · Size: 90–120 calls.

### Phase 3 — the surfaces (order 12–14)

**12 · CS-12 — Cluster screen: MEMBERS, QUORUM, LEASES and the notice band**
- Scope: `ui/src/screens/Cluster.ts` — the three sections above REPLICATION in the DSN-10 order
  (`MEMBERS` rows with role, presence, transport; the `Quorum 2 of 3` / pair chip and the `STORE —`
  line; `LEASES` rows with three bars, score, **owner + active permit** (fence, TTL state), `lost` +
  `re-claim`; **the read-only `KNOWN` section (Q66 = b)** — the remembered device list with
  names, roles, priority, no control and no score), the 56 px notice band, eight kinds), the role word
  and the empty state; strings; DOM tests per state.
- Acceptance: DOM tests per DTO state (pre-ride, running, `reconnecting cluster`, no quorum, no eligible
  Main, record-only, failover, conflict); six widths; no device rating; the band holds one notice; the
  `KNOWN` section renders read-only with no control and no score; a permit row shows no active permit
  while nothing is written.
- Depends on: CS-03 · Serves: CLU-19 (before Start), CLU-03 (visible table), CLU-12 (screen) ·
  Size: 70–100 calls.

**13 · CS-13 — Ride surfaces: role slot, every control on every member, notices, chips**
- Scope: the topbar role/state slot (`Main`, `Mirrored · <device> leads`, `Main · no write`,
  `Record only`, `reconnecting cluster`), **the same workout layout on every member with every control**
  (pause, `Next`, scaling, stop, ride end) — no read-only mirror and no `Take over` row/dialog; a
  control pressed on a non-Main shows a spinner until the Main acknowledges (no optimistic apply), and
  after ~5 s unacknowledged stops spinning with one quiet `not applied` notice and the screen unchanged;
  the cluster notices in the reserved rail queued behind an open ERG notice, the bottom-bar chips with
  score, capability word and `via <device>`; strings; DOM tests.
- Acceptance: NFR-27 / NFR-50 (0 px shift on the value row and chart plot area across the five
  states); a cluster notice queues behind an ERG notice; every member has every control and no read-only
  affordance; the spinner and the quiet `not applied` notice are DOM-tested; there is no `Take over`
  control anywhere.
- Depends on: CS-03 · Serves: CLU-10 (UI), CLU-12, CLU-19 (during the ride), NFR-27, NFR-50 ·
  Size: 80–110 calls.

**14 · CS-14 — Browser proof: six-width gate, NFR-50 boxes, NFR-55 accessibility tree**
- Scope: `ui/e2e/cluster.spec.ts` extended (session rows, six widths) + a new session spec (same
  controls on both members, spinner and `not applied` notice, strip, notice band, `reconnecting
  cluster`); the accessibility-tree assertion for NFR-55; the box measurements at 100 % and 200 % text.
- Acceptance: Playwright green over the fixture sets; NFR-50 boxes measured and recorded; the tree
  contains no rating, rank or weight.
- Depends on: CS-12, CS-13 · Serves: NFR-50, NFR-55, CLU-19 · Size: 50–70 calls.

> **STOP POINT — operator review of the first runnable slice (after order 14).**
> Merged: the session core (transport, membership, quorum, permit, score, inventory, state, snapshot,
> mirrored actions, proxied use) and both surfaces. Runnable on laptop + phone: the operator's scenario
> (trainer on the laptop, strap on the phone, both shown and usable on both) works; the failover,
> owner-loss and conflict paths are still open. The operator walks checklist steps 1–6 and can cut or
> re-order the rest. **Q67 = a (2026-12-29):** this stop point is the release gate — v0.1.28 ships orders
> 1–14; failover, owner-loss/claim and the NFR trial loops land in v0.1.29.

### Phase 4 — resilience (order 15–16)

**15 · CS-15 — Continuous leadership: failover, hysteresis, cooldown, `no eligible Main`, quorum loss**
- Scope: every election trigger (reach degrade, owned score step, broken controller link, challenger
  margin after the cooldown, **owner loss with ownership as criterion 1 (Q22 = b)**, manual call
  removed — the cluster elects itself), the 15 s / 5-computation hysteresis, the 30 s cooldown and
  campaign bar, **no preemption of an authority gained through the owner-loss fallback while it stays
  healthy**, demotion ≤ 200 ms, the new session fence, same plan / elapsed / ride id, the notices
  (role change, quorum loss, restoration, `No eligible Main`), quorum loss stopping writes and resuming
  without a click, the failover of the shadow log.
- Acceptance: NFR-34, NFR-37, NFR-38, NFR-53; every §8.7.5 row: weight handover, Wi-Fi degrade, Main
  crash mid-interval, two simultaneous calls, every member marginal, restored, wired TV's only owner
  leaves.
- Depends on: CS-05, CS-07, CS-09, CS-10 · Serves: CLU-11, CLU-05 (tail), CLU-06 (tail), CLU-12 ·
  Size: 90–120 calls.

**16 · CS-16 — Owner leaves, re-claim, `lost`, two claimants, and the NFR-39/48 trial loops**
- Scope: owner leave (clean, crash, link loss) → peripherals leave, re-claim and re-publish within 10 s,
  permit granted on demand; `lost` row, stale metrics, notice, recording continues; two claimants:
  control permission arbiter, both stop ≤ 200 ms, higher fence wins, loser reader, connection-log row; the
  `SessionRig` dual-claim loop (1,000 trials) and 20 owner-loss failovers.
- Acceptance: NFR-38 ownership transfer ≤ 10 s p95; NFR-39/48 zero double writers in 1,000 trials and
  20 failovers; §8.7.5 rows "laptop owns the trainer and crashes" and "two devices connect to the
  trainer".
- Depends on: CS-06, CS-08, CS-11 · Serves: CLU-17, CLU-18, CLU-15 (leave), NFR-38/39/48 ·
  Size: 80–110 calls.

### Phase 5 — close (order 17–18)

**17 · CS-17 — Docs and ADR: the session lane, the async boundary, the contracts**
- Scope: `docs/architecture/README.md` (§7 the peer-to-peer paragraph, §6.4/§6.7 session lane, the
  runtime note) in the same commit as nothing else; a new `docs/architecture/adr/0024-raft-and-crdt-in-the-cluster-adapter.md`
  (openraft + loro inside `sb-cluster`, private executor, in-memory session, the leader-preference
  predicate — decision, consequences, references to §13 and ADR-0005); `CHANGELOG.md`.
- Acceptance: the arch-rules docs check passes; the ADR states what is not hand-written; no requirement
  or roadmap edit.
- Depends on: CS-15, CS-16 · Serves: NFR-60, PLT-20 · Size: 40–60 calls.

**18 · CS-18 — Release v0.1.28 — Release-PR, signed tag, assets, operator checklist**
- Scope: the release card of the slice: version bump, changelog, Linux assets + `.sha256`, signed APK
  (StatsBiker release key, never changes), the 3-device checklist of §5 in the body.
- Depends on: **CS-14 only** (Q67 = a: the stop point after order 14 is the v0.1.28 release gate;
  CS-15…CS-17 land in **v0.1.29**, not in this release) · Serves: the release · Size: 40–60 calls.

---

## 7. Risks, plan-cuts and deviations

Each deviation names the requirement text it departs from; the requirement stays authority.

| # | Risk / deviation | Reason | Requirement text |
|---|---|---|---|
| 1 | **openraft is async**; the `sb-cluster` async ban is lifted (Q63) | PLT-20 §13.1 names openraft as the Rust Raft; no maintained synchronous Raft exists; ADR-0005 §2 lets an adapter own an executor privately | PLT-20, §13.1; ADR-0005 |
| 2 | **Session state is in memory**; only `cluster_session_meta/_members/_permits` persist | A session is live; durability is the ride log (PLT-17). A session does not survive the restart of its last member | CLU-09, CLU-11 |
| 3 | **Leader preference is an application predicate** (preferred candidate campaigns, fallback ladder, 30 s bar) | CLU-04/CLU-11 require weight-driven leadership; openraft's election is term-based | CLU-11: "The election and its heartbeat are the maintained Raft implementation's … not a custom leader-election protocol" — the protocol is openraft's; the ranking only decides who campaigns |
| 4 | **Two paths for data**: live reading messages (CLU-16) and the 1 Hz replicated metric tick (CLU-08) | CLU-16's stale/latency budget (NFR-46: HR ≤ 600 ms p95) cannot be met by a 1 Hz tick; CLU-08 fixes the recorded state at 1 Hz | CLU-08, CLU-16 |
| 5 | **Ride provenance is a connection-log row**, not a new ride table | ADR-0004 makes ride tables insert-only, `ride_connection_log.fields` is already the free-form record of the ride (DEV-10), and a new table would force a backup format bump | CLU-16: "the ride records which device each stream was proxied through" — it is recorded, as a log row |
| 6 | **CLU-13's 10-foot rendering is v0.6 (TV-03/TV-05)**; the slice delivers the roster entry, quorum weight, no-permit rule | Scope boundary stated in §2; CAP-09 is v0.6 and TV-05 is its face of CLU-13 | CLU-13 — requirement unchanged |
| 7 | **Superseded 2026-12-29: no read-only Mirrored layout, no user-facing `Take over`, no manual `Make this device Main`** | Q18 = c (every member has every control; a non-Main control waits for the Main's ack, spinner, ~5 s quiet `not applied` notice, no optimistic apply), Q16 = c (the cluster elects and heals itself), Q65 = a (the cluster grants the handover itself, the user does not notice); the planned `cluster_take_over` is dropped and the registry stays at **8** | CLU-10 and PLT-03 as amended in `docs/requirements.md` |
| 8 | **Shadow-log disagreement**: no merge; one `ride_connection_log` `notice` row `event=shadow_log_conflict` and the existing History detail is the review surface; no dedicated review screen | CLU-10 forbids a merge and DATA-02 has nothing to merge; a review screen is not a requirement row | CLU-10: "a shadow log that disagrees is a conflict for review, not a merge" — recorded and reviewable, without a new screen |
| 9 | **`remembered_devices` stays device-local in the store; the remembered device list is shown on every member only as the read-only `KNOWN` section** (Q66 = b) | Q66 = b (2026-12-29): `remembered_devices` stays device-local in the store replication (sync-plan cut 4; the cluster-link decisions keep it local); the list is published as a read-only `KNOWN` section of the session state — names, roles, priority; no control, no score. CLU-15's inventory is unchanged (live-linked peripherals only) | CLU-15: "only while some member physically holds it" — `KNOWN` is additive, not inventory |
| 10 | **NFR-34/37/38/42/46/47 timings are proven on the loopback rig**, not on real radios | no radios and no network in CI; the requirement's own acceptance column names rigs, and the 3-device checklist covers the real pass | §6 NFR acceptance columns |
| 11 | **`Cargo.lock` gains crates**: openraft brings `openraft-macros`, `openraft-rt`, `quorum-set`, `backoff-series`, `peel-off`, `display-more`, `derive_more`, `base2histogram`, `maplit`, `itertools`, `futures-util`, `rand 0.10` (its `serde` and `clap` deps stay off); ours are `openraft-rt-tokio` and `tokio` (tokio is already in the lockfile); loro brings `loro-common`, `loro-internal`, `loro-kv-store`, `delta`, `xxhash-rust`, `ctor`, `rustc-hash`, `tracing` | §13 candidates are mandatory; all MIT / Apache-2.0 / MIT-OR-Apache-2.0 per §13; `check-licences.py` must print each | PLT-20, NFR-60 |
| 12 | **`CLUSTER_PROTOCOL_VERSION` 3 → 4**: a v0.1.27 device is refused with `protocol version` | PLT-13 requires the refusal; the session frames cannot be optional on a version that has none | PLT-13 |
| 13 | **Migration number not fixed here**: `0037` is taken on `main` (`0037_ride_discard.sql`); the CS-03 card re-checks the next free number on `main` and in open PRs before pushing | the base `240c437` ended at 0036; `0037_ride_discard.sql` merged after this plan was written | — (mechanical) |
| 14 | **Q58 resolved — Q58 = a (2026-12-29)**: store replication stays the CLU-21 delta exchange with HLC/LWW; no CRDT library for the store — `loro` (Q62 = a) is session-only | the cluster-link decisions of 2026-12-29 answer Q58 = a; the session slice is CRDT-carried either way | PLT-20, §13.2 |
| 15 | **Write authority is an on-demand permit, not a standing lease (2026-12-29)** | CLU-06/CLU-07 as amended: nobody holds write authority while nothing is written; the owner requests a short permit when it has something to write, quorum-granted at the next fence, valid 3 s, renewed only while values change, released; one permit per peripheral; LEASES shows owner + active permit; without quorum no write (record-only) | CLU-06, CLU-07 | 
| 16 | **Events of one shape and plain desired values (2026-12-29)** | CLU-08/CLU-10 as amended: stop, `Next`, interval end, ride end, pause/resume are events (semantic action name — never a button id —, unique id, `requested at`) ordered and applied exactly once by the Main; watts/mode/scale/gear are desired values applied by the owning device under its permit; the proposal path and Main-as-post-office for values are removed | CLU-08, CLU-10 |
| 17 | **Owner-loss fallback with no preemption, and no manual action (Q22 = b, Q16 = c)** | when the only owner leaves, authority falls to the best remaining member that owns a peripheral (ownership is criterion 1); that authority is kept while it stays healthy; the weight election decides at session start and on failure; a returning owner does not preempt; no user action at all | CLU-11, §8.7.1 rule 10 |
| 18 | **Drop rule while the Main is away (Q19 = a, Q20 like Q19)** | a non-Main drops values it no longer receives from the Main, the Main drops values received from the secondary device; overview states `reconnecting cluster`; device info incl. Watt/gear changes resyncs via `loro`; `Skip` is not disabled | CLU-08, §8.7.4 |
| 19 | **Acknowledgement rule with a timeout (PLT-03, CLU-10)** | a control pressed on a non-Main spins while pending (no optimistic apply); still unacknowledged after ~5 s, the spinner stops, one quiet notice says the action was not applied, and the screen stays as it was | PLT-03, CLU-10, NFR-43 |
| 20 | **Lossy-link floor dropped (Q21, Q23 = a)** and **ten wrong attempts per code (CLU-02, Q17 = a)** | no refusal floor for a weak link (labels and stale handling stay, same rule as Q23); pairing allows ten wrong attempts per code, then the code is invalidated and connections for that code are blocked until a new code | §8.7.1/§8.7.3, CLU-02 |
| 21 | **Frozen design record — superseded frames (§9)** | DSN-10 was drawn before the 2026-12-29 answers; `docs/penpot/*` stays untouched; UI cards build from `docs/requirements.md` + `docs/style-guide.md` and treat §9's list as superseded | — (the design record is a mirror; the requirement is authority) |

## 8. Sources of the mechanism check (all read from `origin/main` `240c437`, 2026-12-29)

| Claim | Source |
|---|---|
| Protocol 3, 4 KiB frames, chunking, 14 frames (9 trust / pairing / keepalive: `Hello`, `Accepted`, `Refuse`, `PairOffer`, `PairMsg`, `PairConfirm`, `PairAck`, `WrongCode`, `Ping` + 5 `Rep*`) | `crates/sb-ports/src/cluster.rs:36,98`; `crates/sb-cluster/src/protocol.rs` (`Frame`, `write_frame`, `read_frame`) |
| Schema 36, migration 0036 the highest, no open PR | `crates/sb-adapter-store/src/db.rs:276`; `crates/sb-adapter-store/migrations/`; `gh pr list --state open` → `[]` |
| 8 cluster commands; shell lane wiring | `crates/sb-shell-core/src/commands.rs` (`cluster_*`), `crates/sb-shell-core/src/cluster.rs`, `crates/sb-shell-core/src/wire.rs` (`#[cfg(all(feature = "cluster", not(feature = "sim")))]`) |
| Screen sections and the queued CLU-23 card | `ui/src/screens/Cluster.ts` header comment; board `t_aa6e1120` (`todo`) |
| `sb-cluster` externals, banned `tokio`/`async`/`futures`, README cross-check | `scripts/arch-rules.py` (`sb-cluster` block; `check_docs`); `docs/architecture/README.md` crate table |
| Peripherals: registry, `Ack { at }`, connection log kinds, Android foreground service | `crates/sb-app/src/devices.rs`; `crates/sb-ports/src/trainer.rs:327`; `0008_ride_connection_log.sql`; `apps/phone/.../AndroidManifest.xml` (`RideRecordingService`) |
| Backup format 3 and the §9.2 exclusion rule | `docs/architecture/full-store-export.md` §3, §9.1, §9.2 |
| openraft 0.10.2 (MSRV 1.88, `singlethreaded` feature, runtime-agnostic `openraft-rt`; `openraft-rt-tokio` optional), loro 1.21.4, automerge 0.13.0 (Rust 1.90 — above MSRV) | crates.io sparse index, read 2026-12-29; §13 licence record 2026-12-04 (MIT OR Apache-2.0; MIT; MIT) |
| DSN-10 signature | commit `df13ff1` / merge `240c437` — DSN-10 approved by the operator 2026-12-29 |

---

## 9. Frozen design record — what is superseded (read-only mirror, never edited)

`docs/penpot/dsn-10-cluster.md` was approved on 2026-12-29 (Q59 = a) before the remaining answers of
that day arrived. Penpot is off and `docs/penpot/*` is a **read-only mirror**: it is never edited. UI
cards build from **`docs/requirements.md` + `docs/style-guide.md`**; where a frozen frame or state
differs from the requirement, the requirement wins and the frame is listed here as superseded:

| Frozen DSN-10 frame / state | Superseded by | What to build instead |
|---|---|---|
| **Read-only mirror** (workout layout on the Mirrored device with disabled affordances and `controlled by <device>`) | CLU-10, Q18 = c (2026-12-29) | the same workout screen on every member with every control; a control on a non-Main spins until the Main acknowledges and falls back to one quiet `not applied` notice after ~5 s, screen unchanged |
| **`Take over` frame and its confirmation dialog** (`Take over control?`) | Q16 = c, Q65 = a (2026-12-29) | no `Take over` action, no dialog, no `cluster_take_over` command; the cluster elects and heals itself and the user does not notice |
| **`proposal` frame** (Mirrored edit proposed to the Main for values) | CLU-08, CLU-10 (2026-12-29) | events of one shape for one-shot actions, plain desired values applied by the owning device under its permit; no proposal path, no Main-as-post-office for values |
| **`reconverged` head with the replacement sentence** (`reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8`) | CLU-21, CLU-23, sync-plan §10.12 (2026-12-29) | no replaced-value statement; scalars apply silently. Keep the per-peer replication rows (`current · 0 changes · X s ago`); whether a bare `reconverged … ago` header stays is a UI detail of the cleanup card |
| **TV-Main behaviour** (the TV leads, owns nothing, routes commands; when its only owner leaves, authority stays where the election put it and the session goes record-only) | Q22 = b (2026-12-29) | authority falls to the best remaining member that owns a peripheral; that member keeps it while healthy and a returning owner does not preempt |
| **LEASES rows with a controller lease** (`controller <device>`, standing `lease`) | CLU-06/CLU-07 (2026-12-29) | LEASES shows the owner and the **active permit** (or none while nothing is written) — `owner` + `activePermit` in the DTO |
| **Proposal / claim-conflict frames' text on the read-only role** | CLU-10, Q18 = c, Q65 = a | the notice band, strips and chips stay; the read-only role wording goes with the read-only frame |

Not superseded and still the design source: the REPLICATION table (without the replacement sentence),
the MEMBERS / QUORUM structure, the 56 px notice band and its kinds, the per-peripheral three bars, the
capability word `control` / `read`, the `STORE —` line and the empty state.
