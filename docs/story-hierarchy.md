# Story hierarchy — StatsBiker

The tracking hierarchy: **Capability → Feature → Story**. Seven capabilities own **138
features**, and the features own **200 user stories** worth **826 story points**. PLT-04 is withdrawn
(2026-12-12): its two stories, 3 points each, are withdrawn with it and are not in these totals. A story is a
child of exactly one feature, describes one user-visible outcome, and names that feature in its
`## Feature` section. Points are in `storyPoints`, the release in `version`.

The product is numbered **0.x**: six minor releases and **no 1.0** — there is no major version and
no horizon marker.

## Counts per capability

| capability | features | stories | points |
|---|---:|---:|---:|
| CAP-01 Ride capture and device connectivity | 17 | 20 | 64 |
| CAP-02 Live view and graphs | 16 | 28 | 79 |
| CAP-03 Workout library and execution | 27 | 41 | 135 |
| CAP-04 Ride persistence and history | 15 | 20 | 105 |
| CAP-06 Interoperability and sync | 16 | 21 | 83 |
| CAP-07 Platform and operations | 24 | 34 | 159 |
| CAP-08 Local multi-device cluster | 23 | 36 | 201 |
| **total** | **138** | **200** | **826** |

CAP-05 (Analysis) is closed with no feature rows; its surviving rules moved to CAP-02, CAP-04 and
CAP-07 on 2026-12-07.

## Points per release

| release | version id | features | stories | points |
|---|---:|---:|---:|---:|
| v0.1 — Ride | 138 | 65 | 96 | 338 |
| v0.2 — History & Export | 139 | 8 | 11 | 51 |
| v0.3 — Every trainer | 143 | 7 | 8 | 21 |
| v0.4 — Connect | 140 | 28 | 40 | 173 |
| v0.5 — Local cluster | 141 | 29 | 44 | 238 |
| v0.6 — TV client | 144 | 1 | 1 | 5 |
| **total** | | **138** | **200** | **826** |

v0.3 carries two features' worth of work plus three withdrawn rows (DEV-09, LIVE-08, LIVE-09) that
carry no story and no point; the three are counted in its feature column only.

## Stories per feature

Every feature carries a contiguous slice S1…Sn, and no feature carries two stories of the same
subject:

| stories on a feature | features |
|---:|---:|
| 1 | 81 |
| 2 | 52 |
| 3 | 5 |
| **total stories** | **200** |

200 = 81×1 + 52×2 + 5×3.

## Dependencies

The dependency graph is built at **feature** level, not story level: a story that is re-cut or
deleted takes its relations with it, a feature does not. 24 `blocks` edges, one now void
(`DATA-08` withdrawn 2026-12-12), blocker → blocked:

| # | blocker | blocked | why |
|---:|---|---|---|
| 1 | DATA-01 (372) | DATA-11 (382) | the append-only ride log must exist before DATA-11 can declare it the canonical record |
| 2 | DATA-01 (372) | DATA-13 (384) | DATA-13 embeds the athlete snapshot inside a ride record that DATA-01 must already be writing |
| 3 | DATA-02 (373) | DATA-05 (376) | DATA-05 exports a finished ride; only DATA-02's once-only finalisation yields the immutable summary an export copies |
| 4 | ~~DATA-03 (374)~~ | ~~DATA-08 (379)~~ | **void 2026-12-12:** editing rides is out of scope; DATA-08 and its story 565 are `Rejected` |
| 5 | DATA-01 (372) | DATA-10 (381) | DATA-10 has nothing to back up until DATA-01 writes a persistent store |
| 6 | DATA-02 (373) | SYNC-01 (398) | SYNC-01 uploads finished rides only — the immutable summary produced by DATA-02 |
| 7 | SYNC-09 (406) | SYNC-01 (398) | SYNC-01 authenticates with the Intervals.icu credential that SYNC-09 stores and rotates |
| 8 | SYNC-01 (398) | SYNC-07 (404) | SYNC-07 reports per-ride sync state; there is no state to report until SYNC-01 uploads |
| 9 | SYNC-01 (398) | SYNC-10 (407) | SYNC-10's Garmin pull reuses the HTTP client, retry policy and credential handling established by SYNC-01 |
| 10 | SYNC-10 (407) | SYNC-14 (411) | SYNC-14 imports workouts through the same Garmin client, credential and retry policy that SYNC-10 brings in |
| 11 | PLT-02 (415) | PLT-14 (427) | PLT-14 asserts two clients behave alike; the laptop client of PLT-02 is the reference they are held to |
| 12 | DEV-11 (321) | PLT-15 (428) | PLT-15's three-tap cold start depends on DEV-11 having remembered and reconnected the devices |
| 13 | DATA-01 (372) | PLT-05 (418) | PLT-05 keeps the ride local only in the same append-only store that DATA-01 defines |
| 15 | DATA-01 (372) | PLT-22 (435) | PLT-22 keeps recording with the screen locked into the same sample store that DATA-01 owns |
| 16 | DATA-12 (383) | PLT-09 (422) | PLT-09 migrates the stored schema forward, which needs DATA-12's documented, self-describing record format |
| 17 | CLU-01 (438) | CLU-02 (439) | CLU-02 admits a device that CLU-01 discovery has already found |
| 18 | PLT-07 (420) | CLU-22 (459) | CLU-22 replicates only between devices paired by PLT-07; pairing is the trust anchor |
| 19 | ERG-01 (324) | CLU-06 (443) | CLU-06 gates every peripheral write; the ERG setpoint writes of ERG-01 are the writes it gates |
| 20 | LIVE-01 (328) | CLU-10 (447) | CLU-10 mirrors the workout-mode session state that LIVE-01 defines and renders |
| 21 | CLU-06 (443) | CLU-11 (448) | CLU-11's continuous leadership election is what quorum loss in CLU-06 is detected against |
| 22 | CLU-16 (453) | CLU-18 (455) | CLU-18's owner-leaves handling only exists because CLU-16 lets another member use a borrowed peripheral |
| 23 | PLT-07 (420) | CLU-20 (457) | CLU-20 replicates a complete store between paired devices; pairing from PLT-07 is the precondition |
| 24 | DATA-13 (384) | CLU-21 (458) | CLU-21 converges replicas of rides, and convergence needs the self-contained ride record of DATA-13 |
| 25 | CLU-08 (445) | CLU-11 (448) | a new Main must already hold the replicated session state of CLU-08 before CLU-11 hands it leadership |

The analysis edges of the old graph (ANA-01, ANA-02, ANA-03, ANA-04, ANA-08, ANA-09) went with the
CAP-05 cut on 2026-12-07; seven `blocks` relations were deleted with those features. The graph has
no cycle, checked by search before and after the rewrites.

## Milestones

Each milestone gates one release and is linked with `relates` to every feature of that release:

| milestone | subject | version gated | due | features linked |
|---|---|---|---|---:|
| 461 | M1 — Ride a workout end to end | v0.1 — Ride (138) | 2027-05-31 | 65 |
| 462 | M2 — Ride history and export usable | v0.2 — History & Export (139) | 2027-09-30 | 9 |
| 463 | M3 — Sync and beta ready | v0.4 — Connect (140) | 2028-05-31 | 28 |
| 788 | M4 — Local cluster usable | v0.5 — Local cluster (141) | 2028-11-30 | 29 |

v0.3 and v0.6 carry no milestone.

## What was removed

- **59 legacy outcome stories (WP 464–522)** — children of the capabilities rather than of a
  feature. Deleted after a full snapshot (`legacy_stories_backup.json`). Each re-GET returned 404.
- **19 duplicate CAP-04 story rows** — same-subject twins left behind by a POST whose response was
  lost; each was re-GET and proved identical to the kept lowest id before deletion.
- **Nine CAP-05 features and their stories** — analysis moved to Intervals.icu; ANA-10, ANA-11 and
  ANA-12 were re-homed to CAP-04, CAP-02 and CAP-07.
- **WKT-14 (356) and WKT-15 (357)** — ZWO/ERG/MRC import and the in-app workout editor, with
  stories 715 and 716 and the two M4 links that touched them, deleted on 2026-12-07 after a
  snapshot in `wkt_cut_backup.json`. Workouts are the shipped defaults or come from Intervals.icu
  and Garmin, so the library is never written in the app.

## Verification (read back from the server)

- **139 features, 201 stories, 829 points**; every feature and every story carries a version, and
  every story's version equals its feature's: 0 unversioned, 0 mismatched, 0 without a feature
  parent.
- Releases: v0.1 65/96/338, v0.2 9/13/57, v0.3 7/8/21, v0.4 28/39/170, v0.5 29/44/238, v0.6 1/1/5.
- **156 relations**: 131 `relates` (65 + 9 + 28 + 29 milestone links) and 25 `blocks`.
- M4 (788) is dated 2028-11-30 and links exactly the 29 features of v0.5.
- Deleted and re-GET as 404: WKT-14 (356), WKT-15 (357), stories 715 and 716, relations 512 and
  513, and the empty version 142.
