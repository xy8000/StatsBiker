# 64 `Label` / `Value` placeholder texts in 5 laptop frames — restored 2026-12-14

File `V01.1`, page `Page 1`, **167 roots / 17 905 shapes**, `Dark` active (no toggle issued in this
run). Found by the Light export pass (`themes.md` §11, commit `ea48ec5`); this run writes copy only —
`characters` on 62 text layers, plus `hidden` on 15 row content boards that the 2026-12-13 button
audit had switched off.

## What was actually broken — two classes, not one

The card measured 64 placeholders in 5 frames. A pixel export of each frame before the edit splits
them into **34 texts that painted `Label` / `Value`** and **30 texts that painted nothing at all**,
because their content board was hidden:

| class | rows | texts | what the export showed |
|---|---:|---:|---|
| A — placeholder copy, row visible | 17 | 34 | `Label` + `Value` in the row slot |
| B — placeholder copy, content board hidden | 15 | 30 | an **empty** 56 px slot with a rule — no row at all |

Class B is the worse defect and the card could not see it: `DSN-13 · Trusted devices — laptop` and
`DSN-11 · File — laptop` rendered as headings plus statements with **five resp. nine empty rows**,
and `L07 Settings`'s fifth row (the `Cluster` entry) was an empty slot too. Cause:
`button-audit.md`, section *Duplicates (17)* — *"`row` hand copies sitting exactly on a `cmp /
pref-row*` instance — `DSN-11 · File` ×9, `DSN-13 · Trusted devices` ×5, `DSN-08 HR — laptop` ×2,
`L07 Settings` ×1 — hidden and renamed `void-row`"*. Those 17 boards are the **instance's own
content**, not a duplicate stacked on top of it: hiding them removed the row's label, value and
meta and left the instance's `divider` alone in the slot.

Same family as `fixes-2026-12-13-header-copy.md`: the master's text pair was wrapped into
`label-block` / `value-block` boards, so a copy carries `row` (or, after the audit pass,
`void-row`) instead of the master's direct children and every per-copy string is the master's own
`Label` / `Value`.

## Restored — 31 rows, 62 texts

One line per layer pair. `source` names the document that quotes the string; *twin* means the same
row is drawn with real copy on the other client's frame of the same surface.

### `L07 Settings` — 5 rows (10 texts)

| row (y) | label | value | source |
|---|---|---|---|
| `col-athlete/row-restore` 32 937 | `Restore starter workouts` | `8 templates` | `laptop-screens.md` §L07 keeps the row in the Workouts block; pair quoted on the twin `DSN-08 · Data & privacy — phone` |
| `col-signals/row-hr-zones` 32 852 | `Heart-rate zones` | `Z1–Z5 · estimated` | `dsn-08-athlete-settings.md:57` names the entry; pair on the twin `09 Settings` |
| `col-signals/row-privacy` 32 908 | `Privacy & data` | `2 of 5 granted` | same, twin `09 Settings` |
| `row-sync` 33 055 | `Intervals.icu` | `Connected` | twin `09 Settings` (`SYNC` section); `laptop-screens.md` §L07 makes the row the entry to L10 |
| `cmp / pref-row` (Cluster) 33 111 | `Cluster` | `Pixel 8 · phone` | `dsn-10-cluster.md:107–115` (*"`Cluster` as a `cmp / pref-row` instance at 264,603"*); pair on the twin `09 Settings` — **row unhidden** |

### `L10 Sync` — 4 rows (8 texts)

| row (y) | label | value | source |
|---|---|---|---|
| `dest-intervals` 54 380 | `Intervals.icu` | `Connected` | `dsn-07-sync.md` destination table |
| `dest-strava` 54 436 | `Strava` | `Connected` | same |
| `dest-garmin` 54 492 | `Garmin Connect` | `Connected` | same, incl. *"one state, one truth"* (`13/400` is the type spec, not copy) |
| `field-map` 54 580 | `Field mapping` | `Strava · 3 of 4` | `dsn-07-sync.md:138` verbatim, and the twin `12 Sync`'s own `field-map` row |

### `DSN-08 · Data & privacy — laptop` — 8 of 9 rows (16 texts)

| row (y) | label | value | source |
|---|---|---|---|
| `row-rides-stored` 28 836 | `Rides stored` | `47 · 1.2 GB` | twin `DSN-08 · Data & privacy — phone` |
| `row-retention` 28 892 | `Retention` | `Keep raw forever` | twin |
| `row-migrated` 28 948 | — **left as is** | — **left as is** | no record — see veto list |
| `row-last-backup` 29 004 | `Last backup` | `12 Dec 06:40` | twin |
| `row-backup-copy` 29 060 | `Back up now` | `1.2 GB` | twin |
| `row-intervals-icu` 28 836 | `Intervals.icu` | `Off` | twin (`OUTBOUND`) |
| `row-planned-workouts` 28 892 | `Planned workouts` | `Off` | `dsn-08` decision 8 |
| `row-templates` 28 948 | `Templates` | `Off` | `dsn-08` decision 8 |
| `row-ride-upload` 29 004 | `Ride upload` | `Off` | `dsn-08` decision 8 |

### `DSN-13 · Trusted devices — laptop` — 5 rows (10 texts), all unhidden

| row (y) | label | value | source |
|---|---|---|---|
| 51 488 | `LP-XPS 15` | `this device · Main · current` | `dsn-13-pairing.md:43` |
| 51 544 | `Pixel 8` | `paired 4 Dec · key pinned` | same |
| 51 600 | `Tab S6` | `paired 4 Dec · key pinned` | same |
| 51 720 (`REFUSED`) | `ThinkPad · laptop` | `asked 10:41 · no code entered · Refused · not in the trust list` | same |
| 52 046 | `Pair another device` | *(empty)* | same — the record writes the row as `Pair another device ›`; the value layer carries a no-break space because `characters = ''` is refused by the API. Leaving the `›` out is the open half, see below |

### `DSN-11 · File — laptop` — 9 rows (18 texts), all unhidden

Row order and offsets match `dsn-11-export.md` exactly (`RECORD` 5 rows at +120…+344, `LAPS AND
TARGETS` 2 at +456/+512, `ROUND TRIP` 2 at +624/+680):

| row (y) | label | value |
|---|---|---|
| 59 448 | `SAMPLES` | `2,997 at 1 Hz, no resampling` |
| 59 504 | `STREAM` | `three channels per source, timestamps kept` |
| 59 560 | `SERIES` | `one resolved source per metric, both raw sources in the log` |
| 59 616 | `GAPS` | `two gaps as events` |
| 59 672 | `SOURCE CHANGE` | `09:04 Assioma → Kickr V5, event + developer field` |
| 59 784 | `LAPS` | `6 blocks with target power 200 / 210 / 225 W` |
| 59 840 | `THRESHOLD POWER` | `FIT threshold_power 225 W, HR max 185, this ride's own` |
| 59 952 | `VALIDATOR` | `2,997 samples, start / duration / avg power within 0.1 %` |
| 60 008 | `TCX · CSV` | `same timestamps and values` |

All 18 strings are the `dsn-11-export.md` §*The file's contents* table verbatim. No string in this
run was invented.

## Veto list — one line per open string (nothing invented)

1. `row-migrated` on `DSN-08 · Data & privacy — laptop` (`Label` / `Value`, still painting).
   `component-inventory.md:612` lists the row as present, but §29 of the record removed every
   version statement (`coverage-matrix.md:280` — *"nothing on any screen states or controls a
   version"*) and `coverage-matrix.md:104` gives `ON THIS DEVICE` **four** rows, not five. The only
   quoted migrated string is `Migrated — 12 Dec 06:40, v2 → v3` (`dsn-08` decision 7), which would
   re-introduce the version the operator removed. **Delete the row, or confirm the string.**
2. `L07 Settings` subtitle — reads `Subtitle` and is hidden; `dsn-08:57` records a subtitle on
   `L07` and no document quotes its text. Not a `Label`/`Value`; untouched.
3. `DSN-13` `Pair another device` — the record writes the row with a trailing `›`; the copy's
   `chevron` is hidden by the audit pass (`button-audit.md`: *"Chevron (`›`) and hit children
   removed"*). Rendering the arrow is a visibility decision, not copy.
4. `L10` destination values — written as the state alone (`Connected`), which is what `dsn-07`
   says the laptop tile carries. The identity strings (`synced 4 min ago`,
   `upload 2847193642 · ride 8f3c2a1b`, `Pull-only · JSON, FIT`) live in the row's `meta` layer,
   hidden in this master; showing them is unhiding, not copy.
5. The master's own `Label` / `Value` (`COMPONENTS / cmp / pref-row-wide`) — **left as is on
   purpose**: the placeholder is what makes the next copy that never got its override visible.
   Changing it would have hidden this class for good.

## Barely-visible half: the values clip out of their columns

Rows on `L07` and `DSN-08` are **1152-wide copies of `cmp / pref-row-wide` sitting inside 560-wide
columns with `clipContent`**; the value box is 852 wide at `+300`, right-aligned, so its ink lands
outside the column and never repaints. `component-inventory.md` records these rows as 560 wide with
`value 200 × 56 @300` (`L07`) and `value 240 × 56 @320` (`DSN-08`). The labels now read; **the
values stay invisible** until the boxes are re-cut — out of this card's scope (no box, size or
position changes), filed as a follow-up.

## Verification

- **Placeholder sweep, page-wide**: 66 → **4**. The four left are the master's own pair and
  `row-migrated`'s pair. `0` painted placeholders remain on the five frames.
- **Roots 167, shapes 17 905 — identical before and after**, and none was added or removed.
- **Boxes**: every one of the 62 written texts keeps its recorded box — label `300 × 56` at
  `x 702` / `1294`, value `852 × 56` at `x 1002` / `1594`, `15`/`13`, `growType fixed`; the five
  frames' own boxes are unchanged. One geometry side effect: unhiding a row's content board
  re-laid its `divider` from the row's top (`+0`) to the master's position (`+55`) — 15 dividers,
  no other shape moved. That is the master's own anatomy; the surviving rows on `L07` / `L10` /
  `DSN-08` keep their divider **hidden**, so the two states now differ (see open item 4).
- **Pixels** (`ImageChops.difference`, before/after exported in the same run, `Dark`):

  | frame | size | changed bbox | differing px |
  |---|---|---:|---:|
  | `L07 Settings` | 1440 × 900 | 264,365 – 1416,659 | 4 898 |
  | `L10 Sync` | 1440 × 1172 | 264,132 – 1416,347 | 3 601 |
  | `DSN-08 · Data & privacy — laptop` | 1440 × 900 | 266,140 – 973,379 | 4 270 |
  | `DSN-13 · Trusted devices — laptop` | 1440 × 900 | 264,112 – 1416,726 | 17 169 |
  | `DSN-11 · File — laptop` | 1440 × 900 | 264,120 – 1416,736 | 34 349 |

  Every bbox is the row band of its frame and nothing else. **Control frame**: `01 Home` exported
  now against `exports/dark-01-home-after-light-pass.png` (commit `ea48ec5`) — `bbox None`,
  **0 differing pixels**, so the renderer is stable and no frame outside the five changed.
- Exports: `exports/row-copy-<frame>-before.png` / `-after.png` (10 files).

## Open, reported not fixed

**Items 1–4 were closed the same day** in `fixes-2026-12-14-row-geometry.md` (boxes, sizes and
alignment only: `L07` 200 @300, `DSN-08` 240 @320, `DSN-13` 720 on the two link rows, `DSN-11`
772 @380 left, and one divider rule with two sibling exceptions). Item 1's own count was one too
high — `row-sync` is 1152 wide, so `300 + 852` fits it exactly and only 12 rows lost their value.
Item 5 was closed by `18cdfd0` (the pair sat side by side, not stacked).

1. **Values are invisible on `L07`'s four column rows and on all nine `DSN-08` rows** — row copies
   are the wide master's 1152 geometry inside 560 columns (see above). Needs the rows re-cut to
   560 (label 320 / value 240 @320).
2. **`DSN-13` `Unpair` sits on the value ink.** `dsn-13-pairing.md` decision 5 narrowed the row's
   value box `852 → 720` *"so the two never collide"*; the copy still carries 852, so `paired 4 Dec
   · key pinned` runs under `Unpair` at x 1316–1416. Visible now that the row has copy.
3. **`DSN-11` values are right-aligned at 1854** (852 box); `dsn-11-export.md` documents
   *"value 13/400, left-aligned from 644, 772 wide"*.
4. ~~**Row anatomy differs between restored and untouched rows** — the 15 restored rows show their
   `divider` at `+55`, the rows on `L07` / `L10` / `DSN-08` keep it hidden. One of the two is
   wrong; which one is a house-style call.~~
   **Closed 2026-12-14 — the house-style call is the record's own rule.**
   `fixes-2026-12-14-row-geometry.md` switched `L07`'s `row-hr-zones` / `row-privacy` on and
   normalised every divider to `+55`; `fixes-2026-12-14-hr-row-geometry.md` re-measured the whole
   family afterwards: of **57 `pref-row` / `pref-row-wide` copies, 57 carry a `divider`, every one at
   `+55`, 55 visible and 2 hidden** — both on `L07`, where the frame draws that line itself
   (`row-restore` → `div-workouts`, `row-sync` → `div-sync`) — and **0 copies paint a divider on top of
   a frame rule**. The rule is *the row owns its bottom rule, hidden only where the frame draws the
   same line as a sibling*, so no further shape was switched.
5. ~~**Two more of the audit's 17 hidden rows are outside this card.**~~ **Closed 2026-12-14
   (t_ac48499c).** `DSN-08 · Heart-rate zones — laptop`'s two `CHANGE MAX HR` actions sat behind
   their hidden `void-row` copy boards; both boards are visible now and the rows paint
   `Estimate from age` / `220 − age` and `Type a measured value` / `185 bpm`.
   The card read *"both rows sit at `y 31 248`"* as a stack, but the pair measures `x 702–1166` and
   `x 1390–1854` — **same `y`, different `x`, 224 px gutter, no overlap**: they sit side by side,
   which is what `dsn-08-athlete-settings.md` records (*"the two actions side by side"*) and what
   the export shows. No `y` was changed, because there was nothing to separate.
   One side effect, the master's own: the unhide re-laid both `divider`s from the row top (`+0`)
   to `+55`, the same re-lay the 15 restored rows showed.
   Exports `exports/hr-rows-laptop-before.png` / `-after.png` — changed bbox `264,636 – 1416,692`
   (the row band), 3 507 px; control `01 Home` 0 differing px. Roots 167 and 17 906 shapes before
   and after.
   ~~**Still open, filed separately:** both rows are the phone-sized 464 `cmp / pref-row`, the only
   screen use of that master, so each row draws its own 464 `divider` and the pair leaves a 224 px
   break in the hairline — where every other laptop row is a 1152 `cmp / pref-row-wide` with one
   full-width rule at `+55`.~~
   **Closed 2026-12-14 (`t_0e12a35f`, `fixes-2026-12-14-hr-row-geometry.md`).** Both 464 copies were
   replaced by two 1152 `cmp / pref-row-wide` copies at frame `264,636` and `264,692`, carrying the
   same two strings and the family's ramp (`label` 15/600, `value` 13/400 right); `change-note`,
   `rule-power`, `sec-power`, `power-line` and `power-note` moved `+56` and the frame stays
   1440 × 900. One full-width hairline per row, no break. 17 906 → 17 914 shapes (−10 deleted,
   +18 added); `button-audit.md`'s duplicate count 17 → 15.
