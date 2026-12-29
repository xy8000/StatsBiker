# StatsBiker release roadmap

Derived from [`requirements.md`](requirements.md) and persisted in OpenProject project
`statsbiker` (id 135). **Six releases and 154 feature rows — 150 in a release, four in
`Backlog`** — each feature in exactly one version.

The product is numbered **0.x**: every release is the next minor, and **there is no 1.0** — no
major version, no horizon marker, no release that "marks completeness". Release order follows
the dependency, not the calendar: ride, history, trainer breadth, connectivity, cluster, TV.

CAP-05 (Analysis) is closed: its nine analysis features were deleted on 2026-12-07 and the three
data and configuration rules that survived moved to CAP-02, CAP-04 and CAP-07. WKT-14
(ZWO/ERG/MRC import) and WKT-15 (the in-app editor) were removed on the same date with their
stories: workouts are the shipped defaults or come from Intervals.icu and Garmin.

## Basis

Every feature counted once, grouped by capability and by priority, with the release it lands in —
re-derived from one listing of project 135 (`filters=[{"status":{"operator":"*","values":[""]}}]`,
410 rows) read **2026-12-29T19:24:42+01:00**.
**154 rows: 98 High (`must`), 40 Normal (`should`) and 16 Low — the 5 `could` rows and the 11
withdrawn ones.** A withdrawn row is counted where it was withdrawn, as a tombstone, never as work;
the four rows the tracker defers to `Backlog` (145) are counted in that column and in no release.
The 154 are the tracker's 154 implementation feature rows: 153 carry a requirement id and one is the
umbrella **#843 `[CAP-07] Design system maintenance`** (High, v0.1), counted in CAP-07 so the table
matches the listing. Three requirement rows are not cut in the tracker yet — `DEV-14`, `DATA-15`
and `PLT-25` — and the ten `DSN-xx` design features are excluded here as everywhere in this table.

| Capability | Features | High | Normal | Low | v0.1 | v0.2 | v0.3 | v0.4 | v0.5 | v0.6 | `Backlog` |
|---|---|---|---|---|---|---|---|---|---|---|---|
| CAP-01 | 17 | 11 | 2 | 4 | 9 | 0 | 5 | 0 | 0 | 0 | 3 |
| CAP-02 | 17 | 13 | 0 | 4 | 14 | 0 | 3 | 0 | 0 | 0 | 0 |
| CAP-03 | 28 | 25 | 2 | 1 | 27 | 0 | 0 | 1 | 0 | 0 | 0 |
| CAP-04 | 15 | 12 | 2 | 1 | 7 | 7 | 0 | 1 | 0 | 0 | 0 |
| CAP-06 | 18 | 12 | 4 | 2 | 0 | 0 | 0 | 18 | 0 | 0 | 0 |
| CAP-07 | 25 | 22 | 1 | 2 | 6 | 2 | 4 | 7 | 6 | 0 | 0 |
| CAP-08 | 23 | 3 | 19 | 1 | 0 | 0 | 0 | 0 | 23 | 0 | 0 |
| CAP-09 | 11 | 0 | 10 | 1 | 0 | 0 | 0 | 0 | 0 | 10 | 1 |
| **Total** | **154** | **98** | **40** | **16** | **63** | **9** | **12** | **27** | **29** | **10** | **4** |

The eleven withdrawn features keep their IDs and carry no work, each in the release it was withdrawn
from: DEV-09 (calibration), LIVE-08 (deviation alarm), LIVE-09 and LIVE-07 (metric picker) in v0.3,
SYNC-14 (Garmin workout push) and PLT-24 (editable pre-ride fields) in v0.4, CLU-14 (session across
networks) in v0.5, DATA-08 (ride editing) and PLT-04 (the second layout) in v0.2, WKT-28 (duration
control) and LIVE-05 (manual split, withdrawn 2026-12-14: an athlete can never split a block) in
v0.1. No release claims their story points; LIVE-05's two stories (#595, #611, 3 points each) were
rejected with the feature on 2026-12-14 and are in no total. Story points are in `storyPoints` on
the stories: **218 stories, 901 points** — 215 stories and 886 points in the six releases, 3
stories and 15 points in `Backlog`; 13 further stories are `Rejected` and sit in no total.

## How the assignment was made

- A feature belongs to the earliest release whose capabilities it depends on. The dependency is
  the one stated in its requirement, not the capability it is filed under: `DATA-03` needs the
  store `DATA-01` builds, `SYNC-07` needs a destination that exists, `PLT-16` needs a summary to
  quit from.
- `High` pulls a feature one release earlier than that baseline, but only when the capabilities
  it needs are already in the earlier release. Where a dependency is missing, the pull is
  refused and the baseline stands.
- `Low` pushes a feature one release later. Low features in the last release cannot move further
  and stay there.
- Nothing that only makes sense with the cluster goes before the cluster release. This overrides
  the High rule for CLU-20…CLU-22.

### Deviations from the rule

1. **WKT-23** (post-ride summary, High) is in **v0.1**, not v0.2. WKT-22 ends a workout by opening
   the summary and CAP-03 AC8 requires the summary's content; a ride that is saved but cannot be
   looked at does not satisfy "keep the ride". v0.2 supplies the summary's detail views instead —
   the whole-ride graph (DATA-04) and the lossless export (DATA-05).
2. **DATA-10** (backup and restore, High) is in **v0.4**, not v0.1 or v0.2. A backup of a schema
   that still changes is not a backup; it ships with the migration work (PLT-09) that gives it a
   schema to trust.
3. **PLT-03, PLT-06, PLT-07, PLT-08, PLT-13, PLT-20** (data parity and trainer lease, replica,
   pairing, trust, incompatible peer, established Raft/CRDT/mDNS implementations) are in **v0.5**.
   Each is meaningful only with a second device or a cluster, and the cluster rule holds them
   back.
4. **DEV-13** (one peripheral over several transports, High) is in **v0.3**. It needs the second
   transport that only arrives with the ANT+ adapter (DEV-03); there is nothing to choose between
   on a BLE-only client.
5. **PLT-15** (three-tap start, High) is in **v0.4** rather than v0.1: the ride loop does not
   depend on the tap budget, the beta's first-run path does. **PLT-24** (editable pre-ride fields)
   also stayed in v0.4, as a withdrawn row — no work, no points.
6. **SYNC-17** is in **v0.4 Connect** as an **import** (`could`): structured workouts come in from
   Garmin and Intervals.icu. The push direction was withdrawn on 2026-12-07 and its row followed on
   2026-12-12 (SYNC-14) — there is no workout editor and no ZWO/ERG/MRC import, so the library is fed
   by the shipped defaults and by these two services.
7. **LIVE-07** (metric and layout picker, Normal) sat in **v0.3** with the trainer breadth until it
   was withdrawn on 2026-12-12: it was the layout half of "every trainer and every layout", not a
   later release's work. **WKT-25** (restore starter workouts) is in **v0.4** with the library work,
   **PLT-10** (local diagnostics) and **PLT-25** (the Error reports screen, 2026-12-26) with the
   beta's operator tools.
8. **PLT-02** names the Linux client first and Windows second; it is versioned in v0.1 with the
   Linux target, and the Windows target is built with the beta install work in v0.4. Neither
   milestone claims more than its AC tests: M1 requires the Linux client, M3 the Android build
   beside it.
9. **TV-10** (the Google TV build, formerly PLT-23) left **v0.6** for `Backlog` on 2026-12-12: the
   TV is a display-only member of a cluster session and has nothing to render until the cluster
   runs; the nine client behaviours stay in v0.6 and only the store build waits. It moved to
   **CAP-09** on 2026-12-07, because the build belongs to the TV client rather than to
   platform and operations.
10. **DEV-09, LIVE-08, LIVE-09** are withdrawn and sit in **v0.3** as tombstones — no work, no
    points, and no release claims them.

## Design gates

Ten design features (`DSN-01`…`DSN-10`, listed in `requirements.md` §4) were added on 2026-12-07
because the Penpot audit found surfaces with no drawn design. They are not implementation work:
each is the design deliverable for a surface, with one story of its own and a `blocks` relation to
every implementation feature it gates.

**No implementation story starts on a surface whose design feature is not approved.** The operator
approves each design; the design feature moves from `New` to `Specified` only on that sign-off.
Until then every implementation feature named in its `blocks` relations stays unscheduled. The
relation is the machine-checkable form of the gate: a work package that is blocked by an unapproved
design feature cannot be picked up without the block being visible on the board.

Most gated surfaces sit on the first two releases, so eight of the ten design features are
versioned in v0.1 or v0.2 — DSN-01, DSN-02, DSN-03, DSN-04, DSN-05, DSN-08 and DSN-09 in v0.1,
DSN-06 in v0.2 — with DSN-07 in v0.4 and DSN-10 in v0.5. Where a surface spans releases (pairing
into v0.3, live states and diagnostics into v0.4, the summary detail into v0.2, settings into v0.2
and v0.4) the design is versioned in the earlier release and its description says so. This does not
move the implementation features: each stays in its own release.

The release tables below count implementation features only. The ten design features are
additional, and their story points are design points, not delivery points.

## v0.1 — Ride

OpenProject version **138**, 2027-01-31 → 2027-05-31. **63 features, 106 stories, 369 points.**

**Theme.** The smallest release in which a rider can train and keep the ride: one client (the
Linux laptop build), one trainer over BLE, ERG and SIM, a workout chosen from the folder library
and executed, a live screen and live graph, and a ride written to the local store as it arrives,
finalised once at the end. No network, no account, no second device.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-01 | DEV-05…DEV-08, DEV-11, ERG-01…ERG-04 | 9 of 17 |
| CAP-02 | ANA-11, LIVE-01…LIVE-06, LIVE-10…LIVE-12, NTC-01…NTC-04 (LIVE-05 withdrawn) | 14 of 17 |
| CAP-03 | ACT-02, WKT-01…WKT-13, WKT-16…WKT-24, WKT-26…WKT-29 (WKT-28 withdrawn) | 27 of 28 |
| CAP-04 | DATA-01, DATA-02, DATA-06, DATA-11…DATA-14 | 7 of 15 |
| CAP-07 | PLT-02, PLT-14, PLT-16, PLT-17, PLT-19, 843 (umbrella) | 6 of 25 |
| **Total** | | **63** |

**Ships when these hold.**

- **CAP-01 AC1–AC8** — FTMS trainer and independent sensors with read-only labelling; per-metric
  source priority switching within 2 s; three gaps recorded for three dropped messages with no
  interpolation; reconnect at 1, 2, 4, 8 s then the 15 s cap with the target re-applied and one
  ride kept; six setpoint writes per target with the two detection rules and no notice for a
  repaired retry; ERG↔SIM in both directions with no sample dropped; automatic notice resolution
  within 2 s; connection log in JSON and text.
- **CAP-02 AC1–AC11** — gauge with the shared tolerance band and four rows of numbers; two y-axes
  with plan and actual on the watt axis; zone-coloured plan fill; cadence as a number; stale
  indicator within 2 s per source; time-proportional zone bar; the
  notice model with the app dialog; the uniform 8 s cooldown that clears every notice without a
  tap and logs `cleared automatically`; the standing state in the laptop rail and the phone
  status row; warm-up tone only.
- **CAP-03 AC1–AC8** — folder library, generated previews, starter sessions grouped by the four
  time slots; whole-block repeat with the duration derived from it, and checksum equality between
  preview and execution; ERG execution within 1 s of a boundary with pause and `Next` recorded;
  FTP persisted and applied from the next boundary; planned-today list; free ride; workout end,
  summary and interval signals.
- **CAP-04 AC1, AC2, AC6, AC8, AC9** — at most 1 s lost on power cut with the ride recovered and
  no second ride; one immutable summary per ride; raw samples separate from derived metrics and
  the native log canonical; the ride's own FTP, scale, zone model and max HR stored inside it;
  full-resolution stream so an external service can compute NP, IF and TSS.
- **ANA-11 (CAP-02)** — Z1–Z7 with one fixed colour each, legible by number and name, Sweet Spot
  as an `of which` line.
- **CAP-07 AC4 (PLT-17 clause), AC7 (PLT-14 clause)** — values, settings, templates and rides
  readable and writable with no other device present and surviving restart; both clients built
  against the published style guide with action emphasis as a theme token.

**Not in v0.1.**

- History list, ride detail view, FIT/TCX/CSV export, duplicate merge, ride revisions, retention —
  DATA-03…DATA-05, DATA-07…DATA-09 (v0.2).
- Analysis — not in the product: CAP-05 is closed (2026-12-07) and analysis runs in Intervals.icu.
  ANA-10 (CAP-04) and ANA-12 (CAP-07) are v0.2 data and athlete rules; ANA-11 is the v0.1 zone
  model above.
- Device discovery, roles, the connection log and the single device port — DEV-01, DEV-02,
  DEV-04, DEV-10 and PLT-18 moved to **v0.3** in the tracker on 2026-12-20, with PLT-10, PLT-12
  and PLT-15. DEV-03, DEV-12 and DEV-13 are `Backlog` rows, and LIVE-07 is withdrawn.
- Intervals.icu upload, queue, conflicts, credentials, athlete-value sync, Garmin and Strava
  import, workout import, the four switches — CAP-06 (v0.4).
- Backup and restore — DATA-10 (v0.4).
- Installable Android and Windows builds, the local-only ride and its state line, schema
  migrations, the setup screen, background recording, the no-telemetry claim, pre-ride editing —
  PLT-01, PLT-05, PLT-09, PLT-11, PLT-21, PLT-22, PLT-24 (v0.4); capability detection, local
  diagnostics and the three-tap start — PLT-10, PLT-12, PLT-15 (v0.3).
- Pairing, replication between devices, client parity and the trainer lease — PLT-03,
  PLT-06…PLT-08, PLT-13, PLT-20 (v0.5).
- The whole local cluster — CAP-08 (v0.5).
- The TV client — CAP-09 (v0.6); the store build TV-10 sits in `Backlog`, not in v0.6.

## v0.2 — History & Export

OpenProject version **139**, 2027-05-31 → 2027-09-30. **9 features, 11 stories, 51 points.**

**Theme.** Everything the stored ride can be asked after it ends: a history list with filters that
stay put, the whole-ride graph, lossless export, and the stored-snapshot rule that keeps a
finalised ride as it was ridden. The computations read each ride's own FTP snapshot, so changing
today's FTP never rewrites yesterday. Analysis is not in this release: CAP-05 is closed and
analysis runs in Intervals.icu.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-04 | ANA-10, DATA-03…DATA-05, DATA-07…DATA-09 (DATA-08 withdrawn) | 7 of 15 |
| CAP-07 | ANA-12, PLT-04 (PLT-04 withdrawn) | 2 of 25 |
| **Total** | | **9** |

**Ships when these hold.**

- **CAP-04 AC3** — 200 rides listed with date, duration, work and sync state; filtering by date
  range and template without losing the filter; no visible stall on sort; the phone lists the same
  history, one tap to that ride's summary.
- **CAP-04 AC4** — whole-ride power and HR with min/max decimation, axis values, hover cursor,
  devices and sync state in one line, no gap list.
- **CAP-04 AC5** — FIT, TCX and CSV with every sample unsampled; FIT carries `threshold_power` and
  gaps as events; a validator round trip matches count, start, duration and average power within
  0.1 %; a source failover is an event naming both.
- **CAP-04 AC7 (DATA-12 clause)** — every stored record serialisable into a documented format. The
  restore half (DATA-10) is v0.4.
- **ANA-10 (CAP-04)** — every zone figure in a finalised ride is computed from the FTP snapshot
  stored in that ride, so changing today's FTP leaves it unchanged.
- **ANA-12 (CAP-07)** — max HR is configured in settings and a ride records the value its HR zones
  used.

**Not in v0.2.**

- **Analysis — not in it.** CAP-05 is closed (2026-12-07): a date-range power curve (ANA-01,
  withdrawn), time in zone, CTL/ATL/TSB, ride comparison, best-effort comparison across rides and
  chart export are not built; analysis across rides runs in Intervals.icu. The **single-ride**
  best-effort power curve of the finished ride page is DATA-15 (CAP-04) — one ride's own stored
  power series, not a date-range analysis.
- Backup and restore — DATA-10 (v0.4).
- Intervals.icu, credentials, queue, switches — CAP-06 (v0.4).
- Installable builds, migrations, setup screen, background recording — PLT-01, PLT-05, PLT-09,
  PLT-12, PLT-21, PLT-22 (v0.4).
- ANT+, vendor trainer services, multi-transport identity, the layout picker — DEV-13 (v0.3);
  DEV-03 and DEV-12 sit in `Backlog` and LIVE-07 is withdrawn.
- Cluster, pairing, replication — CAP-08, PLT-03, PLT-06…PLT-08 (v0.5).
- The TV client — CAP-09 (v0.6); the store build TV-10 sits in `Backlog`, not in v0.6.

## v0.3 — Every trainer

OpenProject version **143**, 2027-09-30 → 2028-01-31. **12 features (8 live, 4 withdrawn),
2 stories, 3 points.**

**Theme.** The trainer and sensor work beyond v0.1's FTMS pair: how a trainer and its sensors are
discovered and paired (DEV-01, DEV-02), how roles are assigned (DEV-04), the per-ride connection log
(DEV-10), the single device port (PLT-18), capability detection (PLT-12), local diagnostics
(PLT-10) and the three-tap cold start (PLT-15). Eight rows were re-assigned here from v0.1 and v0.4
in the tracker on 2026-12-20, and DEV-13 (multi-transport identity) left the release for `Backlog`
the same day, so the ANT+ adapter (DEV-03) and the vendor trainer services (DEV-12) sit in
`Backlog` and no ANT+ acceptance is owed here.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-01 | DEV-01, DEV-02, DEV-04, DEV-09, DEV-10 (DEV-09 withdrawn) | 5 of 17 |
| CAP-02 | LIVE-07, LIVE-08, LIVE-09 (all withdrawn) | 3 of 17 |
| CAP-07 | PLT-10, PLT-12, PLT-15, PLT-18 | 4 of 25 |
| **Total** | | **12** |

**Ships when these hold.**

- **CAP-01 AC1–AC8** — the device criteria the v0.1 section names: FTMS discovery and pairing with
  read-only labelling, independent sensors per metric, role assignment and source priority, three
  recorded gaps for three dropped messages, reconnect backoff with the target re-applied, six
  setpoint writes per target, ERG↔SIM in both directions with no sample dropped, a notice resolved
  within 2 s, and the per-ride connection log in JSON and text.
- **CAP-07 AC1 (three-tap clause)** — the phone path from cold start to controlling the trainer in
  at most three taps (PLT-15), plus the diagnostics (PLT-10) and the capability statement (PLT-12)
  those rows own.

**Not in v0.3.**

- Intervals.icu upload, Garmin and Strava import, workout import, credentials, queue — CAP-06
  (v0.4).
- Backup and restore, schema migrations, installable Android and Windows builds — DATA-10,
  PLT-09, PLT-01, PLT-05 (v0.4).
- The cluster and its prerequisites — CAP-08, PLT-03, PLT-06…PLT-08, PLT-13, PLT-20 (v0.5).
- The TV client — CAP-09 (v0.6); the store build TV-10 sits in `Backlog`, not in v0.6.
- DEV-09 (calibration), LIVE-07 (metric and layout picker), LIVE-08 (deviation alarm) and LIVE-09
  are withdrawn: no work, no points. DEV-13 sits in `Backlog` with DEV-03 and DEV-12.

## v0.4 — Connect

OpenProject version **140**, 2028-01-31 → 2028-05-31. **27 features, 40 stories, 173 points.**

**Theme.** The ride leaves the machine and workouts come back in. Intervals.icu upload with a
persistent queue and an explicit conflict policy, Strava upload, Garmin activity import,
structured-workout **import** from Garmin and Intervals.icu, credentials encrypted at rest,
opt-in athlete-value sync — with **SYNC-18** (2026-12-29): a ride under five minutes asks
`Discard` or `Save` on the explicit end, and `Discard` leaves no record and queues nothing —
plus the platform work a beta needs: Android and Windows builds, the local-only ride, schema
migration with a backup, the permission setup screen, recording with the screen off and
pre-ride editing. Capability detection, the diagnostics screen and the three-tap start
(PLT-10, PLT-12, PLT-15) left this release for v0.3 in the tracker's 2026-12-20 re-plan, and
PLT-25 (the Error reports screen, 2026-12-26) is not cut in the tracker yet.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-03 | WKT-25 | 1 of 28 |
| CAP-04 | DATA-10 | 1 of 15 |
| CAP-06 | SYNC-01…SYNC-18 (SYNC-14 withdrawn) | 18 of 18 |
| CAP-07 | PLT-01, PLT-05, PLT-09, PLT-11, PLT-21, PLT-22, PLT-24 (PLT-24 withdrawn) | 7 of 25 |
| **Total** | | **27** |

**Ships when these hold.**

- **CAP-06 AC1–AC9** — upload under a stable `external_id` within 60 s; a ride that is still
  `pending` uploads with its original timestamp across restarts; idempotent retries and suppressed
  duplicates; conflicts that never overwrite silently; the 1 m/5 m/30 m/2 h/6 h backoff with 429
  and `Retry-After` honoured; one sync state per ride and destination with an audit log and a
  repeatable repair; credentials encrypted and absent from logs; four independent switches, all
  off at first run, each enforced in the path it names; a remote FTP that arrives only as a
  proposal.
- **CAP-07 AC1** — Android release build captures and controls, Linux client runs the graph and
  ride-detail layouts, and the phone path from cold start to controlling the trainer is at most
  three taps.
- **CAP-07 AC2** — a ride starts, records and finishes with the network disconnected and only sync
  is affected.
- **CAP-07 AC3** — a fresh install sends no telemetry and makes no third-party call.
- **CAP-07 AC5** — recording continues with the screen locked, the app backgrounded and the
  display off; a process kill reopens into the same ride with the gap marked.
- **CAP-07 AC8** — the setup screen explains each permission before the OS dialog, explains a
  denial, allows fewer permissions while naming what is disabled, and collects FTP and max HR with
  defaults visible.
- **CAP-07 AC9 (PLT-09 clause)** — a schema upgrade takes a backup first, migrates forward
  automatically and has a documented rollback. The incompatible-peer clause is v0.5.
- **CAP-04 AC7 (DATA-10 clause)** — a backup restores into a fresh instance with identical ride
  IDs and summaries; a newer-schema backup is refused.

**Not in v0.4.**

- Data parity between clients, the trainer lease, the replica, pairing and trust, the
  established-implementation audit — PLT-03, PLT-06…PLT-08, PLT-20 (v0.5).
- Client parity of a peer speaking an incompatible protocol version — PLT-13 (v0.5).
- The whole local cluster — CAP-08 (v0.5).
- The TV client — CAP-09 (v0.6); the store build TV-10 sits in `Backlog`, not in v0.6.
- Pushing workouts to Garmin — not in the product: the workout row is import only (SYNC-17, reversed
  2026-12-07), and the push row it replaced is withdrawn (SYNC-14).
- ZWO/ERG/MRC import and the in-app workout editor — removed: WKT-14 and WKT-15 were deleted with
  their stories on 2026-12-07.
- iOS: not a target (no macOS host). A ride spanning two networks: CLU-14, withdrawn 2026-12-12 —
  it needs a relay.

## v0.5 — Local cluster

OpenProject version **141**, 2028-05-31 → 2028-11-30. **29 features, 45 stories, 243 points.**

**Theme.** Two or more of the operator's devices working one session on the local WLAN, and the
platform work that only a second device can justify: a complete replica on every device,
replication between paired devices, mDNS discovery, an elected session authority, quorum, one
controller per peripheral through a fenced lease, and a mirrored session that survives the Main
being killed mid-interval. There is no server anywhere in the product.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-07 | PLT-03, PLT-06…PLT-08, PLT-13, PLT-20 | 6 of 25 |
| CAP-08 | CLU-01…CLU-23 (CLU-14 withdrawn) | 23 of 23 |
| **Total** | | **29** |

**Ships when these hold.**

- **CAP-08 AC1–AC9** — a peer appears and disappears within 3 s with its peripherals and link
  scores; admission only by the rolling six-digit code, revocation within 2 s leaving the local
  copy intact; the membership table keeps role, owner and controller separate and converges within
  1 s; quorum at 2 and 3+ devices with writes stopped within 200 ms on loss and control resumed
  without a click; a killed Main is replaced mid-interval under the same ride ID and plan
  position; a late joiner gets one atomic snapshot; session actions mirror within 1 s with a
  `Take over` handover in 2 s; settings, values and metrics replicate with the Main's ordering and
  a last-writer-wins convergence that states what it replaced; an owner that leaves releases its
  peripherals for reuse within 10 s.
- **CLU-20, CLU-21, CLU-22 (the three replication `must`s)** — a complete replica on every device
  with no master, pending changes converging without a conflict dialogue, deletions as tombstones,
  and replication only between paired devices.
- **CAP-07 AC6** — both clients show the same ride ID, samples, intervals, summary and sync state,
  and exactly one holds the trainer lease with a 2 s handover.
- **CAP-07 AC9 (PLT-13 clause)** — a peer with an incompatible data or protocol version is refused
  with a clear message while the local store stays usable.
- **PLT-20** — quorum, election, fencing, state replication and discovery come from the maintained
  Raft, CRDT and mDNS implementations named in requirements §13; no hand-written consensus ships.

**Not in v0.5.**

- The TV client — CAP-09 (v0.6); the store build TV-10 sits in `Backlog`, not in v0.6. The TV is a
  display-only member of this session and is built after it.
- Nothing else: the 29 features above are the whole cluster, and every one of them is in this
  release.

## v0.6 — TV client

OpenProject version **144**, 2028-11-30 → 2029-02-28. **10 features, 11 stories, 47 points.**

**Theme.** The TV as a defined product surface, not an extra build: a read-only member of a local
session. It joins with one `Connect`, renders the workout the laptop or phone is running at 10-foot
density with no controls at all, reports connected / paused / Main gone without a dialog, is removed
from another device, and reconnects on its own. The two screens are designed before they are built
(TV-11); the store build that would ship them (TV-10) is deferred to `Backlog` (2026-12-12), so no
store build is part of this release.

| Capability | Features in this release | Features |
|---|---|---|
| CAP-09 | TV-01…TV-09, TV-11 (TV-10 is in `Backlog`) | 10 of 11 |
| **Total** | | **10** |

**Ships when these hold.**

- **TV-01, TV-02** — one `Connect` finds and joins the session with no account and no keyboard
  beyond an optional six-digit code; the idle screen says `Start workout`, names the session and
  states what will be shown, and offers no other action.
- **TV-03, TV-04** — the full ride screen — dominant power number, two-axis ride graph (watts left,
  heart rate right, target line, zone-tinted plan fill, both traces, legend), four-cell metric strip,
  seven-segment progress band and source line — is legible at ten feet with no buttons, gestures or
  hover states; no settings, permission prompt, preference or destructive action exists on the TV,
  so a complete workout leaves nothing user-changeable.
- **TV-05, TV-06** — the TV joins without BLE and without a trainer as a display-only member
  (CLU-13), owns no peripheral and holds no lease, consumes the mirrored state within 1 s, and shows
  connected, paused and Main gone in the status area without a dialog.
- **TV-07, TV-08** — removal in the mesh device list on a laptop or phone ends the TV session within
  2 s with `Session ended` and a return to idle, and the TV never offers to remove itself; a 30 s
  silence from the Main or a Main restart is followed by an unattended rejoin of the same session.
- **TV-09** — the device stores only the last session identifier; no ride data, metrics or settings,
  and clearing it makes the next start a first run.
- **TV-11** — two 1920×1080 Penpot frames exist before the build: an idle/connect screen with
  exactly one focusable action and a live screen with zero interactive elements, on the existing
  canvas, text and brand tokens and type scale, with zone colours Z1–Z7 on the progress band and
  every text element inside its frame.

**Relations.** TV-05 is blocked by CLU-13 (450), TV-03 by LIVE-01 (328) and TV-07 by CLU-02's
removal path (439). No other dependency crosses the release, and the three edges form no cycle.

**Not in v0.6.** The store build TV-10, which sits in `Backlog` (2026-12-12) — the screens it would
ship are TV-11's two frames. Everything else already shipped, and everything the cluster did not
include. There is no milestone for this release: one capability with one client is not a checkpoint.

## `Backlog` — no release

OpenProject version **145**. **4 features, 3 stories, 15 points**, all `could` — one five-point
story for DEV-03, DEV-12 and TV-10 (S1 each); DEV-13's story (#718, 3 points) still carries
v0.3.

- **DEV-03** (ANT+ FE-C) and **DEV-12** (vendor trainer services) left v0.3 on 2026-12-12: neither
  is committed to v1, and neither owes a design.
- **DEV-13** (multi-transport identity) left v0.3 on 2026-12-20: without the ANT+ adapter (DEV-03)
  there is no second transport to choose between. The tracker holds it `Low`, while the requirement
  row still reads `must` — a priority drift to reconcile.
- **TV-10** (the store-installable Google TV build) left v0.6 on 2026-12-12: the nine client
  behaviours are v0.6, the store listing is not. Its design (TV-11) stays in v0.6.

A `Backlog` row is `could` in the requirements document (§1.1: `could` is the word for backlog), so
nothing in a release depends on it. `SYNC-17` is the fifth `could` row and the only one outside this
version — Q2 lands the workout import in v0.4 with the rest of the sync work.

## Milestones

Checkpoints, not releases. Each closes only when the acceptance criteria it names hold; the
release it belongs to may continue afterwards. v0.3 and v0.6 carry none: v0.6 is one capability
with one client, and v0.3's hardware row (DEV-13) moved to `Backlog` on 2026-12-20.

| ID | Milestone | Release | Due | Parent | Features gated |
|---|---|---|---|---|---|
| 461 | M1 — Ride a workout end to end | v0.1 | 2027-05-31 | CAP-03 (304) | 74 |
| 462 | M2 — Ride history and export usable | v0.2 | 2027-09-30 | CAP-04 (305) | 10 |
| 463 | M3 — Sync and beta ready | v0.4 | 2028-05-31 | CAP-06 (307) | 30 |
| 788 | M4 — Local cluster usable | v0.5 | 2028-11-30 | none — linked to every v0.5 feature | 30 |

The gated column counts every feature row of the release, `Rejected` ones included, since the link
describes what the checkpoint gates rather than the row's status. **The links lag the 2026-12-20
re-plan** (read back 2026-12-29T19:24:42+01:00): M1 still holds five rows that moved to v0.3
(DEV-01, DEV-02, DEV-04, DEV-10, PLT-18) and does not link the umbrella #843, so it covers 69 of
v0.1's 70 feature rows; M3 still holds PLT-10, PLT-12 and PLT-15 and does not link SYNC-18
(#847), so it covers 27 of v0.4's 28. M2 (10 of 10) and M4 (30 of 30) cover their releases
exactly. Repairing the eight stale links is a tracker decision, not a document edit.

M4 is not parented to a capability: it is linked with `relates` to all 30 feature rows of v0.5, so it
does not appear inside any capability's child list. It closes when two devices run one session
with mirrored state, admission is trusted, a peripheral owned by one device is usable from
another, failover lands inside 2 s, a returning peer converges its pending changes, and replication
runs only between paired devices.
