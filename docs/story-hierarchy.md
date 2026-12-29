# Story hierarchy — StatsBiker

The tracking hierarchy: **Capability → Feature → Story**. Eight capabilities own **153 live
feature rows** — 143 implementation rows and the ten `DSN-xx` design features — and the features
own **218 user stories** worth **901 story points**. Live means the tracker's `New` and `Closed`
rows; a `Rejected` row is in no total. PLT-04 is withdrawn
(2026-12-12): its two stories, 3 points each, are withdrawn with it and are not in these totals;
LIVE-05 is withdrawn (2026-12-14): its two stories, 3 points each, are withdrawn with it likewise
(13 `Rejected` stories in all).
A story is a child of exactly one feature, describes one user-visible outcome, and names that
feature in its `## Feature` section. Points are in `storyPoints`, the release in `version`.

**Three requirement rows are not cut in the tracker (2026-12-29):** `PLT-25` (CAP-07, `must`, the
Error reports screen, §8.13), `DATA-15` (CAP-04, `must`, the single-ride best-effort power curve)
and `DEV-14` (CAP-01, `must`, the shared BLE reason vocabulary) — which is why this listing runs
three feature rows below `docs/requirements.md`'s 156. The new requirement row **`SYNC-18`** is
cut (WP 847, Feature, `New`, High, v0.4 — Connect, parent CAP-06) and carries no story yet: the
one live feature with no child story.

Every count in this file — the header, the two tables below and the read-back at the end — is a
block-by-block sum of **one** listing of project 135
(`filters=[{"status":{"operator":"*","values":[""]}}]`, 410 rows) read **2026-12-29T19:24:42+01:00**,
and counts live rows — `New` and `Closed` — so a `Rejected` row is in no total. Features are counted
as live feature rows, stories and points as live story rows, wherever they hang — two of them still
hang under a withdrawn feature (#781 under PLT-24, #742 under CLU-14) and are counted because the
tracker keeps them live. Five more hung there — #681 under DEV-09, #643 under LIVE-08 and #646
under LIVE-09 (withdrawn with their features on 2026-12-13), and #595/#611 under LIVE-05 (withdrawn
with it on 2026-12-14) — and are in no total now. 65 feature rows and 7 story rows read `Closed`
(the finished work); they stay in every total here.

The product is numbered **0.x**: six minor releases and **no 1.0** — there is no major version and
no horizon marker. The tracker's seventh version row, `Backlog` (145), holds the four rows that
are committed to no release (DEV-03, DEV-12, DEV-13, TV-10).

## Counts per capability

| capability | features | stories | points |
|---|---:|---:|---:|
| CAP-01 Ride capture and device connectivity | 17 | 21 | 68 |
| CAP-02 Live view and graphs | 15 | 27 | 87 |
| CAP-03 Workout library and execution | 29 | 43 | 138 |
| CAP-04 Ride persistence and history | 15 | 20 | 105 |
| CAP-06 Interoperability and sync | 18 | 22 | 88 |
| CAP-07 Platform and operations | 25 | 36 | 157 |
| CAP-08 Local multi-device cluster | 23 | 37 | 206 |
| CAP-09 TV client | 11 | 12 | 52 |
| **total** | **153** | **218** | **901** |

CAP-05 (Analysis) is closed with no feature rows; its surviving rules moved to CAP-02, CAP-04 and
CAP-07 on 2026-12-07.

## Points per release

| release | version id | features | stories | points |
|---|---:|---:|---:|---:|
| v0.1 — Ride | 138 | 68 | 106 | 369 |
| v0.2 — History & Export | 139 | 8 | 11 | 51 |
| v0.3 — Every trainer | 143 | 8 | 2 | 3 |
| v0.4 — Connect | 140 | 26 | 40 | 173 |
| v0.5 — Local cluster | 141 | 29 | 45 | 243 |
| v0.6 — TV client | 144 | 10 | 11 | 47 |
| `Backlog` — no release | 145 | 4 | 3 | 15 |
| **total** | | **153** | **218** | **901** |

v0.3 holds twelve feature rows: eight live ones (DEV-01, DEV-02, DEV-04, DEV-10, PLT-10, PLT-12,
PLT-15, PLT-18 — re-assigned here on 2026-12-20 from v0.1 and v0.4) and four withdrawn ones (DEV-09,
LIVE-07, LIVE-08, LIVE-09). None of the four withdrawn rows is in a feature column. v0.3's story
and point columns are **2 stories, 3 points**: #718 (DEV-13's S1, 3 points, still versioned v0.3
after its feature left for `Backlog`) and #846 (DEV-11's slice, `Closed`, carried here although
its feature reads v0.1, and carrying no `storyPoints`). Fourteen live stories disagree with their
feature's version for the same re-plan reason — the read-back lists them.

The three `Backlog` stories that read `Backlog` themselves are DEV-03's, DEV-12's and TV-10's
(#547, #713, #778), one five-point slice each; both of those features are `could` rows with no v1
commitment (§3 of `docs/requirements.md`). DEV-13 joined `Backlog` on 2026-12-20 without the same
move: its story still reads v0.3.

## Stories per feature

Every live feature carries a contiguous slice S1…Sn, and no feature carries two stories of the same
subject. The `0` bucket holds one row — **SYNC-18** (#847), cut on 2026-12-29 and still without
its story. A withdrawn S1 leaves its siblings' numbers where they are (PLT-24 keeps only S2):

| stories on a feature | features | stories |
|---:|---:|---:|
| 4 | 1 | 4 |
| 3 | 4 | 12 |
| 2 | 53 | 106 |
| 1 | 94 | 94 |
| 0 | 1 | 0 |
| **total** | **153** | **216** |

The 216 sit under the 153 live features (4 + 12 + 106 + 94); the two live stories under
withdrawn features (#781, #742) add 2 and make the listing's live story count **218**.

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
no cycle: a depth-first search over all 86 edges in that listing found none. SYNC-18 (#847) is in
no relation yet, so the graph still carries 231 edges after the insert.

## Milestones

Each milestone gates one release and is linked with `relates` to every feature row of that
release, design features included. The links were last repaired on 2026-12-14 and lag the
2026-12-20 re-plan (read back 2026-12-29T19:24:42+01:00):

| milestone | subject | version gated | due | features linked |
|---|---|---|---|---:|
| 461 | M1 — Ride a workout end to end | v0.1 — Ride (138) | 2027-05-31 | 74 |
| 462 | M2 — Ride history and export usable | v0.2 — History & Export (139) | 2027-09-30 | 10 |
| 463 | M3 — Sync and beta ready | v0.4 — Connect (140) | 2028-05-31 | 30 |
| 788 | M4 — Local cluster usable | v0.5 — Local cluster (141) | 2028-11-30 | 30 |

The four numbers are the tracker's links, `Rejected` rows included: v0.1 holds 70 feature rows
(63 implementation + 7 `DSN-xx`), v0.2 10, v0.4 28 (27 + `DSN-07`), v0.5 30 (29 + `DSN-10`).
M1's 74 are 69 v0.1 rows plus five rows the re-plan moved to v0.3 (DEV-01, DEV-02, DEV-04,
DEV-10, PLT-18), and the umbrella #843 is not linked; M3's 30 are 27 v0.4 rows plus PLT-10,
PLT-12 and PLT-15 (now v0.3), and SYNC-18 (#847) is not linked yet. M2 (10 of 10) and M4
(30 of 30) cover their releases exactly. Repairing the eight links is a tracker decision.
A release-wide gate that skipped its design rows would not gate the release: `DSN-01…DSN-05`,
08 and 09 each `blocks` the implementation features they unblock.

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

- Listing of **2026-12-29T19:24:42+01:00**: **410 rows** — 164 feature rows (88 `New`, 65 `Closed`,
  11 `Rejected`), 231 story rows (211 `New`, 7 `Closed`, 13 `Rejected`), 9 capability rows (8 `New`,
  CAP-05 `Closed`), 4 milestones and 2 tasks. The listing reads 410 rows = 313 `New` + 24 `Rejected`
  + 73 `Closed`. Every feature and every story row carries a version.
- **231 relations**: 145 `relates` — the 144 milestone links (74 + 10 + 30 + 30) plus one
  task-to-story link (#834 → #833) — and 86 `blocks` (58 from the ten `DSN-xx` rows, 28 between
  features, three of them void: DATA-08, PLT-04, SYNC-14). No cycle in the 86 `blocks` edges.
  SYNC-18 (#847) has no relation yet; M3 does not link it.
- **14 live stories carry a different version than their feature parent** — the tracker's 2026-12-20
  re-plan moved eight features to v0.3 (DEV-01, DEV-02, DEV-04, DEV-10, PLT-10, PLT-12, PLT-15,
  PLT-18) and DEV-13 to `Backlog` without moving their stories: #536, #542, #553, #560, #592, #680,
  #687, #692, #697, #718, #723, #740, #836 and #846. The per-release story and point columns group
  by the story's own version, as the tracker holds it.
- **One live story carries no `storyPoints`** — #846 (DEV-11's slice, `Closed`, v0.3).
- **0 story rows without a feature parent**; **65 feature rows and 7 story rows read `Closed`** (the
  finished work, set by `scripts/sync_openproject_progress.py`) and are in every total here.
- **SYNC-18 (#847)** was created on 2026-12-29 as `[CAP-06] SYNC-18 — A ride under five minutes asks
  Discard or Save when the athlete ends it`: Feature, `New`, High, version v0.4 — Connect, parent
  CAP-06 (#307), description byte-identical to the requirement row, `lockVersion` 0. It has no story
  and no relation.
- **Amended rows patched on 2026-12-29** to their new requirement text, each read back byte-equal:
  LIVE-12 (#835, `lockVersion` 5 → 6), WKT-22 (#364, 6 → 7), SYNC-01 (#398, 6 → 7) and DATA-02
  (#373, 6 → 7).
- **Withdrawals** (the 11 `Rejected` feature rows): DEV-09, LIVE-08, LIVE-09, LIVE-07, WKT-28,
  DATA-08, PLT-04, SYNC-14, CLU-14, PLT-24 and LIVE-05 (2026-12-14, an athlete can never split a
  block). The 13 `Rejected` stories: #565 (DATA-08), #595/#611 (LIVE-05), #638/#642 (PLT-04),
  #639/#641 (LIVE-07), #643 (LIVE-08), #646 (LIVE-09), #681 (DEV-09), #780 (PLT-24) and #782/#783
  (WKT-28).
- **Removed earlier and absent from this listing** (see the section above): WKT-14 (#356), WKT-15
  (#357), stories 715 and 716, relations 512 and 513, and the empty version 142.
