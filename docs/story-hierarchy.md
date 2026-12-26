# Story hierarchy — StatsBiker

The tracking hierarchy: **Capability → Feature → Story**. Eight capabilities own **151
features**, and the features own **215 user stories** worth **901 story points**. PLT-04 is withdrawn
(2026-12-12): its two stories, 3 points each, are withdrawn with it and are not in these totals;
LIVE-05 is withdrawn (2026-12-14): its two stories, 3 points each, are withdrawn with it likewise.
A story is a child of exactly one feature, describes one user-visible outcome, and names that
feature in its `## Feature` section. Points are in `storyPoints`, the release in `version`.

**Pending tracker row (2026-12-26):** `docs/requirements.md` gains **`PLT-25`** (CAP-07, `must`,
v0.4 — the Error reports screen, §8.13; 153 feature rows, 142 active, 163 with the ten design
features). The row and its story are not yet cut in project 135 (the tracker holds the 2026-12-14
snapshot below), so the counts here deliberately still derive from that listing; the tracker sync
is a `follow-up:` of the PLT-25 PR.

Every count in this file — the header, the two tables below and the read-back at the end — is a
block-by-block sum of **one** listing of project 135
(`filters=[{"status":{"operator":"*","values":[""]}}]`, 404 rows) read **2026-12-14T22:11:19+01:00**,
and counts `New` rows only: a `Rejected` row is in no total. Features are counted as `New` feature
rows, stories and points as `New` story rows, wherever they hang — two of them still hang under a
withdrawn feature (#781 under PLT-24, #742 under CLU-14) and are counted because the tracker keeps
them `New`. Five more hung there — #681 under DEV-09, #643 under LIVE-08 and #646 under LIVE-09
(withdrawn with their features on 2026-12-13), and #595/#611 under LIVE-05 (withdrawn with it on
2026-12-14) — and are in no total now.

The product is numbered **0.x**: six minor releases and **no 1.0** — there is no major version and
no horizon marker. The tracker's seventh version row, `Backlog` (145), holds the three rows that
are committed to no release (DEV-03, DEV-12, TV-10).

## Counts per capability

| capability | features | stories | points |
|---|---:|---:|---:|
| CAP-01 Ride capture and device connectivity | 17 | 20 | 68 |
| CAP-02 Live view and graphs | 15 | 27 | 87 |
| CAP-03 Workout library and execution | 29 | 43 | 138 |
| CAP-04 Ride persistence and history | 15 | 20 | 105 |
| CAP-06 Interoperability and sync | 17 | 22 | 88 |
| CAP-07 Platform and operations | 24 | 34 | 157 |
| CAP-08 Local multi-device cluster | 23 | 37 | 206 |
| CAP-09 TV client | 11 | 12 | 52 |
| **total** | **151** | **215** | **901** |

CAP-05 (Analysis) is closed with no feature rows; its surviving rules moved to CAP-02, CAP-04 and
CAP-07 on 2026-12-07.

## Points per release

| release | version id | features | stories | points |
|---|---:|---:|---:|---:|
| v0.1 — Ride | 138 | 72 | 104 | 369 |
| v0.2 — History & Export | 139 | 8 | 11 | 51 |
| v0.3 — Every trainer | 143 | 1 | 1 | 3 |
| v0.4 — Connect | 140 | 28 | 40 | 173 |
| v0.5 — Local cluster | 141 | 29 | 45 | 243 |
| v0.6 — TV client | 144 | 10 | 11 | 47 |
| `Backlog` — no release | 145 | 3 | 3 | 15 |
| **total** | | **151** | **215** | **901** |

v0.3 holds five feature rows: DEV-13 (live) and four withdrawn ones (DEV-09, LIVE-07, LIVE-08,
LIVE-09). None of the four is in a feature column, and their stories were withdrawn with them —
LIVE-07's two on 2026-12-12, and the single story of DEV-09, LIVE-08 and LIVE-09 on 2026-12-13 — so
v0.3's story and point columns carry DEV-13's three-point S1 alone: **1 story, 3 points**. Here the
story column equals the live feature column, as it does in `Backlog` (3 / 3) and in no release.

The two stories of the `Backlog` features DEV-03 and DEV-12 (#547, #713) followed their features on
2026-12-13 (journals 1670/1671, v0.3 → `Backlog`) and read `Backlog` themselves: both features are
`could` rows with no v1 commitment (§3 of `docs/requirements.md`), so a story does not stay in a
release its feature has left. `Backlog` therefore carries all three of its stories, one five-point
slice per feature, and every story's version equals its feature's.

## Stories per feature

Every live feature carries a contiguous slice S1…Sn, and no feature carries two stories of the same
subject. LIVE-12 (#835) was the last one without a slice: on 2026-12-13 its two halves were cut as
S1 (#838, the paused state) and S2 (#839, the resume and its 5 s lead-in), so the `0` bucket is
empty. A withdrawn S1 leaves its siblings' numbers where they are (PLT-24 keeps only S2):

| stories on a feature | features | stories |
|---:|---:|---:|
| 4 | 1 | 4 |
| 3 | 4 | 12 |
| 2 | 51 | 102 |
| 1 | 95 | 95 |
| **total** | **151** | **213** |

The 213 sit under the 151 New features (4 + 12 + 102 + 95); the two `New` stories under
withdrawn features (#781, #742) add 2 and make the listing's `New` count **215**.

## Dependencies

The dependency graph is built at **feature** level, not story level: a story that is re-cut or
deleted takes its relations with it, a feature does not. The listing carries **86 `blocks` edges**:
**58** from the ten `DSN-xx` design features to the features each gates, and **28** between
features, three of them now void (`DATA-08`, `PLT-04` and `SYNC-14`, all withdrawn 2026-12-12). The
28, blocker → blocked:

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
| 10 | SYNC-10 (407) | ~~SYNC-14 (411)~~ | **void 2026-12-12, not re-pointed:** SYNC-14 is `Rejected`. The import it carried is SYNC-17 (837) now, but that row names no Garmin client, credential or retry policy of SYNC-10's — it runs behind SYNC-16's `template/library download` switch — so the old justification is not re-argued, and relation 381 still points at the withdrawn row |
| 11 | ~~PLT-02 (415)~~ | ~~PLT-04 (417)~~ | **void 2026-12-12:** PLT-04's second analysis layout was the laptop client PLT-02 ships; PLT-04 is withdrawn and no second layout is built |
| 12 | PLT-02 (415) | PLT-14 (427) | PLT-14 asserts two clients behave alike; the laptop client of PLT-02 is the reference they are held to |
| 13 | DEV-11 (321) | PLT-15 (428) | PLT-15's three-tap cold start depends on DEV-11 having remembered and reconnected the devices |
| 14 | DATA-01 (372) | PLT-05 (418) | PLT-05 keeps the ride local only in the same append-only store that DATA-01 defines |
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
| 26 | LIVE-01 (328) | TV-03 (792) | TV-03 renders the laptop ride screen LIVE-01 defines, enlarged for the room — the screen must exist before it can be blown up |
| 27 | CLU-02 (439) | TV-07 (796) | TV-07's removal path is CLU-02's trust list seen from the TV: there is no device list to remove the TV from until CLU-02 admits devices with a code |
| 28 | CLU-13 (450) | TV-05 (794) | TV-05 is the TV-side face of CLU-13's display-only member; the membership rule must exist before the TV can join as one |

The analysis edges of the old graph (ANA-01, ANA-02, ANA-03, ANA-04, ANA-08, ANA-09) went with the
CAP-05 cut on 2026-12-07; seven `blocks` relations were deleted with those features. The graph has
no cycle: a depth-first search over all 86 edges in that listing found none.

## Milestones

Each milestone gates one release and is linked with `relates` to **every feature row of that
release**, design features included. The ten `DSN-xx` rows and the two features added before
2026-12-13 — LIVE-12 (#835) in v0.1, SYNC-17 (#837) in v0.4 — were the exceptions until 2026-12-13
22:18, when those 12 missing links were written (relations 665–676); the table below is that
read-back plus WKT-29 (#840), linked on 2026-12-14 (relation 677).

| milestone | subject | version gated | due | features linked |
|---|---|---|---|---:|
| 461 | M1 — Ride a workout end to end | v0.1 — Ride (138) | 2027-05-31 | 74 |
| 462 | M2 — Ride history and export usable | v0.2 — History & Export (139) | 2027-09-30 | 10 |
| 463 | M3 — Sync and beta ready | v0.4 — Connect (140) | 2028-05-31 | 30 |
| 788 | M4 — Local cluster usable | v0.5 — Local cluster (141) | 2028-11-30 | 30 |

The four numbers are the feature rows of each version, `Rejected` ones included: v0.1 holds 74 (72
`New` + WKT-28, LIVE-05), v0.2 10 (8 + DATA-08, PLT-04), v0.4 30 (28 + SYNC-14, PLT-24) and v0.5 30 (29 +
CLU-14). Every one of those rows, withdrawn or not, is linked to its release's milestone — the
links describe what the checkpoint gates, they are not a statement about the row's status. A
release-wide gate that skipped its design rows would not gate the release: DSN-01…DSN-05, 08 and 09
each `blocks` the implementation features they unblock, so their absence from M1 left v0.1's design
work outside every checkpoint.

v0.3 and v0.6 carry no milestone, and their features carry no milestone link either.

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

- Listing of **2026-12-14T22:11:19+01:00**: 404 rows — 162 feature rows (151 `New`, 11 `Rejected`),
  228 story rows (215 `New`, 13 `Rejected`), 9 capability rows (8 `New`, CAP-05 `Closed`), 4
  milestones and 1 task. The counts above are that listing's `New` rows; the listing reads 404 rows
  = 379 `New` + 24 `Rejected` + 1 `Closed`.
- **#332 (LIVE-05), #595 (LIVE-05 S1) and #611 (LIVE-05 S2)** were withdrawn on 2026-12-14 on the
  operator's decision (an athlete can never split a block; `Next` or more repeats only): the feature
  reads `Rejected`, `Low`, still v0.1, subject `[CAP-02] LIVE-05 — Withdrawn 2026-12-14: an athlete
  can never split a block`; both stories read `Rejected`, keep High, v0.1 and 3 points each, carry
  the `Withdrawn 2026-12-14: …` marker and a `## Decision 2026-12-14` section quoting the parent's
  withdrawal. CAP-02 (#303) AC7 now states that no action splits a block (still `Covers LIVE-05
  (withdrawn 2026-12-14)`), and M1 (#461) drops `one-action interval split` from its CAP-02 summary
  (range corrected AC1–AC9 → AC1–AC11).
- **#681 (DEV-09 S1), #643 (LIVE-08 S1) and #646 (LIVE-09 S1)** were withdrawn on 2026-12-13: each
  now reads `Rejected`, carries the `Withdrawn …` marker in its subject and a `## Decision` section
  quoting its parent's withdrawal row; the `storyPoints` field was left at its 1 point, the way
  LIVE-07's, PLT-24's and CLU-14's withdrawn stories keep theirs, and no total counts it. Their
  parent rows were not written — the three features still read `Rejected`, v0.3, `Low`.
- LIVE-12 (#835) carries **two** `New` stories and no longer sits in the `0` bucket: #838 (5 points,
  the paused state) and #839 (3 points, the resume and its 5 s lead-in), both parented to #835, both
  `High` in v0.1, both naming the feature in their `## Feature` block. No field of #835 itself was
  written — subject, description, priority, version, parent and status are unchanged — but its
  `lockVersion` went 2 → 3 in journal 1698 at 2026-12-13T21:22:25Z, OpenProject's automatic ancestor
  update (`_Updated automatically by changing values within child work package #838_`), which set the
  scheduling mode from Manual to Automatic. That is the state of every other feature with children:
  161 of the 162 feature rows are on automatic scheduling and the one Manual row is #411 SYNC-14, the
  only feature left with no child.
- Every feature and every story carries a version, and all **228** story rows carry the same version
  as their feature: the #547/#713 pair read v0.3 against two `Backlog` features until both moved at
  2026-12-13T20:49Z (journals 1670/1671); 0 rows without a feature parent.
- **231 relations**: 145 `relates` — the 144 milestone links (74 + 10 + 30 + 30) plus one
  task-to-story link (#834 → #833) — and 86 `blocks` (58 from the ten `DSN-xx` rows, 28 between
  features).
- Each of M1…M4 links **every** feature row of its release: 74 of v0.1's 74, 10 of v0.2's 10, 30 of
  v0.4's 30, 30 of v0.5's 30, and no milestone links a row from another version. The 12 links
  written on 2026-12-13 (relations 665–676: the ten `DSN-xx` rows, LIVE-12 #835, SYNC-17 #837) plus
  relation 677 (WKT-29 #840, 2026-12-14) left the linked rows' `lockVersion` unchanged — a relation
  is not a work-package update. M4 (788) is dated 2028-11-30.
- Deleted and re-GET as 404: WKT-14 (356), WKT-15 (357), stories 715 and 716, relations 512 and
  513, and the empty version 142.
