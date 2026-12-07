# StatsBiker release roadmap

Derived from [`requirements.md`](requirements.md) and persisted in OpenProject project
`statsbiker` (id 135). Four releases, 141 features, each feature in exactly one
version. Work package 310 (`[CAP-01] TEST — import smoke test`) is a test fixture and
is in no release. CAP-05 (Analysis) is closed: its nine analysis features were deleted
on 2026-12-07 and the three data and configuration rules that survived moved to
CAP-02, CAP-04 and CAP-07.

## Basis

Every feature counted once, grouped by capability and by priority, with the release it
lands in. 141 features: 98 High, 33 Normal, 10 Low.

| Capability | Features | High | Normal | Low | v0.1 | v0.2 | v0.3 | v1.0 |
|---|---|---|---|---|---|---|---|---|
| CAP-01 | 17 | 12 | 2 | 3 | 13 | 0 | 0 | 4 |
| CAP-02 | 16 | 13 | 1 | 2 | 13 | 0 | 0 | 3 |
| CAP-03 | 29 | 25 | 2 | 2 | 26 | 0 | 0 | 3 |
| CAP-04 | 15 | 12 | 3 | 0 | 7 | 7 | 1 | 0 |
| CAP-05 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| CAP-06 | 16 | 11 | 4 | 1 | 0 | 0 | 15 | 1 |
| CAP-07 | 25 | 22 | 2 | 1 | 6 | 2 | 10 | 7 |
| CAP-08 | 23 | 3 | 19 | 1 | 0 | 0 | 0 | 23 |
| **Total** | **141** | **98** | **33** | **10** | **65** | **9** | **26** | **41** |

The three withdrawn features (DEV-09, LIVE-08, LIVE-09) keep their IDs and are counted
in CAP-01 and CAP-02; they carry no work and sit in v1.0 so that no shipped release
claims them.

## How the assignment was made

- A feature belongs to the earliest release whose capabilities it depends on. The
  dependency is the one stated in its requirement, not the capability it is filed under:
  `DATA-03` needs the store `DATA-01` builds, `SYNC-07` needs a destination that exists,
  `PLT-16` needs a summary to quit from.
- `High` pulls a feature one release earlier than that baseline, but only when the
  capabilities it needs are already in the earlier release. Where a dependency is
  missing, the pull is refused and the baseline stands.
- `Low` pushes a feature one release later. Low features already at v1.0 cannot move
  further and stay there.
- Nothing that only makes sense with the cluster goes before v1.0. This overrides the
  High rule for CLU-20…CLU-22.

### Deviations from the rule

1. **WKT-23** (post-ride summary, High) is in **v0.1**, not v0.2. WKT-22 ends a workout by
   opening the summary and CAP-03 AC8 requires the summary's content; a ride that is
   saved but cannot be looked at does not satisfy "keep the ride". v0.2 supplies the
   summary's detail views instead — the whole-ride graph (DATA-04), the ride detail
   layout (PLT-04) and the lossless export (DATA-05).
2. **DATA-10** (backup and restore, High) is in **v0.3**, not v0.1 or v0.2. A backup of a
   schema that still changes is not a backup; it ships with the migration work (PLT-09)
   that gives it a schema to trust.
3. **PLT-03, PLT-06, PLT-07, PLT-08, PLT-20** (data parity and trainer lease, replica,
   pairing, trust, established Raft/CRDT/mDNS implementations — all High) are in **v1.0**.
   Each is meaningful only with a second device or a cluster, and the cluster rule holds
   them back.
4. **DEV-13** (one peripheral over several transports, High) is in **v1.0**. It needs the
   second transport that only arrives with the ANT+ adapter (DEV-03); there is nothing to
   choose between on a BLE-only client.
5. **PLT-15, PLT-24** (three-tap start, pre-ride check edited in place, both High) are in
   **v0.3** rather than v0.1: the ride loop does not depend on the tap budget, the beta's
   first-run path does.
6. **SYNC-14** (Low, Garmin workout push) moves from v0.3 to **v1.0** by the Low rule.
7. **LIVE-07, WKT-25, PLT-10** (layout metric choice, restore starter workouts, local
   diagnostics — all Normal) sit later than their capability's first release. Normal does
   not move a feature, so each follows the release whose theme needs it: PLT-10 with the
   beta's operator tools, the other two with v1.0 polish.
8. **PLT-02** names the Linux client first and Windows second; it is versioned in v0.1 with
   the Linux target, and the Windows target is built with the beta install work in v0.3.
   Neither milestone claims more than its AC tests: M1 requires the Linux client, M3 the
   Android build beside it.

## v0.1 — Ride

OpenProject version **138**, 2027-01-31 → 2027-05-31. **65 features.**

**Theme.** The smallest release in which a rider can train and keep the ride: one client
(the Linux laptop build), one trainer over BLE, ERG and SIM, a workout chosen from the
folder library and executed, a live screen and live graph, and a ride written to the local
store as it arrives, finalised once at the end. No network, no account, no second device.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-01 | DEV-01, DEV-02, DEV-04…DEV-08, DEV-10, DEV-11, ERG-01…ERG-04 | 13 of 17 |
| CAP-02 | LIVE-01…LIVE-06, LIVE-10, LIVE-11, NTC-01…NTC-04, ANA-11 | 13 of 16 |
| CAP-03 | WKT-01…WKT-13, WKT-16…WKT-24, WKT-26…WKT-28, ACT-02 | 26 of 29 |
| CAP-04 | DATA-01, DATA-02, DATA-06, DATA-11…DATA-14 | 7 of 15 |
| CAP-07 | PLT-02, PLT-14, PLT-16…PLT-19 | 6 of 25 |
| **Total** | | **65** |

**Ships when these hold.**

- **CAP-01 AC1–AC8** — FTMS trainer and independent sensors with read-only labelling;
  per-metric source priority switching within 2 s; three gaps recorded for three dropped
  messages with no interpolation; reconnect at 1, 2, 4, 8 s then the 15 s cap with the
  target re-applied and one ride kept; six setpoint writes per target with the two
  detection rules and no notice for a repaired retry; ERG↔SIM in both directions with no
  sample dropped; automatic notice resolution within 2 s; connection log in JSON and text.
- **CAP-02 AC1–AC9** — gauge with the shared tolerance band and four rows of numbers; two
  y-axes with plan and actual on the watt axis; zone-coloured plan fill; cadence as a
  number; stale indicator within 2 s per source; time-proportional zone bar; one-action
  interval split; the notice model with the app dialog; warm-up tone only.
- **CAP-03 AC1–AC8** — folder library, generated previews, starter sessions grouped by the
  four time slots; whole-block repeat and 5-minute duration adjustment with checksum
  equality between preview and execution; ERG execution within 1 s of a boundary with
  pause, skip and step-back recorded; FTP persisted and applied from the next boundary;
  planned-today list; free ride; workout end, summary and interval signals.
- **CAP-04 AC1, AC2, AC6, AC8, AC9** — at most 1 s lost on power cut with the ride
  recovered and no second ride; one immutable summary per ride; raw samples separate from
  derived metrics and the native log canonical; the ride's own FTP, scale, zone model and
  max HR stored inside it; full-resolution stream so an external service can compute NP,
  IF and TSS.
- **ANA-11 (CAP-02)** — Z1–Z7 with one fixed colour each, legible by number and name,
  Sweet Spot as an `of which` line.
- **CAP-07 AC4 (PLT-17 clause), AC7 (PLT-14 clause)** — values, settings, templates and
  rides readable and writable with no other device present and surviving restart; both
  clients built against the published style guide with action emphasis as a theme token.

**Not in v0.1.**

- History list, ride detail view, FIT/TCX/CSV export, duplicate merge, ride revisions,
  retention — DATA-03…DATA-05, DATA-07…DATA-09 (v0.2).
- Analysis — not in the product: CAP-05 is closed (2026-12-07) and analysis runs in
  Intervals.icu. ANA-10 (CAP-04) and ANA-12 (CAP-07) are v0.2 data and athlete rules;
  ANA-11 is the v0.1 zone model above.
- The second layout and its per-client override — PLT-04 (v0.2).
- Intervals.icu upload, queue, conflicts, credentials, athlete-value sync, the four
  switches — CAP-06 (v0.3).
- Backup and restore — DATA-10 (v0.3).
- Installable Android and Windows builds, the offline-ride claim, schema migrations, the
  setup screen, background recording, capability detection, the no-telemetry claim, local
  diagnostics, three-tap start, pre-ride editing — PLT-01, PLT-05, PLT-09…PLT-12, PLT-15,
  PLT-21, PLT-22, PLT-24 (v0.3).
- Pairing, replication between devices, client parity and the trainer lease — PLT-03,
  PLT-06…PLT-08 (v1.0).
- The whole local cluster — CAP-08 (v1.0).

## v0.2 — History & Export

OpenProject version **139**, 2027-05-31 → 2027-09-30. **9 features.**

**Theme.** Everything the stored ride can be asked after it ends: a history list with
filters that stay put, the whole-ride graph, lossless export, and the stored-snapshot rule
that keeps a finalised ride as it was ridden. The computations read each ride's own FTP
snapshot, so changing today's FTP never rewrites yesterday. Analysis is not in this
release: CAP-05 is closed and analysis runs in Intervals.icu.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-04 | DATA-03…DATA-05, DATA-07…DATA-09, ANA-10 | 7 of 15 |
| CAP-07 | PLT-04, ANA-12 | 2 of 25 |
| **Total** | | **9** |

**Ships when these hold.**

- **CAP-04 AC3** — 200 rides listed with date, duration, work and sync state; filtering by
  date range and template without losing the filter; no visible stall on sort; the phone
  lists the same history, one tap to that ride's summary.
- **CAP-04 AC4** — whole-ride power and HR with min/max decimation, axis values, hover
  cursor, devices and sync state in one line, no gap list.
- **CAP-04 AC5** — FIT, TCX and CSV with every sample unsampled; FIT carries
  `threshold_power` and gaps as events; a validator round trip matches count, start,
  duration and average power within 0.1 %; a source failover is an event naming both.
- **CAP-04 AC7 (DATA-12 clause)** — every stored record serialisable into a documented
  format. The restore half (DATA-10) is v0.3.
- **ANA-10 (CAP-04)** — every zone figure in a finalised ride is computed from the FTP
  snapshot stored in that ride, so changing today's FTP leaves it unchanged.
- **ANA-12 (CAP-07)** — max HR is configured in settings and a ride records the value its
  HR zones used.
- **CAP-07 AC7 (PLT-04 clause)** — workout mode and the ride-detail layout over the same
  data with the override remembered per client.

**Not in v0.2.**

- **Analysis — not in it.** CAP-05 is closed (2026-12-07): power curves, time in zone,
  CTL/ATL/TSB, ride comparison, best efforts and chart export are not built; analysis
  runs in Intervals.icu.
- Backup and restore — DATA-10 (v0.3).
- Intervals.icu, credentials, queue, switches — CAP-06 (v0.3).
- Installable builds, migrations, setup screen, background recording — PLT-01, PLT-05,
  PLT-09, PLT-12, PLT-21, PLT-22 (v0.3).
- Cluster, pairing, replication — CAP-08, PLT-03, PLT-06…PLT-08 (v1.0).

## v0.3 — Connect

OpenProject version **140**, 2027-09-30 → 2028-01-31. **26 features.**

**Theme.** The ride leaves the machine without losing its identity, and the product becomes
installable and survivable: Intervals.icu upload with a persistent queue and an explicit
conflict policy, credentials encrypted at rest, opt-in athlete-value sync, plus the
platform work a beta needs — Android and Windows builds, riding offline, schema migration
with a backup, the permission setup screen, recording with the screen off.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-04 | DATA-10 | 1 of 15 |
| CAP-06 | SYNC-01…SYNC-13, SYNC-15, SYNC-16 | 15 of 16 |
| CAP-07 | PLT-01, PLT-05, PLT-09…PLT-12, PLT-15, PLT-21, PLT-22, PLT-24 | 10 of 25 |
| **Total** | | **26** |

**Ships when these hold.**

- **CAP-06 AC1–AC9** — upload under a stable `external_id` within 60 s; a queued offline
  ride uploads with its original timestamp across restarts; idempotent retries and
  suppressed duplicates; conflicts that never overwrite silently; the 1 m/5 m/30 m/2 h/6 h
  backoff with 429 and `Retry-After` honoured; one sync state per ride and destination with
  an audit log and a repeatable repair; credentials encrypted and absent from logs; four
  independent switches, all off at first run, each enforced in the path it names; a remote
  FTP that arrives only as a proposal.
- **CAP-07 AC1** — Android release build captures and controls, Linux client runs the graph
  and ride-detail layouts, and the phone path from cold start to controlling the trainer is at
  most three taps.
- **CAP-07 AC2** — a ride starts, records and finishes with the network disconnected and
  only sync is affected.
- **CAP-07 AC3** — a fresh install sends no telemetry and makes no third-party call.
- **CAP-07 AC5** — recording continues with the screen locked, the app backgrounded and the
  display off; a process kill reopens into the same ride with the gap marked.
- **CAP-07 AC8** — the setup screen explains each permission before the OS dialog, explains
  a denial, allows fewer permissions while naming what is disabled, and collects FTP and
  max HR with defaults visible.
- **CAP-07 AC9 (PLT-09 clause)** — a schema upgrade takes a backup first, migrates forward
  automatically and has a documented rollback. The incompatible-peer clause is v1.0.
- **CAP-04 AC7 (DATA-10 clause)** — a backup restores into a fresh instance with identical
  ride IDs and summaries; a newer-schema backup is refused.

**Not in v0.3.**

- Garmin workout push — SYNC-14 (v1.0).
- Data parity between clients, the trainer lease, the replica, pairing and trust, the
  established-implementation audit — PLT-03, PLT-06…PLT-08, PLT-20 (v1.0).
- Client parity of a peer speaking an incompatible protocol version — PLT-13 (v1.0).
- The whole local cluster — CAP-08 (v1.0).
- ANT+, vendor trainer services, multi-transport identity — DEV-03, DEV-12, DEV-13 (v1.0).
- ZWO/ERG/MRC import, the in-app editor, restore-starter-workouts — WKT-14, WKT-15, WKT-25
  (v1.0).
- iOS: not a target (no macOS host). Google TV: PLT-23 (v1.0). A ride spanning two networks:
  CLU-14, `could`, needs a relay.

## v1.0 — Together

OpenProject version **141**, 2028-01-31 → 2028-05-31. **41 features.**

**Theme.** Two or more of the operator's devices working one session on the local WLAN, and
the platform work that only a second device can justify: a complete replica on every device,
replication between paired devices, mDNS discovery, an elected session authority, quorum,
one controller per peripheral through a fenced lease, and a mirrored session that survives
the Main being killed mid-interval. Plus the remaining polish.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-01 | DEV-03, DEV-09, DEV-12, DEV-13 | 4 of 17 |
| CAP-02 | LIVE-07…LIVE-09 | 3 of 16 |
| CAP-03 | WKT-14, WKT-15, WKT-25 | 3 of 29 |
| CAP-06 | SYNC-14 | 1 of 16 |
| CAP-07 | PLT-03, PLT-06…PLT-08, PLT-13, PLT-20, PLT-23 | 7 of 25 |
| CAP-08 | CLU-01…CLU-23 | 23 of 23 |
| **Total** | | **41** |

**Ships when these hold.**

- **CAP-08 AC1–AC9** — a peer appears and disappears within 3 s with its peripherals and
  link scores; admission only by the rolling six-digit code, revocation within 2 s leaving
  the local copy intact; the membership table keeps role, owner and controller separate and
  converges within 1 s; quorum at 2 and 3+ devices with writes stopped within 200 ms on
  loss and control resumed without a click; a killed Main is replaced mid-interval under the
  same ride ID and plan position; a late joiner gets one atomic snapshot; session actions
  mirror within 1 s with a `Take over` handover in 2 s; settings, values and metrics
  replicate with the Main's ordering and a last-writer-wins convergence that states what it
  replaced; an owner that leaves releases its peripherals for reuse within 10 s.
- **CLU-20, CLU-21, CLU-22 (the three replication `must`s)** — a complete replica on every
  device with no master, offline changes converging without a conflict dialogue, deletions
  as tombstones, and replication only between paired devices.
- **CAP-07 AC6** — both clients show the same ride ID, samples, intervals, summary and sync
  state, and exactly one holds the trainer lease with a 2 s handover.
- **CAP-07 AC9 (PLT-13 clause)** — a peer with an incompatible data or protocol version is
  refused with a clear message while the local store stays usable.
- **CAP-01 AC9** — one peripheral reachable over BLE and ANT+ is one entry the operator
  assigns per device.

**Not in v1.0.**

Nothing in the 141 features is left unassigned. DEV-09, LIVE-08 and LIVE-09 are withdrawn
and carry no work. CLU-14 (one session across networks) is `could` and cannot be built
without a relay, which the product does not have.

## Milestones

Checkpoints, not releases. Each closes only when the acceptance criteria it names hold; the
release it belongs to may continue afterwards.

| ID | Milestone | Release | Due | Parent | Features gated | Gating criteria |
|---|---|---|---|---|---|---|
| 461 | M1 — Ride a workout end to end | v0.1 | 2027-05-31 | CAP-03 (304) | 65 | CAP-01 AC1–AC8; CAP-02 AC1–AC9; CAP-03 AC1–AC8; CAP-04 AC1, AC2, AC6, AC8, AC9; ANA-11; CAP-07 AC4 (PLT-17), AC7 (PLT-14) |
| 462 | M2 — Ride history and export usable | v0.2 | 2027-09-30 | CAP-04 (305) | 9 | CAP-04 AC3, AC4, AC5, AC7 (DATA-12); ANA-10; ANA-12; CAP-07 AC7 (PLT-04) |
| 463 | M3 — Sync and beta ready | v0.3 | 2028-01-31 | CAP-06 (307) | 26 | CAP-06 AC1–AC9; CAP-07 AC1, AC2, AC3, AC5, AC8, AC9 (PLT-09); CAP-04 AC7 (DATA-10) |

v1.0 carries no milestone: it is the cluster, and its acceptance criteria are CAP-08 AC1–AC9
plus the replication requirements, tested on two devices and, for the quorum cases, a third.
