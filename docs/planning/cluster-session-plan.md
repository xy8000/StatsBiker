# Cluster-Session — session roles and the shared device inventory (CLU-03…CLU-19, CLU-14 withdrawn)

**Status:** Plan v1, 2026-12-29 — source for the cards **CS-01 … CS-18**. Target **v0.1.28** (the release
after next; v0.1.27 is the next one); **Q67 = a**: the split point is the release gate — v0.1.28 ships the
session core and the surfaces (orders 1–14), failover, owner-loss/claim and the NFR trial loops land in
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
**Open questions:** [`cluster-session-questions.md`](cluster-session-questions.md) — **Q62 = a,
Q63 = a, Q64 = a, Q66 = b and Q67 = a** answered 2026-12-29 (recorded there); **Q65 is still open**
("Too big of a question") and blocks CS-10 and CS-13; the still-open **Q15–Q23** (§11) and **Q60** are
re-surfaced there. **Q58 = a** and **Q61** are answered 2026-12-29 (the cluster-link decisions) and are
not re-decided here.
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
| DTO / commands / UI | `ClusterStateDto` (this device, nearby, paired + `replication`, refused, pairing + outcome, `protocolVersion`, `dataVersion`, `discovery`); **8 commands** (`cluster_state`, `cluster_scan`, `cluster_start_pairing`, `cluster_cancel_pairing`, `cluster_pair_with_code`, `cluster_connect`, `cluster_disconnect`, `cluster_unpair`); `ui/src/screens/Cluster.ts` sections THIS DEVICE / NEARBY / PAIRED DEVICES / REFUSED / WHAT TRUST MEANS; Settings entry card; `ui/e2e/cluster.spec.ts` six-width gate | No session block in the DTO, no MEMBERS / QUORUM / LEASES section, no role word on the ride, no cluster notice, no `Take over`. The CLU-23 REPLICATION section is the queued card `t_aa6e1120` (todo, not merged) — this plan shares the same DTO and screen file and does not depend on that card otherwise. |
| Architecture gates | `scripts/arch-rules.py`: `sb-cluster` layer 3, externals `mdns-sd, rcgen, rustls, serde, serde_json, spake2, sha2, hkdf, getrandom`, `std::net`/`TcpStream` allowed, **`tokio`, `async`, `futures` banned**; `sb-ports` bans serde/tokio/std::net; `sb-shell-core` `cluster` feature is enabled by `shell` only, `--features sim` never enables it (sim graph stays runtime-free); the README crate table is cross-checked against the table | A Raft library and a CRDT library are not in the tree; the async ban in `sb-cluster` blocks `openraft` (see §4.4 and Q63) |
| Peripherals | Device registry in `sb-app/src/devices.rs` (`DeviceEntry`: id, name, role, state, capabilities, kind, rssi; `DeviceRegistry`), `TrainerPort` with `Ack { at }` on every write, reconnect/backoff state, per-ride connection log (`ride_connection_log`, kinds `device`, `setpoint`, `fault`, `notice`, `reconnect`), `RideRecordingService` foreground service on Android (PLT-22) | No per-link measurement (RTT p50/p95, loss, reconnects over 5 min), no link score, no inventory published to other devices, no proxied reading, no routed command, no provenance in the ride |

**Design input named:** DSN-10 approved 2026-12-29 (session frames drawn: `Cluster — laptop/phone`,
`read-only`, `take over` + confirm, `failover`, `no quorum`, `restored`, `No eligible Main`,
`Record only`, `proposal`, `claim conflict`, the 56 px notice band with 8 kinds, the capability word
`control` / `read`, the per-peripheral three bars, the `STORE —` line).

**Open questions that touch this slice** (re-surfaced in the companion file): Q15–Q23 in
`docs/requirements.md` §11 (roles, quorum, pairing, the Mirrored device, owner suspension, lossy links,
TV Main, score-1 peripherals) and **Q60** (tombstone GC — untouched) are still open. **Q58 is answered
(a)** (2026-12-29, the cluster-link decisions): store replication stays the CLU-21 delta exchange with
HLC/LWW and no CRDT library is added for the store — the session slice is not affected. **Q61 is
answered** (2026-12-29): the History reads one cluster-wide upload state; a session ride is recorded
locally on every member under one ride id. **Q62 = a, Q63 = a, Q64 = a, Q66 = b, Q67 = a** are answered
2026-12-29 in the companion file; **Q65 is still open** and blocks CS-10 and CS-13.

---

## 2. Scope of the slice

**In:** CLU-03, CLU-04, CLU-05, CLU-06, CLU-07, CLU-08, CLU-09, CLU-10, CLU-11, CLU-12, CLU-13 (card
boundary below), CLU-15, CLU-16, CLU-17, CLU-18, CLU-19. CLU-14 is withdrawn and never built.

**First acceptance story — the operator's scenario (headline).** Laptop **L** holds trainer **A** over
BLE, phone **P** holds heart-rate strap **B** over BLE; both are paired and on the same WLAN. On **both**
devices the cluster screen lists the same two peripherals — `Trainer A · ●●● · owner L · controller L ·
control` and `HR strap B · ●●● · owner P · controller P · control` — with the link score as three bars
and the state words (`lease`, `lost`), and the ride chips show the same two devices. Both peripherals are
**usable from either device**: the laptop displays B's heart rate labelled `via P` (owner receipt
timestamp in the lease row), and a target change issued on P is routed to L, written by L and
acknowledged back (NFR-47). `Take over` on P moves session authority in ≤ 2 s; the ride continues at the
same elapsed position under the same ride id.

**Out:** CAP-09 TV client (TV-05…TV-08, v0.6), storage replication (CLU-20…CLU-23, done), Intervals.icu
/ Strava / Garmin sync, any server (PLT-06), any design-canvas work (Penpot is off), the remembered /
paired device list as a shared **store** list (`remembered_devices` stays device-local in the store
replication — sync-plan cut 4; Q66 = b publishes it on every member only as the read-only `KNOWN`
section of the session state, CS-08 and CS-12), any manual `Make this device Main` (Q16), `Pause` from
a Mirrored device (Q18).

**CLU-13 boundary — one card boundary, not a half-feature.** This slice owns the **roster entry and the
quorum weight** of a display-only member on laptop and phone: the member row word (`display only`), a
member that owns nothing and holds no lease, that counts toward quorum, and whose weight is reach only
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
  Main; the inventory columns are read from the same table the lease grant writes.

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
  that sleeps, backgrounds, loses Wi-Fi or leaves never takes quorum away; a Mirror is never a controller
  at N = 2; a lost Main at N = 2 → nothing can be granted until it returns or a third device joins, the
  session records without control meanwhile. From **N = 3** majority `floor(N/2)+1` (3 → 2, 4 → 3). N is
  fixed at join and changes only through a clean leave a quorum of the current set accepts.
- One monotonic **fencing token** per election and controller grant from the same quorum; only the
  higher fence may act. On quorum loss every controller stops writing within 200 ms, the session and
  recording continue locally, the Main keeps the session identity marked `no quorum`, a warning notice
  states `no quorum`; when quorum returns the notice resolves without a click.
- Maintained implementation (§13.1, PLT-20): one **openraft** group per session. Majority = the group's
  majority; the session fence = the log index of the committed leader-change entry; a lease = a
  replicated entry with peripheral, controller, fence and expiry; **N = 2 is a group with one voter (the
  Main) and the Mirror as a non-voting learner** — the requirement's own mapping, not a two-voter group.
- Acceptance: §8.7.5 rows for quorum loss, pair-Mirror sleeping (control continues, no notice), pair-Main
  lost (records, no write, resumes on return), clean leave (N reconfigures); NFR-39 / NFR-48 counts zero
  double writers.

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
- Mechanism: **openraft** supplies terms, votes, log replication, the commit index and the leader-change
  entry that is the session fence. On top of it the domain rule fixes the **preferred candidate** (the
  same ranking on every member); only the preferred eligible candidate initiates a vote; if it does not
  take the fence within one election window, the next-ranked eligible member initiates (fallback ladder)
  so a dead preference never strands the session. A demoted device carries a 30 s campaign bar. This is a
  leader-preference predicate over the library's election, not a protocol of this product.
- Acceptance: NFR-34 (trigger → every member on the new role table and the new Main on the fence: ≤ 1 s
  p95, ≤ 3 s max), NFR-37 (last heartbeat → `Main lost`: ≤ 1.5 s, p95 ≤ 2 s), NFR-38 (failover to
  control per role outcome), NFR-53 (0 noise elections in the 60-minute soak); every §8.7.5 failover row.

### CLU-07 — one controller per peripheral, as a fenced lease (§8.7.3)

- Lease per peripheral: `peripheral`, `controller`, `fence` (monotonic, from the quorum), `issued_at` /
  `expires_at` (Main's monotonic clock, replicated), TTL **3 s**, renewed every **1 s** against a quorum
  acknowledgement; the owner is the default controller; a non-owner controller's every command is routed
  to the owner, written by the owner and acknowledged back. A failed renewal or an expired lease stops
  writes; a second claimant is refused unless it presents a higher fence; two devices that both believe
  they control a peripheral stop writing within **200 ms**, the higher fence wins, the loser becomes a
  reader. The owner refuses any write that does not carry the current fence.
- Two invariants, measured separately: one controller per peripheral (NFR-48) and one radio writer per
  peripheral — the owner (NFR-39).
- Acceptance: lease grant / renew / expiry in the Raft log; a stale-fence write is rejected at the
  owner's door; NFR-47 (proxied control ≤ 400 ms p95, ≤ 800 ms max, ≤ 200 ms p95 above the direct path
  over 100 setpoint changes); §8.7.5 rows for two simultaneous claims.

### CLU-08 — replicated session state (PLT-20 / §13.2; Q58 = a)

- Replicated: settings and athlete values, the adjusted plan, interval boundaries, live metrics at
  **1 Hz**, session state, and the **peripheral inventory with its owner and controller per peripheral**;
  value writes are **sequenced by the Main** — a Mirrored edit is proposed to the Main and applied in its
  order, never applied locally first; interval transitions and inventory changes are events. A value
  conflict keeps the PLT-17 rule (last writer wins per key on `updated_at`, the Main's sequence ordering
  an exact tie); one cluster session keeps **one ride id** on every member.
- Maintained implementation: **loro** (MIT, §13.2) — one document per session. The doc holds the
  Main-sequenced keys (plan, settings, athlete values, session state), the owner-published keys
  (inventory rows, link scores, the 1 Hz metric series per source and metric) and the event list. The
  Mirrored-edit path is a proposal message to the Main, which stamps and applies it to the doc; the
  doc's own LWW register per key is the merge rule. Authority-bearing facts (roles, fences, leases) are
  **never** in the doc — they are Raft log entries (§13.2: "a CRDT may carry the plan and the metrics,
  never the write authority").
- Q58 was answered **(a)** on 2026-12-29 (the cluster-link decisions): store replication stays the
  CLU-21 delta exchange with HLC/LWW and no CRDT library is added for the store; `loro` (Q62 = a) is
  session-only (§7 row 14). The session state is CRDT-carried as written above.
- Acceptance: a Mirrored edit never appears locally before the Main's order; a concurrent edit converges
  on both sides to the same value; the tie case resolves on the Main's sequence; the metric stream ticks
  at 1 Hz and carries `via <device>` where proxied; one ride id on every member.

### CLU-09 — the late joiner gets one atomic snapshot (§8.7.4)

- Before it renders anything live: session identity and state, the adjusted plan object being executed,
  current interval and repeat index, elapsed and remaining, the membership table, the peripheral
  inventory with owner and controller, and the **last 120 s of metrics at 1 Hz**. The joiner shows
  `joining` until the snapshot is applied, then consumes increments from the snapshot's sequence number,
  and never renders a partially applied session; a joiner that cannot apply it discards it and asks
  again.
- Acceptance: NFR-42 (join request → live rendering ≤ 2 s p95, ≤ 4 s max; 10 mid-interval joins against
  3 existing members); a corrupted or truncated snapshot is discarded and re-requested; the joiner's
  first live number equals the Main's at the snapshot sequence.

### CLU-10 — mirrored actions, shadow log, `Take over`, finalise once

- Every session action — start, pause, resume, `Next`, target change, finish — begun on any device
  appears on all others within 1 s with the same numbers, including the same displayed values when the
  source is proxied. A Mirrored device renders the workout layout read-only — control affordances
  disabled with the reason `controlled by <device>` — and offers one `Take over` that requests an
  explicit handover of session authority (PLT-03, ≤ 2 s). A local shadow log of the replicated stream so
  a failover loses nothing it saw; a cluster ride finalises once under one ride id, from the Main's log;
  a shadow log that disagrees is a conflict for review, not a merge (PLT-17, DATA-02).
- Acceptance: actions mirror within 1 s; the local ride rows written from the replicated stream carry
  the same ride id and the same numbers; finalisation happens once; a disagreement is recorded (§7
  point 8) and never merged.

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
  claimants stop writing within **200 ms**, the lease's higher fence wins, the loser disconnects its
  control link and becomes a reader, the inventory settles on one owner and one controller, and the
  conflict is written to the ride's connection log (DEV-10) — one `ride_connection_log` row of kind
  `notice` with `event=claim_conflict loser=<device id> fence=<n>`.
- Acceptance: NFR-39 / NFR-48 (0 intervals with two controllers or two writers in 1,000 dual-claim
  trials and 20 owner-loss failovers; loser stops ≤ 200 ms); the §8.7.5 row "two devices connect to the
  trainer".

### CLU-18 — the owner leaves

- On a clean leave, a crash or a lost link the owner's peripherals leave the inventory with it; any
  other member that can reach the same physical peripheral may claim ownership and re-publish it within
  **10 s**, the controller lease is re-granted and the session continues. A peripheral no member can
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
  nothing, holds no lease, counts toward quorum, reach-only weight, elected Main when its weight wins —
  §8.7.1 rule 4). Acceptance: a rig member with no peripherals counts toward quorum at N = 3 and its
  reach-only weight behaves per the table; the lease table never names it as owner or controller. The
  10-foot rendering and the TV behaviours are TV-03 / TV-05…TV-08 (CAP-09, v0.6).

### Maintained implementations named (§13, PLT-20) — and what stays hand-written

| Concern | Requirement | Library (licence, §13) | What this product writes |
|---|---|---|---|
| Quorum, election, fencing, leases, role changes | CLU-06, CLU-11, §13.1 | **openraft 0.10.2** (MIT OR Apache-2.0, MSRV 1.88 — the workspace MSRV) | Storage / network / state-machine glue over the existing trust connection; the leader-preference predicate (§3 CLU-11) |
| Replicated session state, late-join snapshot | CLU-08, CLU-09, §13.2 | **loro 1.21.x** (MIT) | The document schema, the Main-sequenced proposal path, the snapshot handshake |
| Discovery | CLU-01, §13.3 | `mdns-sd` (desktop), Android NSD | already built, unchanged |

No Raft, CRDT or lease algorithm of this product ships (NFR-60). Q58 is answered **(a)** (2026-12-29):
the session slice is `loro`-carried (Q62 = a), the store stays HLC/LWW — recorded in §1 and in the
companion file.

---

## 4. Technical contract (names fixed — the cards inherit them)

### 4.1 Where the session lives

| Name | Path | Responsibility |
|---|---|---|
| Domain rules | `crates/sb-domain/src/cluster_session.rs` (new) | Link score from measurements, reach, weight, ranking, hysteresis / unseat decision, quorum table per N with the pair rule, lease / fence ordering, roles and presence words, every §8.7.1/§8.7.3 constant. Pure, no I/O |
| Ports | `crates/sb-ports/src/cluster_session.rs` (new) + `cluster.rs` | Types and traits (§4.6). `ClusterSnapshot` gains `session: Option<ClusterSessionState>`; `ClusterServicePort` gains `publish_peripherals`, `publish_reading`, `send_command`, `proxied_readings`, `take_over`. No serde, no tokio, no `std::net` |
| Use case | `crates/sb-app/src/cluster_session.rs` (new) | `ClusterSessionView` → DTO-near words, the internal-weight guard (the weight never leaves the domain into a view), notice copy keys |
| Session runtime | `crates/sb-cluster/src/session.rs` (new) + `session/raft.rs`, `session/state.rs` | Session lifecycle and lane, the openraft node (storage, network, state machine), membership / quorum / fence, lease table, inventory publish, reading and command routing, notices, snapshot. Private current-thread tokio runtime for openraft — nothing async above the port (ADR-0005 §2) |
| Frames | `crates/sb-cluster/src/protocol.rs` | `CLUSTER_PROTOCOL_VERSION = 4`; +2 frames (§4.2) |
| Store | `crates/sb-adapter-store/migrations/<NNNN>_cluster_session.sql` (next free number, CS-03) + `src/cluster_session.rs` (new) | Three device-local tables (§4.5); `CURRENT_SCHEMA_VERSION` = the schema on `main` + 1 (37 → 38 on `main` today) |
| IPC | `crates/sb-ipc/src/cluster.rs` (extended), `ui/src/ipc.generated.ts` (regenerated) | `ClusterSessionDto` and its children; **one** new command `cluster_take_over` |
| Shell | `crates/sb-shell-core/src/cluster.rs` (+ `commands.rs`, `lib.rs` handler list) | The `sb-cluster` lane feeds `publish_peripherals` from the session owner's device registry each pass; `cluster_take_over` forwarder. Never the ride lane |
| UI | `ui/src/screens/Cluster.ts`, the ride screen, `ui/src/copy/strings.ts`, `ui/tests/fixtures/cluster-state*.json`, `ui/e2e/cluster.spec.ts` | MEMBERS / QUORUM / LEASES sections, notice band, role slot, strip/chips, read-only mirror, `Take over` |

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
  tick, score recomputation every 2 s, lease renewals every 1 s, the heartbeat every 500 ms. All of them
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
CREATE TABLE cluster_session_leases (          -- last known lease rows
    session_id           TEXT    NOT NULL,
    peripheral_id        TEXT    NOT NULL,
    controller_device_id TEXT    NOT NULL,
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
                "controllerDeviceId": "…", "controllerDeviceName": "Pixel 8",
                "capability": "control",       // control | read
                "score": 3, "rssiDbm": -52, "rttP95Ms": 18, "lossPermille": 2,
                "fence": 7, "expiresInMs": 2100, "state": "lease",   // lease | lost | halted | stale
                "viaDeviceId": null, "viaDeviceName": null, "receivedAgeMs": null }],
  "notice": { "kind": "role_change", "severity": "info", "atMs": 1798342697000 }   // newest only, or null
}
```

- New DTO types in `crates/sb-ipc/src/cluster.rs`: `ClusterSessionDto`, `ClusterSessionMemberDto`,
  `ClusterSessionLeaseDto`, `ClusterSessionQuorumDto`, `ClusterSessionNoticeDto`. **`weight` and
  `reach` are not DTO fields** — NFR-55 holds by construction (the use case never puts them in the
  view).
- **Commands: one new command** — `cluster_take_over {}` → `ClusterStateDto` (PLT-03 handover, CLU-10).
  Everything else is read from `cluster_state` (the existing 1 Hz poll). The registry goes **8 → 9**;
  `scripts/check-command-registry.py` stays green; no `cluster_session_*` action command, no
  `cluster_start_session` (a session forms by itself, §4.8), no join command.
- `cargo run -p sb-ipc --example export_ts` regenerates `ui/src/ipc.generated.ts`; the five fixture sets
  `ui/tests/fixtures/cluster-state*.json` gain `session` (data only) and the existing DOM tests stay
  green.

### 4.7 Constants (one source: `sb-domain::cluster_session` / `sb-ports::cluster_session`)

`SESSION_HEARTBEAT_MS = 500` · `SESSION_LOST_AFTER_BEATS = 3` (≈ 1.5 s) · `SCORE_WINDOW_MS = 10_000` ·
`SCORE_RECOMPUTE_MS = 2_000` · `UNSEAT_MARGIN = 1` · `HYSTERESIS_MS = 15_000` · `HYSTERESIS_TICKS = 5` ·
`ELECTION_COOLDOWN_MS = 30_000` · `DEMOTE_MS = 200` · `STOP_WRITES_MS = 200` · `LEASE_TTL_MS = 3_000` ·
`LEASE_RENEW_MS = 1_000` · `CLAIM_REPUBLISH_MS = 10_000` · `PROXY_STALE_MS = 2_000` ·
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
| Domain | `#[test]` in `sb-domain` | Every row of the §8.7.1 score / reach / weight tables, the ranking tie chain, the hysteresis rule, the §8.7.2 quorum table incl. the pair rule, lease / fence ordering, every §8.7.5 worked example's arithmetic |
| Ports / app | `sb-testkit` doubles (`FakeClusterService` gains a session; new `InMemoryClusterSessionStore`) | View building, the weight never reaching a view (NFR-55 by construction), notice copy keys |
| Store | `sb-adapter-store/tests/cluster_session.rs` | Migration `<NNNN>_cluster_session.sql` (next free number) on the store at the highest migration on `main`, `CURRENT_SCHEMA_VERSION` = that schema + 1, three tables CRUD, export round-trip without the tables and with `format_version` 3 |
| Protocol | `sb-cluster` unit tests | `SessHello` version refusal, `SessMsg` chunk bounds (every frame ≤ 4096), reassembly, `SESSION_MAX_MESSAGE_BYTES` cap, proto 3 vs 4 refusal on `Hello` |
| Session core | loopback 2- and 3-node rigs (`crates/sb-cluster/tests/session_nodes.rs`, new) | Formation, membership convergence ≤ 1 s, quorum loss / restoration, lease grant / renew / expire, the pair rule, snapshot join, proxied reading and routed command, owner loss, two claimants |
| Session core (loops) | in-process `SessionRig` in `sb-testkit` (no socket, `StepClock`, thousands of ticks per second) | 1,000 dual-claim trials (NFR-39/48), the 60-minute soak with 1 % loss and ±10 ms jitter (NFR-53), the 20-run failover loops |
| UI | DOM tests in `ui/src/screens/Cluster.test.ts` and the ride screen's test | The eight notice kinds and their queue order, read-only affordances, the tables per state |
| Browser | `ui/e2e/cluster.spec.ts` + a new session spec | Six-width gate on the cluster screen with session rows; the ride mirror, strip and notice band; the accessibility-tree assertion for NFR-55 |
| Sim shell | `sb-shell-laptop --features sim` test | The shell wires the in-process session double, no socket, no runtime in the graph |

**NFR measurements, named:**

| NFR | Measured by | Where |
|---|---|---|
| NFR-34 (election ≤ 1 s p95, ≤ 3 s max) | Timestamp trigger → role table on every member + fence on the new Main; 20 runs each: kill Main, degrade reach, drop a score step, manual call | 3-node loopback rig |
| NFR-37 (Main lost ≤ 1.5 s, p95 ≤ 2 s) | Cut the Main's link at a random point, 20 runs | 3-node loopback rig |
| NFR-38 (failover to control) | Three role outcomes × 20: controller survived / new lease / ownership transfer; trainer-sim write log with timestamps and fences | 3-node loopback rig, fix 3 pt sim |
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
4. Start a ride on the Main. Within 1 s the other device shows the same interval, elapsed position and
   numbers read-only with `controlled by <device>`. Both power and heart rate show on both devices;
   the laptop's heart rate carries the owner's receipt age (`0.4 s`).
5. `Take over` on the Mirrored device: confirm within 2 s, it becomes Main, the former Main is
   `Mirrored` within 200 ms, the ride continues at the same elapsed position and the `role change`
   notice names the new Main.
6. Change the target on the new controller while the trainer is owned by the other device: the trainer
   follows, and the lease row shows the controller and the owner.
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
  unseat decision, quorum table per N incl. the pair rule, lease / fence ordering, role and presence
  words, the §4.7 constants; unit tests per table row and per §8.7.5 example.
- Acceptance: domain gate 95 % line coverage on the new module; every table row a test; the weight is
  reproducible from the same inputs (NFR-55's domain half).
- Depends on: — · Serves: CLU-04, CLU-05, CLU-06 (rules), CLU-11 (hysteresis), NFR-51/53/55 ·
  Size: 50–70 calls.

**3 · CS-03 — Session contract: ports, migration (next free number), DTO, `cluster_take_over`, fixtures**
- Scope: `sb-ports/src/cluster_session.rs` (types + `ClusterSessionStorePort`), `ClusterSnapshot.session`,
  the five new `ClusterServicePort` methods; `sb-app/src/cluster_session.rs` (view + weight guard);
  `<NNNN>_cluster_session.sql` + `sb-adapter-store/src/cluster_session.rs` (+ `CURRENT_SCHEMA_VERSION` =
  the schema on `main` + 1). **`0037` is taken on `main`** (`0037_ride_discard.sql`, `CURRENT_SCHEMA_VERSION`
  = 37): the card re-checks the next free number on `main` and in open PRs before pushing;
  `full-store-export.md` §9.2 exclusion in the same commit; `sb-ipc` DTO types + `ui/src/ipc.generated.ts`;
  `cluster_take_over` command forwarder + handler list; fixtures; golden JSON.
- Acceptance: `cargo test -p sb-ports -p sb-app -p sb-adapter-store -p sb-ipc`; migration on a store at
  the highest migration on `main`; export round-trip with format 3 and the three tables absent; `check-command-registry.py`
  (8 → 9); `export_ts` reproduces the generated file; the five fixture sets carry `session`.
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
- Scope: the replicated membership table (roles, presence, owner, controller columns), the session fence
  as the committed leader-change index, the N = 2 one-voter rule and learner Mirror, `no quorum` state
  and recovery, heartbeat 500 ms / lost after 3 beats, clean leave reconfiguring N, session_id / ride_id.
- Acceptance: role/owner/controller change visible ≤ 1 s on every member; pair rule: Mirror sleeping
  keeps control, Main lost records without control, third device joining re-enables election; clean
  leave row of §8.7.2; `no quorum` within 200 ms of quorum loss and resumes without a click.
- Depends on: CS-04 · Serves: CLU-03, CLU-06, CLU-11 (heartbeat) · Size: 90–120 calls.

**6 · CS-06 — Per-peripheral lease, fencing and write authority**
- Scope: lease entries in the Raft log (grant, renew every 1 s, TTL 3 s, expire), the fence carried on
  every command, the owner as default controller, refusal of a stale fence, stop within 200 ms on a
  failed renewal, lease table into the snapshot.
- Acceptance: grant → renew → expiry in the log; two claimants → higher fence wins, loser reader ≤
  200 ms; owner rejects a stale fence; a renewal that cannot reach quorum is a failed renewal.
- Depends on: CS-05 · Serves: CLU-07, CLU-06 (lease), NFR-48 · Size: 80–110 calls.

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
- Scope: `session/state.rs` — the loro document (plan, settings, athlete values, session state as
  Main-sequenced keys; inventory rows, scores and the 1 Hz metric series as owner-published keys; the
  event list), the proposal message path for a Mirrored edit, the 1 Hz tick, snapshot export/import over
  `SessMsg{kind:sync}` chunks, the join handshake (`joining` → atomic apply → increments from the
  snapshot sequence), the 120 s metric window, `ride_id` at Start.
- Acceptance: a Mirrored edit never shows locally before the Main's order; concurrent edits converge;
  the tie resolves on the Main's sequence; a joiner is live within 2 s p95 (NFR-42) and never renders a
  partial session; a truncated snapshot is discarded and re-requested.
- Depends on: CS-05 · Serves: CLU-08, CLU-09, NFR-42 · Size: 110–140 calls — **the largest card**; if
  the stop-point review wants it smaller, split at the doc/proposal boundary (CLU-08 | CLU-09).

**10 · CS-10 — Mirrored actions, shadow log, `Take over`, finalise once**
- Scope: start / pause / resume / `Next` / target change / finish proposed to the Main and applied in
  its order, mirrored ≤ 1 s; the shadow log (the ride rows written from the replicated stream under the
  one ride id); `Take over` (quorum-granted handover, new session fence, former Main read-only ≤ 2 s);
  finalise once from the Main's log; the shadow-log disagreement record (§7 point 8).
- Acceptance: actions mirror ≤ 1 s with the same numbers; `Take over` completes ≤ 2 s and the ride
  continues; finalisation happens once; a disagreement is recorded and never merged.
- Depends on: CS-06, CS-09 · Serves: CLU-10, PLT-03 · Size: 80–110 calls.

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
  line; `LEASES` rows with three bars, score, owner, controller + capability word, fence, TTL state,
  `lost` + `re-claim`; **the read-only `KNOWN` section (Q66 = b)** — the remembered device list with
  names, roles, priority, no control and no score), the 56 px notice band, eight kinds), the role word
  and the empty state; strings; DOM tests per state.
- Acceptance: DOM tests per DTO state (pre-ride, running, mirrored, no quorum, no eligible Main,
  record-only, failover, conflict); six widths; no device rating; the band holds one notice; the `KNOWN`
  section renders read-only with no control and no score.
- Depends on: CS-03 · Serves: CLU-19 (before Start), CLU-03 (visible table), CLU-12 (screen) ·
  Size: 70–100 calls.

**13 · CS-13 — Ride surfaces: role slot, read-only mirror, `Take over`, notices, chips**
- Scope: the topbar role/state slot (`Main`, `Mirrored · Pixel 8 controls`, `Main · no write`,
  `Record only`), the read-only workout layout with `controlled by <device>` and disabled affordances,
  the `Take over` row + confirmation dialog, the cluster notices in the reserved rail queued behind an
  open ERG notice, the bottom-bar chips with score and the capability word, `via <device>`; strings;
  DOM tests.
- Acceptance: NFR-27 / NFR-50 (0 px shift on the value row and chart plot area across the five
  states); a cluster notice queues behind an ERG notice; every control affordance disabled with the
  reason on a Mirrored device; `Take over` wired to `cluster_take_over`.
- Depends on: CS-03 · Serves: CLU-10 (UI), CLU-12, CLU-19 (during the ride), NFR-27, NFR-50 ·
  Size: 80–110 calls.

**14 · CS-14 — Browser proof: six-width gate, NFR-50 boxes, NFR-55 accessibility tree**
- Scope: `ui/e2e/cluster.spec.ts` extended (session rows, six widths) + a new session spec (ride mirror,
  strip, notice band, `Take over` confirmation); the accessibility-tree assertion for NFR-55; the box
  measurements at 100 % and 200 % text.
- Acceptance: Playwright green over the fixture sets; NFR-50 boxes measured and recorded; the tree
  contains no rating, rank or weight.
- Depends on: CS-12, CS-13 · Serves: NFR-50, NFR-55, CLU-19 · Size: 50–70 calls.

> **STOP POINT — operator review of the first runnable slice (after order 14).**
> Merged: the session core (transport, membership, quorum, lease, score, inventory, state, snapshot,
> mirrored actions, proxied use) and both surfaces. Runnable on laptop + phone: the operator's scenario
> (trainer on the laptop, strap on the phone, both shown and usable on both) works; the failover,
> owner-loss and conflict paths are still open. The operator walks checklist steps 1–6 and can cut or
> re-order the rest. **Q67 = a (2026-12-29):** this stop point is the release gate — v0.1.28 ships orders
> 1–14; failover, owner-loss/claim and the NFR trial loops land in v0.1.29.

### Phase 4 — resilience (order 15–16)

**15 · CS-15 — Continuous leadership: failover, hysteresis, cooldown, `no eligible Main`, quorum loss**
- Scope: every election trigger (reach degrade, owned score step, broken controller link, challenger
  margin after the cooldown, manual call), the 15 s / 5-computation hysteresis, the 30 s cooldown and
  campaign bar, demotion ≤ 200 ms, the new session fence, same plan / elapsed / ride id, the notices
  (role change, quorum loss, restoration, `No eligible Main`), quorum loss stopping writes and resuming
  without a click, the failover of the shadow log.
- Acceptance: NFR-34, NFR-37, NFR-38, NFR-53; every §8.7.5 row: weight handover, Wi-Fi degrade, Main
  crash mid-interval, two simultaneous calls, every member marginal, restored.
- Depends on: CS-05, CS-07, CS-09, CS-10 · Serves: CLU-11, CLU-05 (tail), CLU-06 (tail), CLU-12 ·
  Size: 90–120 calls.

**16 · CS-16 — Owner leaves, re-claim, `lost`, two claimants, and the NFR-39/48 trial loops**
- Scope: owner leave (clean, crash, link loss) → peripherals leave, re-claim and re-publish within 10 s,
  lease re-grant; `lost` row, stale metrics, notice, recording continues; two claimants: control
  permission arbiter, both stop ≤ 200 ms, higher fence wins, loser reader, connection-log row; the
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
- Depends on: CS-14, CS-16, CS-17 · Serves: the release · Size: 40–60 calls.

---

## 7. Risks, plan-cuts and deviations

Each deviation names the requirement text it departs from; the requirement stays authority.

| # | Risk / deviation | Reason | Requirement text |
|---|---|---|---|
| 1 | **openraft is async**; the `sb-cluster` async ban is lifted (Q63) | PLT-20 §13.1 names openraft as the Rust Raft; no maintained synchronous Raft exists; ADR-0005 §2 lets an adapter own an executor privately | PLT-20, §13.1; ADR-0005 |
| 2 | **Session state is in memory**; only `cluster_session_meta/_members/_leases` persist | A session is live; durability is the ride log (PLT-17). A session does not survive the restart of its last member | CLU-09, CLU-11 |
| 3 | **Leader preference is an application predicate** (preferred candidate campaigns, fallback ladder, 30 s bar) | CLU-04/CLU-11 require weight-driven leadership; openraft's election is term-based | CLU-11: "The election and its heartbeat are the maintained Raft implementation's … not a custom leader-election protocol" — the protocol is openraft's; the ranking only decides who campaigns |
| 4 | **Two paths for data**: live reading messages (CLU-16) and the 1 Hz replicated metric tick (CLU-08) | CLU-16's stale/latency budget (NFR-46: HR ≤ 600 ms p95) cannot be met by a 1 Hz tick; CLU-08 fixes the recorded state at 1 Hz | CLU-08, CLU-16 |
| 5 | **Ride provenance is a connection-log row**, not a new ride table | ADR-0004 makes ride tables insert-only, `ride_connection_log.fields` is already the free-form record of the ride (DEV-10), and a new table would force a backup format bump | CLU-16: "the ride records which device each stream was proxied through" — it is recorded, as a log row |
| 6 | **CLU-13's 10-foot rendering is v0.6 (TV-03/TV-05)**; the slice delivers the roster entry, quorum weight, no-lease rule | Scope boundary stated in §2; CAP-09 is v0.6 and TV-05 is its face of CLU-13 | CLU-13 — requirement unchanged |
| 7 | **No Mirrored `Pause` and no manual `Make this device Main`** | CLU-10 as written; Q18 and Q16 are open | CLU-10 ("read-only"), PLT-03 (handover only) — both revert if Q18 = b or Q16 = a |
| 8 | **Shadow-log disagreement**: no merge; one `ride_connection_log` `notice` row `event=shadow_log_conflict` and the existing History detail is the review surface; no dedicated review screen | CLU-10 forbids a merge and DATA-02 has nothing to merge; a review screen is not a requirement row | CLU-10: "a shadow log that disagrees is a conflict for review, not a merge" — recorded and reviewable, without a new screen |
| 9 | **`remembered_devices` stays device-local in the store; the remembered device list is shown on every member only as the read-only `KNOWN` section** (Q66 = b) | Q66 = b (2026-12-29): `remembered_devices` stays device-local in the store replication (sync-plan cut 4; the cluster-link decisions keep it local); the list is published as a read-only `KNOWN` section of the session state — names, roles, priority; no control, no score. CLU-15's inventory is unchanged (live-linked peripherals only) | CLU-15: "only while some member physically holds it" — `KNOWN` is additive, not inventory |
| 10 | **NFR-34/37/38/42/46/47 timings are proven on the loopback rig**, not on real radios | no radios and no network in CI; the requirement's own acceptance column names rigs, and the 3-device checklist covers the real pass | §6 NFR acceptance columns |
| 11 | **`Cargo.lock` gains crates**: openraft brings `openraft-macros`, `openraft-rt`, `quorum-set`, `backoff-series`, `peel-off`, `display-more`, `derive_more`, `base2histogram`, `maplit`, `itertools`, `futures-util`, `rand 0.10` (its `serde` and `clap` deps stay off); ours are `openraft-rt-tokio` and `tokio` (tokio is already in the lockfile); loro brings `loro-common`, `loro-internal`, `loro-kv-store`, `delta`, `xxhash-rust`, `ctor`, `rustc-hash`, `tracing` | §13 candidates are mandatory; all MIT / Apache-2.0 / MIT-OR-Apache-2.0 per §13; `check-licences.py` must print each | PLT-20, NFR-60 |
| 12 | **`CLUSTER_PROTOCOL_VERSION` 3 → 4**: a v0.1.27 device is refused with `protocol version` | PLT-13 requires the refusal; the session frames cannot be optional on a version that has none | PLT-13 |
| 13 | **Migration number not fixed here**: `0037` is taken on `main` (`0037_ride_discard.sql`); the CS-03 card re-checks the next free number on `main` and in open PRs before pushing | the base `240c437` ended at 0036; `0037_ride_discard.sql` merged after this plan was written | — (mechanical) |
| 14 | **Q58 resolved — Q58 = a (2026-12-29)**: store replication stays the CLU-21 delta exchange with HLC/LWW; no CRDT library for the store — `loro` (Q62 = a) is session-only | the cluster-link decisions of 2026-12-29 answer Q58 = a; the session slice is CRDT-carried either way | PLT-20, §13.2 |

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
