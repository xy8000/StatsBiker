# Q18 — the load figure removed: no load on the chart panel, the estimate block or `before-start` — 2026-12-16 (measured)

File `V01.1`, page `Page 1`, read before and after through the Penpot MCP plugin. Operator Q18:
**we do not compute a workout load.** Page unchanged in its frame counts: **170 roots · 625
interactions (0 dangling) · 19 088 → 19 071 walk nodes · 8 960 → 8 950 texts** (10 texts, 3 boards and
4 divider rectangles removed) · **no export**. Task `t_649d0073`. Every box below is a read-back from
the file.

## 1 · Measure first — every `load` and every `62` on the page

A full walk of the 170 roots (frames, sheets, dialogs and the `COMPONENTS` masters) for text matching
`/\bload\b/i` or `/\b62\b/` returned **15 findings on 7 boards** (the `COMPONENTS` library board and
six screen frames) — the figure in 14 places and one sentence that named it:

| # | frame | shape id | layer | text before | box (page) |
|---|---|---|---|---|---|
| 1 | `COMPONENTS` — `cmp / chart-panel` **Wide** master (`…15dc0a0f9b8b`) | `17874b21-de4a-80fc-8009-15dc0a7b7985` | `panel-meta` | `60:00 · 512 kJ · load 62` | `3810, 4182` · 312 × 14 |
| 2 | `COMPONENTS` — `cmp / chart-panel` **Medium** master (`…15dc06fb21c3`) | `17874b21-de4a-80fc-8009-15dc075f9571` | `panel-meta` | `60:00 · 512 kJ · load 62` | `3042, 4182` · 312 × 14 |
| 3 | `DSN-04 · Detail — laptop` — `panels/profile-panel/cmp / chart-panel` (Wide instance) | `17874b21-de4a-80fc-8009-15dc3731741c` | `panel-meta` | `60:00 · 512 kJ · load 62` | `1102, 1156` · 312 × 14 |
| 4 | `DSN-04 · Detail — laptop` — `panels/plan-panel` | `120ac365-205c-8056-8009-102643df8f8d` | `est-k-LOAD` | `LOAD` | `1486, 1464` · 160 × 16 |
| 5 | `DSN-04 · Detail — laptop` — `panels/plan-panel` | `120ac365-205c-8056-8009-102643fc1edf` | `est-v-LOAD` | `62` | `1662, 1458` · 168 × 26 |
| 6 | `DSN-04 · Detail — laptop` — `before-start` | `120ac365-205c-8056-8009-1026454cad09` | `k-2` | `LOAD` | `1302, 1640` · 240 × 14 |
| 7 | `DSN-04 · Detail — laptop` — `before-start` | `120ac365-205c-8056-8009-10264567dccc` | `v-2` | `62` | `1302, 1658` · 240 × 30 |
| 8 | `DSN-04 · Detail — phone` — `estimate/est-strip/col-load` | `120ac365-205c-8056-8009-1026a5e26afd` | `est-load-label` | `LOAD` | `267.33, 6870` · 67 × 12 |
| 9 | `DSN-04 · Detail — phone` — `estimate/est-strip/col-load` | `120ac365-205c-8056-8009-1026a5fe5de9` | `est-load` | `62` | `267.33, 6884` · 67 × 28 |
| 10 | `DSN-04 · Detail — repeat 4` — `estimate/est-strip/col-load` | `120ac365-205c-8056-8009-1026ae5cd99f` | `est-load-label` | `LOAD` | `267.33, 7738` · 67 × 12 |
| 11 | `DSN-04 · Detail — repeat 4` — `estimate/est-strip/col-load` | `120ac365-205c-8056-8009-1026ae793011` | `est-load` | `72` | `267.33, 7752` · 67 × 28 |
| 12 | `DSN-04 · Planned — one tap to detail` — `estimate/est-strip/col-load` | `120ac365-205c-8056-8009-1026becc83a4` | `est-load-label` | `LOAD` | `267.33, 8606` · 67 × 12 |
| 13 | `DSN-04 · Planned — one tap to detail` — `estimate/est-strip/col-load` | `120ac365-205c-8056-8009-1026beea3686` | `est-load` | `62` | `267.33, 8620` · 67 × 28 |
| 14 | `DSN-04 · Pre-start — plan agrees` — `plan-card` | `120ac365-205c-8056-8009-10278086b47a` | `plan-meta` | `60:00 · 512 kJ · load 62 · 3 × 10 at 198 W` | `36, 9038` · 320 × 16 |
| 15 | `L11 Summary details` | `17874b21-de4a-80fc-8009-15c37888cc5a` | `snapshot` | `Zones and load are computed from this snapshot, not from today’s FTP — a later FTP change cannot rewrite a finished ride.` | `702, 24608` · 1152 × 18 |

**The third `chart-panel` master (Compact, 358 × 240) and its three phone instances never carried a
load:** their `panel-meta` reads `60:00 · 3 × 10` (and `74:00 · 4 × 10` on `repeat 4`). The figure
existed on the laptop master (Wide) and the Medium master only — Medium has **no instance** on the
page, so editing the two masters and the one Wide instance is what changes every screen.

**Reviewed and kept — not the figure** (a sweep after the edit leaves exactly these):

| where | text | why it stays |
|---|---|---|
| `DSN-11 · Exporting — phone` / `— laptop` | `progress-line`: `1,842 of 2,997 samples · 62 %` | export progress, not a load |
| `DSN-09 · Connection log — phone` / `— laptop` | `earlier`: `124 earlier entries — scroll to load` | "load" as in load more |
| `DSN-12 · Library error — phone` / `— laptop` | `title`: `Could not load 4 files` | "load" as in open files |
| `12 Sync` `meta` | `upload 2847193642 · ride 8f3c2a1b` | an upload id |
| 27 layer names (`sync-download`, `sync-upload`, `row-download-state`, `row-upload-state`, `row-workout-download`, `div-workout-download`, `row-ride-upload`, `div-ride-upload`, `row-download-q`, `row-upload-q`, … on `12 Sync`, `L10 Sync`, the four `DSN-07` frames and `DSN-08 · Data & privacy — laptop`) | — | contain "load" only inside download/upload |

## 2 · What was changed — per finding

### 2.1 `panel-meta` on the two masters and the laptop instance (findings 1–3)

Text only, the drawn box stays (`320` → **312 × 14**, right-aligned inside it — the ink still ends on
the panel's 24 px right inset, `4121.0` on the master, `1414.0` in the instance):

| shape | master | text before → after | box before → after | ink width before → after |
|---|---|---|---|---|
| `panel-meta` `…15dc0a7b7985` | Wide, `736 × 460` | `60:00 · 512 kJ · load 62` → **`60:00 · 512 kJ`** | `3810, 4182` 312 × 14 → **unchanged** | 101.73 → 61.08 (ink `4019.27 → 4059.92`, ends `4121.0`) |
| `panel-meta` `…15dc075f9571` | Medium, `552 × 460` | same → **`60:00 · 512 kJ`** | `3042, 4182` 312 × 14 → **unchanged** | 101.73 → 61.08 (ink `3252.27 → 3292.92`, ends `3354.0`) |
| `panel-meta` `…15dc3731741c` | laptop instance (`DSN-04 · Detail — laptop`, `profile-panel`) | inherits the master → **`60:00 · 512 kJ`**, no local override written | `1102, 1156` 312 × 14 → **unchanged** | 101.73 → 61.08 (ink `1312.27 → 1352.92`, ends `1414.0`) |

### 2.2 `DSN-04 · Detail — laptop` — `panels/plan-panel` estimate rows (findings 4–5)

`est-k-LOAD` and `est-v-LOAD` deleted. The rows below close the 34 px pitch (label rows at
1396 / 1430 / **1464**; value boxes at 1390 / 1424 / **1458**), so `div3` and the three lines under
it move up one pitch — no empty slot and no gap changed:

| shape | id | box before | box after |
|---|---|---|---|
| `est-k-LOAD` | `120ac365-205c-8056-8009-102643df8f8d` | `1486, 1464` 160 × 16 | **removed** |
| `est-v-LOAD` | `120ac365-205c-8056-8009-102643fc1edf` | `1662, 1458` 168 × 26 | **removed** |
| `div3` | `120ac365-205c-8056-8009-1026441b3118` | `1486, 1502` 344 × 1 | **`1486, 1468`** 344 × 1 |
| `est-req` | `120ac365-205c-8056-8009-1026442df128` | `1486, 1516` 210 × 14 | **`1486, 1482`** 210 × 14 |
| `est-match` | `120ac365-205c-8056-8009-1026444964ae` | `1706, 1516` 124 × 14 | **`1706, 1482`** 124 × 14 |
| `est-tech` | `120ac365-205c-8056-8009-10264468a017` | `1486, 1540` 344 × 14 | **`1486, 1506`** 344 × 14 |

`plan-panel` stays `1462, 1136` **392 × 460** (it shares the 460 row with the 736 chart panel) and
`est-k/v-DURATION`, `est-k/v-WORK` are untouched. No dense-box children (`plan-panel` is absolute, no
flex), so nothing else moved: `div3` now sits 18 px under `est-v-WORK`'s box exactly as it sat under
`est-v-LOAD`'s, `est-req` 14 px under the rule, `est-tech` 24 px under `est-req` — the same three
offsets as before.

### 2.3 `DSN-04 · Detail — laptop` — `before-start` strip (findings 6–7)

The strip was four 240-wide columns at `726 / 1014 / 1302 / 1590` with a rule at `col + 252`. With
`LOAD` gone the three remaining cells take the same 1104 px content width in one even rhythm
(`726 → 1158 → 1590`, pitch 432) and the two rules stand in the middle of the gaps (96 / 95 px each
side of the 1 px rule):

| shape | id | text | box before | box after |
|---|---|---|---|---|
| `k-2` | `120ac365-205c-8056-8009-1026454cad09` | `LOAD` | `1302, 1640` 240 × 14 | **removed** |
| `v-2` | `120ac365-205c-8056-8009-10264567dccc` | `62` | `1302, 1658` 240 × 30 | **removed** |
| `div-2` | `120ac365-205c-8056-8009-102645876543` | — | `1554, 1644` 1 × 48 | **removed** |
| `k-1` | `120ac365-205c-8056-8009-102644fea790` | `WORK` | `1014, 1640` 240 × 14 | **`1158, 1640`** 240 × 14 |
| `v-1` | `120ac365-205c-8056-8009-1026451af583` | `512 kJ` | `1014, 1658` 240 × 30 | **`1158, 1658`** 240 × 30 |
| `div-0` | `120ac365-205c-8056-8009-102644eb3966` | — | `978, 1644` 1 × 48 | **`1062, 1644`** 1 × 48 |
| `div-1` | `120ac365-205c-8056-8009-1026453930ad` | — | `1266, 1644` 1 × 48 | **`1494, 1644`** 1 × 48 |

Unchanged: `k-0`/`v-0` (`DURATION` · `60:00`, `726`), `k-3`/`v-3` (`NOW` · `4 sensors ready · ERG`,
`1590`) and the strip's own box `702, 1620` 1152 × 96. Children keep `left`/`top`.

### 2.4 Phone estimate strip — three frames (findings 8–13)

`col-load` (its board and its two texts) and `est-div2` deleted in `DSN-04 · Detail — phone`,
`DSN-04 · Detail — repeat 4` and `DSN-04 · Planned — one tap to detail`. `est-strip` is a flex row
with `columnGap 12` and `fill` columns, so the two remaining columns re-divided themselves in the
same edit — the same rule, nothing hand-placed:

| shape | box before (all three) | box after (all three) |
|---|---|---|
| `col-duration` | `36` · 90.67 × 46 | `36` · **148.5 × 46** |
| `est-div1` | `138.67` · 1 × 44 | **`196.5`** · 1 × 44 |
| `col-work` | `151.67` · 90.67 × 46 | **`209.5`** · 148.5 × 46 |
| `est-div2` | `254.33` · 1 × 44 | **removed** |
| `col-load` | `267.33` · 90.67 × 46 (`est-load-label` + `est-load`) | **removed** |

Per frame: the strip stays at `36, 6866` / `36, 7734` / `36, 8602`, 322 × 46; the two columns and the
rule read `148.5 + 12 + 1 + 12 + 148.5 = 322` exactly. Removed ids — `Detail — phone`:
`col-load` `df578486-e5cd-803e-8009-176df3a94a41` (`est-load-label` `…1026a5e26afd`, `est-load`
`…1026a5fe5de9`), `est-div2` `120ac365-205c-8056-8009-1026a558b5cd`; `Detail — repeat 4`: `col-load`
`df578486-e5cd-803e-8009-176e89a4e465` (`…1026ae5cd99f`, `…1026ae793011`, the value being `72`),
`est-div2` `…1026add40e11`; `Planned`: `col-load` `df578486-e5cd-803e-8009-176e8ff604fe`
(`…1026becc83a4`, `…1026beea3686`), `est-div2` `…1026be402d19`.

### 2.5 `DSN-04 · Pre-start — plan agrees` — `plan-card/plan-meta` (finding 14)

Text only; the card (`16, 8980` 358 × 120) and the box (`36, 9038` **320 × 16**, left-aligned) stay:

| shape | id | text before → after | box | ink |
|---|---|---|---|---|
| `plan-meta` | `120ac365-205c-8056-8009-10278086b47a` | `60:00 · 512 kJ · load 62 · 3 × 10 at 198 W` → **`60:00 · 512 kJ · 3 × 10 at 198 W`** | `36, 9038` 320 × 16 → unchanged | 135.57 wide inside the 320 box |

### 2.6 `L11 Summary details` — the rule under the snapshot (finding 15)

The sentence named `load` as something the app computes; with Q18 it no longer is. Text only, the
box (`702, 24608` **1152 × 18**, `leftright`/`top`) stays:

| shape | id | text before → after | box | ink width before → after |
|---|---|---|---|---|
| `snapshot` | `17874b21-de4a-80fc-8009-15c37888cc5a` | `Zones and load are computed from this snapshot, …` → **`Zones are computed from this snapshot, not from today’s FTP — a later FTP change cannot rewrite a finished ride.`** | `702, 24608` 1152 × 18 → unchanged | 613.52 → 567.13 |

The other `snapshot` text on that frame (`17874b21-…-1517b26c2dd5`, `Snapshot in this ride · FTP 225 W
…`) and the `devices` / `facts` lines are untouched. **Flagged for the operator:** this sentence was
not a figure — it was edited because leaving "Zones **and load** are computed" would keep the claim
alive after the figure is gone; restoring it is one text edit.

## 3 · Verification (fresh read-backs, no export)

- **Sweep after the edit:** text matching `/\bload\b/i` or `/\b62\b/` → only the kept items of §1
  (`62 %` ×2, `scroll to load` ×2, `Could not load 4 files` ×2, `upload …` ×1). **0 load figures, 0
  `LOAD` labels, 0 `load 62`.**
- **Counts:** 170 roots before and after · **625 interactions, 0 dangling** · walk nodes
  19 088 → **19 071** (−17: 6 phone texts + 3 `col-load` boards + 3 `est-div2`, 2 plan-panel texts,
  `k-2`/`v-2` + `div-2`) · texts 8 960 → **8 950** (−10: 6 phone texts, `est-k/v-LOAD`, `k-2`/`v-2`).
- **Boxes:** every changed box re-read in a separate call after the write (§2 tables); unchanged
  shapes are not listed because they were not touched.
- **Overlaps:** `est-strip` **0** in all three frames; `before-start` **0**; `plan-panel` keeps its
  three pre-existing value/label pairs (`repeats-value`/`repeats-unit`, `rep-dec`/`rep-dec-label`,
  `rep-inc`/`rep-inc-label`) — untouched, **0 new**.
- **Inheritance:** the laptop instance `panel-meta` (`…15dc3731741c`) reads `60:00 · 512 kJ` with
  **no local override written** — the master edit reached it.
- **Frames not resized:** `DSN-04 · Detail — laptop` 1440 × 900, the three phone frames 390 × 844,
  `DSN-04 · Pre-start — plan agrees` 390 × 844, `L11 Summary details` 1440 × 900.
- **0 exports.**

## 4 · Open, not touched here

- **`docs/requirements.md`** `WKT-09` ("duration, total work (kJ) and load"), `WKT-10` ("duration and
  load figures") and §8.4 still name the load estimate; the plan records the load word as unmet
  until a model exists (Q18 = a). A requirement edit waits for the operator.
- **`docs/penpot/dsn-alignment.md`** (the 2026-12-12 audit) carries the arithmetic check `load 62 ✔`
  / `load 72 ✔`; it is a dated audit record and was left as written.
- **`docs/planning/v0.1-implementation-questions.md`** still lists Q18 as a question with
  recommendation (a); closing it there belongs to the planning note, not to this design card.

## 5 · Docs updated in the same run

- `docs/penpot/coverage-matrix.md` — `WKT-09` moved **shown → partial** (missing: `load`; Q18) in the
  per-feature table, its CAP-03 header (23 shown → **22 shown, 1 partial**), the §3 rollup
  (**110 / 3 → 109 / 4**, share 87 % unchanged) and the closure table; `WKT-06` and §13.2 lose the
  `load 72` sample; `ANA-10` and §16.2 quote the shortened `L11` sentence; `WKT-10` notes the
  omission.
- `docs/design-system/component-contract.md` / `.json` — `chart-panel` `panel-meta` sample for `Wide`
  and `Medium`: `60:00 · 512 kJ · load 62` → `60:00 · 512 kJ`.
