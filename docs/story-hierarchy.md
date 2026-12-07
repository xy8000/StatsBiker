# Story hierarchy — StatsBiker

The tracking hierarchy after the 2026-12-07 consolidation: **CAP → Feature → Story**.

Eight capabilities (WP 302–309) own 150 features (WP 311–460); the features own 213 user
stories. A story is a child of exactly one feature, describes one user-visible outcome, and
names that feature in its `## Feature` section. Points are in `storyPoints`, the release in
`version`.

## Counts per capability

| capability | features | stories | points |
|---|---:|---:|---:|
| CAP-01 Ride capture and device connectivity | 17 | 20 | 64 |
| CAP-02 Live view and graphs | 15 | 27 | 76 |
| CAP-03 Workout library and execution | 29 | 43 | 145 |
| CAP-04 Ride persistence and history | 14 | 19 | 100 |
| CAP-05 Analysis | 12 | 14 | 56 |
| CAP-06 Interoperability and sync | 16 | 21 | 83 |
| CAP-07 Platform and operations | 24 | 33 | 155 |
| CAP-08 Local multi-device cluster | 23 | 36 | 201 |
| **total** | **150** | **213** | **880** |

## Points per release

| release | version id | features | stories | points |
|---|---:|---:|---:|---:|
| v0.1 — Ride | 138 | 65 | 96 | 338 |
| v0.2 — Understand | 139 | 17 | 22 | 96 |
| v0.3 — Connect | 140 | 26 | 37 | 163 |
| v1.0 — Together | 141 | 42 | 58 | 283 |

## Stories per feature

Every one of the 150 features carries a contiguous slice S1…Sn, and no feature carries two
stories of the same subject:

| stories on a feature | features |
|---:|---:|
| 1 | 92 |
| 2 | 53 |
| 3 | 5 |
| **total stories** | **213** |

## Dependencies

The 33 story-level `blocks` relations of the old model were re-read against the features each
story names. Each edge below is the feature pair that carries the same argument — the blocker
feature has to exist before the blocked one can be built. 32 relations were written; one old
edge was dropped because its direction does not survive the translation.

| # | blocker | blocked | why | old story edge |
|---:|---|---|---|---|
| 1 | DATA-01 (372) | DATA-11 (382) | the append-only ride log must exist before DATA-11 can declare it the canonical record | 484→485 |
| 2 | DATA-01 (372) | DATA-13 (384) | DATA-13 embeds the athlete snapshot inside a ride record that DATA-01 must already be writing | 484→486 |
| 3 | DATA-02 (373) | DATA-05 (376) | DATA-05 exports a finished ride; only DATA-02's once-only finalisation yields the immutable summary an export copies | 484→487 |
| 4 | DATA-03 (374) | DATA-08 (379) | DATA-08 edits a ride reached from the history list that DATA-03 builds | 487→488 |
| 5 | DATA-01 (372) | DATA-10 (381) | DATA-10 has nothing to back up until DATA-01 writes a persistent store | 484→489 |
| 6 | DATA-01 (372) | ANA-01 (386) | the mean-maximal power curve of ANA-01 is computed from DATA-01's stored sample streams | 484→491 |
| 7 | DATA-01 (372) | ANA-02 (387) | time-in-zone is summed over stored samples, so DATA-01 precedes ANA-02 | 484→492 |
| 8 | ANA-11 (396) | ANA-02 (387) | ANA-02 sums time in the seven zones that ANA-11 defines; an undefined zone model has nothing to sum | 490→492 |
| 9 | DATA-01 (372) | ANA-03 (388) | per-interval statistics read the samples that DATA-01 records | 484→493 |
| 10 | DATA-01 (372) | ANA-04 (389) | CTL/ATL/TSB is a daily aggregate over the rides DATA-01 stores | 484→494 |
| 11 | DATA-01 (372) | ANA-08 (393) | ANA-08 exposes a read-only query API over the streams DATA-01 writes | 484→495 |
| 12 | ANA-01 (386) | ANA-09 (394) | ANA-09 exports a chart; the power curve of ANA-01 is the chart it exports | 491→496 |
| 13 | DATA-02 (373) | SYNC-01 (398) | SYNC-01 uploads finished rides only — the immutable summary produced by DATA-02 | 484→497 |
| 14 | SYNC-09 (406) | SYNC-01 (398) | SYNC-01 authenticates with the Intervals.icu credential that SYNC-09 stores and rotates | 499→497 |
| 15 | SYNC-01 (398) | SYNC-07 (404) | SYNC-07 reports per-ride sync state; there is no state to report until SYNC-01 uploads | 497→498 |
| 16 | SYNC-01 (398) | SYNC-10 (407) | SYNC-10's Garmin pull reuses the HTTP client, retry policy and credential handling established by SYNC-01 | 497→501 |
| 17 | SYNC-10 (407) | SYNC-14 (411) | SYNC-14 pushes to Garmin through the same Training API client and credential that SYNC-10 brings in | 501→502 |
| 18 | PLT-02 (415) | PLT-14 (427) | PLT-14 asserts two clients behave alike; the laptop client of PLT-02 is the reference they are held to | 503→504 |
| 19 | PLT-02 (415) | PLT-04 (417) | PLT-04's two layouts render inside a client; PLT-02 builds the first one | 503→505 |
| 20 | DEV-11 (321) | PLT-15 (428) | PLT-15's three-tap cold start depends on DEV-11 having remembered and reconnected the devices | 464→506 |
| 21 | DATA-01 (372) | PLT-05 (418) | PLT-05 stores a network-free ride in the same append-only store that DATA-01 defines | 484→508 |
| 22 | DATA-01 (372) | PLT-22 (435) | PLT-22 keeps recording with the screen locked into the same sample store that DATA-01 owns | 484→509 |
| 23 | DATA-12 (383) | PLT-09 (422) | PLT-09 migrates the stored schema forward, which needs DATA-12's documented, self-describing record format | 484→510 |
| 24 | CLU-01 (438) | CLU-02 (439) | CLU-02 admits a device that CLU-01 discovery has already found | 514→515 |
| 25 | PLT-07 (420) | CLU-22 (459) | CLU-22 replicates only between devices paired by PLT-07; pairing is the trust anchor | 512→515 |
| 26 | ERG-01 (324) | CLU-06 (443) | CLU-06 gates every peripheral write; the ERG setpoint writes of ERG-01 are the writes it gates | 467→517 |
| 27 | LIVE-01 (328) | CLU-10 (447) | CLU-10 mirrors the workout-mode session state that LIVE-01 defines and renders | 469→518 |
| 28 | CLU-06 (443) | CLU-11 (448) | CLU-11's continuous leadership election is what quorum loss in CLU-06 is detected against | 517→519 |
| 29 | CLU-16 (453) | CLU-18 (455) | CLU-18's owner-leaves handling only exists because CLU-16 lets another member use a borrowed peripheral | 516→519 |
| 30 | PLT-07 (420) | CLU-20 (457) | CLU-20 replicates a complete store between paired devices; pairing from PLT-07 is the precondition | 512→520 |
| 31 | DATA-13 (384) | CLU-21 (458) | CLU-21 converges replicas of rides, and convergence needs the self-contained ride record of DATA-13 | 486→520 |
| 32 | CLU-08 (445) | CLU-11 (448) | a new Main must already hold the replicated session state of CLU-08 before CLU-11 hands it leadership | 518→519 |

Not carried over: **497 → 500** (upload story blocked “decide what crosses the link”). The
dependency runs the other way — the four per-destination switches (SYNC-16, 413) decide what an
upload may send — so it was not rebuilt as a `blocks` edge.

## Milestones

The three milestone work packages gate a release by `version`, and are now linked with `relates`
to every feature of the release they close:

| milestone | subject | version gated | features linked |
|---|---|---|---:|
| 461 | M1 — Ride a workout end to end | v0.1 — Ride (138) | 65 |
| 462 | M2 — Ride history and analysis usable | v0.2 — Understand (139) | 17 |
| 463 | M3 — Sync and beta ready | v0.3 — Connect (140) | 26 |

## What was removed

- **59 legacy outcome stories (WP 464–522)** — children of the capabilities rather than of a
  feature. Deleted after a full snapshot (`legacy_stories_backup.json`: subject, parent,
  version, points and every relation). Each re-GET returned 404. The 225 relations they carried
  (192 `relates`, 33 `blocks`) went with them; the dependency graph was rebuilt on features.
- **19 duplicate CAP-04 story rows** (557, 572, 576, 579, 583, 594, 596, 599, 603, 662, 665,
  676, 679, 683, 686, 696, 698, 702, 707) — same-subject twins left behind by a POST whose
  response was lost; each was re-GET and proved identical to the kept lowest id before deletion,
  and the ids are gone.

## Verification (read back from the server)

- 213 user stories alive, every one with a feature parent (311–460) and a version; 0 without.
- 150 features, none with two stories of the same subject; 213 = 92×1 + 53×2 + 5×3.
- 78 deletions confirmed: 59 legacy + 19 duplicates, each re-GET 404.
- relations: 140 total — 32 `blocks`, 108 `relates` (65 + 17 + 26 milestone links).
- `blocks` graph: 32 edges over 43 features, no cycle (checked before writing and after).
- no feature changed: subject, parent and version identical to the pre-change snapshot, and 0
  `lockVersion` bumps — the relation is created on the relation resource, which leaves the
  work package itself untouched.

